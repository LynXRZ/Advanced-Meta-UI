use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use crate::mt5_pipe::{
    connect_slot_with_fallback, normalize_lot, resolve_symbol_for_account, round_to_digits,
    AnyMt5Client, DirectMt5Client, PipeTradeResult, MAGIC_MULTI_TRADER,
    ORDER_TYPE_BUY_LIMIT, ORDER_TYPE_BUY_STOP, ORDER_TYPE_SELL_LIMIT, ORDER_TYPE_SELL_STOP,
    POS_TYPE_BUY, POS_TYPE_SELL,
};
use crate::protocol::{ActiveBridge, BridgeMode};
use crate::worker::Mt5TerminalInfo;

pub mod copier;
mod pair_match;
mod sync;
mod types;

pub use pair_match::{
    compute_account_pair_hash, has_verified_matches_for_accounts, is_pair_match_verified,
    load_pair_matches, replace_matches_for_pair, resolve_pair_match_for_accounts,
    resolve_pair_match_for_target, save_pair_matches,
};
#[allow(unused_imports)] // part of the public path; only tests use them today
pub use pair_match::{compute_bar_similarity, resolve_pair_match};
pub use sync::{match_orders, match_positions};
pub use types::{
    ticket_match_hash, AccountExecLog, AccountSlotState, BroadcastLotMode, ManualTicketLink,
    MultiCommand, MultiEvent, PairMatchCandidate, SavedPairMatch,
};

use pair_match::{refresh_pair_match_prices, spawn_pair_match_scan};
use sync::*;
use types::*;

type AsyncConnMsg = (usize, u64, Result<(AnyMt5Client, ActiveBridge, Vec<String>), String>);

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

    /// No thread, no terminal; sends are dropped.
    #[cfg(test)]
    pub fn inert() -> Self {
        Self {
            cmd_tx: mpsc::channel().0,
            event_rx: mpsc::channel().1,
            shutdown: Arc::default(),
            handle: None,
        }
    }

    pub fn send(&self, cmd: MultiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }
}

impl Drop for MultiAccountBridge {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        self.handle.take();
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
        format!("{action}{vol_s} {symbol} REJECTED ({})", res.ret_comment)
    }
}

/// Followers a manual close/cancel-all cannot reach, so the user knows to check them.
fn skipped_follower_logs(
    pipes: &[ManagedPipe],
    sync_cfg: &SyncConfigState,
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    targets: &[LinkedEntry],
) -> Vec<AccountExecLog> {
    pipes
        .iter()
        .filter(|p| {
            let exe = &p.info.exe_path;
            let targeted = targets.iter().any(|t| t.exe_path.eq_ignore_ascii_case(exe));
            let follower = targeted
                || sync_cfg.enabled_exes.iter().any(|e| e.eq_ignore_ascii_case(exe))
                || comment_links.values().flatten().any(|e| e.exe_path.eq_ignore_ascii_case(exe));
            let offline = !p.state.connected || !p.state.terminal_connected;
            !exe.eq_ignore_ascii_case(primary_exe)
                && follower
                && (p.client.is_none() || (offline && !targeted))
        })
        .map(|p| AccountExecLog {
            label: p.state.label.clone(),
            ok: false,
            message: "Skipped: account disconnected or busy, check it manually".to_string(),
        })
        .collect()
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
            p.state.terminal_connected = false;
            p.state.active_bridge = ActiveBridge::None;
            p.state.status = if err.contains("Offline") || err.contains("pipe") {
                if mode == BridgeMode::NativeBridge {
                    "Offline / NativeBridge unavailable".to_string()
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
                Instant::now() + Duration::from_secs(if mode == BridgeMode::NativeBridge { 2 } else { 12 });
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
                terminal_connected: false,
                active_bridge: ActiveBridge::None,
                status: "Scanning bridge...".to_string(),
                account: None,
                terminal_trade_allowed: false,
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

    let (_conn_tx, conn_rx) = mpsc::channel::<AsyncConnMsg>();
    let mut mode_generation: u64 = 1;

    // Tracks trade batches (`AMUI:<id>`) -> list of (exe_path, ticket, symbol)
    let mut comment_links: HashMap<String, Vec<LinkedEntry>> = HashMap::new();
    let mut emitted_auto_hashes: HashSet<String> = HashSet::new();
    let mut sync_cfg = SyncConfigState::default();
    let mut sym_meta: HashMap<(String, String), (i32, f64)> = HashMap::new();
    let mut sltp_retry: HashMap<(String, i64), SltpRetryState> = HashMap::new();
    let mut ord_retry: HashMap<(String, i64), OrdRetryState> = HashMap::new();
    let mut tracked_linked_pos: HashMap<(String, i64), TrackedLinkedPosition> = HashMap::new();
    let mut tracked_linked_orders: HashMap<(String, i64), TrackedLinkedOrder> = HashMap::new();
    let mut saved_pair_matches: Vec<SavedPairMatch> = load_pair_matches();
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
                                    terminal_connected: false,
                                    active_bridge: ActiveBridge::None,
                                    status: "Not connected".into(),
                                    account: None,
                                    terminal_trade_allowed: false,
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
                MultiCommand::SetManualLinks(links) => {
                    let new_links = manual_to_comment_links(&links);
                    let key = |e: &LinkedEntry| (e.exe_path.to_lowercase(), e.ticket);
                    let kept: HashSet<Vec<(String, i64)>> =
                        new_links.values().map(|v| v.iter().map(key).collect()).collect();
                    // Forget unlinked pairs so a later primary close never touches them.
                    for (_, v) in comment_links.iter().filter(|(k, _)| k.starts_with("MANUAL:")) {
                        if !kept.contains(&v.iter().map(key).collect::<Vec<_>>()) {
                            for e in v {
                                tracked_linked_pos.remove(&key(e));
                                tracked_linked_orders.remove(&key(e));
                            }
                        }
                    }
                    comment_links.retain(|k, _| !k.starts_with("MANUAL:"));
                    comment_links.extend(new_links);
                    sltp_retry.clear();
                    ord_retry.clear();
                    force_poll = true;
                }
                MultiCommand::SetBridgeMode(new_mode) => {
                    if bridge_mode != new_mode {
                        bridge_mode = new_mode;
                        crate::worker::launch_extra_terminals(bridge_mode, &sync_cfg.enabled_exes);
                        mode_generation = mode_generation.wrapping_add(1);
                        for p in &mut pipes {
                            p.client = None;
                            p.connecting = false;
                            p.state.connected = false;
                            p.state.terminal_connected = false;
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
                    auto_copy_active,
                } => {
                    if !sync_cfg.primary_exe.eq_ignore_ascii_case(&primary_exe) {
                        sltp_retry.clear();
                        ord_retry.clear();
                    }
                    // Paused or disabled followers must never be closed later for what happened meanwhile.
                    let still_synced = |exe: &str| {
                        sync_linked && enabled_exes.iter().any(|e| e.eq_ignore_ascii_case(exe))
                    };
                    tracked_linked_pos.retain(|k, _| still_synced(&k.0));
                    tracked_linked_orders.retain(|k, _| still_synced(&k.0));
                    // Auto-launch enabled multi-account terminals (once per exe, see LAUNCHED_TERMINALS).
                    crate::worker::launch_extra_terminals(bridge_mode, &enabled_exes);
                    sync_cfg = SyncConfigState {
                        primary_exe,
                        enabled_exes,
                        sync_linked,
                        auto_copy_active,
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
                    let comment = if targets.len() > 1 {
                        format!("AMUI:B{batch_id}")
                    } else {
                        format!("AMUI:{batch_id}")
                    };
                    let mut logs = Vec::new();
                    let mut created_links = Vec::new();

                    // Check out target clients so all target pipes execute simultaneously in parallel threads
                    let primary_login_for_match = pipes
                        .iter()
                        .find(|p| p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
                        .and_then(|p| p.state.account.as_ref().map(|a| a.login))
                        .unwrap_or(0);
                    let mut active_targets: Vec<(usize, AnyMt5Client, String, i64, Vec<String>, f64, String)> = Vec::new();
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
                            let acct_login = p.state.account.as_ref().map(|a| a.login).unwrap_or(0);
                            active_targets.push((
                                idx,
                                c,
                                p.info.exe_path.clone(),
                                acct_login,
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

                    let primary_exe_for_match = sync_cfg.primary_exe.clone();
                    let matches_snapshot = saved_pair_matches.clone();
                    let results: Vec<(usize, AnyMt5Client, String, String, PipeTradeResult, f64)> =
                        thread::scope(|s| {
                            let mut handles = Vec::with_capacity(active_targets.len());
                            for (idx, mut client, target_exe, target_login, syms, acct_eq, lbl) in active_targets {
                                let sym_req = symbol.clone();
                                let side_req = side.clone();
                                let kind_req = order_kind.clone();
                                let cmt = comment.clone();
                                let p_exe = primary_exe_for_match.clone();
                                let pm = matches_snapshot.clone();
                                handles.push(s.spawn(move || {
                                    let resolved_sym = resolve_pair_match_for_accounts(
                                        &pm,
                                        &p_exe,
                                        primary_login_for_match,
                                        &target_exe,
                                        target_login,
                                        &sym_req,
                                        &syms,
                                    )
                                    .unwrap_or_else(|| resolve_symbol_for_account(&sym_req, &syms));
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
                            ok: res.ok,
                            message: msg,
                        });
                    }

                    if !created_links.is_empty() {
                        let confirmed = confirm_order_batch(&sync_cfg.primary_exe, &created_links, &mut emitted_auto_hashes);
                        if !confirmed.is_empty() {
                            for c in &confirmed {
                                logs.push(AccountExecLog {
                                    label: "Trade Match".into(),
                                    ok: true,
                                    message: format!(
                                        "Confirmed {} #{} -> #{} [hash:{}]",
                                        c.target_symbol, c.primary_ticket, c.target_ticket, c.match_hash
                                    ),
                                });
                            }
                            let _ = event_tx.send(MultiEvent::ConfirmedLinks(confirmed));
                        }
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
                    let mut logs = if sync_linked {
                        skipped_follower_logs(&pipes, &sync_cfg, &comment_links, &primary_exe, &targets)
                    } else {
                        Vec::new()
                    };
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
                MultiCommand::PartialClosePositionAll {
                    primary_exe,
                    primary_ticket,
                    close_fraction,
                    sync_linked,
                } => {
                    let frac = close_fraction.clamp(0.0, 1.0);
                    let targets = find_linked_positions(
                        &pipes,
                        &comment_links,
                        &primary_exe,
                        primary_ticket as i64,
                        "",
                        sync_linked,
                    );
                    let mut logs = if sync_linked {
                        skipped_follower_logs(&pipes, &sync_cfg, &comment_links, &primary_exe, &targets)
                    } else {
                        Vec::new()
                    };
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
                                    let close_vol = if frac >= 1.0 - 1e-6 {
                                        vol
                                    } else if let Ok(info) = client.symbol_info(&sym) {
                                        let raw = vol * frac;
                                        let nv = crate::mt5_pipe::normalize_lot(
                                            raw,
                                            info.volume_min,
                                            info.volume_max,
                                            info.volume_step,
                                        );
                                        if nv >= vol - 1e-9 || (vol - nv) < (info.volume_min - 1e-9) {
                                            vol
                                        } else {
                                            nv
                                        }
                                    } else {
                                        vol * frac
                                    };
                                    let res = client.close_position(
                                        ticket,
                                        &sym,
                                        pos_type,
                                        close_vol,
                                        30,
                                        MAGIC_MULTI_TRADER,
                                    );
                                    (idx, client, lbl, sym, res)
                                }));
                            }
                            handles.into_iter().filter_map(|h| h.join().ok()).collect()
                        });
                    for (idx, client, lbl, sym, res) in results {
                        pipes[idx].client = Some(client);
                        logs.push(AccountExecLog {
                            label: lbl,
                            ok: res.ok,
                            message: format_trade_msg("Partial Close", &sym, None, &res),
                        });
                    }
                    if !logs.is_empty() {
                        let _ = event_tx.send(MultiEvent::BatchLog {
                            title: format!("Sync Partial Close #{primary_ticket}"),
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
                    let mut logs = if sync_linked {
                        skipped_follower_logs(&pipes, &sync_cfg, &comment_links, &primary_exe, &targets)
                    } else {
                        Vec::new()
                    };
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
                MultiCommand::CancelSlotOrder { exe_path, ticket } => {
                    if let Some(idx) = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_path))
                    {
                        let ord_match = pipes[idx]
                            .state
                            .orders
                            .iter()
                            .find(|o| o.ticket == ticket as i64)
                            .cloned();
                        if let (Some(om), Some(mut client)) = (ord_match, pipes[idx].client.take()) {
                            let res = client.cancel_pending(om.ticket);
                            let lbl = pipes[idx].state.label.clone();
                            pipes[idx].client = Some(client);
                            let _ = event_tx.send(MultiEvent::BatchLog {
                                title: format!("Guardian Cancel #{ticket}"),
                                results: vec![AccountExecLog {
                                    label: lbl,
                                    ok: res.ok && res.error.is_empty(),
                                    message: format_trade_msg("Cancel Order", &om.symbol, None, &res),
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
                MultiCommand::SetPairMatches(matches) => {
                    saved_pair_matches = matches;
                }
                MultiCommand::ScanPairMatches { exe_a, exe_b } => {
                    spawn_pair_match_scan(&pipes, &saved_pair_matches, exe_a, exe_b, &event_tx, &ctx);
                }
                MultiCommand::RefreshPairMatchPrices { exe_a, exe_b, pairs } => {
                    refresh_pair_match_prices(&mut pipes, exe_a, exe_b, pairs, &event_tx);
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
                            apply_slot_connect_result(p, bridge_mode, Err(rust_err));
                        }
                    }
                }
            }

            for p in &mut pipes {
                if let Some(c) = p.client.as_mut() {
                    match c.fetch_snapshot() {
                        Ok((acct, term_trade_allowed, term_connected, positions, orders)) => {
                            p.state.terminal_connected = term_connected;
                            p.state.account = Some(acct);
                            p.state.terminal_trade_allowed = term_trade_allowed;
                            p.state.positions = positions;
                            p.state.orders = orders;
                            p.state.connected = true;
                            p.state.status = format!("Connected ({})", p.state.active_bridge.label());
                        }
                        Err(err) => {
                            p.client = None;
                            p.state.connected = false;
                            p.state.terminal_connected = false;
                            p.state.active_bridge = ActiveBridge::None;
                            p.state.status = err;
                            p.state.account = None;
                            p.state.terminal_trade_allowed = false;
                            p.state.positions.clear();
                            p.state.orders.clear();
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
                let any_pos_closed = sync_linked_positions_close(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut tracked_linked_pos,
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
                let any_ord_cancelled = sync_linked_orders_cancel(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut tracked_linked_orders,
                    &event_tx,
                );
                if any_pos_synced || any_pos_closed || any_ord_synced || any_ord_cancelled {
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                }
            }

            let auto_confirmed = discover_auto_matches(
                &pipes,
                &comment_links,
                &sync_cfg.primary_exe,
                &mut emitted_auto_hashes,
            );
            if !auto_confirmed.is_empty() {
                let _ = event_tx.send(MultiEvent::ConfirmedLinks(auto_confirmed));
            }

            let snapshots: Vec<AccountSlotState> = pipes.iter().map(|p| p.state.clone()).collect();
            let _ = event_tx.send(MultiEvent::Snapshot(snapshots));
            ctx.request_repaint_after(Duration::from_millis(100));
            last_fast_sync = Instant::now();
        } else if sync_cfg.sync_linked
            && !sync_cfg.primary_exe.is_empty()
            && Instant::now() >= skip_auto_sltp_until
            && last_fast_sync.elapsed() >= {
                let any_active_trades = pipes.iter().any(|p| {
                    p.state.connected
                        && (!p.state.positions.is_empty() || !p.state.orders.is_empty())
                });
                if any_active_trades {
                    Duration::from_millis(60)
                } else {
                    Duration::from_millis(250)
                }
            }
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
                let fast_results: Vec<(usize, AnyMt5Client, Result<_, String>)> =
                    thread::scope(|s| {
                        let mut handles = Vec::with_capacity(fast_work.len());
                        for (idx, mut client) in fast_work {
                            handles.push(s.spawn(move || {
                                let res = client.fetch_snapshot();
                                (idx, client, res)
                            }));
                        }
                        handles.into_iter().filter_map(|h| h.join().ok()).collect()
                    });

                let mut any_changed = false;
                for (idx, client, res) in fast_results {
                    match res {
                        Ok((acct, trade_allowed, term_connected, pos, ord)) => {
                            pipes[idx].state.account = Some(acct);
                            pipes[idx].state.terminal_trade_allowed = trade_allowed;
                            pipes[idx].state.terminal_connected = term_connected;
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
                            // Stale lists; the next full poll drops the client.
                            pipes[idx].state.terminal_connected = false;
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
                let any_pos_closed = sync_linked_positions_close(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut tracked_linked_pos,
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
                let any_ord_cancelled = sync_linked_orders_cancel(
                    &mut pipes,
                    &comment_links,
                    &sync_cfg,
                    &mut tracked_linked_orders,
                    &event_tx,
                );
                if any_changed
                    || any_pos_synced
                    || any_pos_closed
                    || any_ord_synced
                    || any_ord_cancelled
                {
                    let auto_confirmed = discover_auto_matches(
                        &pipes,
                        &comment_links,
                        &sync_cfg.primary_exe,
                        &mut emitted_auto_hashes,
                    );
                    if !auto_confirmed.is_empty() {
                        let _ = event_tx.send(MultiEvent::ConfirmedLinks(auto_confirmed));
                    }
                    fast_poll_until = Instant::now() + Duration::from_secs(2);
                    let snapshots: Vec<AccountSlotState> = pipes.iter().map(|p| p.state.clone()).collect();
                    let _ = event_tx.send(MultiEvent::Snapshot(snapshots));
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
        }

        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mt5_pipe::{strip_common_suffix, PipeOrder, PipePosition};
    use crate::protocol::BarItem;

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
                terminal_connected: true,
                active_bridge: ActiveBridge::Rust,
                status: "Connected".into(),
                account: None,
                terminal_trade_allowed: true,
                symbols: Vec::new(),
                positions,
                orders: Vec::new(),
            },
        }
    }

    #[test]
    fn close_sync_waits_for_terminal_and_forgets_other_master_logins() {
        let mut pipes = vec![mk_pipe("a", Vec::new()), mk_pipe("b", Vec::new())];
        pipes[0].state.terminal_connected = false;
        let cfg = SyncConfigState {
            primary_exe: "a".into(),
            enabled_exes: vec!["b".into()],
            sync_linked: true,
            auto_copy_active: false,
        };
        let entry = TrackedLinkedPosition {
            master_login: 1,
            primary_exe_lower: "a".into(),
            primary_ticket: 10,
            primary_pos_id: 10,
            fail_count: 0,
            last_attempt: Instant::now(),
        };
        let mut tracked = HashMap::from([(("b".to_string(), 20), entry)]);
        let (tx, _rx) = mpsc::channel();

        sync_linked_positions_close(&mut pipes, &HashMap::new(), &cfg, &mut tracked, &tx);
        assert_eq!(tracked.len(), 1);

        // Primary back, but logged into a different account (login 0 here).
        pipes[0].state.terminal_connected = true;
        sync_linked_positions_close(&mut pipes, &HashMap::new(), &cfg, &mut tracked, &tx);
        assert!(tracked.is_empty());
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

        // Untagged same-symbol/same-direction trades are NON-matching: no fuzzy fallback.
        assert!(find_linked_positions(&pipes, &HashMap::new(), master_exe, 1001, "EURUSD", true).is_empty());

        // An explicit manual ticket link does match (symbol suffix irrelevant), and removing it unmatches.
        let link = ManualTicketLink::new(
            master_exe.into(),
            1001,
            slave_exe.into(),
            2001,
            "EURUSD.m".into(),
        );
        let manual = manual_to_comment_links(std::slice::from_ref(&link));
        let linked = find_linked_positions(&pipes, &manual, master_exe, 1001, "EURUSD", true);
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].ticket, 2001);
        assert_eq!(linked[0].symbol, "EURUSD.m");
        let m = match_positions(master_exe, &pipes[0].state.positions, slave_exe, &pipes[1].state.positions, &[link]);
        assert_eq!(m, vec![(0, 0, false)]);
        assert!(match_positions(master_exe, &pipes[0].state.positions, slave_exe, &pipes[1].state.positions, &[]).is_empty());

        // Disabled when sync_linked = false
        assert!(find_linked_positions(&pipes, &manual, master_exe, 1001, "EURUSD", false).is_empty());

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

        // Nothing is linked implicitly, and SL/TP is never synced (no pairs at all).
        for t in [642944757, 642965156] {
            assert!(find_linked_positions(&pipes, &HashMap::new(), master_exe, t, "EURUSD", true).is_empty());
        }
        let (pp, sp) = (&pipes[0].state.positions, &pipes[1].state.positions);
        assert!(pair_positions_for_slave(master_exe, pp, slave_exe, sp, &HashMap::new()).is_empty());

        // Manual links pair strictly 1-to-1 by ticket.
        let mk = |p, t| ManualTicketLink::new(
            master_exe.into(),
            p,
            slave_exe.into(),
            t,
            "EURUSD".into(),
        );
        let manual = manual_to_comment_links(&[mk(642965156, 642948118)]);
        assert!(find_linked_positions(&pipes, &manual, master_exe, 642944757, "EURUSD", true).is_empty());
        let l = find_linked_positions(&pipes, &manual, master_exe, 642965156, "EURUSD", true);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].ticket, 642948118);
    }

    /// `sync_linked_positions_sltp` / `sync_linked_orders_sltp` only touch pairs returned here.
    #[test]
    fn sltp_sync_pairs_only_tag_or_manual_ticket_matches() {
        let (m, s) = (r"C:\MT5_A\terminal64.exe", r"C:\MT5_B\terminal64.exe");
        let p = |t: i64, c: &str, sl: f64| PipePosition {
            pos_id: t,
            ticket: t,
            symbol: "EURUSD".into(),
            pos_type: POS_TYPE_SELL,
            comment: c.into(),
            sl,
            tp: sl,
            ..Default::default()
        };
        let o = |t: i64, c: &str| PipeOrder {
            ticket: t,
            symbol: "EURUSD".into(),
            ord_type: ORDER_TYPE_SELL_LIMIT as i32,
            comment: c.into(),
            ..Default::default()
        };
        let pair = |a: &[PipePosition], b: &[PipePosition], l: &[ManualTicketLink]| {
            pair_positions_for_slave(m, a, s, b, &manual_to_comment_links(l))
        };
        let link = ManualTicketLink::new(
            m.into(),
            1,
            s.into(),
            2,
            "EURUSD".into(),
        );

        // Untagged same symbol/direction on both accounts: non-matching -> nothing to sync.
        let (a, b) = ([p(1, "", 1.1)], [p(2, "", 0.0)]);
        assert!(pair(&a, &b, &[]).is_empty());
        // Explicit ticket match syncs; unmatching stops it again.
        assert_eq!(pair(&a, &b, std::slice::from_ref(&link)), vec![(0, 0)]);
        assert!(pair(&a, &b, &[]).is_empty());
        // A link to a different ticket does not match this one.
        let other = ManualTicketLink { target_ticket: 99, ..link.clone() };
        assert!(pair(&a, &b, &[other]).is_empty());
        // AMUI tag match still syncs; differing tags do not.
        assert_eq!(pair(&[p(1, "AMUI:5", 1.1)], &[p(2, "AMUI:5", 0.0)], &[]), vec![(0, 0)]);
        assert!(pair(&[p(1, "AMUI:5", 1.1)], &[p(2, "AMUI:6", 0.0)], &[]).is_empty());

        // Orders follow the same rules.
        let ol = manual_to_comment_links(std::slice::from_ref(&link));
        assert!(pair_orders_for_slave(m, &[o(1, "")], s, &[o(2, "")], &HashMap::new()).is_empty());
        assert_eq!(pair_orders_for_slave(m, &[o(1, "")], s, &[o(2, "")], &ol), vec![(0, 0)]);
        assert_eq!(
            pair_orders_for_slave(m, &[o(1, "AMUI:5")], s, &[o(2, "AMUI:5")], &HashMap::new()),
            vec![(0, 0)]
        );
        assert_eq!(
            match_orders(m, &[o(1, "AMUI:5")], s, &[o(2, "AMUI:5")], &[]),
            vec![(0, 0, true)]
        );
        assert_eq!(
            match_orders(m, &[o(1, "")], s, &[o(2, "")], std::slice::from_ref(&link)),
            vec![(0, 0, false)]
        );
        // Copy Trader CTO:<master_ticket> and CT:<master_ticket> tags match pending orders & positions automatically.
        assert_eq!(
            match_orders(m, &[o(555, "")], s, &[o(777, "CTO:555")], &[]),
            vec![(0, 0, true)]
        );
        assert_eq!(
            match_positions(m, &[p(555, "", 1.1)], s, &[p(888, "CT:555", 0.0)], &[]),
            vec![(0, 0, true)]
        );

        let h1 = ticket_match_hash(m, 1, s, 2);
        let h2 = ticket_match_hash(m, 1, s, 2);
        let h3 = ticket_match_hash(m, 1, s, 3);
        assert_eq!(h1.len(), 12);
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);

        let mut seen = HashSet::new();
        let batch = vec![
            LinkedEntry { exe_path: m.into(), ticket: 10, symbol: "EURUSD".into() },
            LinkedEntry { exe_path: s.into(), ticket: 20, symbol: "EURUSD.m".into() },
        ];
        let confirmed = confirm_order_batch(m, &batch, &mut seen);
        assert_eq!(confirmed.len(), 1);
        assert_eq!(confirmed[0].primary_ticket, 10);
        assert_eq!(confirmed[0].target_ticket, 20);
        assert_eq!(confirmed[0].match_hash, ticket_match_hash(m, 10, s, 20));
        assert!(confirm_order_batch(m, &batch, &mut seen).is_empty());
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

    #[test]
    fn ct_tags_skipped_when_auto_copy_active_prevents_double_sync() {
        let (m, s) = (r"C:\MT5_A\terminal64.exe", r"C:\MT5_B\terminal64.exe");
        let p = |t: i64, c: &str| PipePosition {
            pos_id: t,
            ticket: t,
            symbol: "EURUSD".into(),
            pos_type: POS_TYPE_BUY,
            comment: c.into(),
            ..Default::default()
        };
        let primary = vec![p(10, ""), p(11, "AMUI:5")];
        let slave = vec![p(20, "CT:10"), p(21, "AMUI:5")];
        assert_eq!(
            pair_positions_for_slave_filtered(m, &primary, s, &slave, &HashMap::new(), true),
            vec![(1, 1), (0, 0)]
        );
        // When CopierEngine is active (`include_ct_tags = false`), only AMUI:/manual links pair.
        assert_eq!(
            pair_positions_for_slave_filtered(m, &primary, s, &slave, &HashMap::new(), false),
            vec![(1, 1)]
        );
    }

    #[test]
    fn filled_order_is_not_treated_as_cancelled() {
        let pos = vec![PipePosition {
            ticket: 501,
            pos_id: 501,
            symbol: "EURUSD".into(),
            comment: "AMUI:B10".into(),
            ..Default::default()
        }];
        assert!(order_was_filled_on_primary(501, "AMUI:B10", &pos));
        assert!(order_was_filled_on_primary(999, "AMUI:B10", &pos));
        assert!(!order_was_filled_on_primary(502, "AMUI:B11", &pos));
        assert!(!order_was_filled_on_primary(501, "AMUI:B10", &[]));
    }

    #[test]
    fn pair_match_similarity_and_resolution_work() {
        let bars_a: Vec<BarItem> = (0..12)
            .map(|i| BarItem {
                time: 1_700_000_000 + i * 3600,
                open: 100.0,
                high: 101.0,
                low: 99.0,
                close: 100.0 + (i as f64) * 0.5 + if i % 2 == 0 { 0.2 } else { -0.1 },
                volume: 10,
            })
            .collect();
        let bars_b: Vec<BarItem> = bars_a
            .iter()
            .map(|b| BarItem {
                close: b.close + 0.15,
                ..b.clone()
            })
            .collect();
        let sim = compute_bar_similarity(&bars_a, &bars_b).unwrap();
        assert!(sim > 0.99, "expected high similarity, got {sim}");

        let saved = vec![SavedPairMatch {
            exe_a: r"C:\MT5_A\terminal64.exe".into(),
            exe_b: r"C:\MT5_B\terminal64.exe".into(),
            sym_a: "NAS100".into(),
            sym_b: "USTEC".into(),
            similarity: sim,
            account_a: 0,
            account_b: 0,
            verification_hash: String::new(),
        }];
        let avail_b = vec!["EURUSD".into(), "USTEC".into()];
        let avail_a = vec!["NAS100".into(), "EURUSD".into()];
        assert_eq!(
            resolve_pair_match(
                &saved,
                r"C:\MT5_A\terminal64.exe",
                r"C:\MT5_B\terminal64.exe",
                "NAS100",
                &avail_b
            ),
            Some("USTEC".into())
        );
        assert_eq!(
            resolve_pair_match(
                &saved,
                r"C:\MT5_B\terminal64.exe",
                r"C:\MT5_A\terminal64.exe",
                "USTEC",
                &avail_a
            ),
            Some("NAS100".into())
        );

        // Non-overlapping timestamps must return None rather than a bogus ~0% from positional zipping.
        let shifted_b: Vec<BarItem> = bars_a
            .iter()
            .map(|b| BarItem {
                time: b.time - 24 * 3600,
                close: b.close * (if b.time % 7200 == 0 { 1.01 } else { 0.99 }),
                ..b.clone()
            })
            .collect();
        assert_eq!(compute_bar_similarity(&bars_a, &shifted_b), None);
    }

    #[test]
    fn account_pair_hash_verification_binds_symbols_to_accounts() {
        let h1 = compute_account_pair_hash(26880967, 25410650);
        let h2 = compute_account_pair_hash(25410650, 26880967);
        assert_eq!(h1.len(), 64);
        assert_eq!(h1, h2);
        assert!(compute_account_pair_hash(0, 25410650).is_empty());

        let mut saved = Vec::new();
        let cands = vec![PairMatchCandidate {
            sym_a: "NAS100".into(),
            bid_a: 20000.0,
            ask_a: 20001.0,
            sym_b: "USTEC".into(),
            bid_b: 20000.0,
            ask_b: 20001.0,
            price_diff_pct: 0.0,
            bar_similarity: Some(0.99),
            confirmed: true,
        }];
        let exe_a = r"C:\MT5_A\terminal64.exe";
        let exe_b = r"C:\MT5_B\terminal64.exe";
        replace_matches_for_pair(&mut saved, exe_a, 26880967, exe_b, 25410650, &cands);
        assert_eq!(saved.len(), 1);
        assert!(is_pair_match_verified(&saved[0], 26880967, 25410650));
        assert!(has_verified_matches_for_accounts(
            &saved, exe_a, 26880967, exe_b, 25410650
        ));
        assert!(!has_verified_matches_for_accounts(
            &saved, exe_a, 99999999, exe_b, 25410650
        ));

        let avail_b = vec!["USTEC".into()];
        assert_eq!(
            resolve_pair_match_for_accounts(
                &saved, exe_a, 26880967, exe_b, 25410650, "NAS100", &avail_b
            ),
            Some("USTEC".into())
        );
        // Different account login on the same terminal must not pass verification.
        assert_eq!(
            resolve_pair_match_for_accounts(
                &saved, exe_a, 99999999, exe_b, 25410650, "NAS100", &avail_b
            ),
            None
        );
        // Target-only resolution works both with prev_exe and when prev_exe is unknown.
        assert_eq!(
            resolve_pair_match_for_target(
                &saved, Some(exe_a), 26880967, exe_b, 25410650, "NAS100", &avail_b
            ),
            Some("USTEC".into())
        );
        assert_eq!(
            resolve_pair_match_for_target(
                &saved, None, 0, exe_b, 25410650, "NAS100", &avail_b
            ),
            Some("USTEC".into())
        );
        assert_eq!(
            resolve_pair_match_for_target(
                &saved, None, 0, exe_b, 99999999, "NAS100", &avail_b
            ),
            None
        );
    }

    #[test]
    #[ignore]
    fn verify_live_symbol_matching_5ers_tickmill() {
        let exe_5ers = r"C:\Users\XRZ\Documents\5ers_Bootcamp\terminal64.exe";
        let exe_tm2 = r"C:\Users\XRZ\AppData\Roaming\AdvancedMetaUI\Terminals\Tickmill 2\terminal64.exe";
        let mut client_a = crate::mt5_pipe::DirectMt5Client::connect_existing(exe_5ers, "VerifyA", 3000)
            .expect("connect 5ers");
        let mut client_b = crate::mt5_pipe::DirectMt5Client::connect_existing(exe_tm2, "VerifyB", 3000)
            .expect("connect TM2");

        let (mut ca_done, sa_all, qa, mut cb_done, sb_all, qb) = std::thread::scope(|s| {
            let ha = s.spawn(move || {
                let syms = client_a.list_symbols().unwrap_or_default();
                let mut quotes = Vec::new();
                for sym in syms.iter().take(400) {
                    if let Ok(si) = client_a.symbol_info(sym) {
                        if si.bid > 0.0 && si.ask > 0.0 {
                            quotes.push((sym.clone(), si.bid, si.ask));
                        }
                    }
                }
                (client_a, syms, quotes)
            });
            let hb = s.spawn(move || {
                let syms = client_b.list_symbols().unwrap_or_default();
                let mut quotes = Vec::new();
                for sym in syms.iter().take(400) {
                    if let Ok(si) = client_b.symbol_info(sym) {
                        if si.bid > 0.0 && si.ask > 0.0 {
                            quotes.push((sym.clone(), si.bid, si.ask));
                        }
                    }
                }
                (client_b, syms, quotes)
            });
            let (ca, sa, qa) = ha.join().unwrap();
            let (cb, sb, qb) = hb.join().unwrap();
            (ca, sa, qa, cb, sb, qb)
        });

        let mut raw_cands: Vec<PairMatchCandidate> = Vec::new();
        for (sym_a, bid_a, ask_a) in &qa {
            let mid_a = (bid_a + ask_a) * 0.5;
            let mut best_for_a: Vec<PairMatchCandidate> = Vec::new();
            for (sym_b, bid_b, ask_b) in &qb {
                let mid_b = (bid_b + ask_b) * 0.5;
                let denom = mid_a.max(mid_b);
                if denom <= 0.0 { continue; }
                let diff_pct = (mid_a - mid_b).abs() / denom;
                if diff_pct <= 0.015 {
                    best_for_a.push(PairMatchCandidate {
                        sym_a: sym_a.clone(), bid_a: *bid_a, ask_a: *ask_a,
                        sym_b: sym_b.clone(), bid_b: *bid_b, ask_b: *ask_b,
                        price_diff_pct: diff_pct, bar_similarity: None, confirmed: false,
                    });
                }
            }
            best_for_a.sort_by(|x, y| {
                let x_same = x.sym_a.eq_ignore_ascii_case(&x.sym_b);
                let y_same = y.sym_a.eq_ignore_ascii_case(&y.sym_b);
                y_same.cmp(&x_same).then_with(|| x.price_diff_pct.total_cmp(&y.price_diff_pct))
            });
            raw_cands.extend(best_for_a.into_iter().take(2));
        }

        let qa_map: HashMap<String, (String, f64, f64)> = qa.iter().map(|(s, b, a)| (s.to_ascii_uppercase(), (s.clone(), *b, *a))).collect();
        let qb_map: HashMap<String, (String, f64, f64)> = qb.iter().map(|(s, b, a)| (s.to_ascii_uppercase(), (s.clone(), *b, *a))).collect();
        for sym_a in sa_all.iter().take(400) {
            let base_a = strip_common_suffix(sym_a);
            if let Some(sym_b) = sb_all.iter().take(400).find(|sb| strip_common_suffix(sb).eq_ignore_ascii_case(&base_a)) {
                if raw_cands.iter().any(|c| c.sym_a.eq_ignore_ascii_case(sym_a) && c.sym_b.eq_ignore_ascii_case(sym_b)) {
                    continue;
                }
                let (bid_a, ask_a) = qa_map.get(&sym_a.to_ascii_uppercase()).map(|(_, b, a)| (*b, *a)).unwrap_or((0.0, 0.0));
                let (bid_b, ask_b) = qb_map.get(&sym_b.to_ascii_uppercase()).map(|(_, b, a)| (*b, *a)).unwrap_or((0.0, 0.0));
                raw_cands.push(PairMatchCandidate {
                    sym_a: sym_a.clone(), bid_a, ask_a, sym_b: sym_b.clone(), bid_b, ask_b,
                    price_diff_pct: 0.0, bar_similarity: None, confirmed: false,
                });
            }
        }

        raw_cands.sort_by(|x, y| {
            let x_same = strip_common_suffix(&x.sym_a).eq_ignore_ascii_case(&strip_common_suffix(&x.sym_b));
            let y_same = strip_common_suffix(&y.sym_a).eq_ignore_ascii_case(&strip_common_suffix(&y.sym_b));
            y_same.cmp(&x_same).then_with(|| x.price_diff_pct.total_cmp(&y.price_diff_pct))
        });

        const PERIOD_H1: u32 = 16385;
        let mut uniq_a: Vec<String> = Vec::new();
        let mut uniq_b: Vec<String> = Vec::new();
        for cand in raw_cands.iter().take(450) {
            if !uniq_a.iter().any(|u| u.eq_ignore_ascii_case(&cand.sym_a)) { uniq_a.push(cand.sym_a.clone()); }
            if !uniq_b.iter().any(|u| u.eq_ignore_ascii_case(&cand.sym_b)) { uniq_b.push(cand.sym_b.clone()); }
        }
        let (_ca2, bars_a_map, _cb2, bars_b_map) = std::thread::scope(|s2| {
            let ha2 = s2.spawn(move || {
                let mut map = HashMap::new();
                for sym in uniq_a {
                    let bars = ca_done.copy_rates_from_pos(&sym, PERIOD_H1, 0, 120).unwrap_or_default();
                    map.insert(sym.to_ascii_uppercase(), bars);
                }
                (ca_done, map)
            });
            let hb2 = s2.spawn(move || {
                let mut map = HashMap::new();
                for sym in uniq_b {
                    let bars = cb_done.copy_rates_from_pos(&sym, PERIOD_H1, 0, 120).unwrap_or_default();
                    map.insert(sym.to_ascii_uppercase(), bars);
                }
                (cb_done, map)
            });
            let (ca2, ma) = ha2.join().unwrap();
            let (cb2, mb) = hb2.join().unwrap();
            (ca2, ma, cb2, mb)
        });

        for cand in raw_cands.iter_mut().take(120) {
            let ba = bars_a_map.get(&cand.sym_a.to_ascii_uppercase()).map(Vec::as_slice).unwrap_or(&[]);
            let bb = bars_b_map.get(&cand.sym_b.to_ascii_uppercase()).map(Vec::as_slice).unwrap_or(&[]);
            if (cand.bid_a <= 0.0 || cand.ask_a <= 0.0) && !ba.is_empty() {
                if let Some(last) = ba.last().filter(|b| b.close.is_finite() && b.close > 0.0) {
                    cand.bid_a = last.close; cand.ask_a = last.close;
                }
            }
            if (cand.bid_b <= 0.0 || cand.ask_b <= 0.0) && !bb.is_empty() {
                if let Some(last) = bb.last().filter(|b| b.close.is_finite() && b.close > 0.0) {
                    cand.bid_b = last.close; cand.ask_b = last.close;
                }
            }
            let mid_a = (cand.bid_a + cand.ask_a) * 0.5;
            let mid_b = (cand.bid_b + cand.ask_b) * 0.5;
            let denom = mid_a.max(mid_b);
            if denom > 0.0 { cand.price_diff_pct = (mid_a - mid_b).abs() / denom; }
            cand.bar_similarity = compute_bar_similarity(ba, bb);
            let same_base = strip_common_suffix(&cand.sym_a).eq_ignore_ascii_case(&strip_common_suffix(&cand.sym_b));
            cand.confirmed = same_base
                || cand.bar_similarity.is_some_and(|sim| sim >= 0.85 && cand.price_diff_pct <= 0.005)
                || (cand.bar_similarity.is_none() && cand.price_diff_pct <= 0.002);
        }
        raw_cands.retain(|c| {
            let same_base = strip_common_suffix(&c.sym_a).eq_ignore_ascii_case(&strip_common_suffix(&c.sym_b));
            c.bid_a > 0.0 && c.bid_b > 0.0 && (same_base || c.bar_similarity.is_none_or(|sim| sim >= 0.60))
        });

        println!("Final candidates: {}", raw_cands.len());
        let mut zero_or_low = 0usize;
        for c in &raw_cands {
            let same_base = strip_common_suffix(&c.sym_a).eq_ignore_ascii_case(&strip_common_suffix(&c.sym_b));
            if same_base && c.bar_similarity.is_none_or(|s| s < 0.85) {
                zero_or_low += 1;
                println!("LOW/NONE SAME-BASE: {} vs {} | bid=({:.5},{:.5}) | diff={:.3}% | sim={:?}", c.sym_a, c.sym_b, c.bid_a, c.bid_b, c.price_diff_pct * 100.0, c.bar_similarity);
            }
        }
        for c in raw_cands.iter().take(15) {
            println!("  SAMPLE: {} vs {} | sim={:?} | diff={:.3}% | confirmed={}", c.sym_a, c.sym_b, c.bar_similarity, c.price_diff_pct * 100.0, c.confirmed);
        }
        println!("zero_or_low same-base count: {zero_or_low}");
        assert_eq!(zero_or_low, 0, "Expected all same-base pairs to have >= 85% similarity");
    }
}
