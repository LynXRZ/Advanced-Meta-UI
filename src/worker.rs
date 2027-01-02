use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::indicators::bar_bucket_time;
use crate::mt5_pipe::{
    pipe_exists_in_namespace, resolve_symbol_for_account, round_to_digits,
    timeframe_to_mt5_code, DirectMt5Client, MAGIC_MULTI_TRADER, ORDER_TYPE_BUY_LIMIT,
    ORDER_TYPE_BUY_STOP, ORDER_TYPE_SELL_LIMIT, ORDER_TYPE_SELL_STOP, POS_TYPE_BUY, POS_TYPE_SELL,
};
use crate::protocol::{
    AccountPayload, ActiveBridge, BarItem, BridgeMode, DriverCommand, DriverEvent, HelloPayload,
    OrderItem, PositionItem, TerminalLogLine, Timeframe, daily_ref,
};

#[derive(Debug, Clone, Default)]
pub struct Mt5TerminalInfo {
    pub terminal_id: String,
    pub exe_path: String,
    pub label: String,
}

pub fn decode_origin_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let utf16: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&utf16).trim().to_string();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let utf16: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&utf16).trim().to_string();
    }
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(stripped).trim().to_string()
}

pub fn discover_mt5_terminals() -> Vec<Mt5TerminalInfo> {
    let mut found = Vec::new();
    let mut seen_exes: HashSet<String> = HashSet::new();

    if let Some(appdata) = std::env::var_os("APPDATA") {
        let root = PathBuf::from(appdata).join("MetaQuotes").join("Terminal");
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let term_dir = entry.path();
                if !term_dir.is_dir() {
                    continue;
                }
                let origin_file = term_dir.join("origin.txt");
                let Ok(bytes) = fs::read(&origin_file) else {
                    continue;
                };
                let origin = decode_origin_bytes(&bytes);
                if origin.is_empty() {
                    continue;
                }
                let exe = PathBuf::from(&origin).join("terminal64.exe");
                if exe.is_file() {
                    let exe_str = exe.display().to_string();
                    let key = exe_str.to_lowercase();
                    if seen_exes.insert(key) {
                        let label = PathBuf::from(&origin)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| origin.clone());
                        found.push(Mt5TerminalInfo {
                            terminal_id: entry.file_name().to_string_lossy().to_string(),
                            exe_path: exe_str,
                            label,
                        });
                    }
                }
            }
        }
    }

    if let Some(custom_root) = appdata_terminals_root() {
        if let Ok(entries) = fs::read_dir(&custom_root) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.is_dir() {
                    continue;
                }
                let exe = dir.join("terminal64.exe");
                if exe.is_file() {
                    let exe_str = exe.display().to_string();
                    let key = exe_str.to_lowercase();
                    if seen_exes.insert(key) {
                        let label = entry.file_name().to_string_lossy().to_string();
                        found.push(Mt5TerminalInfo {
                            terminal_id: format!("appdata:{label}"),
                            exe_path: exe_str,
                            label,
                        });
                    }
                }
            }
        }
    }

    found
}

/// Root folder in `%APPDATA%` where user-created multi-account MT5 copies live.
pub fn appdata_terminals_root() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|appdata| PathBuf::from(appdata).join("AdvancedMetaUI").join("Terminals"))
}

/// Picks the default MetaTrader 5 installation directory containing `terminal64.exe`.
pub fn default_mt5_source_dir(terminals: &[Mt5TerminalInfo], selected: &str) -> Option<PathBuf> {
    let custom_root = appdata_terminals_root().map(|p| p.to_string_lossy().to_lowercase());
    let is_custom = |dir: &Path| {
        custom_root
            .as_ref()
            .is_some_and(|r| dir.to_string_lossy().to_lowercase().starts_with(r))
    };
    for env_var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = std::env::var_os(env_var) {
            let candidate = PathBuf::from(base).join("MetaTrader 5");
            if candidate.join("terminal64.exe").is_file() {
                return Some(candidate);
            }
        }
    }
    if !selected.trim().is_empty() {
        if let Some(parent) = Path::new(selected.trim()).parent() {
            if parent.join("terminal64.exe").is_file() && !is_custom(parent) {
                return Some(parent.to_path_buf());
            }
        }
    }
    if let Some(t) = terminals.iter().find(|t| {
        Path::new(&t.exe_path)
            .parent()
            .is_some_and(|p| p.join("terminal64.exe").is_file() && !is_custom(p))
    }) {
        return Path::new(&t.exe_path).parent().map(Path::to_path_buf);
    }
    terminals
        .iter()
        .find_map(|t| Path::new(&t.exe_path).parent().filter(|p| p.join("terminal64.exe").is_file()).map(Path::to_path_buf))
}

/// Copies `terminal64.exe`, `MetaEditor64.exe`, and `metatester64.exe` from `source_dir`
/// into `dest_root/<folder_name>`.
pub fn create_mt5_account_copy_in(
    source_dir: &Path,
    dest_root: &Path,
    folder_name: &str,
) -> Result<Mt5TerminalInfo, String> {
    let clean: String = folder_name
        .trim()
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control())
        .collect();
    let clean = clean.trim().trim_end_matches('.').to_string();
    if clean.is_empty() {
        return Err("Enter a valid account folder name.".to_string());
    }
    let src_term = source_dir.join("terminal64.exe");
    if !src_term.is_file() {
        return Err(format!("terminal64.exe not found in {}", source_dir.display()));
    }
    let dest_dir = dest_root.join(&clean);
    let dest_term = dest_dir.join("terminal64.exe");
    if dest_term.exists() {
        return Err(format!("Account folder already exists: {}", dest_dir.display()));
    }
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dest_dir.display()))?;
    fs::copy(&src_term, &dest_term)
        .map_err(|e| format!("Failed to copy terminal64.exe: {e}"))?;
    for extra in ["MetaEditor64.exe", "metatester64.exe"] {
        let src_extra = source_dir.join(extra);
        if src_extra.is_file() {
            fs::copy(&src_extra, dest_dir.join(extra))
                .map_err(|e| format!("Failed to copy {extra}: {e}"))?;
        }
    }
    Ok(Mt5TerminalInfo {
        terminal_id: format!("appdata:{clean}"),
        exe_path: dest_term.display().to_string(),
        label: clean,
    })
}

/// Creates a new multi-account MT5 copy inside `%APPDATA%\AdvancedMetaUI\Terminals\<folder_name>`.
pub fn create_mt5_account_copy(
    source_dir: &Path,
    folder_name: &str,
) -> Result<Mt5TerminalInfo, String> {
    let root = appdata_terminals_root()
        .ok_or_else(|| "APPDATA environment variable is not set.".to_string())?;
    create_mt5_account_copy_in(source_dir, &root, folder_name)
}

pub(crate) struct BgRingingAlarm {
    pub alert_id: u64,
    pub sound: crate::sound::AlarmSoundKind,
    pub repeat_mode: crate::toolbox::AlarmRepeatMode,
    pub remaining_plays: Option<u32>,
    pub next_play_at: Instant,
}

#[derive(Debug, Clone)]
pub(crate) struct BgFiredAlarm {
    pub alert_id: u64,
    pub symbol: String,
    pub condition: crate::toolbox::AlertCondition,
    pub value: f64,
    pub note: String,
    pub priority: u8,
    pub sound: crate::sound::AlarmSoundKind,
    pub repeat_mode: crate::toolbox::AlarmRepeatMode,
    pub repeat_times: u32,
    pub focus_chart: bool,
    pub bid: f64,
    pub ask: f64,
    pub triggered_at: String,
}

#[derive(Default)]
pub(crate) struct BackgroundAlarmState {
    pub alerts: Vec<crate::toolbox::PriceAlert>,
    pub alarm_sound: bool,
    pub ringing: Vec<BgRingingAlarm>,
    pub fired_events: Vec<BgFiredAlarm>,
    pub last_positions: Vec<crate::protocol::PositionItem>,
    pub positions_initialized: bool,
    pub last_ticks: HashMap<String, (f64, f64)>,
    pub notified_closed_tickets: HashSet<u64>,
}

pub(crate) fn detect_tp_sl_hit(
    pos: &crate::protocol::PositionItem,
    live_bid_ask: Option<(f64, f64)>,
) -> Option<crate::sound::TradeHitSoundKind> {
    let is_buy = pos.side.eq_ignore_ascii_case("BUY");
    let close_px = live_bid_ask
        .map(|(b, a)| if is_buy { b } else { a })
        .filter(|p| *p > 0.0 && p.is_finite())
        .unwrap_or(pos.current_price);
    if close_px <= 0.0 || !close_px.is_finite() {
        return None;
    }
    let tick_tol = if pos.tick_size > 0.0 && pos.tick_size.is_finite() {
        pos.tick_size * 25.0
    } else {
        (pos.open_price * 0.0005).max(1e-5)
    };
    let tp_tol = tick_tol
        .max((pos.open_price - pos.tp).abs() * 0.05)
        .min((pos.open_price * 0.002).max(tick_tol));
    let sl_tol = tick_tol
        .max((pos.open_price - pos.sl).abs() * 0.05)
        .min((pos.open_price * 0.002).max(tick_tol));
    if is_buy {
        if pos.tp > 0.0 && close_px >= pos.tp - tp_tol {
            Some(crate::sound::TradeHitSoundKind::TakeProfit)
        } else if pos.sl > 0.0 && close_px <= pos.sl + sl_tol {
            Some(crate::sound::TradeHitSoundKind::StopLoss)
        } else {
            None
        }
    } else if pos.tp > 0.0 && close_px <= pos.tp + tp_tol {
        Some(crate::sound::TradeHitSoundKind::TakeProfit)
    } else if pos.sl > 0.0 && close_px >= pos.sl - sl_tol {
        Some(crate::sound::TradeHitSoundKind::StopLoss)
    } else {
        None
    }
}

fn evaluate_bg_tp_sl_hits(
    bg: &Arc<Mutex<BackgroundAlarmState>>,
    items: &[crate::protocol::PositionItem],
) {
    let mut hit_tp = false;
    let mut hit_sl = false;
    let play_sound;
    {
        let mut st = bg.lock().unwrap_or_else(|e| e.into_inner());
        play_sound = st.alarm_sound;
        if !st.positions_initialized {
            st.last_positions = items.to_vec();
            st.positions_initialized = true;
            return;
        }
        let open_tickets: HashSet<u64> = items.iter().map(|p| p.ticket).collect();
        let mut newly_notified = Vec::new();
        for prev in &st.last_positions {
            if open_tickets.contains(&prev.ticket) || st.notified_closed_tickets.contains(&prev.ticket) {
                continue;
            }
            if let Some(kind) = detect_tp_sl_hit(prev, st.last_ticks.get(&prev.symbol).copied()) {
                match kind {
                    crate::sound::TradeHitSoundKind::TakeProfit => hit_tp = true,
                    crate::sound::TradeHitSoundKind::StopLoss => hit_sl = true,
                    crate::sound::TradeHitSoundKind::OrderExecuted => {}
                }
                newly_notified.push(prev.ticket);
            }
        }
        for t in newly_notified {
            st.notified_closed_tickets.insert(t);
        }
        st.last_positions = items.to_vec();
    }
    if play_sound {
        if hit_tp {
            crate::sound::play_tp_hit_sound();
        } else if hit_sl {
            crate::sound::play_sl_hit_sound();
        }
    }
}

fn evaluate_bg_alarms(
    bg: &Arc<Mutex<BackgroundAlarmState>>,
    tick: &crate::protocol::TickItem,
    ctx: &egui::Context,
) {
    if !tick.bid.is_finite() || !tick.ask.is_finite() || tick.bid <= 0.0 || tick.ask <= 0.0 {
        return;
    }
    let mut st = bg.lock().unwrap_or_else(|e| e.into_inner());
    st.last_ticks
        .insert(tick.symbol.clone(), (tick.bid, tick.ask));
    let mut any_changed = false;
    let mut any_fired = false;
    let mut focus_win = false;
    let now = Instant::now();
    let triggered_at = chrono::Local::now().format("%H:%M:%S").to_string();
    let play_sound = st.alarm_sound;
    let mut newly_fired: Vec<BgFiredAlarm> = Vec::new();

    for alert in &mut st.alerts {
        if !alert.symbol.eq_ignore_ascii_case(&tick.symbol) {
            continue;
        }
        let before = alert.condition;
        let fired = alert.on_quote(tick.bid, tick.ask);
        if alert.condition != before {
            any_changed = true;
        }
        if fired {
            any_changed = true;
            any_fired = true;
            alert.last_triggered = triggered_at.clone();
            if play_sound {
                crate::sound::play_alarm_sound_kind(alert.sound);
            }
            if alert.focus_chart {
                focus_win = true;
            }
            newly_fired.push(BgFiredAlarm {
                alert_id: alert.id,
                symbol: alert.symbol.clone(),
                condition: alert.condition,
                value: alert.value,
                note: alert.note.clone(),
                priority: alert.priority,
                sound: alert.sound,
                repeat_mode: alert.repeat_mode,
                repeat_times: alert.repeat_times,
                focus_chart: alert.focus_chart,
                bid: tick.bid,
                ask: tick.ask,
                triggered_at: triggered_at.clone(),
            });
        }
    }

    for f in &newly_fired {
        match f.repeat_mode {
            crate::toolbox::AlarmRepeatMode::Once => {
                if f.repeat_times > 1 {
                    st.ringing.retain(|r| r.alert_id != f.alert_id);
                    st.ringing.push(BgRingingAlarm {
                        alert_id: f.alert_id,
                        sound: f.sound,
                        repeat_mode: crate::toolbox::AlarmRepeatMode::Constant,
                        remaining_plays: Some(f.repeat_times - 1),
                        next_play_at: now + Duration::from_secs(2),
                    });
                }
            }
            crate::toolbox::AlarmRepeatMode::EveryMinutes(mins) => {
                let mins = mins.max(1) as u64;
                st.ringing.retain(|r| r.alert_id != f.alert_id);
                st.ringing.push(BgRingingAlarm {
                    alert_id: f.alert_id,
                    sound: f.sound,
                    repeat_mode: f.repeat_mode,
                    remaining_plays: None,
                    next_play_at: now + Duration::from_secs(mins * 60),
                });
            }
            crate::toolbox::AlarmRepeatMode::Constant => {
                st.ringing.retain(|r| r.alert_id != f.alert_id);
                st.ringing.push(BgRingingAlarm {
                    alert_id: f.alert_id,
                    sound: f.sound,
                    repeat_mode: f.repeat_mode,
                    remaining_plays: None,
                    next_play_at: now + Duration::from_secs(2),
                });
            }
        }
    }
    if !newly_fired.is_empty() {
        st.fired_events.extend(newly_fired);
    }
    if any_changed {
        crate::app::side_panels::save_alerts(&st.alerts);
    }
    drop(st);

    if focus_win {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    if any_fired {
        ctx.request_repaint();
    }
}

fn tick_bg_ringing(bg: &Arc<Mutex<BackgroundAlarmState>>) {
    let mut st = bg.lock().unwrap_or_else(|e| e.into_inner());
    if st.ringing.is_empty() {
        return;
    }
    let play_sound = st.alarm_sound;
    let now = Instant::now();
    for r in &mut st.ringing {
        if now >= r.next_play_at {
            if play_sound {
                crate::sound::play_alarm_sound_kind(r.sound);
            }
            if let Some(ref mut rem) = r.remaining_plays {
                *rem = rem.saturating_sub(1);
            }
            r.next_play_at = match r.repeat_mode {
                crate::toolbox::AlarmRepeatMode::Constant => now + Duration::from_secs(2),
                crate::toolbox::AlarmRepeatMode::EveryMinutes(m) => {
                    now + Duration::from_secs(m.max(1) as u64 * 60)
                }
                crate::toolbox::AlarmRepeatMode::Once => now + Duration::from_secs(3600),
            };
        }
    }
    st.ringing
        .retain(|r| r.remaining_plays.is_none_or(|rem| rem > 0));
}

pub struct WorkerBridge {
    cmd_tx: mpsc::Sender<DriverCommand>,
    pub event_rx: mpsc::Receiver<DriverEvent>,
    shutdown: Arc<AtomicBool>,
    restart_req: Arc<AtomicBool>,
    last_selected_terminal: Arc<Mutex<Option<String>>>,
    bg_alarms: Arc<Mutex<BackgroundAlarmState>>,
}

fn pipe_order_type_name(t: i32) -> &'static str {
    match t {
        0 => "BUY",
        1 => "SELL",
        2 => "BUY_LIMIT",
        3 => "SELL_LIMIT",
        4 => "BUY_STOP",
        5 => "SELL_STOP",
        6 => "BUY_STOP_LIMIT",
        7 => "SELL_STOP_LIMIT",
        _ => "ORDER",
    }
}

pub(crate) fn resolve_rust_target_exe(selected: &str, terminals: &[Mt5TerminalInfo]) -> String {
    let trimmed = selected.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    terminals
        .first()
        .map(|t| t.exe_path.clone())
        .unwrap_or_default()
}

/// Shows or hides top-level MT5 windows for a batch of `(exe_path, visible)` pairs
/// in a single `EnumWindows` pass. Returns the number of windows whose visibility changed.
#[cfg(windows)]
pub(crate) fn apply_mt5_window_visibility(targets: &[(String, bool)]) -> usize {
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
        ShowWindow, GW_OWNER, SW_HIDE, SW_RESTORE, SW_SHOW,
    };

    struct Ctx {
        targets: Vec<(String, bool)>,
        changed: usize,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        let ctx = &mut *(lparam as *mut Ctx);
        if !GetWindow(hwnd, GW_OWNER).is_null() || GetWindowTextLengthW(hwnd) <= 0 {
            return 1;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return 1;
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if hproc.is_null() {
            return 1;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(hproc);
        if ok == 0 || len == 0 {
            return 1;
        }
        let proc_path = String::from_utf16_lossy(&buf[..len as usize])
            .replace('/', "\\")
            .to_ascii_lowercase();
        let Some(&(_, visible)) = ctx.targets.iter().find(|(t, _)| *t == proc_path) else {
            return 1;
        };
        let is_vis = IsWindowVisible(hwnd) != 0;
        if visible && !is_vis {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            ctx.changed += 1;
        } else if !visible && is_vis {
            ShowWindow(hwnd, SW_HIDE);
            ctx.changed += 1;
        }
        1
    }

    let normalized: Vec<(String, bool)> = targets
        .iter()
        .filter_map(|(exe, vis)| {
            let t = exe.trim();
            if t.is_empty() {
                None
            } else {
                Some((t.replace('/', "\\").to_ascii_lowercase(), *vis))
            }
        })
        .collect();
    if normalized.is_empty() {
        return 0;
    }
    let mut ctx = Ctx {
        targets: normalized,
        changed: 0,
    };
    unsafe {
        EnumWindows(Some(enum_cb), &mut ctx as *mut Ctx as LPARAM);
    }
    ctx.changed
}

#[cfg(not(windows))]
pub(crate) fn apply_mt5_window_visibility(_targets: &[(String, bool)]) -> usize {
    0
}

/// True once per terminal path (and only if the exe exists): the launch-once guard.
fn should_launch_terminal(launched: &mut HashSet<PathBuf>, exe: &std::path::Path) -> bool {
    exe.is_file() && launched.insert(exe.to_path_buf())
}

static LAUNCHED_TERMINALS: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// Starts `terminal64.exe` (normal GUI window) if its pipe is not open and we have not
/// launched it yet this session; the 2s probe loop then connects once MT5 has booted.
/// Returns true if this call just spawned the terminal (it is still booting).
/// Terminals to auto-launch alongside the main one: non-empty, de-duplicated (case-insensitive),
/// and only for bridges that talk to MT5 over its named pipe.
pub(crate) fn startup_launch_exes<S: AsRef<str>>(
    _mode: BridgeMode,
    main_exe: &str,
    extras: &[S],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in std::iter::once(main_exe).chain(extras.iter().map(|s| s.as_ref())) {
        let e = e.trim();
        if !e.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(e)) {
            out.push(e.to_string());
        }
    }
    out
}

/// Launches every enabled extra terminal (the main one is handled by the worker probe loop).
pub(crate) fn launch_extra_terminals<S: AsRef<str>>(mode: BridgeMode, extras: &[S]) {
    for exe in startup_launch_exes(mode, "", extras) {
        ensure_mt5_launched(&exe);
    }
}

pub(crate) fn ensure_mt5_launched(exe: &str) -> bool {
    let exe = exe.trim();
    if exe.is_empty() || pipe_exists_in_namespace(exe) {
        return false;
    }
    let path = PathBuf::from(exe);
    {
        let guard = LAUNCHED_TERMINALS.lock().unwrap_or_else(|e| e.into_inner());
        if !path.is_file() || guard.as_ref().is_some_and(|s| s.contains(&path)) {
            return false;
        }
    }
    eprintln!("Launching MetaTrader 5: {exe}");
    let mut cmd = Command::new(&path);
    if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }
    match cmd.spawn() {
        Ok(_) => {
            let mut guard = LAUNCHED_TERMINALS.lock().unwrap_or_else(|e| e.into_inner());
            should_launch_terminal(guard.get_or_insert_with(HashSet::new), &path);
            true
        }
        Err(e) => {
            eprintln!("Failed to launch MetaTrader 5 ({exe}): {e}");
            false
        }
    }
}

/// Clears the one-shot launch guard for `exe` and launches it if its pipe is not open.
pub(crate) fn relaunch_mt5(exe: &str) -> bool {
    let exe = exe.trim();
    if exe.is_empty() || pipe_exists_in_namespace(exe) {
        return false;
    }
    let path = PathBuf::from(exe);
    {
        let mut guard = LAUNCHED_TERMINALS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(set) = guard.as_mut() {
            set.remove(&path);
        }
    }
    ensure_mt5_launched(exe)
}

fn is_symbol_unavailable_err(err: &str) -> bool {
    err.contains("status=-4")
        || err.contains("symbol info unavailable")
        || err.contains("symbol_not_found")
}

fn broker_symbol_name_score(missing: &str, candidate: &str) -> f32 {
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(|c| c.to_uppercase())
            .collect()
    };
    let a = norm(missing);
    let b = norm(candidate);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if b.contains(&a) || a.contains(&b) {
        return 0.85;
    }
    const ALIAS_GROUPS: &[&[&str]] = &[
        &["NAS100", "USTEC", "US100", "NDX", "NQ100", "NASDAQ"],
        &["US30", "DJ30", "WS30", "DOW30", "DOW"],
        &["SPX500", "US500", "SP500", "SPX", "ES"],
        &["GER40", "DE40", "DAX40", "DAX", "GER30", "DE30"],
        &["UK100", "FTSE100", "FTSE"],
        &["JP225", "JPN225", "NIKKEI"],
        &["XAUUSD", "GOLD"],
        &["XAGUSD", "SILVER"],
        &["USOIL", "WTI", "XTIUSD", "CL"],
        &["UKOIL", "BRENT", "XBRUSD"],
        &["DXY", "USDX", "DX"],
    ];
    for group in ALIAS_GROUPS {
        let has_a = group.iter().any(|k| a.contains(k));
        let has_b = group.iter().any(|k| b.contains(k));
        if has_a && has_b {
            return 0.90;
        }
    }
    let common = a.bytes().filter(|ch| b.as_bytes().contains(ch)).count();
    (common as f32 / a.len().max(b.len()) as f32) * 0.5
}

fn scan_broker_symbols(
    client: &mut DirectMt5Client,
    cached_symbols: &mut Vec<String>,
    missing_symbol: &str,
    target_price: Option<f64>,
) -> Result<Vec<crate::protocol::BrokerSymbolCandidate>, String> {
    if cached_symbols.is_empty() {
        *cached_symbols = client.list_symbols()?;
    }
    let mut ranked_names: Vec<(String, f32)> = cached_symbols
        .iter()
        .map(|s| (s.clone(), broker_symbol_name_score(missing_symbol, s)))
        .collect();
    ranked_names.sort_by(|x, y| {
        y.1.partial_cmp(&x.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| x.0.cmp(&y.0))
    });

    let mut out = Vec::new();
    let scan_limit = if target_price.is_some() { 150 } else { 100 };
    let scan_start = Instant::now();
    for (sym, name_score) in ranked_names.into_iter().take(scan_limit) {
        if scan_start.elapsed() >= Duration::from_secs(10) {
            break;
        }
        if sym.eq_ignore_ascii_case(missing_symbol) {
            continue;
        }
        let info_res = match client.symbol_info_no_select(&sym) {
            Ok(si) if (si.bid <= 0.0 || si.ask <= 0.0) && name_score >= 0.45 => {
                client.symbol_info(&sym)
            }
            other => other,
        };
        match info_res {
            Ok(si) => {
                if si.bid > 0.0 && si.ask > 0.0 {
                    let mid = 0.5 * (si.bid + si.ask);
                    let price_diff_pct = target_price
                        .filter(|&tp| tp > 0.0)
                        .map(|tp| ((mid - tp).abs() / tp) * 100.0);
                    out.push(crate::protocol::BrokerSymbolCandidate {
                        symbol: sym,
                        bid: si.bid,
                        ask: si.ask,
                        digits: si.digits,
                        price_diff_pct,
                        name_score,
                    });
                }
            }
            Err(err) if is_pipe_transport_error(&err) || !client.is_connected() => {
                return Err(err);
            }
            Err(_) => {}
        }
    }

    out.sort_by(|a, b| match (a.price_diff_pct, b.price_diff_pct) {
        (Some(da), Some(db)) => da
            .partial_cmp(&db)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.name_score
                    .partial_cmp(&a.name_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
        _ => b
            .name_score
            .partial_cmp(&a.name_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.symbol.cmp(&b.symbol)),
    });
    out.truncate(60);
    Ok(out)
}

fn terminal_ready_for_data(acct_login: i64, term_connected: bool) -> Result<(), String> {
    if !term_connected || acct_login <= 0 {
        return Err("MetaTrader 5 is still connecting to the trade server...".to_string());
    }
    Ok(())
}

fn try_connect_rust_primary(
    target_exe: &str,
    terminals: &[Mt5TerminalInfo],
) -> Result<(DirectMt5Client, String, String, HelloPayload, Vec<String>), String> {
    let mut candidates = Vec::new();
    let explicit = target_exe.trim();
    if !explicit.is_empty() {
        candidates.push(explicit.to_string());
    } else {
        for t in terminals {
            candidates.push(t.exe_path.clone());
        }
    }
    if candidates.is_empty() {
        return Err("No MT5 terminal executable discovered for Rust named pipe".to_string());
    }

    let mut last_err = String::new();
    for exe in candidates {
        match DirectMt5Client::connect_existing(&exe, "Primary", 1_500) {
            Ok(mut client) => match client.verify_health() {
                Ok(()) => {
                    let acct = client.fetch_account_info()?;
                    let term = client.fetch_terminal_info()?;
                    terminal_ready_for_data(acct.login, term.connected)?;
                    let all_syms = client.list_symbols()?;
                    let visible: Vec<String> = all_syms.iter().take(250).cloned().collect();
                    let data_path = term.data_path.clone();
                    let hello = HelloPayload {
                        account: acct.login,
                        broker: acct.company,
                        server: String::new(),
                        currency: if acct.currency.is_empty() {
                            "USD".to_string()
                        } else {
                            acct.currency
                        },
                        leverage: acct.leverage,
                        trade_mode: if term.trade_allowed { "LIVE" } else { "VIEW" }.to_string(),
                        terminal_path: if term.path.is_empty() { exe.clone() } else { term.path },
                        symbols: visible,
                    };
                    return Ok((client, exe, data_path, hello, all_syms));
                }
                Err(err) => last_err = err,
            },
            Err(err) => last_err = err,
        }
    }
    Err(if last_err.is_empty() {
        "MT5 Rust pipe offline".to_string()
    } else {
        last_err
    })
}

/// Bucket a source bar belongs to. MT5 stamps W1 bars on Sunday, so weekly targets
/// look one day ahead to land on the Monday that week actually starts.
fn agg_bucket(time: i64, tf: Timeframe) -> i64 {
    let shift = if tf.is_weekly() { 86_400 } else { 0 };
    bar_bucket_time(time + shift, tf)
}

/// Combines ascending source bars into `target_tf` candles. Returns them with the number of
/// source bars discarded along with a possibly incomplete oldest candle.
fn aggregate_bars_to_timeframe(
    src: &[BarItem],
    target_tf: Timeframe,
    digits: i32,
    drop_incomplete_oldest: bool,
) -> (Vec<BarItem>, usize) {
    let mut buckets: Vec<BarItem> = Vec::new();
    let mut first_bucket_len = 0;

    for r in src {
        let b_time = agg_bucket(r.time, target_tf);
        let o = round_to_digits(r.open, digits);
        let h = round_to_digits(r.high, digits);
        let l = round_to_digits(r.low, digits);
        let c = round_to_digits(r.close, digits);

        match buckets.last_mut() {
            Some(cur) if cur.time == b_time => {
                cur.high = cur.high.max(h);
                cur.low = cur.low.min(l);
                cur.close = c;
                cur.volume += r.volume;
            }
            _ => buckets.push(BarItem {
                time: b_time,
                open: o,
                high: h,
                low: l,
                close: c,
                volume: r.volume,
            }),
        }
        if buckets.len() == 1 {
            first_bucket_len += 1;
        }
    }

    let mut dropped = 0;
    if drop_incomplete_oldest && buckets.len() > 1 {
        dropped = first_bucket_len;
        buckets.remove(0);
    }

    (buckets, dropped)
}

fn trim_agg_overlap(
    bars: &mut Vec<BarItem>,
    rates: &[BarItem],
    tf: Timeframe,
    src_start: u32,
    prev_cursor: Option<u32>,
) {
    let Some(prev_c) = prev_cursor else {
        return;
    };
    let overlap = (prev_c as usize).saturating_sub(src_start as usize);
    if overlap == 0 {
        return;
    }
    // `rates` is oldest-to-newest, while MT5 positions count backwards from
    // the newest bar (`rates[len - 1]` is at `src_start`), so the overlap sits
    // at `rates.len() - overlap` from the end, not `overlap` from index 0.
    let Some(boundary_idx) = rates.len().checked_sub(overlap) else {
        bars.clear();
        return;
    };
    if let Some(boundary_bar) = rates.get(boundary_idx) {
        let boundary_bucket = agg_bucket(boundary_bar.time, tf);
        bars.retain(|b| b.time < boundary_bucket);
    }
}

/// Per `(symbol, tf_label)`: number of aggregated bars a pane holds -> source position
/// where its history ends. Keyed by count so a latest-bar refresh doesn't rewind scroll-back.
type AggCursors = HashMap<(String, String), BTreeMap<u32, u32>>;

fn is_pipe_transport_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("namedpipe")
        || lower.contains("pipe")
        || lower.contains("readfile")
        || lower.contains("writefile")
        || lower.contains("timed out")
}

#[derive(Debug, Clone)]
struct PendingRustBarTask {
    request_id: String,
    symbol: String,
    timeframe: String,
    count: u32,
    start_pos: u32,
    attempt: u32,
    due: Instant,
    prev_sig: Option<(usize, i64, i64)>,
}

fn symbol_in_broker_list(resolved: &str, rust_symbols: &[String]) -> bool {
    rust_symbols.is_empty() || rust_symbols.iter().any(|s| s.eq_ignore_ascii_case(resolved))
}

fn symbol_set_contains(set: &std::collections::HashSet<String>, sym: &str) -> bool {
    let key = sym.to_ascii_uppercase();
    set.contains(&key)
}

struct WorkerSymbolCtx {
    saved_matches: Vec<crate::multi_account::SavedPairMatch>,
    prev_exe: String,
    prev_login: i64,
    active_exe: String,
    active_login: i64,
}

impl WorkerSymbolCtx {
    fn load() -> Self {
        Self {
            saved_matches: crate::multi_account::load_pair_matches(),
            prev_exe: String::new(),
            prev_login: 0,
            active_exe: String::new(),
            active_login: 0,
        }
    }

    fn reload_matches(&mut self) {
        self.saved_matches = crate::multi_account::load_pair_matches();
    }

    fn on_connected(&mut self, connected_exe: &str, login: i64) {
        self.reload_matches();
        if !self.active_exe.is_empty()
            && (!self.active_exe.eq_ignore_ascii_case(connected_exe)
                || (login > 0 && self.active_login > 0 && self.active_login != login))
        {
            self.prev_exe = self.active_exe.clone();
            self.prev_login = self.active_login;
        }
        self.active_exe = connected_exe.to_string();
        self.active_login = login;
    }

    fn resolve(&self, req_symbol: &str, rust_symbols: &[String]) -> String {
        let direct = resolve_symbol_for_account(req_symbol, rust_symbols);
        if rust_symbols.is_empty() || symbol_in_broker_list(&direct, rust_symbols) {
            return direct;
        }
        crate::multi_account::resolve_pair_match_for_target(
            &self.saved_matches,
            (!self.prev_exe.is_empty()).then_some(self.prev_exe.as_str()),
            self.prev_login,
            &self.active_exe,
            self.active_login,
            req_symbol,
            rust_symbols,
        )
        .unwrap_or(direct)
    }
}

fn fetch_bars_via_rust(
    client: &mut DirectMt5Client,
    rust_symbols: &mut Vec<String>,
    sym_ctx: &WorkerSymbolCtx,
    timed_out_symbols: &std::collections::HashSet<String>,
    agg_cursors: &mut AggCursors,
    request_id: &str,
    req_symbol: &str,
    tf_str: &str,
    count_in: u32,
    start_pos: u32,
) -> Result<(Vec<BarItem>, i32, bool), String> {
    let mut resolved = sym_ctx.resolve(req_symbol, rust_symbols);
    if rust_symbols.is_empty() {
        if let Ok(fresh) = client.list_symbols() {
            if !fresh.is_empty() {
                *rust_symbols = fresh;
                resolved = sym_ctx.resolve(req_symbol, rust_symbols);
            }
        }
    }
    if !symbol_in_broker_list(&resolved, rust_symbols)
        || symbol_set_contains(timed_out_symbols, req_symbol)
        || symbol_set_contains(timed_out_symbols, &resolved)
    {
        return Err(format!(
            "symbol_not_found: {resolved} is not available on this broker"
        ));
    }

    let si = client.symbol_info_no_select(&resolved)?;
    if si.bid <= 0.0 && si.ask <= 0.0 && si.tick_time == 0 {
        return Err(format!(
            "symbol_not_found: {resolved} has no live quotes on this broker"
        ));
    }
    if start_pos == 0 {
        let _ = client.symbol_select(&resolved, true);
    }
    let digits = si.digits.clamp(0, 8);
    let count = count_in.clamp(10, 5000);

    let aggregated = Timeframe::from_label(tf_str)
        .and_then(|tf| Some((tf, tf.base_aggregation_source()?)));
    if let Some((tf, (source, factor))) = aggregated {
        let cursors = agg_cursors.entry((resolved.clone(), tf_str.to_string())).or_default();
        // Live candles added since a page was served shift positions by about `factor` each.
        let prev_cursor = cursors
            .range(..=start_pos)
            .next_back()
            .filter(|_| start_pos > 0)
            .map(|(&held, &pos)| pos.saturating_add((start_pos - held).saturating_mul(factor)));
        let overlap = factor.saturating_mul(10).clamp(30, 1000);
        let (src_start, extra) = if start_pos == 0 {
            (0, factor.saturating_mul(2))
        } else {
            let pos = prev_cursor.unwrap_or(start_pos.saturating_mul(factor));
            (pos.saturating_sub(overlap), overlap + factor)
        };
        // shortcut: one 15000-bar request per page, so very large factors (e.g. M9999 from M1)
        // return few candles per page; loop over several requests if that matters.
        let src_count = count.saturating_mul(factor).saturating_add(extra).min(15000);
        let code = timeframe_to_mt5_code(source.as_str());
        client.set_read_timeout(Some(Duration::from_secs(20)));
        let rates = client.copy_rates_from_pos(&resolved, code, src_start, src_count);
        client.set_read_timeout(Some(Duration::from_secs(8)));
        let rates = rates?;
        if rates.is_empty() {
            return Ok((Vec::new(), digits, false));
        }
        let reached_end = (rates.len() as u32) < src_count;
        let (mut bars, dropped) = aggregate_bars_to_timeframe(&rates, tf, digits, !reached_end);
        if start_pos == 0 && bars.len() > count as usize {
            bars.drain(..bars.len() - count as usize);
            let oldest = bars[0].time;
            let consumed = rates.iter().filter(|r| agg_bucket(r.time, tf) >= oldest).count();
            cursors.insert(bars.len() as u32, consumed as u32);
        } else {
            // Drop candles the previous page already covered (we re-request `overlap` bars).
            if start_pos > 0 {
                trim_agg_overlap(&mut bars, &rates, tf, src_start, prev_cursor);
            }
            let end = src_start + (rates.len() as u32).saturating_sub(dropped as u32);
            cursors.insert(start_pos + bars.len() as u32, end);
        }
        let _ = request_id;
        return Ok((bars, digits, !reached_end));
    }

    let tf_code = timeframe_to_mt5_code(tf_str);
    client.set_read_timeout(Some(Duration::from_secs(20)));
    let rates = client.copy_rates_from_pos(&resolved, tf_code, start_pos, count);
    client.set_read_timeout(Some(Duration::from_secs(8)));
    let rates = rates?;
    if rates.is_empty() {
        return Ok((Vec::new(), digits, false));
    }
    let has_more = (rates.len() as u32) >= count;
    let rounded = rates
        .into_iter()
        .map(|b| BarItem {
            time: b.time,
            open: round_to_digits(b.open, digits),
            high: round_to_digits(b.high, digits),
            low: round_to_digits(b.low, digits),
            close: round_to_digits(b.close, digits),
            volume: b.volume,
        })
        .collect();
    Ok((rounded, digits, has_more))
}

fn read_mt5_log_folder(folder: &std::path::Path, limit: usize) -> Vec<TerminalLogLine> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut latest: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("log")) {
            if let Ok(meta) = entry.metadata() {
                let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                if latest.as_ref().is_none_or(|(best, _)| mtime > *best) {
                    latest = Some((mtime, path));
                }
            }
        }
    }
    let Some((_, log_path)) = latest else {
        return Vec::new();
    };
    let Ok(bytes) = fs::read(log_path) else {
        return Vec::new();
    };
    let text = decode_origin_bytes(&bytes);
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() > limit {
        lines.drain(..lines.len() - limit);
    }
    lines
        .into_iter()
        .rev()
        .map(|ln| {
            let parts: Vec<&str> = ln.split('\t').collect();
            if parts.len() >= 5 {
                TerminalLogLine {
                    time: parts[2].trim().to_string(),
                    source: parts[3].trim().to_string(),
                    message: parts[4..].join("\t").trim().to_string(),
                }
            } else {
                TerminalLogLine {
                    time: String::new(),
                    source: "MT5".to_string(),
                    message: ln.trim().to_string(),
                }
            }
        })
        .collect()
}

fn sync_rust_primary_state(
    client: &mut DirectMt5Client,
    rust_positions: &mut Vec<crate::mt5_pipe::PipePosition>,
    rust_orders: &mut Vec<crate::mt5_pipe::PipeOrder>,
    last_sent_acct: &mut Option<AccountPayload>,
    last_sent_positions: &mut Vec<PositionItem>,
    last_sent_orders: &mut Vec<OrderItem>,
    rust_sym_specs: &mut HashMap<String, (f64, f64)>,
    event_tx: &mpsc::Sender<DriverEvent>,
    bg_alarms: &Arc<Mutex<BackgroundAlarmState>>,
) -> Result<bool, String> {
    let acct = client.fetch_account_info()?;
    let positions = client.fetch_positions_all()?;
    let orders = client.fetch_orders_all()?;

    let mut get_spec = |sym: &str| -> (f64, f64) {
        if let Some(&cached) = rust_sym_specs.get(sym) {
            return cached;
        }
        if let Ok(si) = client.symbol_info(sym) {
            let tv = if si.tick_value > 0.0 && si.tick_value.is_finite() { si.tick_value } else { 0.0 };
            let ts = if si.tick_size > 0.0 && si.tick_size.is_finite() { si.tick_size } else { si.point };
            let spec = (tv, ts);
            rust_sym_specs.insert(sym.to_string(), spec);
            return spec;
        }
        (0.0, 0.0)
    };

    let mut changed = false;
    let acct_payload = AccountPayload {
        balance: (acct.balance * 100.0).round() / 100.0,
        equity: (acct.equity * 100.0).round() / 100.0,
        margin: (acct.margin * 100.0).round() / 100.0,
        free_margin: (acct.margin_free * 100.0).round() / 100.0,
        profit: (acct.profit * 100.0).round() / 100.0,
        currency: if acct.currency.is_empty() {
            "USD".to_string()
        } else {
            acct.currency
        },
    };
    if last_sent_acct.as_ref() != Some(&acct_payload) {
        *last_sent_acct = Some(acct_payload.clone());
        let _ = event_tx.send(DriverEvent::Account(acct_payload));
        changed = true;
    }

    let pos_items: Vec<PositionItem> = positions
        .iter()
        .map(|p| {
            let (tick_value, tick_size) = get_spec(&p.symbol);
            PositionItem {
                ticket: p.ticket as u64,
                symbol: p.symbol.clone(),
                side: if p.pos_type == POS_TYPE_BUY { "BUY" } else { "SELL" }.to_string(),
                volume: p.volume,
                open_price: p.open_price,
                current_price: if p.current_price > 0.0 {
                    p.current_price
                } else {
                    p.open_price
                },
                sl: p.sl,
                tp: p.tp,
                profit: (p.profit * 100.0).round() / 100.0,
                swap: (p.swap * 100.0).round() / 100.0,
                open_time: p.open_time,
                comment: p.comment.clone(),
                tick_value,
                tick_size,
            }
        })
        .collect();
    evaluate_bg_tp_sl_hits(bg_alarms, &pos_items);
    if pos_items != *last_sent_positions {
        *last_sent_positions = pos_items.clone();
        let _ = event_tx.send(DriverEvent::Positions { items: pos_items });
        changed = true;
    }

    let ord_items: Vec<OrderItem> = orders
        .iter()
        .map(|o| {
            let (tick_value, tick_size) = get_spec(&o.symbol);
            OrderItem {
                ticket: o.ticket as u64,
                symbol: o.symbol.clone(),
                order_type: pipe_order_type_name(o.ord_type).to_string(),
                volume: o.volume,
                price: o.open_price,
                sl: o.sl,
                tp: o.tp,
                time_setup: o.setup_time,
                comment: o.comment.clone(),
                tick_value,
                tick_size,
            }
        })
        .collect();
    if ord_items != *last_sent_orders {
        *last_sent_orders = ord_items.clone();
        let _ = event_tx.send(DriverEvent::Orders { items: ord_items });
        changed = true;
    }

    *rust_positions = positions;
    *rust_orders = orders;
    Ok(changed)
}

impl WorkerBridge {
    /// No thread, no terminal: commands stay in the returned receiver.
    #[cfg(test)]
    pub fn inert() -> (Self, mpsc::Receiver<DriverCommand>) {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let bridge = Self {
            cmd_tx,
            event_rx: mpsc::channel().1,
            shutdown: Arc::default(),
            restart_req: Arc::default(),
            last_selected_terminal: Arc::default(),
            bg_alarms: Arc::new(Mutex::new(BackgroundAlarmState::default())),
        };
        (bridge, cmd_rx)
    }

    pub fn start(
        ctx: egui::Context,
        initial_mode: BridgeMode,
        initial_terminal: String,
        terminals: Vec<Mt5TerminalInfo>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<DriverCommand>();
        let (event_tx, event_rx) = mpsc::channel::<DriverEvent>();
        let shutdown = Arc::new(AtomicBool::new(false));
        let restart_req = Arc::new(AtomicBool::new(false));
        let last_selected_terminal: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(
            if initial_terminal.trim().is_empty() {
                None
            } else {
                Some(initial_terminal.clone())
            },
        ));
        let bg_alarms = Arc::new(Mutex::new(BackgroundAlarmState::default()));
        let bg_alarms_thread = Arc::clone(&bg_alarms);
        let shutdown_flag = Arc::clone(&shutdown);
        let restart_flag = Arc::clone(&restart_req);
        let term_state = Arc::clone(&last_selected_terminal);

        std::thread::spawn(move || {
            let mut bridge_mode = initial_mode;
            let mut target_terminal = initial_terminal;
            if let Ok(guard) = term_state.lock() {
                if let Some(term_path) = guard.as_ref() {
                    target_terminal = term_path.clone();
                }
            }
            let mut subscribed_symbols: Vec<String> = vec!["EURUSD".to_string()];

            let mut rust_client: Option<DirectMt5Client> = None;
            let mut rust_data_path = String::new();
            let mut rust_symbols: Vec<String> = Vec::new();
            let mut rust_positions = Vec::new();
            let mut rust_orders = Vec::new();
            let mut last_sent_acct: Option<AccountPayload> = None;
            let mut last_sent_positions: Vec<PositionItem> = Vec::new();
            let mut last_sent_orders: Vec<OrderItem> = Vec::new();
            let mut rust_sym_specs: HashMap<String, (f64, f64)> = HashMap::new();
            let mut timed_out_symbols: std::collections::HashSet<String> =
                std::collections::HashSet::new();
            let mut rust_agg_cursors = AggCursors::new();
            let mut pending_rust_bars: Vec<PendingRustBarTask> = Vec::new();
            let mut last_ticks: HashMap<String, (f64, f64, i64)> = HashMap::new();
            // Daily-ref cache: symbol -> next retry (None = done for this UTC day).
            let mut daily_ref_due: HashMap<String, Option<Instant>> = HashMap::new();
            let mut daily_ref_key = (0u64, String::new());
            let mut last_rust_probe = Instant::now() - Duration::from_secs(30);
            let mut last_rust_state_sync = Instant::now() - Duration::from_secs(10);
            let mut fast_sync_until = Instant::now();
            let mut sym_ctx = WorkerSymbolCtx::load();

            let activate_bridge = |target_exe: &str,
                                   rust_c: &mut Option<DirectMt5Client>,
                                   data_path_out: &mut String,
                                   rust_syms: &mut Vec<String>,
                                   rust_pos: &mut Vec<crate::mt5_pipe::PipePosition>,
                                   rust_ord: &mut Vec<crate::mt5_pipe::PipeOrder>,
                                   rust_specs: &mut HashMap<String, (f64, f64)>,
                                   agg_cur: &mut AggCursors,
                                   pending_bars: &mut Vec<PendingRustBarTask>,
                                   ticks_cache: &mut HashMap<String, (f64, f64, i64)>,
                                   sym_ctx: &mut WorkerSymbolCtx|
             -> ActiveBridge {
                *rust_c = None;
                data_path_out.clear();
                rust_specs.clear();
                agg_cur.clear();
                pending_bars.clear();
                ticks_cache.clear();
                let just_launched = ensure_mt5_launched(target_exe);
                match try_connect_rust_primary(target_exe, &terminals) {
                    Ok((mut c, connected_exe, dpath, hello, all_syms)) => {
                        *data_path_out = dpath;
                        *rust_syms = all_syms;
                        sym_ctx.on_connected(&connected_exe, hello.account);
                        let _ = event_tx.send(DriverEvent::IpcStatus {
                            connected: true,
                            terminal_path: connected_exe,
                            active_bridge: ActiveBridge::Rust,
                        });
                        let _ = event_tx.send(DriverEvent::Hello(hello));
                        let mut init_acct = None;
                        let mut init_pos = Vec::new();
                        let mut init_ord = Vec::new();
                        let sync_res = sync_rust_primary_state(
                            &mut c,
                            rust_pos,
                            rust_ord,
                            &mut init_acct,
                            &mut init_pos,
                            &mut init_ord,
                            rust_specs,
                            &event_tx,
                            &bg_alarms_thread,
                        );
                        if let Err(err) = sync_res {
                            if is_pipe_transport_error(&err) || !c.is_connected() {
                                let _ = event_tx.send(DriverEvent::IpcStatus {
                                    connected: false,
                                    terminal_path: target_exe.to_string(),
                                    active_bridge: ActiveBridge::None,
                                });
                                let _ = event_tx.send(DriverEvent::Error {
                                    request_id: String::new(),
                                    message: format!("NativeBridge pipe failed: {err}"),
                                });
                                ctx.request_repaint();
                                return ActiveBridge::None;
                            }
                        }
                        *rust_c = Some(c);
                        ctx.request_repaint();
                        ActiveBridge::Rust
                    }
                    Err(err) => {
                        let still_booting = just_launched
                            || err.starts_with("MetaTrader 5 is still connecting");
                        let _ = event_tx.send(DriverEvent::IpcStatus {
                            connected: false,
                            terminal_path: target_exe.to_string(),
                            active_bridge: ActiveBridge::None,
                        });
                        if !still_booting {
                            let _ = event_tx.send(DriverEvent::Error {
                                request_id: String::new(),
                                message: format!("NativeBridge pipe failed: {err}"),
                            });
                        }
                        ctx.request_repaint();
                        ActiveBridge::None
                    }
                }
            };

            let _ = activate_bridge(
                &resolve_rust_target_exe(&target_terminal, &terminals),
                &mut rust_client,
                &mut rust_data_path,
                &mut rust_symbols,
                &mut rust_positions,
                &mut rust_orders,
                &mut rust_sym_specs,
                &mut rust_agg_cursors,
                &mut pending_rust_bars,
                &mut last_ticks,
                &mut sym_ctx,
            );

            while !shutdown_flag.load(Ordering::Relaxed) {
                tick_bg_ringing(&bg_alarms_thread);
                if restart_flag.swap(false, Ordering::AcqRel) {
                    rust_client = None;
                    let _ = activate_bridge(
                        &resolve_rust_target_exe(&target_terminal, &terminals),
                        &mut rust_client,
                        &mut rust_data_path,
                        &mut rust_symbols,
                        &mut rust_positions,
                        &mut rust_orders,
                        &mut rust_sym_specs,
                        &mut rust_agg_cursors,
                        &mut pending_rust_bars,
                        &mut last_ticks,
                        &mut sym_ctx,
                    );
                }

                if rust_client.is_none()
                    && last_rust_probe.elapsed() >= Duration::from_secs(1)
                {
                    last_rust_probe = Instant::now();
                    let resolved_exe = resolve_rust_target_exe(&target_terminal, &terminals);
                    let pipe_ready = if !resolved_exe.is_empty() {
                        pipe_exists_in_namespace(&resolved_exe)
                    } else {
                        terminals
                            .iter()
                            .any(|t| pipe_exists_in_namespace(&t.exe_path))
                    };
                    if !pipe_ready {
                        ensure_mt5_launched(&resolved_exe);
                    }
                    if pipe_ready {
                        let _ = activate_bridge(
                            &resolved_exe,
                            &mut rust_client,
                            &mut rust_data_path,
                            &mut rust_symbols,
                            &mut rust_positions,
                            &mut rust_orders,
                            &mut rust_sym_specs,
                            &mut rust_agg_cursors,
                            &mut pending_rust_bars,
                            &mut last_ticks,
                            &mut sym_ctx,
                        );
                    }
                }

                let mut trigger_pipe_err: Option<String> = None;
                let mut defer_daily_ref = false;

                match cmd_rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(cmd) => match cmd {
                        DriverCommand::SetBridgeMode { mode } => {
                            if bridge_mode != mode {
                                bridge_mode = mode;
                                let _ = activate_bridge(
                                    &resolve_rust_target_exe(&target_terminal, &terminals),
                                    &mut rust_client,
                                    &mut rust_data_path,
                                    &mut rust_symbols,
                                    &mut rust_positions,
                                    &mut rust_orders,
                                    &mut rust_sym_specs,
                                    &mut rust_agg_cursors,
                                    &mut pending_rust_bars,
                                    &mut last_ticks,
                                    &mut sym_ctx,
                                );
                            }
                        }
                        DriverCommand::SelectTerminal { path } => {
                            target_terminal = path.clone();
                            timed_out_symbols.clear();
                            let resolved_exe = resolve_rust_target_exe(&target_terminal, &terminals);
                            let _ = activate_bridge(
                                &resolved_exe,
                                &mut rust_client,
                                &mut rust_data_path,
                                &mut rust_symbols,
                                &mut rust_positions,
                                &mut rust_orders,
                                &mut rust_sym_specs,
                                &mut rust_agg_cursors,
                                &mut pending_rust_bars,
                                &mut last_ticks,
                                &mut sym_ctx,
                            );
                        }
                        DriverCommand::ReloadPairMatches => {
                            sym_ctx.reload_matches();
                            timed_out_symbols.clear();
                        }
                        DriverCommand::Subscribe { symbols } => {
                            subscribed_symbols = symbols;
                            last_ticks.clear();
                            defer_daily_ref = true;
                        }
                        DriverCommand::SyncState => {
                            if let Some(c) = rust_client.as_mut() {
                                match sync_rust_primary_state(
                                    c,
                                    &mut rust_positions,
                                    &mut rust_orders,
                                    &mut last_sent_acct,
                                    &mut last_sent_positions,
                                    &mut last_sent_orders,
                                    &mut rust_sym_specs,
                                    &event_tx,
                                    &bg_alarms_thread,
                                ) {
                                    Err(err) => {
                                        if is_pipe_transport_error(&err) || !c.is_connected() {
                                            trigger_pipe_err = Some(err);
                                        }
                                    }
                                    Ok(changed) => {
                                        last_rust_state_sync = Instant::now();
                                        if changed {
                                            ctx.request_repaint();
                                        }
                                    }
                                }
                            }
                        }
                        DriverCommand::GetBars {
                            request_id,
                            symbol,
                            timeframe,
                            count,
                            start_pos,
                        } if rust_client.is_some() => {
                            defer_daily_ref = true;
                            let c = rust_client.as_mut().unwrap();
                            let prev_attempt = pending_rust_bars
                                .iter()
                                .find(|t| {
                                    t.symbol == symbol
                                        && t.timeframe == timeframe
                                        && t.start_pos == start_pos
                                        && t.prev_sig.is_none()
                                })
                                .map(|t| t.attempt)
                                .unwrap_or(0);
                            pending_rust_bars.retain(|t| {
                                !(t.symbol == symbol
                                    && t.timeframe == timeframe
                                    && t.start_pos == start_pos)
                            });
                            match fetch_bars_via_rust(
                                c,
                                &mut rust_symbols,
                                &sym_ctx,
                                &timed_out_symbols,
                                &mut rust_agg_cursors,
                                &request_id,
                                &symbol,
                                &timeframe,
                                count,
                                start_pos,
                            ) {
                                Ok((bars, digits, has_more)) => {
                                    if bars.is_empty() && start_pos > 0 {
                                        let _ = event_tx.send(DriverEvent::Bars {
                                            request_id,
                                            symbol,
                                            timeframe,
                                            digits,
                                            start_pos,
                                            has_more: false,
                                            bars: Vec::new(),
                                        });
                                        ctx.request_repaint();
                                    } else if bars.is_empty() {
                                        let next_attempt = prev_attempt + 1;
                                        if next_attempt <= 8 {
                                            let delay = if next_attempt <= 3 {
                                                Duration::from_millis(300)
                                            } else {
                                                Duration::from_millis(750)
                                            };
                                            pending_rust_bars.push(PendingRustBarTask {
                                                request_id,
                                                symbol,
                                                timeframe,
                                                count,
                                                start_pos,
                                                attempt: next_attempt,
                                                due: Instant::now() + delay,
                                                prev_sig: None,
                                            });
                                            if pending_rust_bars.len() > 8 {
                                                pending_rust_bars.remove(0);
                                            }
                                        } else if start_pos > 0 {
                                            let _ = event_tx.send(DriverEvent::Bars {
                                                request_id,
                                                symbol,
                                                timeframe,
                                                digits,
                                                start_pos,
                                                has_more: false,
                                                bars: Vec::new(),
                                            });
                                        } else {
                                            let _ = event_tx.send(DriverEvent::Error {
                                                request_id,
                                                message: format!(
                                                    "No {timeframe} candles available for {symbol}"
                                                ),
                                            });
                                        }
                                    } else {
                                        let sig = (
                                            bars.len(),
                                            bars.first().map(|b| b.time).unwrap_or(0),
                                            bars.last().map(|b| b.time).unwrap_or(0),
                                        );
                                        let _ = event_tx.send(DriverEvent::Bars {
                                            request_id: request_id.clone(),
                                            symbol: symbol.clone(),
                                            timeframe: timeframe.clone(),
                                            digits,
                                            start_pos,
                                            has_more,
                                            bars,
                                        });
                                        if start_pos == 0 {
                                            pending_rust_bars.push(PendingRustBarTask {
                                                request_id,
                                                symbol,
                                                timeframe,
                                                count,
                                                start_pos,
                                                attempt: 1,
                                                due: Instant::now() + Duration::from_millis(1300),
                                                prev_sig: Some(sig),
                                            });
                                        }
                                        ctx.request_repaint();
                                    }
                                }
                                Err(err) => {
                                    if is_pipe_transport_error(&err) || !c.is_connected() {
                                        let _ = event_tx.send(DriverEvent::Error {
                                            request_id,
                                            message: err.clone(),
                                        });
                                        ctx.request_repaint();
                                        trigger_pipe_err = Some(err);
                                    } else {
                                        if is_symbol_unavailable_err(&err) {
                                            let _ = event_tx.send(DriverEvent::SymbolUnavailable {
                                                symbol: symbol.clone(),
                                            });
                                        }
                                        let _ = event_tx.send(DriverEvent::Error {
                                            request_id,
                                            message: err,
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                        DriverCommand::GetDeals { request_id, from_ts, to_ts }
                            if rust_client.is_some() =>
                        {
                            let c = rust_client.as_mut().unwrap();
                            match c.fetch_history_deals_limited(from_ts, to_ts, usize::MAX) {
                                Ok(deals) => {
                                    let _ = event_tx.send(DriverEvent::History {
                                        request_id,
                                        deals,
                                        orders: Vec::new(),
                                    });
                                    ctx.request_repaint();
                                }
                                Err(e) => {
                                    if is_pipe_transport_error(&e) {
                                        trigger_pipe_err = Some(e);
                                    } else {
                                        let _ = event_tx.send(DriverEvent::Error {
                                            request_id,
                                            message: format!("GetDeals failed: {e}"),
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                        DriverCommand::GetHistory { request_id, days }
                            if rust_client.is_some() =>
                        {
                            let c = rust_client.as_mut().unwrap();
                            let now_dt = chrono::Local::now();
                            let to_ts = (now_dt + chrono::Duration::days(2)).timestamp();
                            let from_ts = if days == 0 {
                                let midnight = now_dt
                                    .date_naive()
                                    .and_hms_opt(0, 0, 0)
                                    .unwrap()
                                    .and_local_timezone(chrono::Local)
                                    .single()
                                    .unwrap_or(now_dt);
                                // MT5 filters on server-clock stamps; pad a day either side of the
                                // offset and let the caller keep only deals of its local day.
                                midnight.timestamp() - 86_400
                            } else {
                                (now_dt - chrono::Duration::days(i64::from(days.max(1)))).timestamp()
                            };
                            match (
                                c.fetch_history_deals_range(from_ts, to_ts),
                                c.fetch_history_orders_range(from_ts, to_ts),
                            ) {
                                (Ok(deals), Ok(orders)) => {
                                    let _ = event_tx.send(DriverEvent::History {
                                        request_id,
                                        deals,
                                        orders,
                                    });
                                    ctx.request_repaint();
                                }
                                (Err(e), _) | (_, Err(e)) => {
                                    if is_pipe_transport_error(&e) {
                                        trigger_pipe_err = Some(e);
                                    } else {
                                        let _ = event_tx.send(DriverEvent::Error {
                                            request_id,
                                            message: format!("GetHistory failed: {e}"),
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }
                        DriverCommand::GetTerminalLogs { request_id, limit }
                            if rust_client.is_some() =>
                        {
                            let lim = limit.clamp(20, 300);
                            let (experts, journal) = if !rust_data_path.is_empty() {
                                let base = PathBuf::from(&rust_data_path);
                                (
                                    read_mt5_log_folder(&base.join("MQL5").join("Logs"), lim),
                                    read_mt5_log_folder(&base.join("Logs"), lim),
                                )
                            } else {
                                (Vec::new(), Vec::new())
                            };
                            let _ = event_tx.send(DriverEvent::TerminalLogs {
                                request_id,
                                experts,
                                journal,
                            });
                            ctx.request_repaint();
                        }
                        DriverCommand::GetSymbolInfo { request_id, symbol }
                            if rust_client.is_some() =>
                        {
                            let c = rust_client.as_mut().unwrap();
                            let resolved = sym_ctx.resolve(&symbol, &rust_symbols);
                            if !symbol_in_broker_list(&resolved, &rust_symbols)
                                || symbol_set_contains(&timed_out_symbols, &symbol)
                                || symbol_set_contains(&timed_out_symbols, &resolved)
                            {
                                let _ = event_tx.send(DriverEvent::SymbolUnavailable { symbol });
                                ctx.request_repaint();
                            } else {
                                match c.symbol_info(&resolved) {
                                Ok(si) => {
                                    let _ = event_tx.send(DriverEvent::SymbolSpec {
                                        request_id,
                                        symbol,
                                        digits: si.digits,
                                        tick_value: si.tick_value,
                                        tick_size: if si.tick_size > 0.0 { si.tick_size } else { si.point },
                                        volume_min: si.volume_min,
                                        volume_max: si.volume_max,
                                        volume_step: si.volume_step,
                                    });
                                    ctx.request_repaint();
                                }
                                Err(err) => {
                                    if err.to_ascii_lowercase().contains("timed out") {
                                        timed_out_symbols.insert(symbol.to_ascii_uppercase());
                                        timed_out_symbols.insert(resolved.to_ascii_uppercase());
                                        let _ = event_tx.send(DriverEvent::SymbolUnavailable {
                                            symbol,
                                        });
                                        ctx.request_repaint();
                                        trigger_pipe_err = Some(err);
                                    } else if is_pipe_transport_error(&err) {
                                        trigger_pipe_err = Some(err);
                                    } else if is_symbol_unavailable_err(&err) {
                                        let _ = event_tx.send(DriverEvent::SymbolUnavailable {
                                            symbol,
                                        });
                                        ctx.request_repaint();
                                    } else {
                                        let _ = event_tx.send(DriverEvent::Error {
                                            request_id,
                                            message: format!("GetSymbolInfo failed: {err}"),
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                            }
                        }
                        DriverCommand::ScanBrokerSymbols {
                            missing_symbol,
                            target_price,
                        } => {
                            if rust_client.is_some() {
                                let scan_exe = resolve_rust_target_exe(&target_terminal, &terminals);
                                let mut cached_syms = rust_symbols.clone();
                                let tx = event_tx.clone();
                                let repaint_ctx = ctx.clone();
                                std::thread::spawn(move || {
                                    let res = (|| -> Result<Vec<crate::protocol::BrokerSymbolCandidate>, String> {
                                        let mut scan_client = DirectMt5Client::connect_existing(
                                            &scan_exe,
                                            "BrokerScan",
                                            3_000,
                                        )?;
                                        scan_client.set_read_timeout(Some(Duration::from_secs(2)));
                                        scan_broker_symbols(
                                            &mut scan_client,
                                            &mut cached_syms,
                                            &missing_symbol,
                                            target_price,
                                        )
                                    })();
                                    match res {
                                        Ok(candidates) => {
                                            let _ = tx.send(DriverEvent::BrokerSymbolScanResult {
                                                missing_symbol,
                                                target_price,
                                                candidates,
                                                error: None,
                                            });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(DriverEvent::BrokerSymbolScanResult {
                                                missing_symbol,
                                                target_price,
                                                candidates: Vec::new(),
                                                error: Some(err),
                                            });
                                        }
                                    }
                                    repaint_ctx.request_repaint();
                                });
                            } else {
                                let _ = event_tx.send(DriverEvent::BrokerSymbolScanResult {
                                    missing_symbol,
                                    target_price,
                                    candidates: Vec::new(),
                                    error: Some("Not connected to MetaTrader 5.".into()),
                                });
                            }
                            ctx.request_repaint();
                        }
                        DriverCommand::PlaceOrder {
                            request_id,
                            symbol,
                            side,
                            order_kind,
                            volume,
                            price,
                            sl,
                            tp,
                            comment,
                        } if rust_client.is_some() => {
                            let c = rust_client.as_mut().unwrap();
                            let resolved = sym_ctx.resolve(&symbol, &rust_symbols);
                            let is_buy = side.eq_ignore_ascii_case("BUY");
                            let res = if order_kind.eq_ignore_ascii_case("MARKET") {
                                c.open_market(
                                    &resolved,
                                    if is_buy { POS_TYPE_BUY } else { POS_TYPE_SELL },
                                    volume,
                                    sl,
                                    tp,
                                    30,
                                    MAGIC_MULTI_TRADER,
                                    &comment,
                                )
                            } else {
                                let ord_type = match (order_kind.to_uppercase().as_str(), is_buy) {
                                    ("LIMIT", true) => ORDER_TYPE_BUY_LIMIT,
                                    ("LIMIT", false) => ORDER_TYPE_SELL_LIMIT,
                                    (_, true) => ORDER_TYPE_BUY_STOP,
                                    (_, false) => ORDER_TYPE_SELL_STOP,
                                };
                                c.place_pending(
                                    &resolved,
                                    ord_type,
                                    volume,
                                    price,
                                    sl,
                                    tp,
                                    MAGIC_MULTI_TRADER,
                                    &comment,
                                )
                            };
                            if is_pipe_transport_error(&res.error) {
                                trigger_pipe_err = Some(res.error.clone());
                            }
                            let _ = event_tx.send(DriverEvent::TradeResult {
                                request_id,
                                ok: res.ok,
                                retcode: res.retcode.max(0) as u32,
                                deal: if res.deal > 0 { res.deal as u64 } else { res.pos_id.max(0) as u64 },
                                order: res.order.max(0) as u64,
                                price: if res.price > 0.0 { res.price } else { price },
                                volume: if res.volume > 0.0 { res.volume } else { volume },
                                comment: if !res.error.is_empty() {
                                    res.error
                                } else {
                                    res.ret_comment
                                },
                            });
                            fast_sync_until = Instant::now() + Duration::from_secs(2);
                            last_rust_state_sync = Instant::now() - Duration::from_secs(5);
                            ctx.request_repaint();
                        }
                        DriverCommand::ModifyPosition {
                            request_id,
                            ticket,
                            sl,
                            tp,
                        } if rust_client.is_some() => {
                            let c = rust_client.as_mut().unwrap();
                            if let Some(pos) = rust_positions.iter().find(|p| p.ticket == ticket as i64) {
                                let res = c.modify_sltp(pos.ticket, &pos.symbol, sl, tp);
                                if is_pipe_transport_error(&res.error) {
                                    trigger_pipe_err = Some(res.error.clone());
                                }
                                let _ = event_tx.send(DriverEvent::TradeResult {
                                    request_id,
                                    ok: res.ok,
                                    retcode: res.retcode.max(0) as u32,
                                    deal: ticket,
                                    order: 0,
                                    price: 0.0,
                                    volume: pos.volume,
                                    comment: if !res.error.is_empty() {
                                        res.error
                                    } else {
                                        res.ret_comment
                                    },
                                });
                            } else {
                                let _ = event_tx.send(DriverEvent::Error {
                                    request_id,
                                    message: format!("Position #{ticket} not found"),
                                });
                            }
                            fast_sync_until = Instant::now() + Duration::from_secs(2);
                            last_rust_state_sync = Instant::now() - Duration::from_secs(5);
                            ctx.request_repaint();
                        }
                        DriverCommand::ModifyOrder {
                            request_id,
                            ticket,
                            price,
                            sl,
                            tp,
                        } if rust_client.is_some() => {
                            let c = rust_client.as_mut().unwrap();
                            if let Some(ord) = rust_orders.iter().find(|o| o.ticket == ticket as i64) {
                                let target_price = if price > 0.0 { price } else { ord.open_price };
                                let res = c.modify_pending(ord.ticket, &ord.symbol, target_price, sl, tp);
                                if is_pipe_transport_error(&res.error) {
                                    trigger_pipe_err = Some(res.error.clone());
                                }
                                let _ = event_tx.send(DriverEvent::TradeResult {
                                    request_id,
                                    ok: res.ok,
                                    retcode: res.retcode.max(0) as u32,
                                    deal: 0,
                                    order: ticket,
                                    price: target_price,
                                    volume: ord.volume,
                                    comment: if !res.error.is_empty() {
                                        res.error
                                    } else {
                                        res.ret_comment
                                    },
                                });
                            } else {
                                let _ = event_tx.send(DriverEvent::Error {
                                    request_id,
                                    message: format!("Pending order #{ticket} not found"),
                                });
                            }
                            fast_sync_until = Instant::now() + Duration::from_secs(2);
                            last_rust_state_sync = Instant::now() - Duration::from_secs(5);
                            ctx.request_repaint();
                        }
                        DriverCommand::ClosePosition {
                            request_id,
                            ticket,
                            volume,
                        } if rust_client.is_some() => {
                            let c = rust_client.as_mut().unwrap();
                            if let Some(pos) = rust_positions.iter().find(|p| p.ticket == ticket as i64) {
                                let close_vol = if volume > 0.0 { volume } else { pos.volume };
                                let res = c.close_position(
                                    pos.ticket,
                                    &pos.symbol,
                                    pos.pos_type,
                                    close_vol,
                                    30,
                                    MAGIC_MULTI_TRADER,
                                );
                                if is_pipe_transport_error(&res.error) {
                                    trigger_pipe_err = Some(res.error.clone());
                                }
                                let _ = event_tx.send(DriverEvent::TradeResult {
                                    request_id,
                                    ok: res.ok,
                                    retcode: res.retcode.max(0) as u32,
                                    deal: ticket,
                                    order: 0,
                                    price: 0.0,
                                    volume: close_vol,
                                    comment: if !res.error.is_empty() {
                                        res.error
                                    } else {
                                        res.ret_comment
                                    },
                                });
                            } else {
                                let _ = event_tx.send(DriverEvent::Error {
                                    request_id,
                                    message: format!("Position #{ticket} not found"),
                                });
                            }
                            fast_sync_until = Instant::now() + Duration::from_secs(2);
                            last_rust_state_sync = Instant::now() - Duration::from_secs(5);
                            ctx.request_repaint();
                        }
                        DriverCommand::CancelOrder { request_id, ticket }
                            if rust_client.is_some() =>
                        {
                            let c = rust_client.as_mut().unwrap();
                            let res = c.cancel_pending(ticket as i64);
                            if is_pipe_transport_error(&res.error) {
                                trigger_pipe_err = Some(res.error.clone());
                            }
                            let _ = event_tx.send(DriverEvent::TradeResult {
                                request_id,
                                ok: res.ok,
                                retcode: res.retcode.max(0) as u32,
                                deal: 0,
                                order: ticket,
                                price: 0.0,
                                volume: 0.0,
                                comment: if !res.error.is_empty() {
                                    res.error
                                } else {
                                    res.ret_comment
                                },
                            });
                            fast_sync_until = Instant::now() + Duration::from_secs(2);
                            last_rust_state_sync = Instant::now() - Duration::from_secs(5);
                            ctx.request_repaint();
                        }
                        DriverCommand::Ping => {}
                        other => {
                            match other {
                                DriverCommand::GetNews { request_id } => {
                                    let _ = event_tx.send(DriverEvent::News {
                                        request_id,
                                        items: Vec::new(),
                                        error: "MT5 news feed unavailable in NativeBridge.".into(),
                                    });
                                }
                                DriverCommand::GetCalendar { request_id } => {
                                    let _ = event_tx.send(DriverEvent::Calendar {
                                        request_id,
                                        items: Vec::new(),
                                        error: "MT5 calendar unavailable in NativeBridge.".into(),
                                    });
                                }
                                DriverCommand::GetCodebase { request_id } => {
                                    let _ = event_tx.send(DriverEvent::Codebase {
                                        request_id,
                                        items: Vec::new(),
                                    });
                                }
                                DriverCommand::PlaceOrder {
                                    request_id,
                                    price,
                                    volume,
                                    ..
                                } => {
                                    let _ = event_tx.send(DriverEvent::TradeResult {
                                        request_id,
                                        ok: false,
                                        retcode: 0,
                                        deal: 0,
                                        order: 0,
                                        price,
                                        volume,
                                        comment: "MT5 IPC pipe is not connected.".into(),
                                    });
                                    ctx.request_repaint();
                                }
                                _ => {}
                            }
                        }
                    },
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        shutdown_flag.store(true, Ordering::Relaxed);
                        break;
                    }
                }

                // Process deferred .hcc bar retries / initial backfill checks in Rust mode
                if trigger_pipe_err.is_none() && rust_client.is_some() && !pending_rust_bars.is_empty()
                {
                    let c = rust_client.as_mut().unwrap();
                    let now = Instant::now();
                    let mut next_tasks = Vec::new();
                    for mut task in pending_rust_bars.drain(..) {
                        if now < task.due {
                            next_tasks.push(task);
                            continue;
                        }
                        match fetch_bars_via_rust(
                            c,
                            &mut rust_symbols,
                            &sym_ctx,
                            &timed_out_symbols,
                            &mut rust_agg_cursors,
                            &task.request_id,
                            &task.symbol,
                            &task.timeframe,
                            task.count,
                            task.start_pos,
                        ) {
                            Ok((bars, digits, has_more)) => {
                                if task.prev_sig.is_none() {
                                    if bars.is_empty() {
                                        if task.attempt < 8 {
                                            task.attempt += 1;
                                            let delay = if task.attempt <= 3 {
                                                Duration::from_millis(300)
                                            } else {
                                                Duration::from_millis(750)
                                            };
                                            task.due = now + delay;
                                            next_tasks.push(task);
                                        } else if task.start_pos > 0 {
                                            let _ = event_tx.send(DriverEvent::Bars {
                                                request_id: task.request_id,
                                                symbol: task.symbol,
                                                timeframe: task.timeframe,
                                                digits,
                                                start_pos: task.start_pos,
                                                has_more: false,
                                                bars: Vec::new(),
                                            });
                                        } else {
                                            let _ = event_tx.send(DriverEvent::Error {
                                                request_id: task.request_id,
                                                message: format!(
                                                    "No {} candles available for {}",
                                                    task.timeframe, task.symbol
                                                ),
                                            });
                                        }
                                    } else {
                                        let _ = event_tx.send(DriverEvent::Bars {
                                            request_id: task.request_id,
                                            symbol: task.symbol,
                                            timeframe: task.timeframe,
                                            digits,
                                            start_pos: task.start_pos,
                                            has_more,
                                            bars,
                                        });
                                        ctx.request_repaint();
                                    }
                                } else if !bars.is_empty() {
                                    let new_sig = (
                                        bars.len(),
                                        bars.first().map(|b| b.time).unwrap_or(0),
                                        bars.last().map(|b| b.time).unwrap_or(0),
                                    );
                                    if Some(new_sig) != task.prev_sig {
                                        let _ = event_tx.send(DriverEvent::Bars {
                                            request_id: task.request_id,
                                            symbol: task.symbol,
                                            timeframe: task.timeframe,
                                            digits,
                                            start_pos: 0,
                                            has_more,
                                            bars,
                                        });
                                        ctx.request_repaint();
                                    }
                                }
                            }
                            Err(err) => {
                                if is_pipe_transport_error(&err) {
                                    trigger_pipe_err = Some(err);
                                    break;
                                }
                            }
                        }
                    }
                    pending_rust_bars = next_tasks;
                }

                if let Some(c) = rust_client.as_mut() {
                    if trigger_pipe_err.is_none() {
                        for req_sym in &subscribed_symbols {
                            let resolved = sym_ctx.resolve(req_sym, &rust_symbols);
                            if !symbol_in_broker_list(&resolved, &rust_symbols)
                                || symbol_set_contains(&timed_out_symbols, req_sym)
                                || symbol_set_contains(&timed_out_symbols, &resolved)
                            {
                                continue;
                            }
                            match c.symbol_tick(&resolved) {
                                Ok(mut t) => {
                                    let key = (t.bid, t.ask, t.time_msc);
                                    if last_ticks.get(req_sym).copied() != Some(key) {
                                        last_ticks.insert(req_sym.clone(), key);
                                        t.symbol = req_sym.clone();
                                        evaluate_bg_alarms(&bg_alarms_thread, &t, &ctx);
                                        let _ = event_tx.send(DriverEvent::Tick(t));
                                        ctx.request_repaint_after(Duration::from_millis(80));
                                    }
                                }
                                Err(e) => {
                                    if is_pipe_transport_error(&e) || !c.is_connected() {
                                        trigger_pipe_err = Some(e);
                                        break;
                                    }
                                }
                            }
                        }
                    }

                    let utc_day = std::time::SystemTime::now()
                        .duration_since(std::time::SystemTime::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs() / 86_400);
                    if daily_ref_key.0 != utc_day || daily_ref_key.1 != rust_data_path {
                        daily_ref_key = (utc_day, rust_data_path.clone());
                        daily_ref_due.clear();
                    }
                    // At most one symbol per loop pass, and defer when chart bars are queued.
                    let next = if defer_daily_ref || !pending_rust_bars.is_empty() {
                        None
                    } else {
                        subscribed_symbols.iter().find(|s| {
                            daily_ref_due
                                .get(*s)
                                .is_none_or(|due| due.is_some_and(|at| Instant::now() >= at))
                        })
                    };
                    if let Some(req_sym) = next.filter(|_| trigger_pipe_err.is_none()) {
                        let resolved = sym_ctx.resolve(req_sym, &rust_symbols);
                        if !symbol_in_broker_list(&resolved, &rust_symbols)
                            || symbol_set_contains(&timed_out_symbols, req_sym)
                            || symbol_set_contains(&timed_out_symbols, &resolved)
                        {
                            daily_ref_due.insert(req_sym.clone(), None);
                        } else {
                        let retry = Some(Instant::now() + Duration::from_secs(30));
                        let has_quotes = match c.symbol_info_no_select(&resolved) {
                            Ok(si) => !(si.bid <= 0.0 && si.ask <= 0.0 && si.tick_time == 0),
                            Err(e) => {
                                if is_pipe_transport_error(&e) || !c.is_connected() {
                                    trigger_pipe_err = Some(e);
                                }
                                false
                            }
                        };
                        if !has_quotes {
                            daily_ref_due.insert(req_sym.clone(), if trigger_pipe_err.is_some() { retry } else { None });
                        } else {
                        let select_err = c.symbol_select(&resolved, true).err().filter(|_| !c.is_connected());
                        let d1 = timeframe_to_mt5_code("D1");
                        let rates_res = if let Some(err) = select_err {
                            Err(err)
                        } else {
                            c.set_read_timeout(Some(Duration::from_secs(20)));
                            let res = c.copy_rates_from_pos(&resolved, d1, 0, 2);
                            c.set_read_timeout(Some(Duration::from_secs(8)));
                            res
                        };
                        let due = match rates_res {
                            Ok(rates) => {
                                let bars: Vec<BarItem> = rates
                                    .iter()
                                    .map(|b| BarItem {
                                        time: b.time,
                                        open: b.open,
                                        high: b.high,
                                        low: b.low,
                                        close: b.close,
                                        volume: b.volume,
                                    })
                                    .collect();
                                if let Some(ref_price) = daily_ref(&bars) {
                                    let _ = event_tx.send(DriverEvent::DailyRef {
                                        symbol: req_sym.clone(),
                                        ref_price,
                                    });
                                    ctx.request_repaint();
                                }
                                // Fewer than 2 bars: history may still be syncing.
                                if bars.len() >= 2 { None } else { retry }
                            }
                            Err(e) => {
                                if is_pipe_transport_error(&e) || !c.is_connected() {
                                    trigger_pipe_err = Some(e);
                                }
                                retry
                            }
                        };
                        daily_ref_due.insert(req_sym.clone(), due);
                        }
                        }
                    }

                    if trigger_pipe_err.is_none() {
                        let state_every = if Instant::now() < fast_sync_until {
                            Duration::from_millis(80)
                        } else {
                            Duration::from_millis(180)
                        };
                        if last_rust_state_sync.elapsed() >= state_every {
                            last_rust_state_sync = Instant::now();
                            match sync_rust_primary_state(
                                c,
                                &mut rust_positions,
                                &mut rust_orders,
                                &mut last_sent_acct,
                                &mut last_sent_positions,
                                &mut last_sent_orders,
                                &mut rust_sym_specs,
                                &event_tx,
                                &bg_alarms_thread,
                            ) {
                                Err(e) => {
                                    if is_pipe_transport_error(&e) || !c.is_connected() {
                                        trigger_pipe_err = Some(e);
                                    }
                                }
                                Ok(true) => {
                                    ctx.request_repaint_after(Duration::from_millis(100));
                                }
                                Ok(false) => {}
                            }
                        }
                    }

                    if let Some(err) = trigger_pipe_err {
                        rust_client = None;
                        let _ = event_tx.send(DriverEvent::IpcStatus {
                            connected: false,
                            terminal_path: target_terminal.clone(),
                            active_bridge: ActiveBridge::None,
                        });
                        let _ = event_tx.send(DriverEvent::Error {
                            request_id: String::new(),
                            message: format!("Rust pipe disconnected: {err}"),
                        });
                        ctx.request_repaint();
                    }
                }
            }

            drop(rust_client);
        });

        Self {
            cmd_tx,
            event_rx,
            shutdown,
            restart_req,
            last_selected_terminal,
            bg_alarms,
        }
    }

    pub(crate) fn sync_alarms(&self, alerts: &[crate::toolbox::PriceAlert], alarm_sound: bool) {
        if let Ok(mut guard) = self.bg_alarms.lock() {
            guard.alerts = alerts.to_vec();
            guard.alarm_sound = alarm_sound;
            guard.ringing.retain(|r| {
                alerts.iter().any(|a| a.id == r.alert_id && !a.enabled)
            });
        }
    }

    pub(crate) fn stop_ringing_alarm(&self, alert_id: u64) {
        if let Ok(mut guard) = self.bg_alarms.lock() {
            guard.ringing.retain(|r| r.alert_id != alert_id);
        }
    }

    pub(crate) fn clear_ringing_alarms(&self) {
        if let Ok(mut guard) = self.bg_alarms.lock() {
            guard.ringing.clear();
        }
    }

    pub(crate) fn take_fired_alarms(&self) -> Vec<BgFiredAlarm> {
        if let Ok(mut guard) = self.bg_alarms.lock() {
            std::mem::take(&mut guard.fired_events)
        } else {
            Vec::new()
        }
    }

    pub(crate) fn has_ringing_alarms(&self) -> bool {
        self.bg_alarms
            .lock()
            .map(|g| !g.ringing.is_empty())
            .unwrap_or(false)
    }

    pub fn request_restart(&self) {
        self.restart_req.store(true, Ordering::Release);
    }

    pub fn send(&self, cmd: &DriverCommand) {
        if let DriverCommand::SelectTerminal { path } = cmd {
            if let Ok(mut guard) = self.last_selected_terminal.lock() {
                *guard = Some(path.clone());
            }
            if let Ok(mut guard) = self.bg_alarms.lock() {
                guard.positions_initialized = false;
                guard.last_positions.clear();
                guard.notified_closed_tickets.clear();
            }
        }
        let _ = self.cmd_tx.send(cmd.clone());
    }
}

impl Drop for WorkerBridge {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_once_guard_and_target_resolution() {
        let exe = std::env::temp_dir().join(format!("amui_fake_{}.exe", std::process::id()));
        fs::write(&exe, b"x").unwrap();
        let mut set = HashSet::new();
        assert!(should_launch_terminal(&mut set, &exe));
        assert!(!should_launch_terminal(&mut set, &exe));
        let _ = fs::remove_file(&exe);
        assert!(!should_launch_terminal(&mut set, &exe.with_extension("missing")));

        let t = Mt5TerminalInfo { exe_path: "C:/a/terminal64.exe".into(), ..Default::default() };
        assert_eq!(resolve_rust_target_exe("  C:/b/terminal64.exe ", &[t.clone()]), "C:/b/terminal64.exe");
        assert_eq!(resolve_rust_target_exe("", &[t]), "C:/a/terminal64.exe");
        assert_eq!(resolve_rust_target_exe("", &[]), "");
    }

    #[test]
    fn startup_launch_exes_dedupes_and_respects_mode() {
        let extras = ["C:/b/terminal64.exe", " c:/A/terminal64.exe ", "", "C:/b/TERMINAL64.exe"];
        let got = startup_launch_exes(BridgeMode::NativeBridge, "C:/a/terminal64.exe", &extras);
        assert_eq!(got, vec!["C:/a/terminal64.exe", "C:/b/terminal64.exe"]);
        assert_eq!(startup_launch_exes(BridgeMode::NativeBridge, "", &extras).len(), 2);
    }

    #[test]
    fn create_mt5_account_copy_copies_executables_and_rejects_duplicates() {
        let base = std::env::temp_dir().join(format!("amui_mt5_copy_test_{}", std::process::id()));
        let src = base.join("src_mt5");
        let dest_root = base.join("appdata_terminals");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&src).unwrap();
        for f in ["terminal64.exe", "MetaEditor64.exe", "metatester64.exe"] {
            fs::write(src.join(f), b"stub").unwrap();
        }

        let info = create_mt5_account_copy_in(&src, &dest_root, "Account 2").unwrap();
        assert_eq!(info.label, "Account 2");
        assert!(dest_root.join("Account 2").join("terminal64.exe").is_file());
        assert!(dest_root.join("Account 2").join("MetaEditor64.exe").is_file());
        assert!(dest_root.join("Account 2").join("metatester64.exe").is_file());
        assert!(create_mt5_account_copy_in(&src, &dest_root, "Account 2").is_err());
        assert!(create_mt5_account_copy_in(&src, &dest_root, "   ").is_err());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn aggregate_bars_to_timeframe_handles_custom_buckets() {
        let bar = |time: i64, price: f64| BarItem {
            time,
            open: price,
            high: price + 1.0,
            low: price - 1.0,
            close: price + 0.5,
            volume: 10,
        };
        let check = |label: &str, times: &[i64], want_time: i64| {
            let tf = Timeframe::from_label(label).unwrap();
            let src: Vec<BarItem> =
                times.iter().enumerate().map(|(i, &t)| bar(t, 100.0 + i as f64)).collect();
            let (bars, _) = aggregate_bars_to_timeframe(&src, tf, 5, false);
            assert_eq!(bars.len(), 2, "{label}");
            let b = bars[0];
            let n = (times.len() - 1) as f64; // last source bar opens the next bucket
            assert_eq!(b.time, want_time, "{label}");
            assert_eq!((b.open, b.high), (100.0, 100.0 + n), "{label}");
            assert_eq!((b.low, b.close), (99.0, 99.5 + n), "{label}");
            assert_eq!(b.volume, 10 * n as u64, "{label}");
        };
        let m7: Vec<i64> = (0..8).map(|i| i * 60).collect();
        check("M7", &m7, 0);
        let h5: Vec<i64> = (0..6).map(|i| i * 3600).collect();
        check("H5", &h5, 0);
        check("D2", &[0, 86_400, 172_800], 0);
        // Jan, Feb, Mar, Apr 2024 -> Q1 + start of Q2.
        check("MN3", &[1_704_067_200, 1_706_745_600, 1_709_251_200, 1_711_929_600], 1_704_067_200);
        // Sunday-stamped W1 bars bucket to the following Monday.
        let tf = Timeframe::from_label("W2").unwrap();
        let sunday = 1_704_585_600; // 2024-01-07
        let weeks: Vec<BarItem> = (0..4).map(|i| bar(sunday + i * 604_800, 1.0)).collect();
        let (bars, _) = aggregate_bars_to_timeframe(&weeks, tf, 5, false);
        assert!(bars.iter().all(|b| bar_bucket_time(b.time, tf) == b.time));
        assert_eq!(bars.iter().map(|b| b.volume).sum::<u64>(), 40);
    }

    #[test]
    fn aggregate_m45_combines_ohlcv_buckets() {
        let base = 1796640300i64 - (1796640300i64 % 2700);
        let m15 = vec![
            BarItem { time: base - 900, open: 1.0, high: 1.1, low: 0.9, close: 1.05, volume: 10 },
            BarItem { time: base, open: 1.05, high: 1.2, low: 1.0, close: 1.15, volume: 20 },
            BarItem { time: base + 900, open: 1.15, high: 1.25, low: 1.1, close: 1.12, volume: 30 },
            BarItem { time: base + 1800, open: 1.12, high: 1.18, low: 1.08, close: 1.16, volume: 40 },
        ];
        let (bars, dropped) = aggregate_bars_to_timeframe(&m15, Timeframe::M45, 5, true);
        assert_eq!(dropped, 1);
        assert_eq!(bars.len(), 1);
        assert_eq!(bars[0].time, base);
        assert!((bars[0].open - 1.05).abs() < 1e-6);
        assert!((bars[0].high - 1.25).abs() < 1e-6);
        assert!((bars[0].low - 1.0).abs() < 1e-6);
        assert!((bars[0].close - 1.16).abs() < 1e-6);
        assert_eq!(bars[0].volume, 90);
    }

    #[test]
    fn trim_agg_overlap_drops_only_newest_overlap_and_keeps_older_bars() {
        let base = 1796640300i64 - (1796640300i64 % 2700);
        // 60 M15 bars = 20 M45 bars, oldest-to-newest.
        let rates: Vec<BarItem> = (0..60)
            .map(|i| BarItem {
                time: base + i * 900,
                open: 1.0,
                high: 1.0,
                low: 1.0,
                close: 1.0,
                volume: 1,
            })
            .collect();
        let (mut bars, _) = aggregate_bars_to_timeframe(&rates, Timeframe::M45, 5, false);
        assert_eq!(bars.len(), 20);
        // Previous page ended at cursor 90, and this page backed up by 30 (m15_start = 60).
        // The newest 30 M15 bars (10 M45 bars) overlap and must be trimmed, leaving the 10 older ones.
        trim_agg_overlap(&mut bars, &rates, Timeframe::M45, 60, Some(90));
        assert_eq!(bars.len(), 10);
        assert_eq!(bars[0].time, base);
        assert_eq!(bars[9].time, base + 9 * 2700);
    }

    #[test]
    fn terminal_ready_requires_connected_and_login() {
        assert!(terminal_ready_for_data(0, true).is_err());
        assert!(terminal_ready_for_data(12345, false).is_err());
        assert!(terminal_ready_for_data(0, false).is_err());
        assert!(terminal_ready_for_data(12345, true).is_ok());
    }

    #[test]
    fn detect_tp_sl_hit_identifies_buy_and_sell_exits() {
        let mut buy = crate::protocol::PositionItem {
            ticket: 1,
            symbol: "EURUSD".into(),
            side: "BUY".into(),
            volume: 0.1,
            open_price: 1.1000,
            current_price: 1.1020,
            sl: 1.0950,
            tp: 1.1100,
            profit: 20.0,
            swap: 0.0,
            open_time: 0,
            comment: String::new(),
            tick_value: 1.0,
            tick_size: 1e-5,
        };
        assert_eq!(detect_tp_sl_hit(&buy, Some((1.1100, 1.1102))), Some(crate::sound::TradeHitSoundKind::TakeProfit));
        assert_eq!(detect_tp_sl_hit(&buy, Some((1.0950, 1.0952))), Some(crate::sound::TradeHitSoundKind::StopLoss));
        assert_eq!(detect_tp_sl_hit(&buy, Some((1.1020, 1.1022))), None);

        buy.side = "SELL".into();
        buy.tp = 1.0950;
        buy.sl = 1.1050;
        assert_eq!(detect_tp_sl_hit(&buy, Some((1.0948, 1.0950))), Some(crate::sound::TradeHitSoundKind::TakeProfit));
        assert_eq!(detect_tp_sl_hit(&buy, Some((1.1048, 1.1050))), Some(crate::sound::TradeHitSoundKind::StopLoss));
        assert_eq!(detect_tp_sl_hit(&buy, Some((1.0998, 1.1000))), None);
    }

    #[test]
    fn bg_ringing_alarm_respects_repeat_times_limit() {
        let bg = Arc::new(Mutex::new(BackgroundAlarmState::default()));
        {
            let mut st = bg.lock().unwrap();
            st.alarm_sound = false;
            st.ringing.push(BgRingingAlarm {
                alert_id: 7,
                sound: crate::sound::AlarmSoundKind::Chime,
                repeat_mode: crate::toolbox::AlarmRepeatMode::Constant,
                remaining_plays: Some(2),
                next_play_at: Instant::now() - Duration::from_secs(1),
            });
        }
        tick_bg_ringing(&bg);
        assert_eq!(bg.lock().unwrap().ringing.len(), 1);
        assert_eq!(bg.lock().unwrap().ringing[0].remaining_plays, Some(1));

        bg.lock().unwrap().ringing[0].next_play_at = Instant::now() - Duration::from_secs(1);
        tick_bg_ringing(&bg);
        assert!(bg.lock().unwrap().ringing.is_empty());
    }
}
