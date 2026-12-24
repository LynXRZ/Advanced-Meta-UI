use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::mt5_pipe::{
    connect_slot_with_fallback, normalize_lot, pipe_exists_in_namespace,
    resolve_symbol_for_account, round_to_digits, sha256, strip_common_suffix, AnyMt5Client,
    DirectMt5Client, PipeAccountInfo, PipeOrder, PipePosition, PipeTradeResult, PythonPipeClient,
    MAGIC_MULTI_TRADER, ORDER_TYPE_BUY_LIMIT, ORDER_TYPE_BUY_STOP, ORDER_TYPE_SELL_LIMIT,
    ORDER_TYPE_SELL_STOP, POS_TYPE_BUY, POS_TYPE_SELL,
};
use crate::protocol::{ActiveBridge, BarItem, BridgeMode};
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
    #[allow(dead_code)]
    pub terminal_id: String,
    pub exe_path: String,
    pub label: String,
    pub connected: bool,
    pub active_bridge: ActiveBridge,
    pub status: String,
    pub account: Option<PipeAccountInfo>,
    pub terminal_trade_allowed: bool,
    pub symbols: Vec<String>,
    pub positions: Vec<PipePosition>,
    pub orders: Vec<PipeOrder>,
}

#[derive(Debug, Clone)]
pub enum MultiCommand {
    RefreshNow,
    SetBridgeMode(BridgeMode),
    SetManualLinks(Vec<ManualTicketLink>),
    SetSyncConfig {
        primary_exe: String,
        enabled_exes: Vec<String>,
        sync_linked: bool,
        auto_copy_active: bool,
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
    SetPairMatches(Vec<SavedPairMatch>),
    ScanPairMatches {
        exe_a: String,
        exe_b: String,
    },
    RefreshPairMatchPrices {
        exe_a: String,
        exe_b: String,
        pairs: Vec<(String, String)>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPairMatch {
    pub exe_a: String,
    pub exe_b: String,
    pub sym_a: String,
    pub sym_b: String,
    #[serde(default)]
    pub similarity: f32,
}

#[derive(Debug, Clone)]
pub struct PairMatchCandidate {
    pub sym_a: String,
    pub bid_a: f64,
    pub ask_a: f64,
    pub sym_b: String,
    pub bid_b: f64,
    pub ask_b: f64,
    pub price_diff_pct: f64,
    pub bar_similarity: Option<f32>,
    pub confirmed: bool,
}

fn pair_matches_file_path() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = std::path::PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("pair_matches.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_pair_matches.json")
}

pub fn load_pair_matches() -> Vec<SavedPairMatch> {
    let path = pair_matches_file_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_pair_matches(matches: &[SavedPairMatch]) {
    if let Ok(json) = serde_json::to_string_pretty(matches) {
        crate::config::WorkspaceConfig::save_json_to_path(&json, &pair_matches_file_path());
    }
}

pub fn resolve_pair_match(
    saved: &[SavedPairMatch],
    src_exe: &str,
    dst_exe: &str,
    sym: &str,
    dst_available: &[String],
) -> Option<String> {
    let candidate = saved.iter().find_map(|m| {
        if m.exe_a.eq_ignore_ascii_case(src_exe)
            && m.exe_b.eq_ignore_ascii_case(dst_exe)
            && m.sym_a.eq_ignore_ascii_case(sym)
        {
            Some(m.sym_b.clone())
        } else if m.exe_b.eq_ignore_ascii_case(src_exe)
            && m.exe_a.eq_ignore_ascii_case(dst_exe)
            && m.sym_b.eq_ignore_ascii_case(sym)
        {
            Some(m.sym_a.clone())
        } else {
            None
        }
    })?;
    if dst_available.is_empty()
        || dst_available
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&candidate))
    {
        Some(candidate)
    } else {
        None
    }
}

pub fn compute_bar_similarity(bars_a: &[BarItem], bars_b: &[BarItem]) -> Option<f32> {
    let map_b: HashMap<i64, f64> = bars_b
        .iter()
        .filter(|b| b.close.is_finite() && b.close > 0.0)
        .map(|b| (b.time, b.close))
        .collect();
    let mut aligned: Vec<(f64, f64)> = bars_a
        .iter()
        .filter(|b| b.close.is_finite() && b.close > 0.0)
        .filter_map(|a| map_b.get(&a.time).map(|&cb| (a.close, cb)))
        .collect();
    if aligned.len() < 6 {
        let n = bars_a.len().min(bars_b.len());
        if n < 6 {
            return None;
        }
        aligned = bars_a[bars_a.len() - n..]
            .iter()
            .zip(&bars_b[bars_b.len() - n..])
            .filter(|(a, b)| a.close > 0.0 && b.close > 0.0)
            .map(|(a, b)| (a.close, b.close))
            .collect();
        if aligned.len() < 6 {
            return None;
        }
    }
    let mut ra = Vec::with_capacity(aligned.len() - 1);
    let mut rb = Vec::with_capacity(aligned.len() - 1);
    for w in aligned.windows(2) {
        ra.push((w[1].0 - w[0].0) / w[0].0);
        rb.push((w[1].1 - w[0].1) / w[0].1);
    }
    let n = ra.len() as f64;
    let mean_a = ra.iter().sum::<f64>() / n;
    let mean_b = rb.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut den_a = 0.0;
    let mut den_b = 0.0;
    for (&x, &y) in ra.iter().zip(&rb) {
        let dx = x - mean_a;
        let dy = y - mean_b;
        num += dx * dy;
        den_a += dx * dx;
        den_b += dy * dy;
    }
    let denom = (den_a * den_b).sqrt();
    if denom <= 1e-18 || !denom.is_finite() {
        return None;
    }
    let corr = (num / denom).clamp(0.0, 1.0);
    Some(corr as f32)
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
    /// Automatically confirmed & hashed ticket pairs (Market, Limit, Stop, or AMUI-tagged).
    ConfirmedLinks(Vec<ManualTicketLink>),
    PairMatchScanResult {
        exe_a: String,
        exe_b: String,
        candidates: Vec<PairMatchCandidate>,
        error: Option<String>,
    },
    PairMatchPricesUpdated {
        exe_a: String,
        exe_b: String,
        quotes: Vec<(String, String, f64, f64, f64, f64)>,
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

/// Manual Trade Match link: a primary ticket explicitly matched to a ticket on another account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualTicketLink {
    pub primary_exe: String,
    pub primary_ticket: i64,
    pub target_exe: String,
    pub target_ticket: i64,
    pub target_symbol: String,
    #[serde(default)]
    pub match_hash: String,
}

/// Deterministic 12-hex-char SHA-256 hash of a matched `(primary_exe, primary_ticket, target_exe, target_ticket)` pair.
pub fn ticket_match_hash(
    primary_exe: &str,
    primary_ticket: i64,
    target_exe: &str,
    target_ticket: i64,
) -> String {
    let mut data = Vec::with_capacity(primary_exe.len() + target_exe.len() + 20);
    data.extend_from_slice(primary_exe.to_ascii_lowercase().as_bytes());
    data.push(b':');
    data.extend_from_slice(&primary_ticket.to_le_bytes());
    data.extend_from_slice(b"->");
    data.extend_from_slice(target_exe.to_ascii_lowercase().as_bytes());
    data.push(b':');
    data.extend_from_slice(&target_ticket.to_le_bytes());
    let digest = sha256(&data);
    let mut hex = String::with_capacity(12);
    for b in &digest[..6] {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

impl ManualTicketLink {
    pub fn new(
        primary_exe: String,
        primary_ticket: i64,
        target_exe: String,
        target_ticket: i64,
        target_symbol: String,
    ) -> Self {
        let match_hash = ticket_match_hash(&primary_exe, primary_ticket, &target_exe, target_ticket);
        Self {
            primary_exe,
            primary_ticket,
            target_exe,
            target_ticket,
            target_symbol,
            match_hash,
        }
    }

    pub fn ensure_hash(&mut self) {
        if self.match_hash.is_empty() {
            self.match_hash = ticket_match_hash(
                &self.primary_exe,
                self.primary_ticket,
                &self.target_exe,
                self.target_ticket,
            );
        }
    }
}

/// Manual links as `comment_links` batches (`MANUAL:<n>`), so the strict pairing treats them like broadcast links.
fn manual_to_comment_links(links: &[ManualTicketLink]) -> HashMap<String, Vec<LinkedEntry>> {
    let e = |exe: &str, ticket, symbol: &str| LinkedEntry {
        exe_path: exe.to_string(),
        ticket,
        symbol: symbol.to_string(),
    };
    links
        .iter()
        .enumerate()
        .map(|(i, l)| {
            (
                format!("MANUAL:{i}"),
                vec![e(&l.primary_exe, l.primary_ticket, ""), e(&l.target_exe, l.target_ticket, &l.target_symbol)],
            )
        })
        .collect()
}

fn is_ct_position_match(m: &PipePosition, s_comment: &str) -> bool {
    let rest = if let Some(r) = s_comment.strip_prefix("CTO:") {
        r
    } else if let Some(r) = s_comment.strip_prefix("CT:") {
        r
    } else {
        return false;
    };
    let Ok(id) = rest.trim().parse::<i64>() else {
        return false;
    };
    id > 0 && (id == m.ticket || (m.pos_id > 0 && id == m.pos_id))
}

fn is_ct_order_match(m: &PipeOrder, s_comment: &str) -> bool {
    let rest = if let Some(r) = s_comment.strip_prefix("CTO:") {
        r
    } else if let Some(r) = s_comment.strip_prefix("CT:") {
        r
    } else {
        return false;
    };
    let Ok(id) = rest.trim().parse::<i64>() else {
        return false;
    };
    id > 0 && id == m.ticket
}

/// Positions of `slave` matched to `primary` (index pairs). `true` = matched by `AMUI:`/`CT:`/`CTO:` tag, `false` = manual/confirmed ticket link.
pub fn match_positions(
    primary_exe: &str,
    primary: &[PipePosition],
    slave_exe: &str,
    slave: &[PipePosition],
    links: &[ManualTicketLink],
) -> Vec<(usize, usize, bool)> {
    pair_positions_for_slave(primary_exe, primary, slave_exe, slave, &manual_to_comment_links(links))
        .into_iter()
        .map(|(mi, si)| {
            let by_tag = (primary[mi].comment.starts_with("AMUI:")
                && primary[mi].comment == slave[si].comment)
                || is_ct_position_match(&primary[mi], &slave[si].comment);
            (mi, si, by_tag)
        })
        .collect()
}

/// Pending orders of `slave` matched to `primary` (index pairs). `true` = matched by `AMUI:`/`CT:`/`CTO:` tag, `false` = manual/confirmed ticket link.
pub fn match_orders(
    primary_exe: &str,
    primary: &[PipeOrder],
    slave_exe: &str,
    slave: &[PipeOrder],
    links: &[ManualTicketLink],
) -> Vec<(usize, usize, bool)> {
    pair_orders_for_slave(primary_exe, primary, slave_exe, slave, &manual_to_comment_links(links))
        .into_iter()
        .map(|(mi, si)| {
            let by_tag = (primary[mi].comment.starts_with("AMUI:")
                && primary[mi].comment == slave[si].comment)
                || is_ct_order_match(&primary[mi], &slave[si].comment);
            (mi, si, by_tag)
        })
        .collect()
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

    let (conn_tx, conn_rx) = mpsc::channel::<AsyncConnMsg>();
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
                    comment_links.retain(|k, _| !k.starts_with("MANUAL:"));
                    comment_links.extend(manual_to_comment_links(&links));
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
                    let mut active_targets: Vec<(usize, AnyMt5Client, String, Vec<String>, f64, String)> = Vec::new();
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
                                p.info.exe_path.clone(),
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
                            for (idx, mut client, target_exe, syms, acct_eq, lbl) in active_targets {
                                let sym_req = symbol.clone();
                                let side_req = side.clone();
                                let kind_req = order_kind.clone();
                                let cmt = comment.clone();
                                let p_exe = primary_exe_for_match.clone();
                                let pm = matches_snapshot.clone();
                                handles.push(s.spawn(move || {
                                    let resolved_sym = resolve_pair_match(
                                        &pm,
                                        &p_exe,
                                        &target_exe,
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
                            ok: res.ok && res.error.is_empty(),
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
                MultiCommand::SetPairMatches(matches) => {
                    saved_pair_matches = matches;
                }
                MultiCommand::ScanPairMatches { exe_a, exe_b } => {
                    let idx_a = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_a));
                    let idx_b = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_b));
                    let (Some(ia), Some(ib)) = (idx_a, idx_b) else {
                        let _ = event_tx.send(MultiEvent::PairMatchScanResult {
                            exe_a,
                            exe_b,
                            candidates: Vec::new(),
                            error: Some("Selected accounts not found.".into()),
                        });
                        continue;
                    };
                    if ia == ib {
                        let _ = event_tx.send(MultiEvent::PairMatchScanResult {
                            exe_a,
                            exe_b,
                            candidates: Vec::new(),
                            error: Some("Please select two different accounts.".into()),
                        });
                        continue;
                    }
                    if pipes[ia].client.is_none() || pipes[ib].client.is_none() {
                        let _ = event_tx.send(MultiEvent::PairMatchScanResult {
                            exe_a,
                            exe_b,
                            candidates: Vec::new(),
                            error: Some("Both accounts must be connected to scan.".into()),
                        });
                        continue;
                    }
                    let mut client_a = pipes[ia].client.take().unwrap();
                    let mut client_b = pipes[ib].client.take().unwrap();

                    let syms_a_cached = pipes[ia].state.symbols.clone();
                    let syms_b_cached = pipes[ib].state.symbols.clone();
                    let saved_snapshot = saved_pair_matches.clone();

                    let (client_a_back, client_b_back, scan_res) = thread::scope(|s| {
                        let ha = s.spawn(move || {
                            let syms = if syms_a_cached.is_empty() {
                                client_a.list_symbols().unwrap_or_default()
                            } else {
                                syms_a_cached
                            };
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
                            let syms = if syms_b_cached.is_empty() {
                                client_b.list_symbols().unwrap_or_default()
                            } else {
                                syms_b_cached
                            };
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
                        let (mut ca_done, _sa, qa) = ha.join().unwrap();
                        let (mut cb_done, _sb, qb) = hb.join().unwrap();

                        let mut raw_cands: Vec<PairMatchCandidate> = Vec::new();
                        for (sym_a, bid_a, ask_a) in &qa {
                            let mid_a = (bid_a + ask_a) * 0.5;
                            let mut best_for_a: Vec<PairMatchCandidate> = Vec::new();
                            for (sym_b, bid_b, ask_b) in &qb {
                                let mid_b = (bid_b + ask_b) * 0.5;
                                let denom = mid_a.max(mid_b);
                                if denom <= 0.0 {
                                    continue;
                                }
                                let diff_pct = (mid_a - mid_b).abs() / denom;
                                if diff_pct <= 0.015 {
                                    let already_saved = saved_snapshot.iter().any(|m| {
                                        (m.exe_a.eq_ignore_ascii_case(&exe_a)
                                            && m.exe_b.eq_ignore_ascii_case(&exe_b)
                                            && m.sym_a.eq_ignore_ascii_case(sym_a)
                                            && m.sym_b.eq_ignore_ascii_case(sym_b))
                                            || (m.exe_b.eq_ignore_ascii_case(&exe_a)
                                                && m.exe_a.eq_ignore_ascii_case(&exe_b)
                                                && m.sym_b.eq_ignore_ascii_case(sym_a)
                                                && m.sym_a.eq_ignore_ascii_case(sym_b))
                                    });
                                    best_for_a.push(PairMatchCandidate {
                                        sym_a: sym_a.clone(),
                                        bid_a: *bid_a,
                                        ask_a: *ask_a,
                                        sym_b: sym_b.clone(),
                                        bid_b: *bid_b,
                                        ask_b: *ask_b,
                                        price_diff_pct: diff_pct,
                                        bar_similarity: None,
                                        confirmed: already_saved,
                                    });
                                }
                            }
                            best_for_a.sort_by(|x, y| {
                                let x_same = x.sym_a.eq_ignore_ascii_case(&x.sym_b);
                                let y_same = y.sym_a.eq_ignore_ascii_case(&y.sym_b);
                                y_same
                                    .cmp(&x_same)
                                    .then_with(|| x.price_diff_pct.total_cmp(&y.price_diff_pct))
                            });
                            raw_cands.extend(best_for_a.into_iter().take(2));
                        }

                        const PERIOD_H1: u32 = 16385;
                        for cand in raw_cands.iter_mut().take(80) {
                            let ba = ca_done.copy_rates_from_pos(&cand.sym_a, PERIOD_H1, 0, 24).unwrap_or_default();
                            let bb = cb_done.copy_rates_from_pos(&cand.sym_b, PERIOD_H1, 0, 24).unwrap_or_default();
                            cand.bar_similarity = compute_bar_similarity(&ba, &bb);
                            if !cand.confirmed {
                                let same_base = strip_common_suffix(&cand.sym_a)
                                    .eq_ignore_ascii_case(&strip_common_suffix(&cand.sym_b));
                                cand.confirmed = same_base
                                    || cand.bar_similarity.is_some_and(|sim| sim >= 0.85 && cand.price_diff_pct <= 0.005)
                                    || (cand.bar_similarity.is_none() && cand.price_diff_pct <= 0.002);
                            }
                        }

                        raw_cands.retain(|c| {
                            let same_base = strip_common_suffix(&c.sym_a)
                                .eq_ignore_ascii_case(&strip_common_suffix(&c.sym_b));
                            same_base || c.bar_similarity.is_none_or(|sim| sim >= 0.60)
                        });
                        raw_cands.sort_by(|x, y| {
                            y.confirmed
                                .cmp(&x.confirmed)
                                .then_with(|| {
                                    let sx = x.bar_similarity.unwrap_or(0.5);
                                    let sy = y.bar_similarity.unwrap_or(0.5);
                                    sy.total_cmp(&sx)
                                })
                                .then_with(|| x.price_diff_pct.total_cmp(&y.price_diff_pct))
                        });
                        (ca_done, cb_done, raw_cands)
                    });

                    pipes[ia].client = Some(client_a_back);
                    pipes[ib].client = Some(client_b_back);
                    let _ = event_tx.send(MultiEvent::PairMatchScanResult {
                        exe_a,
                        exe_b,
                        candidates: scan_res,
                        error: None,
                    });
                    ctx.request_repaint();
                }
                MultiCommand::RefreshPairMatchPrices { exe_a, exe_b, pairs } => {
                    let idx_a = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_a));
                    let idx_b = pipes
                        .iter()
                        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_b));
                    if let (Some(ia), Some(ib)) = (idx_a, idx_b) {
                        if ia != ib {
                            if pipes[ia].client.is_some() && pipes[ib].client.is_some() {
                                let mut client_a = pipes[ia].client.take().unwrap();
                                let mut client_b = pipes[ib].client.take().unwrap();
                                let (ca_back, cb_back, quotes) = thread::scope(|s| {
                                    let pairs_a: Vec<String> = pairs.iter().map(|(a, _)| a.clone()).collect();
                                    let pairs_b: Vec<String> = pairs.iter().map(|(_, b)| b.clone()).collect();
                                    let ha = s.spawn(move || {
                                        let mut out = HashMap::new();
                                        for sym in pairs_a {
                                            if let Ok(si) = client_a.symbol_info(&sym) {
                                                out.insert(sym, (si.bid, si.ask));
                                            }
                                        }
                                        (client_a, out)
                                    });
                                    let hb = s.spawn(move || {
                                        let mut out = HashMap::new();
                                        for sym in pairs_b {
                                            if let Ok(si) = client_b.symbol_info(&sym) {
                                                out.insert(sym, (si.bid, si.ask));
                                            }
                                        }
                                        (client_b, out)
                                    });
                                    let (ca_done, map_a) = ha.join().unwrap();
                                    let (cb_done, map_b) = hb.join().unwrap();
                                    let mut q = Vec::new();
                                    for (sa, sb) in &pairs {
                                        if let (Some(&(ba, aa)), Some(&(bb, ab))) =
                                            (map_a.get(sa), map_b.get(sb))
                                        {
                                            q.push((sa.clone(), sb.clone(), ba, aa, bb, ab));
                                        }
                                    }
                                    (ca_done, cb_done, q)
                                });
                                pipes[ia].client = Some(ca_back);
                                pipes[ib].client = Some(cb_back);
                                if !quotes.is_empty() {
                                    let _ = event_tx.send(MultiEvent::PairMatchPricesUpdated {
                                        exe_a,
                                        exe_b,
                                        quotes,
                                    });
                                }
                            }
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
                        Ok((acct, term_trade_allowed, positions, orders)) => {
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
                            p.state.active_bridge = ActiveBridge::None;
                            p.state.status = err;
                            p.state.account = None;
                            p.state.terminal_trade_allowed = false;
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
    auto_copy_active: bool,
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

#[derive(Debug, Clone)]
struct TrackedLinkedPosition {
    primary_exe_lower: String,
    primary_ticket: i64,
    primary_pos_id: i64,
    fail_count: u8,
    last_attempt: Instant,
}

#[derive(Debug, Clone)]
struct TrackedLinkedOrder {
    primary_exe_lower: String,
    primary_ticket: i64,
    primary_comment: String,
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
        let pairs = pair_positions_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_positions,
            &slave_exe,
            &slave_positions,
            comment_links,
            !sync_cfg.auto_copy_active,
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

fn sync_linked_positions_close(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    tracked: &mut HashMap<(String, i64), TrackedLinkedPosition>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_exe_lower = sync_cfg.primary_exe.to_lowercase();
    let primary_positions = primary_pipe.state.positions.clone();

    let mut live_slave_keys: HashSet<(String, i64)> = HashSet::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    let mut connected_slave_exes: HashSet<String> = HashSet::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        connected_slave_exes.insert(exe_l.clone());
        for sp in &pipes[slave_idx].state.positions {
            live_slave_keys.insert((exe_l.clone(), sp.ticket));
        }
    }
    // Preserve tracked entries for temporarily disconnected slaves so a primary close
    // while a slave is offline still closes the slave position once it reconnects.
    tracked.retain(|k, v| {
        v.primary_exe_lower == primary_exe_lower
            && (!connected_slave_exes.contains(&k.0) || live_slave_keys.contains(k))
    });

    // Record currently paired positions so an external close on primary (e.g. mobile MT5)
    // is detected on the next poll and mirrored to the linked slave position(s).
    for &slave_idx in &enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_exe_l = slave_exe.to_lowercase();
        let slave_positions = &pipes[slave_idx].state.positions;
        for (mi, si) in pair_positions_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_positions,
            &slave_exe,
            slave_positions,
            comment_links,
            !sync_cfg.auto_copy_active,
        ) {
            let mpos = &primary_positions[mi];
            let spos = &slave_positions[si];
            tracked
                .entry((slave_exe_l.clone(), spos.ticket))
                .and_modify(|e| {
                    e.primary_ticket = mpos.ticket;
                    e.primary_pos_id = mpos.pos_id;
                })
                .or_insert_with(|| TrackedLinkedPosition {
                    primary_exe_lower: primary_exe_lower.clone(),
                    primary_ticket: mpos.ticket,
                    primary_pos_id: mpos.pos_id,
                    fail_count: 0,
                    last_attempt: Instant::now() - Duration::from_secs(10),
                });
        }
    }

    struct PendingClose {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        pos_type: i32,
        volume: f64,
        primary_ticket: i64,
    }

    let mut pending: Vec<PendingClose> = Vec::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        for sp in &pipes[slave_idx].state.positions {
            let key = (exe_l.clone(), sp.ticket);
            let Some(t) = tracked.get(&key) else {
                continue;
            };
            let still_open_on_primary = primary_positions.iter().any(|p| {
                p.ticket == t.primary_ticket || (t.primary_pos_id > 0 && p.pos_id == t.primary_pos_id)
            });
            if still_open_on_primary {
                continue;
            }
            if t.fail_count >= 3 || (t.fail_count > 0 && t.last_attempt.elapsed() < Duration::from_secs(2)) {
                continue;
            }
            pending.push(PendingClose {
                slave_idx,
                exe_lower: exe_l.clone(),
                ticket: sp.ticket,
                symbol: sp.symbol.clone(),
                pos_type: sp.pos_type,
                volume: sp.volume,
                primary_ticket: t.primary_ticket,
            });
        }
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingClose, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(client) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, client, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingClose, AnyMt5Client, String, PipeTradeResult)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(work.len());
        for (item, mut client, lbl) in work {
            handles.push(s.spawn(move || {
                let res = client.close_position(
                    item.ticket,
                    &item.symbol,
                    item.pos_type,
                    item.volume,
                    30,
                    MAGIC_MULTI_TRADER,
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
            pipes[idx].state.positions.retain(|p| p.ticket != item.ticket);
            tracked.remove(&key);
        } else if let Some(t) = tracked.get_mut(&key) {
            t.fail_count = t.fail_count.saturating_add(1);
            t.last_attempt = Instant::now();
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg(
                &format!("Sync Close #{}", item.primary_ticket),
                &item.symbol,
                None,
                &res,
            ),
        });
    }

    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto Sync Close".to_string(),
            results: logs,
        });
    }
    any_ok
}

fn order_was_filled_on_primary(
    primary_ticket: i64,
    primary_comment: &str,
    primary_positions: &[PipePosition],
) -> bool {
    primary_positions.iter().any(|p| {
        p.ticket == primary_ticket
            || p.pos_id == primary_ticket
            || (!primary_comment.is_empty() && p.comment == primary_comment)
    })
}

fn sync_linked_orders_cancel(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    tracked: &mut HashMap<(String, i64), TrackedLinkedOrder>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_exe_lower = sync_cfg.primary_exe.to_lowercase();
    let primary_orders = primary_pipe.state.orders.clone();
    let primary_positions = primary_pipe.state.positions.clone();

    let mut live_slave_keys: HashSet<(String, i64)> = HashSet::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    let mut connected_slave_exes: HashSet<String> = HashSet::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        connected_slave_exes.insert(exe_l.clone());
        for so in &pipes[slave_idx].state.orders {
            live_slave_keys.insert((exe_l.clone(), so.ticket));
        }
    }
    tracked.retain(|k, v| {
        v.primary_exe_lower == primary_exe_lower
            && (!connected_slave_exes.contains(&k.0) || live_slave_keys.contains(k))
    });

    for &slave_idx in &enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_exe_l = slave_exe.to_lowercase();
        let slave_orders = &pipes[slave_idx].state.orders;
        for (mi, si) in pair_orders_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_orders,
            &slave_exe,
            slave_orders,
            comment_links,
            !sync_cfg.auto_copy_active,
        ) {
            let mord = &primary_orders[mi];
            let sord = &slave_orders[si];
            tracked
                .entry((slave_exe_l.clone(), sord.ticket))
                .and_modify(|e| {
                    e.primary_ticket = mord.ticket;
                    e.primary_comment = mord.comment.clone();
                })
                .or_insert_with(|| TrackedLinkedOrder {
                    primary_exe_lower: primary_exe_lower.clone(),
                    primary_ticket: mord.ticket,
                    primary_comment: mord.comment.clone(),
                    fail_count: 0,
                    last_attempt: Instant::now() - Duration::from_secs(10),
                });
        }
    }

    struct PendingOrderCancel {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        primary_ticket: i64,
    }

    let mut pending: Vec<PendingOrderCancel> = Vec::new();
    let mut filled_keys: Vec<(String, i64)> = Vec::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        for so in &pipes[slave_idx].state.orders {
            let key = (exe_l.clone(), so.ticket);
            let Some(t) = tracked.get(&key) else {
                continue;
            };
            if primary_orders.iter().any(|o| o.ticket == t.primary_ticket) {
                continue;
            }
            if order_was_filled_on_primary(t.primary_ticket, &t.primary_comment, &primary_positions)
            {
                filled_keys.push(key);
                continue;
            }
            if t.fail_count >= 3
                || (t.fail_count > 0 && t.last_attempt.elapsed() < Duration::from_secs(2))
            {
                continue;
            }
            pending.push(PendingOrderCancel {
                slave_idx,
                exe_lower: exe_l.clone(),
                ticket: so.ticket,
                symbol: so.symbol.clone(),
                primary_ticket: t.primary_ticket,
            });
        }
    }
    for k in filled_keys {
        tracked.remove(&k);
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingOrderCancel, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(client) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, client, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingOrderCancel, AnyMt5Client, String, PipeTradeResult)> =
        thread::scope(|s| {
            let mut handles = Vec::with_capacity(work.len());
            for (item, mut client, lbl) in work {
                handles.push(s.spawn(move || {
                    let res = client.cancel_pending(item.ticket);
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
            pipes[idx].state.orders.retain(|o| o.ticket != item.ticket);
            tracked.remove(&key);
        } else if let Some(t) = tracked.get_mut(&key) {
            t.fail_count = t.fail_count.saturating_add(1);
            t.last_attempt = Instant::now();
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg(
                &format!("Cancel Order #{} (primary #{})", item.ticket, item.primary_ticket),
                &item.symbol,
                None,
                &res,
            ),
        });
    }
    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto Sync Cancel Order".to_string(),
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
        let pairs = pair_orders_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_orders,
            &slave_exe,
            &slave_orders,
            comment_links,
            !sync_cfg.auto_copy_active,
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
/// 2) `comment_links` ticket match (broadcast batches and manual Trade Match links).
/// Anything else is a non-matching ticket: never fuzzy-paired, so SL/TP is never synced to it.
fn pair_positions_for_slave(
    primary_exe: &str,
    primary_positions: &[PipePosition],
    slave_exe: &str,
    slave_positions: &[PipePosition],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
) -> Vec<(usize, usize)> {
    pair_positions_for_slave_filtered(
        primary_exe,
        primary_positions,
        slave_exe,
        slave_positions,
        comment_links,
        true,
    )
}

fn pair_positions_for_slave_filtered(
    primary_exe: &str,
    primary_positions: &[PipePosition],
    slave_exe: &str,
    slave_positions: &[PipePosition],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    include_ct_tags: bool,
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

    // Pass 1b: Copy Trader CT:<master_ticket> / CTO:<master_ticket> comment tag match
    if include_ct_tags {
        for (mi, m) in primary_positions.iter().enumerate() {
            if used_m[mi] {
                continue;
            }
            if let Some((si, _)) = slave_positions
                .iter()
                .enumerate()
                .find(|(si, s)| !used_s[*si] && is_ct_position_match(m, &s.comment))
            {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
            }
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

    pairs
}

fn pair_orders_for_slave(
    primary_exe: &str,
    primary_orders: &[PipeOrder],
    slave_exe: &str,
    slave_orders: &[PipeOrder],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
) -> Vec<(usize, usize)> {
    pair_orders_for_slave_filtered(
        primary_exe,
        primary_orders,
        slave_exe,
        slave_orders,
        comment_links,
        true,
    )
}

fn pair_orders_for_slave_filtered(
    primary_exe: &str,
    primary_orders: &[PipeOrder],
    slave_exe: &str,
    slave_orders: &[PipeOrder],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    include_ct_tags: bool,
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

    // Pass 1b: Copy Trader CTO:<master_ticket> / CT:<master_ticket> comment tag match
    if include_ct_tags {
        for (mi, m) in primary_orders.iter().enumerate() {
            if used_m[mi] {
                continue;
            }
            if let Some((si, _)) = slave_orders
                .iter()
                .enumerate()
                .find(|(si, s)| !used_s[*si] && is_ct_order_match(m, &s.comment))
            {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
            }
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

    pairs
}

/// Confirms newly placed orders (Market, Limit, or Stop) from a `PlaceOrderAll` batch,
/// pairs the Primary ticket with every Secondary ticket, and computes each pair's SHA-256 `match_hash`.
fn confirm_order_batch(
    primary_exe: &str,
    created_links: &[LinkedEntry],
    emitted_hashes: &mut HashSet<String>,
) -> Vec<ManualTicketLink> {
    if primary_exe.is_empty() {
        return Vec::new();
    }
    let Some(primary_entry) = created_links
        .iter()
        .find(|e| e.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in created_links {
        if entry.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        let link = ManualTicketLink::new(
            primary_exe.to_string(),
            primary_entry.ticket,
            entry.exe_path.clone(),
            entry.ticket,
            entry.symbol.clone(),
        );
        if emitted_hashes.insert(link.match_hash.clone()) {
            out.push(link);
        }
    }
    out
}

/// Scans live positions and pending orders on Primary vs Secondary accounts and automatically
/// confirms & hashes any `AMUI:`-tagged or `comment_links`-paired trades not yet emitted.
fn discover_auto_matches(
    pipes: &[ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    emitted_hashes: &mut HashSet<String>,
) -> Vec<ManualTicketLink> {
    if primary_exe.is_empty() {
        return Vec::new();
    }
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in pipes {
        if !p.state.connected || p.info.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        for (mi, si) in pair_positions_for_slave(
            primary_exe,
            &primary_pipe.state.positions,
            &p.info.exe_path,
            &p.state.positions,
            comment_links,
        ) {
            let mp = &primary_pipe.state.positions[mi];
            let sp = &p.state.positions[si];
            let link = ManualTicketLink::new(
                primary_exe.to_string(),
                mp.ticket,
                p.info.exe_path.clone(),
                sp.ticket,
                sp.symbol.clone(),
            );
            if emitted_hashes.insert(link.match_hash.clone()) {
                out.push(link);
            }
        }
        for (mi, si) in pair_orders_for_slave(
            primary_exe,
            &primary_pipe.state.orders,
            &p.info.exe_path,
            &p.state.orders,
            comment_links,
        ) {
            let mo = &primary_pipe.state.orders[mi];
            let so = &p.state.orders[si];
            let link = ManualTicketLink::new(
                primary_exe.to_string(),
                mo.ticket,
                p.info.exe_path.clone(),
                so.ticket,
                so.symbol.clone(),
            );
            if emitted_hashes.insert(link.match_hash.clone()) {
                out.push(link);
            }
        }
    }
    out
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
                terminal_trade_allowed: true,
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
    }
}
