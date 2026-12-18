use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::mt5_pipe::{
    connect_slot_with_fallback, normalize_lot, pipe_exists_in_namespace,
    resolve_symbol_for_account, round_to_digits, strip_common_suffix, AnyMt5Client,
    DirectMt5Client, PipeAccountInfo, PipeOrder, PipePosition, PipeTradeResult, PythonPipeClient,
    MAGIC_MULTI_TRADER, ORDER_TYPE_BUY_LIMIT, ORDER_TYPE_BUY_STOP, ORDER_TYPE_SELL_LIMIT,
    ORDER_TYPE_SELL_STOP, POS_TYPE_BUY, POS_TYPE_SELL,
};
use crate::protocol::{ActiveBridge, BridgeMode};
use crate::worker::Mt5TerminalInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BroadcastLotMode {
    SameLot,
    ProportionalEquity,
}

impl BroadcastLotMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::SameLot => "Same Lot on All",
            Self::ProportionalEquity => "Proportional Equity",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AccountSlotState {
    pub terminal_id: String,
    pub exe_path: String,
    pub label: String,
    pub connected: bool,
    pub active_bridge: ActiveBridge,
    pub status: String,
    pub account: Option<PipeAccountInfo>,
    pub symbols: Vec<String>,
    pub positions: Vec<PipePosition>,
    pub orders: Vec<PipeOrder>,
}

#[derive(Debug, Clone)]
pub enum MultiCommand {
    RefreshNow,
    SetBridgeMode(BridgeMode),
    SetSyncConfig {
        primary_exe: String,
        enabled_exes: Vec<String>,
        sync_linked: bool,
    },
    BroadcastOrder {
        batch_id: u64,
        targets: Vec<String>,
        symbol: String,
        side: String,
        order_kind: String,
        base_volume: f64,
        reference_equity: f64,
        lot_mode: BroadcastLotMode,
        price: f64,
        sl: f64,
        tp: f64,
    },
    ModifyPositionAll {
        primary_exe: String,
        primary_ticket: u64,
        symbol: String,
        sl: f64,
        tp: f64,
        sync_linked: bool,
    },
    ModifyOrderAll {
        primary_exe: String,
        primary_ticket: u64,
        symbol: String,
        price: f64,
        sl: f64,
        tp: f64,
        sync_linked: bool,
    },
    ClosePositionAll {
        primary_exe: String,
        primary_ticket: u64,
        sync_linked: bool,
    },
    CancelOrderAll {
        primary_exe: String,
        primary_ticket: u64,
        sync_linked: bool,
    },
    CloseSlotPosition {
        exe_path: String,
        ticket: u64,
    },
    ModifySlotPosition {
        exe_path: String,
        ticket: u64,
        sl: f64,
        tp: f64,
    },
}

#[derive(Debug, Clone)]
pub struct AccountExecLog {
    pub label: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub enum MultiEvent {
    Snapshot(Vec<AccountSlotState>),
    BatchLog {
        title: String,
        results: Vec<AccountExecLog>,
    },
}

struct ManagedPipe {
    info: Mt5TerminalInfo,
    client: Option<AnyMt5Client>,
    connecting: bool,
    next_connect_at: Instant,
    state: AccountSlotState,
}

type AsyncConnMsg = (usize, u64, Result<(AnyMt5Client, ActiveBridge, Vec<String>), String>);

#[derive(Debug, Clone)]
struct LinkedEntry {
    exe_path: String,
    ticket: i64,
    symbol: String,
}

pub struct MultiAccountBridge {
    cmd_tx: mpsc::Sender<MultiCommand>,
    pub event_rx: mpsc::Receiver<MultiEvent>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MultiAccountBridge {
    pub fn start(
        terminals: Vec<Mt5TerminalInfo>,
        bridge_mode: BridgeMode,
        ctx: eframe::egui::Context,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<MultiCommand>();
        let (event_tx, event_rx) = mpsc::channel::<MultiEvent>();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_bg = Arc::clone(&shutdown);

        let handle = thread::spawn(move || {
            run_multi_loop(terminals, bridge_mode, cmd_rx, event_tx, shutdown_bg, ctx);
        });

        Self {
            cmd_tx,
            event_rx,
            shutdown,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: MultiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }
}

impl Drop for MultiAccountBridge {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn format_trade_msg(action: &str, symbol: &str, vol: Option<f64>, res: &PipeTradeResult) -> String {
    let vol_s = vol.map(|v| format!(" {v:.2}")).unwrap_or_default();
    if res.ok {
        let ticket = if res.pos_id > 0 { res.pos_id } else { res.order };
        if res.error.is_empty() {
            format!("{action}{vol_s} {symbol} -> #{ticket} ({})", res.ret_comment)
        } else {
            format!("{action}{vol_s} {symbol} -> #{ticket} ({})", res.error)
        }
    } else if !res.error.is_empty() {
        format!("{action}{vol_s} {symbol} FAILED: {}", res.error)
    } else {
        format!("{action}{vol_s} {symbol} REJECTED ({}: {})", res.retcode, res.ret_comment)
    }
}

fn apply_slot_connect_result(
    p: &mut ManagedPipe,
    mode: BridgeMode,
    res: Result<(AnyMt5Client, ActiveBridge, Vec<String>), String>,
) {
    match res {
        Ok((client, active, syms)) => {
            if !syms.is_empty() {
                p.state.symbols = syms;
            }
            p.client = Some(client);
            p.state.connected = true;
            p.state.active_bridge = active;
            p.state.status = format!("Connected ({})", active.label());
        }
        Err(err) => {
            p.client = None;
            p.state.connected = false;
            p.state.active_bridge = ActiveBridge::None;
            p.state.status = if err.contains("Offline") || err.contains("pipe") {
                if mode == BridgeMode::RustOnly {
                    "Offline / Rust pipe unavailable".to_string()
                } else if err.contains("Python") {
                    format!("Offline ({err})")
                } else {
                    "Offline (terminal closed)".to_string()
                }
            } else {
                err
            };
            p.state.account = None;
            p.state.positions.clear();
            p.state.orders.clear();
            p.next_connect_at =
                Instant::now() + Duration::from_secs(if mode == BridgeMode::RustOnly { 2 } else { 12 });
        }
    }
}

fn try_connect_slot(p: &mut ManagedPipe, mode: BridgeMode) {
    let mut last_note = String::new();
    let res = connect_slot_with_fallback(
        mode,
        &p.info.exe_path,
        &p.info.label,
        1_500,
        &mut |msg| last_note = msg,
    )
    .map(|(mut c, active)| {
        let syms = c.list_symbols().unwrap_or_default();
        (c, active, syms)
    });
    apply_slot_connect_result(p, mode, res);
}

fn spawn_python_slot_connect(
    idx: usize,
    generation: u64,
    exe_path: String,
    active_kind: ActiveBridge,
    conn_tx: mpsc::Sender<AsyncConnMsg>,
    shutdown: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        if shutdown.load(Ordering::Relaxed) {
            return;
        }
        let res = PythonPipeClient::connect(&exe_path, 3_000).map(|mut py| {
            let syms = py.list_symbols().unwrap_or_default();
            (AnyMt5Client::Python(py), active_kind, syms)
        });
        if !shutdown.load(Ordering::Relaxed) {
            let _ = conn_tx.send((idx, generation, res));
        }
    });
}

fn run_multi_loop(
    terminals: Vec<Mt5TerminalInfo>,
    mut bridge_mode: BridgeMode,
    cmd_rx: mpsc::Receiver<MultiCommand>,
    event_tx: mpsc::Sender<MultiEvent>,
    shutdown: Arc<AtomicBool>,
    ctx: eframe::egui::Context,
) {
    let now0 = Instant::now();
    let mut pipes: Vec<ManagedPipe> = terminals
        .into_iter()
        .map(|t| ManagedPipe {
            state: AccountSlotState {
                terminal_id: t.terminal_id.clone(),
                exe_path: t.exe_path.clone(),
                label: t.label.clone(),
                connected: false,
                active_bridge: ActiveBridge::None,
                status: "Scanning bridge...".to_string(),
                account: None,
                symbols: Vec::new(),
                positions: Vec::new(),
                orders: Vec::new(),
            },
            info: t,
            client: None,
            connecting: false,
            next_connect_at: now0,
        })
        .collect();

    let (conn_tx, conn_rx) = mpsc::channel::<AsyncConnMsg>();
    let mut mode_generation: u64 = 1;

    // Tracks trade batches (`AMUI:<id>`) -> list of (exe_path, ticket, symbol)
    let mut comment_links: HashMap<String, Vec<LinkedEntry>> = HashMap::new();
    let mut sync_cfg = SyncConfigState::default();
    let mut sym_meta: HashMap<(String, String), (i32, f64)> = HashMap::new();
    let mut sltp_retry: HashMap<(String, i64), SltpRetryState> = HashMap::new();
    let mut ord_retry: HashMap<(String, i64), OrdRetryState> = HashMap::new();
    let mut skip_auto_sltp_until = Instant::now();
    let mut last_poll = Instant::now() - Duration::from_secs(5);
    let mut last_fast_sync = Instant::now() - Duration::from_secs(1);
    let mut fast_poll_until = Instant::now();

    while !shutdown.load(Ordering::Relaxed) {
        let mut force_poll = false;

        while let Ok((idx, gen, res)) = conn_rx.try_recv() {
            if let Some(p) = pipes.get_mut(idx) {
                if gen == mode_generation {
                    p.connecting = false;
                    if p.client.is_none() {
                        apply_slot_connect_result(p, bridge_mode, res);
                        force_poll = true;
                    }
                }
            }
        }

        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                MultiCommand::RefreshNow => {
                    for term in crate::worker::discover_mt5_terminals() {
                        if !pipes
                            .iter()
                            .any(|p| p.info.exe_path.eq_ignore_ascii_case(&term.exe_path))
                        {
                            pipes.push(ManagedPipe {
                                info: term.clone(),
                                client: None,
                                state: AccountSlotState {
                                    terminal_id: term.terminal_id,
                                    exe_path: term.exe_path,
                                    label: term.label,
                                    connected: false,
                                    active_bridge: ActiveBridge::None,
                                    status: "Not connected".into(),
                                    account: None,
                                    symbols: Vec::new(),
                                    positions: Vec::new(),
                                    orders: Vec::new(),
                                },
                                connecting: false,
                                next_connect_at: Instant::now(),
                            });
                        }
                    }
                    for p in &mut pipes {
                        p.next_connect_at = Instant::now();
                    }
                    force_poll = true;
                }
                MultiCommand::SetBridgeMode(new_mode) => {
                    if bridge_mode != new_mode {
                        bridge_mode = new_mode;
                        mode_generation = mode_generation.wrapping_add(1);
                        for p in &mut pipes {
                            p.client = None;
                            p.connecting = false;
                            p.state.connected = false;
                            p.state.active_bridge = ActiveBridge::None;
                            p.state.status = format!("Switching to {}...", bridge_mode.short_label());
                            p.next_connect_at = Instant::now();
                        }
                        force_poll = true;
                    }
                }
                MultiCommand::SetSyncConfig {
                    primary_exe,
                    enabled_exes,
                    sync_linked,
                } => {
                    if !sync_cfg.primary_exe.eq_ignore_ascii_case(&primary_exe) {
                        sltp_retry.clear();
                        ord_retry.clear();
                    }
                    sync_cfg = SyncConfigState {
                        primary_exe,
                        enabled_exes,
                        sync_linked,
                    };
                    if sync_linked {
                        force_poll = true;
                    }
                }
                MultiCommand::BroadcastOrder {
                    batch_id,
                    targets,
                    symbol,
                    side,
                    order_kind,
                    base_volume,
                    reference_equity,
                    lot_mode,
                    price,
                    sl,
                    tp,
                } => {
                    let comment = format!("AMUI:{batch_id}");
                    let mut logs = Vec::new();
                    let mut created_links = Vec::new();

                    // Check out target clients so all target pipes execute simultaneously in parallel threads
                    let mut active_targets: Vec<(usize, AnyMt5Client, Vec<String>, f64, String)> = Vec::new();
                    for (idx, p) in pipes.iter_mut().enumerate() {
                        if !targets.iter().any(|t| t.eq_ignore_ascii_case(&p.info.exe_path)) {
                            continue;
                        }
                        if p.client.is_none() && !p.connecting {
                            try_connect_slot(p, bridge_mode);
                        }
                        if let Some(mut c) = p.client.take() {
                            if p.state.symbols.is_empty() {
                                if let Ok(syms) = c.list_symbols() {
                                    p.state.symbols = syms;
                                }
                            }
                            let acct_eq = p.state.account.as_ref().map(|a| a.equity).unwrap_or(0.0);
                            active_targets.push((
                                idx,
                                c,
                                p.state.symbols.clone(),
                                acct_eq,
                                p.state.label.clone(),
                            ));
                        } else {
                            logs.push(AccountExecLog {
                                label: p.state.label.clone(),
                                ok: false,
                                message: "Pipe not connected (is MT5 terminal open & logged in?)".to_string(),
                            });
                        }
                    }

                    let results: Vec<(usize, AnyMt5Client, String, String, PipeTradeResult, f64)> =
                        thread::scope(|s| {
                            let mut handles = Vec::with_capacity(active_targets.len());
                            for (idx, mut client, syms, acct_eq, lbl) in active_targets {
                                let sym_req = symbol.clone();
                                let side_req = side.clone();
                                let kind_req = order_kind.clone();
                                let cmt = comment.clone();
                                handles.push(s.spawn(move || {
                                    let resolved_sym = resolve_symbol_for_account(&sym_req, &syms);
                                    let sym_info = client.symbol_info(&resolved_sym).ok();
                                    let (vol_opt, ord_digits) = match &sym_info {
                                        Some(si) => {
                                            let rv = match lot_mode {
                                                BroadcastLotMode::SameLot => Some(base_volume),
                                                BroadcastLotMode::ProportionalEquity => {
                                                    if reference_equity > 0.0 && acct_eq > 0.0 {
                                                        Some(base_volume * (acct_eq / reference_equity))
                                                    } else {
                                                        None
                                                    }
                                                }
                                            };
                                            (
                                                rv.map(|v| normalize_lot(v, si.volume_min, si.volume_max, si.volume_step).max(0.01)),
                                                si.digits,
                                            )
                                        }
                                        None => {
                                            let rv = match lot_mode {
                                                BroadcastLotMode::SameLot => Some(base_volume),
                                                BroadcastLotMode::ProportionalEquity => {
                                                    if reference_equity > 0.0 && acct_eq > 0.0 {
                                                        Some(base_volume * (acct_eq / reference_equity))
                                                    } else {
                                                        None
                                                    }
                                                }
                                            };
                                            (rv.map(|v| ((v * 100.0).round() / 100.0).max(0.01)), 5)
                                        }
                                    };
                                    let Some(vol) = vol_opt else {
                                        return (
                                            idx,
                                            client,
                                            lbl,
                                            resolved_sym,
                                            PipeTradeResult {
                                                ok: false,
                                                error: "Missing reference/account equity for ProportionalEquity".into(),
                                                ..Default::default()
                                            },
                                            0.0,
                                        );
                                    };
                                    let norm_price = round_to_digits(price, ord_digits);
                                    let norm_sl = round_to_digits(sl, ord_digits);
                                    let norm_tp = round_to_digits(tp, ord_digits);

                                    let is_buy = side_req.eq_ignore_ascii_case("BUY");
                                    let res = if kind_req.eq_ignore_ascii_case("MARKET") {
                                        let pos_type = if is_buy { POS_TYPE_BUY } else { POS_TYPE_SELL };
                                        client.open_market(
                                            &resolved_sym,
                                            pos_type,
                                            vol,
                                            norm_sl,
                                            norm_tp,
                                            30,
                                            MAGIC_MULTI_TRADER,
                                            &cmt,
                                        )
                                    } else {
                                        let ord_type = match (kind_req.as_str(), is_buy) {
                                            ("LIMIT", true) => ORDER_TYPE_BUY_LIMIT,
                                            ("LIMIT", false) => ORDER_TYPE_SELL_LIMIT,
                                            (_, true) => ORDER_TYPE_BUY_STOP,
                                            (_, false) => ORDER_TYPE_SELL_STOP,
                                        };
                                        client.place_pending(
                                            &resolved_sym,
                                            ord_type,
                                            vol,
                                            norm_price,
                                            norm_sl,
                                            norm_tp,
                                            MAGIC_MULTI_TRADER,
                                            &cmt,
                                        )
                                    };
                                    (idx, client, lbl, resolved_sym, res, vol)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });

                    for (idx, client, lbl, resolved_sym, res, vol) in results {
                        let exe = pipes[idx].info.exe_path.clone();
                        pipes[idx].client = Some(client);
                        let ticket = if res.pos_id > 0 { res.pos_id } else { res.order };
                        if res.ok && ticket > 0 {
                            created_links.push(LinkedEntry {
                                exe_path: exe.clone(),
                                ticket,
                                symbol: resolved_sym.clone(),
                            });
                            if res.order > 0 && res.order != ticket {
                                created_links.push(LinkedEntry {
                                    exe_path: exe,
                                    ticket: res.order,
                                    symbol: resolved_sym.clone(),
                                });
                            }
                        }
                        let msg = format_trade_msg(
                            &format!("{order_kind} {side}"),
                            &resolved_sym,
                            Some(vol),
                            &res,
                        );
                        logs.push(AccountExecLog {
                            label: lbl,
                            ok: res.ok && res.error.is_empty(),
                            message: msg,
                        });
                    }

                    if !created_links.is_empty() {
                        comment_links.insert(comment, created_links);
                    }

                    let _ = event_tx.send(MultiEvent::BatchLog {
                        title: format!("Multi-Order {order_kind} {side} {symbol}"),
                        results: logs,
                    });
                    force_poll = true;
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
                MultiCommand::ModifyPositionAll {
                    primary_exe,
                    primary_ticket,
                    symbol,
                    sl,
                    tp,
                    sync_linked,
                } => {
                    let targets = find_linked_positions(
                        &pipes,
                        &comment_links,
                        &primary_exe,
                        primary_ticket as i64,
                        &symbol,
                        sync_linked,
                    );
                    for t in &targets {
                        sltp_retry.remove(&(t.exe_path.to_lowercase(), t.ticket));
                    }
                    let mut active = checkout_clients(&mut pipes, &targets);
                    let results: Vec<(usize, AnyMt5Client, i64, String, String, PipeTradeResult)> =
                        thread::scope(|s| {
                            let mut handles = Vec::new();
                            for (idx, mut client, lbl, ticket, sym) in active.drain(..) {
                                handles.push(s.spawn(move || {
                                    let res = client.modify_sltp(ticket, &sym, sl, tp);
                                    (idx, client, ticket, lbl, sym, res)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });
                    let mut logs = Vec::new();
                    for (idx, client, ticket, lbl, sym, res) in results {
                        if res.ok {
                            if let Some(pos) = pipes[idx]
                                .state
                                .positions
                                .iter_mut()
                                .find(|p| p.ticket == ticket || p.pos_id == ticket)
                            {
                                pos.sl = if res.sl > 0.0 || sl == 0.0 { res.sl } else { sl };
                                pos.tp = if res.tp > 0.0 || tp == 0.0 { res.tp } else { tp };
                            }
                        }
                        pipes[idx].client = Some(client);
                        logs.push(AccountExecLog {
                            label: lbl,
                            ok: res.ok,
                            message: format_trade_msg("SL/TP", &sym, None, &res),
                        });
                    }
                    if !logs.is_empty() {
                        let _ = event_tx.send(MultiEvent::BatchLog {
                            title: format!("Sync SL/TP #{primary_ticket}"),
                            results: logs,
                        });
                    }
                    skip_auto_sltp_until = Instant::now() + Duration::from_millis(1500);
                    force_poll = true;
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
                MultiCommand::ModifyOrderAll {
                    primary_exe,
                    primary_ticket,
                    symbol,
                    price,
                    sl,
                    tp,
                    sync_linked,
                } => {
                    let targets = find_linked_orders(
                        &pipes,
                        &comment_links,
                        &primary_exe,
                        primary_ticket as i64,
                        &symbol,
                        sync_linked,
                    );
                    for t in &targets {
                        ord_retry.remove(&(t.exe_path.to_lowercase(), t.ticket));
                    }
                    let mut active = checkout_clients(&mut pipes, &targets);
                    let results: Vec<(usize, AnyMt5Client, i64, String, String, PipeTradeResult)> =
                        thread::scope(|s| {
                            let mut handles = Vec::new();
                            for (idx, mut client, lbl, ticket, sym) in active.drain(..) {
                                handles.push(s.spawn(move || {
                                    let res = client.modify_pending(ticket, &sym, price, sl, tp);
                                    (idx, client, ticket, lbl, sym, res)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });
                    let mut logs = Vec::new();
                    for (idx, client, ticket, lbl, sym, res) in results {
                        if res.ok {
                            if let Some(ord) = pipes[idx].state.orders.iter_mut().find(|o| o.ticket == ticket) {
                                if price > 0.0 {
                                    ord.open_price = price;
                                }
                                ord.sl = if res.sl > 0.0 || sl == 0.0 { res.sl } else { sl };
                                ord.tp = if res.tp > 0.0 || tp == 0.0 { res.tp } else { tp };
                            }
                        }
                        pipes[idx].client = Some(client);
                        logs.push(AccountExecLog {
                            label: lbl,
                            ok: res.ok,
                            message: format_trade_msg("Modify Order", &sym, None, &res),
                        });
                    }
                    if !logs.is_empty() {
                        let _ = event_tx.send(MultiEvent::BatchLog {
                            title: format!("Sync Order #{primary_ticket}"),
                            results: logs,
                        });
                    }
                    skip_auto_sltp_until = Instant::now() + Duration::from_millis(1500);
                    force_poll = true;
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
                MultiCommand::ClosePositionAll {
                    primary_exe,
                    primary_ticket,
                    sync_linked,
                } => {
                    let targets = find_linked_positions(
                        &pipes,
                        &comment_links,
                        &primary_exe,
                        primary_ticket as i64,
                        "",
                        sync_linked,
                    );
                    let mut to_close: Vec<(usize, AnyMt5Client, String, i64, String, i32, f64)> = Vec::new();
                    for t in targets {
                        if let Some(idx) = pipes
                            .iter()
                            .position(|p| p.info.exe_path.eq_ignore_ascii_case(&t.exe_path))
                        {
                            let pos_match = pipes[idx]
                                .state
                                .positions
                                .iter()
                                .find(|p| p.ticket == t.ticket)
                                .cloned();
                            if let (Some(pm), Some(client)) = (pos_match, pipes[idx].client.take()) {
                                to_close.push((
                                    idx,
                                    client,
                                    pipes[idx].state.label.clone(),
                                    pm.ticket,
                                    pm.symbol,
                                    pm.pos_type,
                                    pm.volume,
                                ));
                            }
                        }
                    }
                    let results: Vec<(usize, AnyMt5Client, String, String, PipeTradeResult)> =
                        thread::scope(|s| {
                            let mut handles = Vec::new();
                            for (idx, mut client, lbl, ticket, sym, pos_type, vol) in to_close {
                                handles.push(s.spawn(move || {
                                    let res = client.close_position(ticket, &sym, pos_type, vol, 30, MAGIC_MULTI_TRADER);
                                    (idx, client, lbl, sym, res)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });
                    let mut logs = Vec::new();
                    for (idx, client, lbl, sym, res) in results {
                        pipes[idx].client = Some(client);
                        logs.push(AccountExecLog {
                            label: lbl,
                            ok: res.ok,
                            message: format_trade_msg("Close", &sym, None, &res),
                        });
                    }
                    if !logs.is_empty() {
                        let _ = event_tx.send(MultiEvent::BatchLog {
                            title: format!("Sync Close #{primary_ticket}"),
                            results: logs,
                        });
                    }
                    force_poll = true;
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
                MultiCommand::CancelOrderAll {
                    primary_exe,
                    primary_ticket,
                    sync_linked,
                } => {
                    let targets = find_linked_orders(
                        &pipes,
                        &comment_links,
                        &primary_exe,
                        primary_ticket as i64,
                        "",
                        sync_linked,
                    );
                    let mut active = checkout_clients(&mut pipes, &targets);
                    let results: Vec<(usize, AnyMt5Client, String, String, PipeTradeResult)> =
                        thread::scope(|s| {
                            let mut handles = Vec::new();
                            for (idx, mut client, lbl, ticket, sym) in active.drain(..) {
                                handles.push(s.spawn(move || {
                                    let res = client.cancel_pending(ticket);
                                    (idx, client, lbl, sym, res)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });
                    let mut logs = Vec::new();
                    for (idx, client, lbl, sym, res) in results {
                        pipes[idx].client = Some(client);
                        logs.push(AccountExecLog {
                            label: lbl,
                            ok: res.ok,
                            message: format_trade_msg("Cancel Order", &sym, None, &res),
                        });
                    }
                    if !logs.is_empty() {
                        let _ = event_tx.send(MultiEvent::BatchLog {
                            title: format!("Sync Cancel #{primary_ticket}"),
                            results: logs,
                        });
                    }
                    force_poll = true;
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
                MultiCommand::CloseSlotPosition { exe_path, ticket } => {
                    if let Some(idx) = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_path))
                    {
                        let pos_match = pipes[idx]
                            .state
                            .positions
                            .iter()
                            .find(|p| p.ticket == ticket as i64 || p.pos_id == ticket as i64)
                            .cloned();
                        if let (Some(pm), Some(mut client)) = (pos_match, pipes[idx].client.take()) {
                            let res = client.close_position(
                                pm.ticket,
                                &pm.symbol,
                                pm.pos_type,
                                pm.volume,
                                30,
                                MAGIC_MULTI_TRADER,
                            );
                            let lbl = pipes[idx].state.label.clone();
                            pipes[idx].client = Some(client);
                            let _ = event_tx.send(MultiEvent::BatchLog {
                                title: format!("Guardian Close #{ticket}"),
                                results: vec![AccountExecLog {
                                    label: lbl,
                                    ok: res.ok && res.error.is_empty(),
                                    message: format_trade_msg("Close", &pm.symbol, None, &res),
                                }],
                            });
                            force_poll = true;
                            fast_poll_until = Instant::now() + Duration::from_secs(2);
                        }
                    }
                }
                MultiCommand::ModifySlotPosition {
                    exe_path,
                    ticket,
                    sl,
                    tp,
                } => {
                    if let Some(idx) = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_path))
                    {
                        let pos_match = pipes[idx]
                            .state
                            .positions
                            .iter()
                            .find(|p| p.ticket == ticket as i64 || p.pos_id == ticket as i64)
                            .cloned();
                        if let (Some(pm), Some(mut client)) = (pos_match, pipes[idx].client.take()) {
                            let res = client.modify_sltp(pm.ticket, &pm.symbol, sl, tp);
                            let lbl = pipes[idx].state.label.clone();
                            if res.ok {
                                if let Some(pos) = pipes[idx]
                                    .state
                                    .positions
                                    .iter_mut()
                                    .find(|p| p.ticket == pm.ticket)
                                {
                                    pos.sl = if res.sl > 0.0 || sl == 0.0 { res.sl } else { sl };
                                    pos.tp = if res.tp > 0.0 || tp == 0.0 { res.tp } else { tp };
                                }
                            }
                            pipes[idx].client = Some(client);
                            let _ = event_tx.send(MultiEvent::BatchLog {
                                title: format!("Guardian SL Revert #{ticket}"),
                                results: vec![AccountExecLog {
                                    label: lbl,
                                    ok: res.ok && res.error.is_empty(),
                                    message: format_trade_msg("SL/TP", &pm.symbol, None, &res),
                                }],
                            });
                            force_poll = true;
                            fast_poll_until = Instant::now() + Duration::from_secs(2);
                        }
                    }
                }
            }
        }

        let poll_every = if Instant::now() < fast_poll_until {
            Duration::from_millis(180)
        } else {
            Duration::from_millis(750)
        };

        if force_poll || last_poll.elapsed() >= poll_every {
            last_poll = Instant::now();
            let now = Instant::now();
            let mut due_indices: Vec<usize> = Vec::new();
            for (idx, p) in pipes.iter().enumerate() {
                if p.client.is_none() && !p.connecting && now >= p.next_connect_at {
                    due_indices.push(idx);
                }
            }

            if !due_indices.is_empty() {
                if bridge_mode == BridgeMode::PythonOnly {
                    for idx in due_indices {
                        let p = &mut pipes[idx];
                        if pipe_exists_in_namespace(&p.info.exe_path) {
                            p.connecting = true;
                            p.state.status = "Connecting (Python)...".to_string();
                            spawn_python_slot_connect(
                                idx,
                                mode_generation,
                                p.info.exe_path.clone(),
                                ActiveBridge::Python,
                                conn_tx.clone(),
                                Arc::clone(&shutdown),
                            );
                        } else {
                            p.state.connected = false;
                            p.state.active_bridge = ActiveBridge::None;
                            p.state.status = "Offline (terminal closed)".to_string();
                            p.next_connect_at = Instant::now() + Duration::from_secs(2);
                        }
                    }
                } else {
                    // Fast parallel Rust Native pipe sweep (<15ms total for all live terminals)
                    let probes: Vec<(usize, String, String)> = due_indices
                        .iter()
                        .map(|&idx| {
                            (
                                idx,
                                pipes[idx].info.exe_path.clone(),
                                pipes[idx].info.label.clone(),
                            )
                        })
                        .collect();
                    let rust_results: Vec<(usize, Result<(DirectMt5Client, Vec<String>), String>)> =
                        thread::scope(|s| {
                            let mut handles = Vec::with_capacity(probes.len());
                            for (idx, exe, lbl) in probes {
                                handles.push(s.spawn(move || {
                                    let res = (|| {
                                        let mut c = DirectMt5Client::connect_existing(&exe, &lbl, 1_500)?;
                                        c.verify_health()?;
                                        let syms = c.list_symbols().unwrap_or_default();
                                        Ok((c, syms))
                                    })();
                                    (idx, res)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });

                    for (idx, res) in rust_results {
                        let p = &mut pipes[idx];
                        match res {
                            Ok((c, syms)) => {
                                apply_slot_connect_result(
                                    p,
                                    bridge_mode,
                                    Ok((AnyMt5Client::Rust(c), ActiveBridge::Rust, syms)),
                                );
                            }
                            Err(rust_err) => {
                                let can_try_python = bridge_mode == BridgeMode::Auto
                                    && (!rust_err.contains("pipe not open")
                                        || pipe_exists_in_namespace(&p.info.exe_path));
                                if can_try_python {
                                    p.connecting = true;
                                    p.state.status = "Rust unavailable — trying Python...".to_string();
                                    spawn_python_slot_connect(
                                        idx,
                                        mode_generation,
                                        p.info.exe_path.clone(),
                                        ActiveBridge::PythonFallback,
                                        conn_tx.clone(),
                                        Arc::clone(&shutdown),
                                    );
                                } else {
                                    apply_slot_connect_result(p, bridge_mode, Err(rust_err));
                                }
                            }
                        }
                    }
                }
            }

            for (idx, p) in pipes.iter_mut().enumerate() {
                if let Some(c) = p.client.as_mut() {
                    let was_rust = matches!(c, AnyMt5Client::Rust(_));
                    match c.fetch_snapshot() {
                        Ok((acct, positions, orders)) => {
                            p.state.account = Some(acct);
                            p.state.positions = positions;
                            p.state.orders = orders;
                            p.state.connected = true;
                            p.state.status = format!("Connected ({})", p.state.active_bridge.label());
                        }
                        Err(err) => {
                            p.client = None;
                            p.state.connected = false;
                            p.state.active_bridge = ActiveBridge::None;
                            p.state.status = err;
                            p.state.account = None;
                            p.state.positions.clear();
                            p.state.orders.clear();
                            if was_rust && bridge_mode == BridgeMode::Auto {
                                p.connecting = true;
                                p.state.status = "Rust dropped — falling back to Python...".to_string();
                                spawn_python_slot_connect(
                                    idx,
                                    mode_generation,
                                    p.info.exe_path.clone(),
                                    ActiveBridge::PythonFallback,
                                    conn_tx.clone(),
                                    Arc::clone(&shutdown),
                                );
                            }
                        }
                    }
                }
            }

            if sync_cfg.sync_linked
                && !sync_cfg.primary_exe.is_empty()
                && Instant::now() >= skip_auto_sltp_until
            {
                let any_pos_synced = sync_linked_positions_sltp(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut sym_meta,
                    &mut sltp_retry,
                    &event_tx,
                );
                let any_ord_synced = sync_linked_orders_sltp(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut sym_meta,
                    &mut ord_retry,
                    &event_tx,
                );
                if any_pos_synced || any_ord_synced {
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
            }

            let snapshots: Vec<AccountSlotState> = pipes.iter().map(|p| p.state.clone()).collect();
            let _ = event_tx.send(MultiEvent::Snapshot(snapshots));
            ctx.request_repaint();
            last_fast_sync = Instant::now();
        } else if sync_cfg.sync_linked
            && !sync_cfg.primary_exe.is_empty()
            && Instant::now() >= skip_auto_sltp_until
            && last_fast_sync.elapsed() >= Duration::from_millis(60)
        {
            last_fast_sync = Instant::now();
            // High-frequency parallel poll for Primary + enabled Slave positions/orders (Rust & Python bridges)
            let mut fast_work: Vec<(usize, AnyMt5Client)> = Vec::new();
            for (idx, p) in pipes.iter_mut().enumerate() {
                let is_primary = p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe);
                let is_sync_target = is_primary || slot_is_sync_enabled(&sync_cfg, &p.info.exe_path);
                if is_sync_target && p.state.connected && p.client.is_some() {
                    if let Some(c) = p.client.take() {
                        fast_work.push((idx, c));
                    }
                }
            }

            if !fast_work.is_empty() {
                let fast_results: Vec<(usize, AnyMt5Client, Result<(Vec<PipePosition>, Vec<PipeOrder>), String>)> =
                    thread::scope(|s| {
                        let mut handles = Vec::with_capacity(fast_work.len());
                        for (idx, mut client) in fast_work {
                            handles.push(s.spawn(move || {
                                let res = client.fetch_positions_orders();
                                (idx, client, res)
                            }));
                        }
                        handles.into_iter().filter_map(|h| h.join().ok()).collect()
                    });

                let mut any_changed = false;
                for (idx, client, res) in fast_results {
                    match res {
                        Ok((pos, ord)) => {
                            if positions_or_orders_changed(
                                &pipes[idx].state.positions,
                                &pos,
                                &pipes[idx].state.orders,
                                &ord,
                            ) {
                                any_changed = true;
                            }
                            pipes[idx].state.positions = pos;
                            pipes[idx].state.orders = ord;
                            pipes[idx].client = Some(client);
                        }
                        Err(_) => {
                            pipes[idx].client = Some(client);
                        }
                    }
                }

                let any_pos_synced = sync_linked_positions_sltp(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut sym_meta,
                    &mut sltp_retry,
                    &event_tx,
                );
                let any_ord_synced = sync_linked_orders_sltp(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut sym_meta,
                    &mut ord_retry,
                    &event_tx,
                );
                if any_changed || any_pos_synced || any_ord_synced {
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                    let snapshots: Vec<AccountSlotState> = pipes.iter().map(|p| p.state.clone()).collect();
                    let _ = event_tx.send(MultiEvent::Snapshot(snapshots));
                    ctx.request_repaint();
                }
            }
        }

        thread::sleep(Duration::from_millis(20));
    }
}

#[derive(Debug, Clone, Default)]
struct SyncConfigState {
    primary_exe: String,
    enabled_exes: Vec<String>,
    sync_linked: bool,
}

#[derive(Debug, Clone)]
struct SltpRetryState {
    last_target_sl: f64,
    last_target_tp: f64,
    last_live_sl: f64,
    last_live_tp: f64,
    fail_count: u8,
    last_attempt: Instant,
}

#[derive(Debug, Clone)]
struct OrdRetryState {
    last_target_price: f64,
    last_target_sl: f64,
    last_target_tp: f64,
    last_live_price: f64,
    last_live_sl: f64,
    last_live_tp: f64,
    fail_count: u8,
    last_attempt: Instant,
}

fn positions_or_orders_changed(
    old_pos: &[PipePosition],
    new_pos: &[PipePosition],
    old_ord: &[PipeOrder],
    new_ord: &[PipeOrder],
) -> bool {
    if old_pos.len() != new_pos.len() || old_ord.len() != new_ord.len() {
        return true;
    }
    for (a, b) in old_pos.iter().zip(new_pos.iter()) {
        if a.ticket != b.ticket
            || (a.sl - b.sl).abs() > 1e-9
            || (a.tp - b.tp).abs() > 1e-9
            || (a.volume - b.volume).abs() > 1e-9
        {
            return true;
        }
    }
    for (a, b) in old_ord.iter().zip(new_ord.iter()) {
        if a.ticket != b.ticket
            || (a.open_price - b.open_price).abs() > 1e-9
            || (a.sl - b.sl).abs() > 1e-9
            || (a.tp - b.tp).abs() > 1e-9
            || (a.volume - b.volume).abs() > 1e-9
        {
            return true;
        }
    }
    false
}

fn prices_differ(a: f64, b: f64, point: f64) -> bool {
    let a_set = a > 0.0;
    let b_set = b > 0.0;
    if a_set != b_set {
        return true;
    }
    if !a_set && !b_set {
        return false;
    }
    let eps = (point * 0.5).max(1e-7);
    (a - b).abs() > eps
}

fn slot_is_sync_enabled(sync_cfg: &SyncConfigState, exe_path: &str) -> bool {
    if sync_cfg.primary_exe.eq_ignore_ascii_case(exe_path) {
        return false;
    }
    sync_cfg
        .enabled_exes
        .iter()
        .any(|e| e.eq_ignore_ascii_case(exe_path))
}

fn get_or_fetch_sym_meta(
    pipe: &mut ManagedPipe,
    sym: &str,
    sym_meta: &mut HashMap<(String, String), (i32, f64)>,
) -> (i32, f64) {
    let key = (pipe.info.exe_path.to_lowercase(), sym.to_string());
    if let Some(&cached) = sym_meta.get(&key) {
        return cached;
    }
    if let Some(c) = pipe.client.as_mut() {
        if let Ok(si) = c.symbol_info(sym) {
            let meta = (si.digits, if si.point > 0.0 { si.point } else { 10f64.powi(-si.digits.max(0)) });
            sym_meta.insert(key, meta);
            return meta;
        }
    }
    (5, 1e-5)
}

fn sync_linked_positions_sltp(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    sym_meta: &mut HashMap<(String, String), (i32, f64)>,
    retry_map: &mut HashMap<(String, i64), SltpRetryState>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_positions = primary_pipe.state.positions.clone();

    let mut live_slave_keys: Vec<(String, i64)> = Vec::new();
    for p in pipes.iter() {
        if slot_is_sync_enabled(sync_cfg, &p.info.exe_path) && p.state.connected {
            let exe_l = p.info.exe_path.to_lowercase();
            for sp in &p.state.positions {
                live_slave_keys.push((exe_l.clone(), sp.ticket));
            }
        }
    }
    retry_map.retain(|k, _| live_slave_keys.contains(k));

    struct PendingMod {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        digits: i32,
        target_sl: f64,
        target_tp: f64,
        live_sl: f64,
        live_tp: f64,
    }

    let mut pending: Vec<PendingMod> = Vec::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    for slave_idx in enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_positions = pipes[slave_idx].state.positions.clone();
        let pairs = pair_positions_for_slave(
            &sync_cfg.primary_exe,
            &primary_positions,
            &slave_exe,
            &slave_positions,
            comment_links,
        );

        for (mi, si) in pairs {
            let mpos = &primary_positions[mi];
            let spos = &slave_positions[si];
            let live_sl = spos.sl;
            let live_tp = spos.tp;
            let live_sym = spos.symbol.clone();

            let (digits, point) = get_or_fetch_sym_meta(&mut pipes[slave_idx], &live_sym, sym_meta);
            let target_sl = round_to_digits(mpos.sl, digits);
            let target_tp = round_to_digits(mpos.tp, digits);
            if !prices_differ(target_sl, live_sl, point) && !prices_differ(target_tp, live_tp, point) {
                continue;
            }

            let exe_lower = slave_exe.to_lowercase();
            let key = (exe_lower.clone(), spos.ticket);
            let allow = match retry_map.get(&key) {
                None => true,
                Some(prev) => {
                    let target_changed = prices_differ(target_sl, prev.last_target_sl, point)
                        || prices_differ(target_tp, prev.last_target_tp, point);
                    let slave_changed_externally = prices_differ(live_sl, prev.last_live_sl, point)
                        || prices_differ(live_tp, prev.last_live_tp, point);
                    if target_changed || slave_changed_externally {
                        true
                    } else {
                        prev.fail_count < 3
                            && prev.last_attempt.elapsed() >= Duration::from_secs(3)
                    }
                }
            };
            if !allow {
                continue;
            }

            pending.push(PendingMod {
                slave_idx,
                exe_lower,
                ticket: spos.ticket,
                symbol: live_sym,
                digits,
                target_sl,
                target_tp,
                live_sl,
                live_tp,
            });
        }
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingMod, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(c) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, c, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingMod, AnyMt5Client, String, PipeTradeResult)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(work.len());
        for (item, mut client, lbl) in work {
            handles.push(s.spawn(move || {
                let res = client.modify_sltp_with_digits(
                    item.ticket,
                    &item.symbol,
                    item.target_sl,
                    item.target_tp,
                    item.digits,
                );
                (item, client, lbl, res)
            }));
        }
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    let mut logs = Vec::new();
    let mut any_ok = false;
    for (item, client, lbl, res) in results {
        let idx = item.slave_idx;
        let key = (item.exe_lower, item.ticket);
        if res.ok {
            any_ok = true;
            if let Some(sp) = pipes[idx]
                .state
                .positions
                .iter_mut()
                .find(|p| p.ticket == item.ticket)
            {
                sp.sl = item.target_sl;
                sp.tp = item.target_tp;
            }
            retry_map.insert(
                key,
                SltpRetryState {
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_sl: item.target_sl,
                    last_live_tp: item.target_tp,
                    fail_count: 0,
                    last_attempt: Instant::now(),
                },
            );
        } else {
            let next_fail = retry_map.get(&key).map(|r| r.fail_count.saturating_add(1)).unwrap_or(1);
            retry_map.insert(
                key,
                SltpRetryState {
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_sl: item.live_sl,
                    last_live_tp: item.live_tp,
                    fail_count: next_fail,
                    last_attempt: Instant::now(),
                },
            );
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg("Auto Sync SL/TP", &item.symbol, None, &res),
        });
    }

    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto SL/TP Sync".to_string(),
            results: logs,
        });
    }
    any_ok
}

fn sync_linked_orders_sltp(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    sym_meta: &mut HashMap<(String, String), (i32, f64)>,
    retry_map: &mut HashMap<(String, i64), OrdRetryState>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_orders = primary_pipe.state.orders.clone();

    let mut live_slave_keys: Vec<(String, i64)> = Vec::new();
    for p in pipes.iter() {
        if slot_is_sync_enabled(sync_cfg, &p.info.exe_path) && p.state.connected {
            let exe_l = p.info.exe_path.to_lowercase();
            for so in &p.state.orders {
                live_slave_keys.push((exe_l.clone(), so.ticket));
            }
        }
    }
    retry_map.retain(|k, _| live_slave_keys.contains(k));

    struct PendingOrdMod {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        digits: i32,
        target_price: f64,
        target_sl: f64,
        target_tp: f64,
        live_price: f64,
        live_sl: f64,
        live_tp: f64,
    }

    let mut pending: Vec<PendingOrdMod> = Vec::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    for slave_idx in enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_orders = pipes[slave_idx].state.orders.clone();
        let pairs = pair_orders_for_slave(
            &sync_cfg.primary_exe,
            &primary_orders,
            &slave_exe,
            &slave_orders,
            comment_links,
        );

        for (mi, si) in pairs {
            let mord = &primary_orders[mi];
            let sord = &slave_orders[si];
            let live_price = sord.open_price;
            let live_sl = sord.sl;
            let live_tp = sord.tp;
            let live_sym = sord.symbol.clone();

            let (digits, point) = get_or_fetch_sym_meta(&mut pipes[slave_idx], &live_sym, sym_meta);
            let target_price = round_to_digits(mord.open_price, digits);
            let target_sl = round_to_digits(mord.sl, digits);
            let target_tp = round_to_digits(mord.tp, digits);
            if !prices_differ(target_price, live_price, point)
                && !prices_differ(target_sl, live_sl, point)
                && !prices_differ(target_tp, live_tp, point)
            {
                continue;
            }

            let exe_lower = slave_exe.to_lowercase();
            let key = (exe_lower.clone(), sord.ticket);
            let allow = match retry_map.get(&key) {
                None => true,
                Some(prev) => {
                    let target_changed = prices_differ(target_price, prev.last_target_price, point)
                        || prices_differ(target_sl, prev.last_target_sl, point)
                        || prices_differ(target_tp, prev.last_target_tp, point);
                    let slave_changed = prices_differ(live_price, prev.last_live_price, point)
                        || prices_differ(live_sl, prev.last_live_sl, point)
                        || prices_differ(live_tp, prev.last_live_tp, point);
                    if target_changed || slave_changed {
                        true
                    } else {
                        prev.fail_count < 3
                            && prev.last_attempt.elapsed() >= Duration::from_secs(3)
                    }
                }
            };
            if !allow {
                continue;
            }

            pending.push(PendingOrdMod {
                slave_idx,
                exe_lower,
                ticket: sord.ticket,
                symbol: live_sym,
                digits,
                target_price,
                target_sl,
                target_tp,
                live_price,
                live_sl,
                live_tp,
            });
        }
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingOrdMod, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(c) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, c, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingOrdMod, AnyMt5Client, String, PipeTradeResult)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(work.len());
        for (item, mut client, lbl) in work {
            handles.push(s.spawn(move || {
                let res = client.modify_pending_with_digits(
                    item.ticket,
                    &item.symbol,
                    item.target_price,
                    item.target_sl,
                    item.target_tp,
                    item.digits,
                );
                (item, client, lbl, res)
            }));
        }
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    let mut logs = Vec::new();
    let mut any_ok = false;
    for (item, client, lbl, res) in results {
        let idx = item.slave_idx;
        let key = (item.exe_lower, item.ticket);
        if res.ok {
            any_ok = true;
            if let Some(so) = pipes[idx]
                .state
                .orders
                .iter_mut()
                .find(|o| o.ticket == item.ticket)
            {
                so.open_price = item.target_price;
                so.sl = item.target_sl;
                so.tp = item.target_tp;
            }
            retry_map.insert(
                key,
                OrdRetryState {
                    last_target_price: item.target_price,
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_price: item.target_price,
                    last_live_sl: item.target_sl,
                    last_live_tp: item.target_tp,
                    fail_count: 0,
                    last_attempt: Instant::now(),
                },
            );
        } else {
            let next_fail = retry_map.get(&key).map(|r| r.fail_count.saturating_add(1)).unwrap_or(1);
            retry_map.insert(
                key,
                OrdRetryState {
                    last_target_price: item.target_price,
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_price: item.live_price,
                    last_live_sl: item.live_sl,
                    last_live_tp: item.live_tp,
                    fail_count: next_fail,
                    last_attempt: Instant::now(),
                },
            );
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg("Auto Sync Order", &item.symbol, None, &res),
        });
    }

    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto Order SL/TP Sync".to_string(),
            results: logs,
        });
    }
    any_ok
}

/// Strict 1-to-1 pairing between Primary positions and a Slave account's positions:
/// 1) Exact `AMUI:<batch_id>` comment tag;
/// 2) In-session `comment_links` ticket match;
/// 3) Nearest `(open_time, volume, ticket)` match sharing canonical symbol & direction.
fn pair_positions_for_slave(
    primary_exe: &str,
    primary_positions: &[PipePosition],
    slave_exe: &str,
    slave_positions: &[PipePosition],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
) -> Vec<(usize, usize)> {
    let mut used_m = vec![false; primary_positions.len()];
    let mut used_s = vec![false; slave_positions.len()];
    let mut pairs = Vec::new();

    // Pass 1: AMUI:<id> comment tag match (1-to-1)
    for (mi, m) in primary_positions.iter().enumerate() {
        if !m.comment.starts_with("AMUI:") {
            continue;
        }
        if let Some((si, _)) = slave_positions
            .iter()
            .enumerate()
            .find(|(si, s)| !used_s[*si] && s.comment == m.comment)
        {
            used_m[mi] = true;
            used_s[si] = true;
            pairs.push((mi, si));
        }
    }

    // Pass 2: Explicit in-session batch links (even if broker modified comments)
    for (mi, m) in primary_positions.iter().enumerate() {
        if used_m[mi] {
            continue;
        }
        for entries in comment_links.values() {
            let primary_in_batch = entries.iter().any(|e| {
                e.exe_path.eq_ignore_ascii_case(primary_exe)
                    && (e.ticket == m.ticket || (m.pos_id > 0 && e.ticket == m.pos_id))
            });
            if !primary_in_batch {
                continue;
            }
            if let Some((si, _)) = slave_positions.iter().enumerate().find(|(si, s)| {
                !used_s[*si]
                    && entries.iter().any(|e| {
                        e.exe_path.eq_ignore_ascii_case(slave_exe)
                            && (e.ticket == s.ticket || (s.pos_id > 0 && e.ticket == s.pos_id))
                    })
            }) {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
                break;
            }
        }
    }

    // Pass 3: Greedy nearest chronological 1-to-1 match on canonical symbol + direction
    let mut cands: Vec<(i64, i64, i64, i64, usize, usize)> = Vec::new();
    for (mi, m) in primary_positions.iter().enumerate() {
        if used_m[mi] {
            continue;
        }
        let m_base = strip_common_suffix(&m.symbol);
        for (si, s) in slave_positions.iter().enumerate() {
            if used_s[si] || m.pos_type != s.pos_type {
                continue;
            }
            // An AMUI-tagged order belongs to a specific batch: never fuzzy-pair it with another one.
            if m.comment.starts_with("AMUI:") || s.comment.starts_with("AMUI:") {
                continue;
            }
            if !strip_common_suffix(&s.symbol).eq_ignore_ascii_case(&m_base) {
                continue;
            }
            let dt = (m.open_time - s.open_time).abs();
            let dvol = ((m.volume - s.volume).abs() * 1000.0).round() as i64;
            cands.push((dt, dvol, m.ticket, s.ticket, mi, si));
        }
    }
    cands.sort_unstable();
    for (_, _, _, _, mi, si) in cands {
        if !used_m[mi] && !used_s[si] {
            used_m[mi] = true;
            used_s[si] = true;
            pairs.push((mi, si));
        }
    }

    pairs
}

fn pair_orders_for_slave(
    primary_exe: &str,
    primary_orders: &[PipeOrder],
    slave_exe: &str,
    slave_orders: &[PipeOrder],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
) -> Vec<(usize, usize)> {
    let mut used_m = vec![false; primary_orders.len()];
    let mut used_s = vec![false; slave_orders.len()];
    let mut pairs = Vec::new();

    for (mi, m) in primary_orders.iter().enumerate() {
        if !m.comment.starts_with("AMUI:") {
            continue;
        }
        if let Some((si, _)) = slave_orders
            .iter()
            .enumerate()
            .find(|(si, s)| !used_s[*si] && s.comment == m.comment)
        {
            used_m[mi] = true;
            used_s[si] = true;
            pairs.push((mi, si));
        }
    }

    for (mi, m) in primary_orders.iter().enumerate() {
        if used_m[mi] {
            continue;
        }
        for entries in comment_links.values() {
            let primary_in_batch = entries
                .iter()
                .any(|e| e.exe_path.eq_ignore_ascii_case(primary_exe) && e.ticket == m.ticket);
            if !primary_in_batch {
                continue;
            }
            if let Some((si, _)) = slave_orders.iter().enumerate().find(|(si, s)| {
                !used_s[*si]
                    && entries.iter().any(|e| {
                        e.exe_path.eq_ignore_ascii_case(slave_exe) && e.ticket == s.ticket
                    })
            }) {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
                break;
            }
        }
    }

    let mut cands: Vec<(i64, i64, i64, i64, usize, usize)> = Vec::new();
    for (mi, m) in primary_orders.iter().enumerate() {
        if used_m[mi] {
            continue;
        }
        let m_base = strip_common_suffix(&m.symbol);
        for (si, s) in slave_orders.iter().enumerate() {
            if used_s[si] || m.ord_type != s.ord_type {
                continue;
            }
            if m.comment.starts_with("AMUI:") || s.comment.starts_with("AMUI:") {
                continue;
            }
            if !strip_common_suffix(&s.symbol).eq_ignore_ascii_case(&m_base) {
                continue;
            }
            let dt = (m.setup_time - s.setup_time).abs();
            let dvol = ((m.volume - s.volume).abs() * 1000.0).round() as i64;
            cands.push((dt, dvol, m.ticket, s.ticket, mi, si));
        }
    }
    cands.sort_unstable();
    for (_, _, _, _, mi, si) in cands {
        if !used_m[mi] && !used_s[si] {
            used_m[mi] = true;
            used_s[si] = true;
            pairs.push((mi, si));
        }
    }

    pairs
}

fn find_linked_positions(
    pipes: &[ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    primary_ticket: i64,
    fallback_symbol: &str,
    sync_linked: bool,
) -> Vec<LinkedEntry> {
    if !sync_linked {
        return Vec::new();
    }
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.info.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let Some(master_idx) = primary_pipe
        .state
        .positions
        .iter()
        .position(|pos| pos.ticket == primary_ticket || pos.pos_id == primary_ticket)
    else {
        let _ = fallback_symbol;
        let mut out = Vec::new();
        for entries in comment_links.values() {
            if entries
                .iter()
                .any(|e| e.exe_path.eq_ignore_ascii_case(primary_exe) && e.ticket == primary_ticket)
            {
                for e in entries {
                    if !e.exe_path.eq_ignore_ascii_case(primary_exe) {
                        out.push(e.clone());
                    }
                }
                break;
            }
        }
        return out;
    };

    let mut out = Vec::new();
    for p in pipes {
        if p.info.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        let pairs = pair_positions_for_slave(
            primary_exe,
            &primary_pipe.state.positions,
            &p.info.exe_path,
            &p.state.positions,
            comment_links,
        );
        if let Some((_, si)) = pairs.into_iter().find(|(mi, _)| *mi == master_idx) {
            let sp = &p.state.positions[si];
            out.push(LinkedEntry {
                exe_path: p.info.exe_path.clone(),
                ticket: sp.ticket,
                symbol: sp.symbol.clone(),
            });
        }
    }
    out
}

fn find_linked_orders(
    pipes: &[ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    primary_ticket: i64,
    fallback_symbol: &str,
    sync_linked: bool,
) -> Vec<LinkedEntry> {
    if !sync_linked {
        return Vec::new();
    }
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.info.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let Some(master_idx) = primary_pipe
        .state
        .orders
        .iter()
        .position(|o| o.ticket == primary_ticket)
    else {
        let _ = fallback_symbol;
        let mut out = Vec::new();
        for entries in comment_links.values() {
            if entries
                .iter()
                .any(|e| e.exe_path.eq_ignore_ascii_case(primary_exe) && e.ticket == primary_ticket)
            {
                for e in entries {
                    if !e.exe_path.eq_ignore_ascii_case(primary_exe) {
                        out.push(e.clone());
                    }
                }
                break;
            }
        }
        return out;
    };

    let mut out = Vec::new();
    for p in pipes {
        if p.info.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        let pairs = pair_orders_for_slave(
            primary_exe,
            &primary_pipe.state.orders,
            &p.info.exe_path,
            &p.state.orders,
            comment_links,
        );
        if let Some((_, si)) = pairs.into_iter().find(|(mi, _)| *mi == master_idx) {
            let so = &p.state.orders[si];
            out.push(LinkedEntry {
                exe_path: p.info.exe_path.clone(),
                ticket: so.ticket,
                symbol: so.symbol.clone(),
            });
        }
    }
    out
}

fn checkout_clients(
    pipes: &mut [ManagedPipe],
    targets: &[LinkedEntry],
) -> Vec<(usize, AnyMt5Client, String, i64, String)> {
    let mut active = Vec::new();
    for t in targets {
        if let Some(idx) = pipes
            .iter()
            .position(|p| p.info.exe_path.eq_ignore_ascii_case(&t.exe_path))
        {
            if let Some(c) = pipes[idx].client.take() {
                active.push((idx, c, pipes[idx].state.label.clone(), t.ticket, t.symbol.clone()));
            }
        }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_pipe(exe: &str, positions: Vec<PipePosition>) -> ManagedPipe {
        ManagedPipe {
            info: Mt5TerminalInfo {
                terminal_id: "id".into(),
                exe_path: exe.into(),
                label: exe.into(),
            },
            client: None,
            connecting: false,
            next_connect_at: Instant::now(),
            state: AccountSlotState {
                terminal_id: "id".into(),
                exe_path: exe.into(),
                label: exe.into(),
                connected: true,
                active_bridge: ActiveBridge::Rust,
                status: "Connected".into(),
                account: None,
                symbols: Vec::new(),
                positions,
                orders: Vec::new(),
            },
        }
    }

    #[test]
    fn find_linked_positions_handles_tag_comment_link_and_symbol_suffix_fallback() {
        let master_exe = r"C:\MT5_A\terminal64.exe";
        let slave_exe = r"C:\MT5_B\terminal64.exe";

        // 1. Broker stripped AMUI comment -> fallback matches canonical symbol + direction across suffixes
        let pipes = vec![
            mk_pipe(
                master_exe,
                vec![PipePosition {
                    pos_id: 1001,
                    ticket: 1001,
                    symbol: "EURUSD".into(),
                    pos_type: POS_TYPE_SELL,
                    volume: 0.16,
                    open_price: 1.0828,
                    sl: 1.0845,
                    tp: 1.0807,
                    comment: "".into(),
                    ..Default::default()
                }],
            ),
            mk_pipe(
                slave_exe,
                vec![
                    PipePosition {
                        pos_id: 2001,
                        ticket: 2001,
                        symbol: "EURUSD.m".into(),
                        pos_type: POS_TYPE_SELL,
                        volume: 0.16,
                        open_price: 1.0828,
                        sl: 0.0,
                        tp: 0.0,
                        comment: "".into(),
                        ..Default::default()
                    },
                    PipePosition {
                        pos_id: 2002,
                        ticket: 2002,
                        symbol: "EURUSD.m".into(),
                        pos_type: POS_TYPE_BUY,
                        volume: 0.10,
                        open_price: 1.0830,
                        sl: 0.0,
                        tp: 0.0,
                        comment: "".into(),
                        ..Default::default()
                    },
                ],
            ),
        ];

        let linked = find_linked_positions(&pipes, &HashMap::new(), master_exe, 1001, "EURUSD", true);
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].ticket, 2001);
        assert_eq!(linked[0].symbol, "EURUSD.m");

        // Disabled when sync_linked = false
        assert!(find_linked_positions(&pipes, &HashMap::new(), master_exe, 1001, "EURUSD", false).is_empty());

        // 2. AMUI tag prefers exact tag match
        let mut tagged_pipes = pipes;
        tagged_pipes[0].state.positions[0].comment = "AMUI:77".into();
        tagged_pipes[1].state.positions.push(PipePosition {
            pos_id: 2003,
            ticket: 2003,
            symbol: "EURUSD.m".into(),
            pos_type: POS_TYPE_SELL,
            comment: "AMUI:77".into(),
            ..Default::default()
        });
        let tagged_linked = find_linked_positions(&tagged_pipes, &HashMap::new(), master_exe, 1001, "EURUSD", true);
        assert_eq!(tagged_linked.len(), 1);
        assert_eq!(tagged_linked[0].ticket, 2003);
    }

    #[test]
    fn prices_differ_respects_point_half_tolerance() {
        assert!(!prices_differ(0.0, 0.0, 1e-5));
        assert!(prices_differ(1.08500, 0.0, 1e-5));
        assert!(prices_differ(0.0, 1.08500, 1e-5));
        assert!(!prices_differ(1.08500, 1.085002, 1e-5));
        assert!(prices_differ(1.08500, 1.08501, 1e-5));
    }

    #[test]
    fn multi_order_same_symbol_pairs_strictly_one_to_one() {
        let master_exe = r"C:\MT5_A\terminal64.exe";
        let slave_exe = r"C:\MT5_B\terminal64.exe";

        // Exact scenario from live account dump: Master has 2 EURUSD SELL orders, Slave has 1
        let pipes = vec![
            mk_pipe(
                master_exe,
                vec![
                    PipePosition {
                        pos_id: 642944757,
                        ticket: 642944757,
                        symbol: "EURUSD".into(),
                        pos_type: POS_TYPE_SELL,
                        volume: 0.10,
                        open_time: 1796638935,
                        sl: 1.08656,
                        tp: 1.07897,
                        ..Default::default()
                    },
                    PipePosition {
                        pos_id: 642965156,
                        ticket: 642965156,
                        symbol: "EURUSD".into(),
                        pos_type: POS_TYPE_SELL,
                        volume: 0.05,
                        open_time: 1796641043,
                        sl: 1.08676,
                        tp: 0.0,
                        ..Default::default()
                    },
                ],
            ),
            mk_pipe(
                slave_exe,
                vec![PipePosition {
                    pos_id: 642948118,
                    ticket: 642948118,
                    symbol: "EURUSD".into(),
                    pos_type: POS_TYPE_SELL,
                    volume: 0.10,
                    open_time: 1796639268,
                    sl: 1.08676,
                    tp: 0.0,
                    ..Default::default()
                }],
            ),
        ];

        // Master #1 pairs 1-to-1 with Slave #642948118; Master #2 leaves Slave untouched (no loop!)
        let l1 = find_linked_positions(&pipes, &HashMap::new(), master_exe, 642944757, "EURUSD", true);
        assert_eq!(l1.len(), 1);
        assert_eq!(l1[0].ticket, 642948118);

        let l2 = find_linked_positions(&pipes, &HashMap::new(), master_exe, 642965156, "EURUSD", true);
        assert!(l2.is_empty());

        // When Slave also has a second position, each pairs cleanly 1-to-1
        let mut both_two = pipes;
        both_two[1].state.positions.push(PipePosition {
            pos_id: 642970000,
            ticket: 642970000,
            symbol: "EURUSD".into(),
            pos_type: POS_TYPE_SELL,
            volume: 0.05,
            open_time: 1796641045,
            ..Default::default()
        });
        let p1 = find_linked_positions(&both_two, &HashMap::new(), master_exe, 642944757, "EURUSD", true);
        let p2 = find_linked_positions(&both_two, &HashMap::new(), master_exe, 642965156, "EURUSD", true);
        assert_eq!(p1[0].ticket, 642948118);
        assert_eq!(p2[0].ticket, 642970000);
    }

    #[test]
    fn amui_tagged_positions_never_fuzzy_pair_with_unrelated_positions() {
        let (m, s) = (r"C:\MT5_A\terminal64.exe", r"C:\MT5_B\terminal64.exe");
        let p = |t: i64, c: &str| PipePosition {
            pos_id: t,
            ticket: t,
            symbol: "EURUSD".into(),
            pos_type: POS_TYPE_SELL,
            comment: c.into(),
            ..Default::default()
        };
        // Primary #1 (batch 77) has no slave twin; slave holds unrelated #2 (batch 99) and #3 (untagged).
        let pipes = vec![mk_pipe(m, vec![p(1, "AMUI:77")]), mk_pipe(s, vec![p(2, "AMUI:99"), p(3, "")])];
        assert!(find_linked_positions(&pipes, &HashMap::new(), m, 1, "EURUSD", true).is_empty());
        // Matching tag still links, leaving the unrelated ones untouched.
        let mut pipes = pipes;
        pipes[1].state.positions.push(p(4, "AMUI:77"));
        let l = find_linked_positions(&pipes, &HashMap::new(), m, 1, "EURUSD", true);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].ticket, 4);
    }
}
