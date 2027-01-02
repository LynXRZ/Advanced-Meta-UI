use eframe::egui;
use crate::multi_account::copier::engine::CopierEngine;
use crate::multi_account::copier::i18n::{tr, translate_row_status, translate_side, translate_status};
use crate::multi_account::copier::mt5_pipe::connect_pair_with_fallback;
use crate::multi_account::copier::types::{
    ActiveBridge, BridgeMode, CopierConfig, CopierSnapshotView, DiscoveredTerminal, Language,
    LotMode,
};
use crate::multi_account::copier::worker::discover_terminals;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

enum RunnerCmd {
    Stop,
    SetPaused(bool),
    SetPollMs(u64),
    SetGuardianLimits(bool, Option<f64>),
    SetTickSpecs(HashMap<String, (f64, f64)>),
}

struct SharedUiState {
    view: CopierSnapshotView,
    logs: Vec<String>,
    last_error: Option<String>,
    pending_notifications: Vec<(String, String)>,
}

impl Default for SharedUiState {
    fn default() -> Self {
        Self {
            view: CopierSnapshotView {
                status_text: "Stopped".to_string(),
                ..Default::default()
            },
            logs: Vec::new(),
            last_error: None,
            pending_notifications: Vec::new(),
        }
    }
}

/// Per-user data folder shared with Advanced Meta UI's own workspace config.
fn appdata_copy_trader_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| PathBuf::from(appdata).join("AdvancedMetaUI").join("CopyTrader"))
}

fn default_config_path() -> PathBuf {
    // 1. "./config.json" relative to the current working directory (manual dev runs).
    let local = PathBuf::from("config.json");
    if local.exists() {
        return local;
    }
    // 2. Next to the running exe (shared workspace target/ dir alongside advanced-meta-ui.exe).
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("config.json");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    // 3. Per-user AppData folder (created on first run if missing).
    if let Some(dir) = appdata_copy_trader_dir() {
        return dir.join("config.json");
    }
    local
}

fn load_initial_config(discovered: &[DiscoveredTerminal]) -> (CopierConfig, PathBuf) {
    let cfg_path = default_config_path();

    let mut cfg = if cfg_path.exists() {
        std::fs::read_to_string(&cfg_path)
            .ok()
            .and_then(|s| serde_json::from_str::<CopierConfig>(&s).ok())
            .unwrap_or_default()
    } else {
        CopierConfig::default()
    };

    if cfg.master_terminal_path.is_empty() && !discovered.is_empty() {
        cfg.master_terminal_path = discovered[0].exe_path.clone();
    }
    if cfg.copier_terminal_path.is_empty() && discovered.len() > 1 {
        cfg.copier_terminal_path = discovered[1].exe_path.clone();
    }
    if cfg.state_dir == "." || cfg.state_dir.is_empty() {
        if let Some(dir) = appdata_copy_trader_dir() {
            cfg.state_dir = dir.to_string_lossy().to_string();
        } else if let Some(parent) = cfg_path.parent() {
            if !parent.as_os_str().is_empty() {
                cfg.state_dir = parent.to_string_lossy().to_string();
            }
        }
    }
    (cfg, cfg_path)
}

/// Sanitizes a channel name the same way `CopierEngine::state_path` does, so filenames agree.
fn safe_channel_name(channel_name: &str) -> String {
    channel_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn status_path(state_dir: &str, channel_name: &str) -> PathBuf {
    Path::new(state_dir).join(format!("copier_status_{}.json", safe_channel_name(channel_name)))
}

/// Small JSON status snapshot polled by Advanced Meta UI's own UI — decoupled from
/// `CopierSnapshotView` so the two processes only need to agree on JSON shape, not types.
#[derive(serde::Serialize)]
struct CopyTraderStatusFile {
    running: bool,
    status_text: String,
    bridge_type: String,
    master_login: i64,
    master_balance: f64,
    master_equity: f64,
    master_currency: String,
    copier_login: i64,
    copier_balance: f64,
    copier_equity: f64,
    copier_currency: String,
    master_positions_count: usize,
    master_orders_count: usize,
    active_copied_count: usize,
    recent_logs: Vec<String>,
}

fn write_status_file(path: &Path, status: &CopyTraderStatusFile) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(status) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

fn write_disconnected_status(path: &Path, status_text: &str) {
    write_status_file(
        path,
        &CopyTraderStatusFile {
            running: false,
            status_text: status_text.to_string(),
            bridge_type: "None".to_string(),
            master_login: 0,
            master_balance: 0.0,
            master_equity: 0.0,
            master_currency: String::new(),
            copier_login: 0,
            copier_balance: 0.0,
            copier_equity: 0.0,
            copier_currency: String::new(),
            master_positions_count: 0,
            master_orders_count: 0,
            active_copied_count: 0,
            recent_logs: Vec::new(),
        },
    );
}

fn format_symbol_map(map: &HashMap<String, String>) -> String {
    let mut pairs: Vec<String> = map.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
    pairs.sort();
    pairs.join(";")
}

fn parse_symbol_map(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for part in raw.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            let kt = k.trim();
            let vt = v.trim();
            if !kt.is_empty() && !vt.is_empty() {
                map.insert(kt.to_string(), vt.to_string());
            }
        }
    }
    map
}

pub struct CopyTraderPanel {
    cfg: CopierConfig,
    cfg_path: PathBuf,
    symbol_map_text: String,
    magic_filter_text: String,
    discovered: Vec<DiscoveredTerminal>,
    show_settings: bool,
    shared: Arc<Mutex<SharedUiState>>,
    cmd_tx: Option<Sender<RunnerCmd>>,
    worker_thread: Option<JoinHandle<()>>,
    paused_new_entries: bool,
    guardian_blocked: bool,
    guardian_remaining_budget: Option<f64>,
    tick_specs: HashMap<String, (f64, f64)>,
    save_banner: Option<String>,
    /// Warning text set by the host app while Restricted Mode is on; blocks `start`.
    pub restricted: Option<String>,
}

impl CopyTraderPanel {
    pub fn new(show_settings: bool) -> Self {
        let discovered = discover_terminals();
        let (cfg, cfg_path) = load_initial_config(&discovered);
        let symbol_map_text = format_symbol_map(&cfg.symbol_map);
        let magic_filter_text = cfg
            .magic_filter
            .map(|v| v.to_string())
            .unwrap_or_default();

        Self {
            cfg,
            cfg_path,
            symbol_map_text,
            magic_filter_text,
            discovered,
            show_settings,
            shared: Arc::new(Mutex::new(SharedUiState::default())),
            cmd_tx: None,
            worker_thread: None,
            paused_new_entries: false,
            guardian_blocked: false,
            guardian_remaining_budget: None,
            tick_specs: HashMap::new(),
            save_banner: None,
            restricted: None,
        }
    }

    pub fn language(&self) -> Language {
        self.cfg.language
    }

    pub fn snapshot_view(&self) -> CopierSnapshotView {
        self.shared
            .lock()
            .map(|st| st.view.clone())
            .unwrap_or_default()
    }

    pub fn last_error(&self) -> Option<String> {
        self.shared
            .lock()
            .ok()
            .and_then(|st| st.last_error.clone())
    }

    /// Syncs discovered terminals and Master/Copier defaults from Multi Accounts so the user
    /// never has to re-scan or re-add terminals separately for Copy Trader.
    pub fn sync_terminals(
        &mut self,
        terminals: &[crate::worker::Mt5TerminalInfo],
        primary_exe: &str,
        preferred_slave: Option<&str>,
        multi_enabled: &HashMap<String, bool>,
    ) {
        let prev_master = self.cfg.master_terminal_path.clone();
        let prev_copier = self.cfg.copier_terminal_path.clone();
        self.discovered = terminals
            .iter()
            .map(|t| DiscoveredTerminal {
                exe_path: t.exe_path.clone(),
                folder: std::path::Path::new(&t.exe_path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| t.label.clone()),
            })
            .collect();

        let has_exe = |exe: &str| {
            !exe.is_empty()
                && terminals
                    .iter()
                    .any(|t| t.exe_path.eq_ignore_ascii_case(exe))
        };

        if has_exe(primary_exe) {
            self.cfg.master_terminal_path = primary_exe.to_string();
        } else if !has_exe(&self.cfg.master_terminal_path) {
            if let Some(first) = terminals.first() {
                self.cfg.master_terminal_path = first.exe_path.clone();
            }
        }

        if let Some(slave) = preferred_slave.filter(|s| has_exe(s)) {
            self.cfg.copier_terminal_path = slave.to_string();
        } else if !has_exe(&self.cfg.copier_terminal_path)
            || self
                .cfg
                .copier_terminal_path
                .eq_ignore_ascii_case(&self.cfg.master_terminal_path)
            || !multi_enabled
                .get(&self.cfg.copier_terminal_path)
                .copied()
                .unwrap_or(true)
        {
            if let Some(slave) = terminals.iter().find(|t| {
                !t.exe_path.eq_ignore_ascii_case(&self.cfg.master_terminal_path)
                    && multi_enabled.get(&t.exe_path).copied().unwrap_or(true)
            }) {
                self.cfg.copier_terminal_path = slave.exe_path.clone();
            } else {
                self.cfg.copier_terminal_path.clear();
            }
        }

        let pair_changed = !prev_master.eq_ignore_ascii_case(&self.cfg.master_terminal_path)
            || !prev_copier.eq_ignore_ascii_case(&self.cfg.copier_terminal_path);
        if pair_changed && self.is_running() {
            self.stop();
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.cfg.enabled = enabled;
    }

    pub fn has_valid_pair(&self) -> bool {
        !self.cfg.master_terminal_path.is_empty()
            && !self.cfg.copier_terminal_path.is_empty()
            && !self
                .cfg
                .master_terminal_path
                .eq_ignore_ascii_case(&self.cfg.copier_terminal_path)
    }

    /// Syncs an additional slave `CopyTraderPanel` with the primary template rules and master/slave paths.
    pub fn sync_as_slave(&mut self, master_exe: &str, slave_exe: &str, template: &CopyTraderPanel) {
        self.discovered = template.discovered.clone();
        self.restricted = template.restricted.clone();
        // Every rule comes from the template; only per-slave identity stays our own.
        let mut cfg = template.cfg.clone();
        cfg.enabled = true;
        cfg.copier_portable = self.cfg.copier_portable;
        cfg.symbol_map = self.cfg.symbol_map.clone(); // set per pair by set_symbol_map
        // Give each extra slave its own channel name so state files never collide.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in slave_exe.to_lowercase().as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        cfg.channel_name = format!("slave_{h:016x}");
        cfg.master_terminal_path = master_exe.to_string();
        cfg.copier_terminal_path = slave_exe.to_string();
        // Poll interval and language apply without a restart.
        let mut old = self.cfg.clone();
        old.poll_interval_ms = cfg.poll_interval_ms;
        old.language = cfg.language;
        let rules_changed = serde_json::to_value(&old).ok() != serde_json::to_value(&cfg).ok();

        self.magic_filter_text = cfg.magic_filter.map(|v| v.to_string()).unwrap_or_default();
        let poll_ms = cfg.poll_interval_ms;
        cfg.poll_interval_ms = self.cfg.poll_interval_ms;
        self.cfg = cfg;
        self.set_poll_interval_ms(poll_ms);
        if rules_changed && self.is_running() {
            self.stop();
        }
    }

    /// Renders compact auto-copy rule settings inline inside Multi Accounts.
    pub fn render_auto_copy_rules(
        &mut self,
        ui: &mut egui::Ui,
        app_lang: crate::i18n::Language,
    ) {
        let lang = match app_lang {
            crate::i18n::Language::English => Language::English,
            crate::i18n::Language::Turkish => Language::Turkish,
            crate::i18n::Language::German => Language::German,
            crate::i18n::Language::French => Language::French,
            crate::i18n::Language::Spanish => Language::Spanish,
            crate::i18n::Language::Italian => Language::Italian,
            crate::i18n::Language::Portuguese => Language::Portuguese,
            crate::i18n::Language::Hindi => Language::Hindi,
            crate::i18n::Language::Russian => Language::Russian,
            crate::i18n::Language::Urdu => Language::Urdu,
        };
        if self.cfg.language != lang {
            self.cfg.language = lang;
            self.save_config();
        }
        let s = tr(lang);
        let running = self.is_running();
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.small(s.lot_sizing_mode);
            egui::ComboBox::from_id_salt("ma_auto_copy_lot")
                .selected_text(self.cfg.lot_mode.label_lang(lang))
                .show_ui(ui, |ui| {
                    for mode in [
                        LotMode::ProportionalEquity,
                        LotMode::ProportionalBalance,
                        LotMode::Multiplier,
                        LotMode::Fixed,
                    ] {
                        if ui
                            .selectable_label(self.cfg.lot_mode == mode, mode.label_lang(lang))
                            .clicked()
                        {
                            self.cfg.lot_mode = mode;
                            changed = true;
                        }
                    }
                });
        });
        let copier_pal = crate::theme::ThemePalette::for_theme(if ui.visuals().dark_mode {
            crate::theme::AppTheme::Dark
        } else {
            crate::theme::AppTheme::Light
        });
        if self.cfg.lot_mode == LotMode::Multiplier {
            ui.horizontal(|ui| {
                ui.small(s.risk_mult);
                if crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "copier_risk_mult_compact",
                    &copier_pal,
                    &mut self.cfg.risk_multiplier,
                    |v| egui::DragValue::new(v).speed(0.05).range(0.01..=100.0),
                    0.05,
                    0.01,
                    100.0,
                )
                .changed()
                {
                    changed = true;
                }
            });
        } else if self.cfg.lot_mode == LotMode::Fixed {
            ui.horizontal(|ui| {
                ui.small(s.fixed_lot);
                if crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "copier_fixed_lot_compact",
                    &copier_pal,
                    &mut self.cfg.fixed_lot,
                    |v| egui::DragValue::new(v).speed(0.01).range(0.01..=100.0),
                    0.01,
                    0.01,
                    100.0,
                )
                .changed()
                {
                    changed = true;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            changed |= ui.checkbox(&mut self.cfg.copy_sl_tp, s.copy_sltp).changed();
            changed |= ui
                .checkbox(&mut self.cfg.copy_pending_orders, s.copy_pending)
                .changed();
            changed |= ui
                .checkbox(&mut self.cfg.close_on_master_close, s.close_on_master)
                .changed();
            changed |= ui
                .checkbox(&mut self.cfg.copy_existing_on_start, s.copy_existing)
                .changed();
        });
        if changed {
            self.save_config();
            if running {
                self.stop();
            }
        }
    }

    pub fn poll_worker_finished(&mut self) {
        let thread_finished = self
            .worker_thread
            .as_ref()
            .map(|h| h.is_finished())
            .unwrap_or(false);
        if thread_finished {
            if let Some(h) = self.worker_thread.take() {
                let _ = h.join();
            }
            self.cmd_tx = None;
        }
    }

    fn apply_text_fields(&mut self) {
        self.cfg.symbol_map = parse_symbol_map(&self.symbol_map_text);
        let mf = self.magic_filter_text.trim();
        self.cfg.magic_filter = if mf.is_empty() {
            None
        } else {
            mf.parse::<i64>().ok()
        };
    }

    fn save_config(&mut self) {
        self.apply_text_fields();
        if let Some(parent) = self.cfg_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        match serde_json::to_string_pretty(&self.cfg) {
            Ok(json) => match std::fs::write(&self.cfg_path, json) {
                Ok(_) => self.save_banner = Some(format!("Saved {}", self.cfg_path.display())),
                Err(e) => self.save_banner = Some(format!("Save failed: {}", e)),
            },
            Err(e) => self.save_banner = Some(format!("Serialize failed: {}", e)),
        }
    }

    pub fn is_running(&self) -> bool {
        self.cmd_tx.is_some()
    }

    pub fn start(&mut self, ctx: &egui::Context) {
        if self.is_running() || !self.cfg.enabled {
            return;
        }
        // Never run two workers on one pair: retry once the stopped one has exited.
        if self.worker_thread.as_ref().is_some_and(|h| !h.is_finished()) {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        let s = tr(self.cfg.language);
        if let Some(msg) = &self.restricted {
            if let Ok(mut st) = self.shared.lock() {
                st.last_error = Some(msg.clone());
            }
            return;
        }
        self.apply_text_fields();
        if self.show_settings {
            self.save_config();
        }

        if self.cfg.master_terminal_path.trim().is_empty()
            || self.cfg.copier_terminal_path.trim().is_empty()
        {
            if let Ok(mut st) = self.shared.lock() {
                st.last_error = Some(s.select_both_err.to_string());
            }
            return;
        }
        if self.cfg.master_terminal_path.trim().eq_ignore_ascii_case(self.cfg.copier_terminal_path.trim()) {
            if let Ok(mut st) = self.shared.lock() {
                st.last_error = Some(s.diff_paths_err.to_string());
            }
            return;
        }

        let cfg = self.cfg.clone();
        let shared = Arc::clone(&self.shared);
        let repaint_ctx = ctx.clone();
        let (tx, rx): (Sender<RunnerCmd>, Receiver<RunnerCmd>) = mpsc::channel();
        let initial_pause = self.paused_new_entries;
        let initial_guardian = (self.guardian_blocked, self.guardian_remaining_budget);
        let initial_specs = self.tick_specs.clone();
        let status_file = status_path(&cfg.state_dir, &cfg.channel_name);

        if let Ok(mut st) = shared.lock() {
            st.last_error = None;
            st.view.running = true;
            st.view.bridge_type = ActiveBridge::None;
            st.view.status_text = "Connecting to MT5 terminals...".to_string();
        }

        let handle = thread::spawn(move || {
            let shared_log = Arc::clone(&shared);
            let ctx_log = repaint_ctx.clone();
            let (master, copier, active_bridge) = match connect_pair_with_fallback(&cfg, |msg| {
                if let Ok(mut st) = shared_log.lock() {
                    st.logs.push(msg);
                    if st.logs.len() > 500 {
                        let excess = st.logs.len() - 500;
                        st.logs.drain(0..excess);
                    }
                }
                ctx_log.request_repaint();
            }) {
                Ok(pair) => pair,
                Err(e) => {
                    let title = "Copy Trader — Account Closed".to_string();
                    let body = "Copy trader account is closed — paused until program opened.".to_string();
                    crate::multi_account::copier::notify::send_toast(&title, &body);
                    if let Ok(mut st) = shared.lock() {
                        st.last_error = Some(e.clone());
                        st.view.running = false;
                        st.view.bridge_type = ActiveBridge::None;
                        st.view.status_text = "Stopped (Master connect error)".to_string();
                        st.logs.push(format!("[ERROR] {}", e));
                        st.pending_notifications.push((title, body));
                    }
                    write_disconnected_status(&status_file, &format!("Stopped (Master connect error): {e}"));
                    repaint_ctx.request_repaint();
                    return;
                }
            };

            if let Ok(mut st) = shared.lock() {
                st.view.bridge_type = active_bridge;
            }
            repaint_ctx.request_repaint();

            let mut poll_ms = cfg.poll_interval_ms.clamp(10, 5000);
            let mut engine = CopierEngine::new(cfg, master, copier);
            engine.paused_new_entries = initial_pause;
            (engine.guardian_blocked, engine.guardian_remaining_budget) = initial_guardian;
            engine.tick_specs = initial_specs;

            if let Err(e) = engine.initialize() {
                if let Ok(mut st) = shared.lock() {
                    st.last_error = Some(e.clone());
                    st.view.running = false;
                    st.view.bridge_type = ActiveBridge::None;
                    st.view.status_text = "Stopped (Init error)".to_string();
                    st.logs.push(format!("[ERROR] {}", e));
                }
                write_disconnected_status(&status_file, &format!("Stopped (Init error): {e}"));
                repaint_ctx.request_repaint();
                return;
            }

            let mut last_status_write = std::time::Instant::now() - Duration::from_secs(10);
            let mut prev_status_text = String::new();
            let mut prev_running = false;
            let mut prev_master_pos = usize::MAX;
            let mut prev_copied = usize::MAX;
            loop {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        RunnerCmd::Stop => {
                            if let Ok(mut st) = shared.lock() {
                                st.view.running = false;
                                st.view.bridge_type = ActiveBridge::None;
                                st.view.status_text = "Stopped".to_string();
                                st.logs.push("[UI] Copier stopped cleanly.".to_string());
                            }
                            write_disconnected_status(&status_file, "Stopped");
                            repaint_ctx.request_repaint();
                            return;
                        }
                        RunnerCmd::SetPaused(p) => {
                            engine.paused_new_entries = p;
                        }
                        RunnerCmd::SetPollMs(ms) => {
                            poll_ms = ms.clamp(10, 5000);
                        }
                        RunnerCmd::SetGuardianLimits(blocked, budget) => {
                            engine.guardian_blocked = blocked;
                            engine.guardian_remaining_budget = budget;
                        }
                        RunnerCmd::SetTickSpecs(specs) => {
                            engine.tick_specs = specs;
                        }
                    }
                }

                engine.step();
                let new_logs = engine.drain_logs();
                let new_notifs = engine.drain_notifications();
                for (title, body) in &new_notifs {
                    crate::multi_account::copier::notify::send_toast(title, body);
                }
                let mut view = engine.last_view.clone();
                view.bridge_type = active_bridge;
                let ui_changed = !new_logs.is_empty()
                    || !new_notifs.is_empty()
                    || view.status_text != prev_status_text
                    || view.running != prev_running
                    || view.master_positions_count != prev_master_pos
                    || view.active_copied_count != prev_copied;
                if ui_changed {
                    prev_status_text = view.status_text.clone();
                    prev_running = view.running;
                    prev_master_pos = view.master_positions_count;
                    prev_copied = view.active_copied_count;
                }

                if let Ok(mut st) = shared.lock() {
                    st.view = view.clone();
                    if !new_notifs.is_empty() {
                        st.pending_notifications.extend(new_notifs);
                    }
                    if !new_logs.is_empty() {
                        st.logs.extend(new_logs);
                        if st.logs.len() > 500 {
                            let excess = st.logs.len() - 500;
                            st.logs.drain(0..excess);
                        }
                    }
                }

                if last_status_write.elapsed() >= Duration::from_millis(900) {
                    last_status_write = std::time::Instant::now();
                    let recent_logs = shared
                        .lock()
                        .map(|st| st.logs.iter().rev().take(20).rev().cloned().collect())
                        .unwrap_or_default();
                    write_status_file(
                        &status_file,
                        &CopyTraderStatusFile {
                            running: view.running,
                            status_text: view.status_text.clone(),
                            bridge_type: view.bridge_type.label_lang(Language::English).to_string(),
                            master_login: view.master_account.login,
                            master_balance: view.master_account.balance,
                            master_equity: view.master_account.equity,
                            master_currency: view.master_account.currency.clone(),
                            copier_login: view.copier_account.login,
                            copier_balance: view.copier_account.balance,
                            copier_equity: view.copier_account.equity,
                            copier_currency: view.copier_account.currency.clone(),
                            master_positions_count: view.master_positions_count,
                            master_orders_count: view.master_orders_count,
                            active_copied_count: view.active_copied_count,
                            recent_logs,
                        },
                    );
                }

                if ui_changed {
                    repaint_ctx.request_repaint();
                }
                thread::park_timeout(Duration::from_millis(poll_ms)); // stop() unparks
            }
        });

        self.cmd_tx = Some(tx);
        self.worker_thread = Some(handle);
        self.show_settings = false;
    }

    pub fn set_poll_interval_ms(&mut self, ms: u64) {
        let clamped = ms.clamp(10, 5000);
        if self.cfg.poll_interval_ms != clamped {
            self.cfg.poll_interval_ms = clamped;
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.send(RunnerCmd::SetPollMs(clamped));
            }
        }
    }

    /// Safe to call every frame; applies to a running worker and to the next `start`.
    pub fn set_guardian_limits(&mut self, blocked: bool, remaining_budget: Option<f64>) {
        if (self.guardian_blocked, self.guardian_remaining_budget) == (blocked, remaining_budget) {
            return;
        }
        self.guardian_blocked = blocked;
        self.guardian_remaining_budget = remaining_budget;
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(RunnerCmd::SetGuardianLimits(blocked, remaining_budget));
        }
    }

    pub fn drain_notifications(&self) -> Vec<(String, String)> {
        self.shared
            .lock()
            .map(|mut st| std::mem::take(&mut st.pending_notifications))
            .unwrap_or_default()
    }

    /// Copier symbol -> (tick_value, tick_size), needed for the remaining-budget check.
    pub fn set_tick_specs(&mut self, specs: HashMap<String, (f64, f64)>) {
        if self.tick_specs != specs {
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.send(RunnerCmd::SetTickSpecs(specs.clone()));
            }
            self.tick_specs = specs;
        }
    }

    pub fn set_symbol_map(&mut self, map: std::collections::HashMap<String, String>) {
        if self.cfg.symbol_map != map {
            let was_running = self.is_running();
            // Keep the text field in sync, else start() -> apply_text_fields() reverts the map and we restart every frame.
            self.symbol_map_text = format_symbol_map(&map);
            self.cfg.symbol_map = map;
            if was_running {
                self.stop();
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(RunnerCmd::Stop);
        }
        // Wait for the worker, but bounded so a hung terminal cannot freeze the UI. If it is
        // still busy the handle is kept and start() holds off until it exits.
        if let Some(h) = self.worker_thread.take() {
            h.thread().unpark();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while !h.is_finished() && std::time::Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            if h.is_finished() {
                let _ = h.join();
            } else {
                self.worker_thread = Some(h);
            }
        }
        if let Ok(mut st) = self.shared.lock() {
            st.view.running = false;
            st.view.bridge_type = ActiveBridge::None;
            st.view.status_text = "Stopped".to_string();
        }
    }
}

impl Drop for CopyTraderPanel {
    fn drop(&mut self) {
        self.stop();
    }
}

impl CopyTraderPanel {
    /// Renders the Copy Trader UI inside any `egui::Ui`.
    /// Returns `true` if the user changed the Copy Trader language setting.
    pub fn render_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
    ) -> bool {
        self.poll_worker_finished();
        let mut lang_changed = false;

        let (view, logs, last_error) = {
            let st = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            (st.view.clone(), st.logs.clone(), st.last_error.clone())
        };

        let lang = self.cfg.language;
        let s = tr(lang);

        ui.horizontal(|ui| {
            ui.heading(s.app_title);
            ui.separator();

            let status_color = if !self.is_running() {
                egui::Color32::GRAY
            } else if view.status_text.starts_with("CONNECTED") {
                egui::Color32::from_rgb(60, 200, 110)
            } else if view.status_text.starts_with("PAUSED")
                || view.status_text.starts_with("WARNING")
            {
                egui::Color32::from_rgb(240, 180, 50)
            } else {
                egui::Color32::from_rgb(235, 85, 85)
            };

            let (dot_rect, _) =
                ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(dot_rect.center(), 4.5, status_color);
            ui.colored_label(status_color, translate_status(&view.status_text, lang));
            ui.separator();
            ui.label(s.bridge_type_lbl);
            let bridge_color = match view.bridge_type {
                ActiveBridge::None => egui::Color32::GRAY,
                ActiveBridge::Rust => egui::Color32::from_rgb(60, 200, 110),
                ActiveBridge::Python => egui::Color32::from_rgb(110, 175, 245),
                ActiveBridge::PythonFallback => egui::Color32::from_rgb(240, 180, 50),
            };
            ui.colored_label(bridge_color, view.bridge_type.label_lang(lang));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .selectable_label(self.show_settings, s.settings)
                    .clicked()
                {
                    self.show_settings = !self.show_settings;
                }

                if self.is_running() {
                    if ui.button(s.stop).clicked() {
                        self.stop();
                    }
                    let pause_lbl = if self.paused_new_entries {
                        s.resume_new
                    } else {
                        s.pause_new
                    };
                    if ui.button(pause_lbl).clicked() {
                        self.paused_new_entries = !self.paused_new_entries;
                        if let Some(ref tx) = self.cmd_tx {
                            let _ = tx.send(RunnerCmd::SetPaused(self.paused_new_entries));
                        }
                    }
                } else if ui
                    .add_enabled(self.cfg.enabled, egui::Button::new(s.start_copier))
                    .on_disabled_hover_text(s.enable_to_edit)
                    .clicked()
                {
                    self.start(ctx);
                }
            });
        });
        ui.separator();

        // Main switch: OFF stops the copier and locks every option below.
        ui.horizontal(|ui| {
            let was_on = self.cfg.enabled;
            ui.checkbox(&mut self.cfg.enabled, s.main_switch);
            let (txt, col) = if self.cfg.enabled {
                (s.main_switch_on, egui::Color32::from_rgb(60, 200, 110))
            } else {
                (s.main_switch_off, egui::Color32::GRAY)
            };
            ui.colored_label(col, txt);
            if was_on != self.cfg.enabled {
                if !self.cfg.enabled {
                    self.stop();
                }
                self.save_config();
            }
        });
        ui.separator();
        let is_active = self.cfg.enabled;

        {
            if let Some(err) = last_error {
                egui::Frame::group(ui.style())
                    .fill(egui::Color32::from_rgb(80, 25, 25))
                    .show(ui, |ui| {
                        ui.colored_label(
                            egui::Color32::from_rgb(255, 160, 160),
                            format!("{} {}", s.error_prefix, err),
                        );
                    });
                ui.add_space(6.0);
            }

            // Account Summary Cards
            ui.columns(2, |cols| {
                egui::Frame::group(cols[0].style()).show(&mut cols[0], |ui| {
                    ui.strong(s.master_account);
                    ui.separator();
                    let m = &view.master_account;
                    ui.label(format!("{} : {} ({})", s.login_broker, m.login, m.company));
                    ui.label(format!(
                        "{} : {:.2} / {:.2} {}",
                        s.balance_eq, m.balance, m.equity, m.currency
                    ));
                    ui.label(format!(
                        "{} : {} {} | {} {}",
                        s.open_pending,
                        view.master_positions_count,
                        s.pos_word,
                        view.master_orders_count,
                        s.ord_word
                    ));
                });

                egui::Frame::group(cols[1].style()).show(&mut cols[1], |ui| {
                    ui.strong(s.copier_account);
                    ui.separator();
                    let c = &view.copier_account;
                    ui.label(format!("{} : {} ({})", s.login_broker, c.login, c.company));
                    ui.label(format!(
                        "{} : {:.2} / {:.2} {}",
                        s.balance_eq, c.balance, c.equity, c.currency
                    ));
                    ui.label(format!(
                        "{} : {} ({:.4}x) | {}: {}",
                        s.lot_mode_lbl,
                        self.cfg.lot_mode.label_lang(lang),
                        view.current_ratio,
                        s.active_lbl,
                        view.active_copied_count
                    ));
                });
            });

            ui.add_space(8.0);

            if self.show_settings {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(s.configuration);
                        if self.is_running() {
                            ui.colored_label(
                                egui::Color32::from_rgb(240, 180, 50),
                                s.stop_to_edit,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(s.save_config).clicked() {
                                self.save_config();
                            }
                            if ui.button(s.scan_folders).clicked() {
                                self.discovered = discover_terminals();
                            }
                            if let Some(ref b) = self.save_banner {
                                ui.small(b);
                            }
                        });
                    });
                    ui.separator();

                    // Language switcher (always interactive, even while running)
                    ui.horizontal(|ui| {
                        ui.label(s.language_lbl);
                        let prev_lang = self.cfg.language;
                        egui::ComboBox::from_id_salt("ui_lang")
                            .selected_text(self.cfg.language.label())
                            .show_ui(ui, |ui| {
                                for l in Language::ALL {
                                    ui.selectable_value(&mut self.cfg.language, l, l.label());
                                }
                            });
                        if self.cfg.language != prev_lang {
                            lang_changed = true;
                            self.save_config();
                        }
                    });
                    ui.add_space(4.0);

                    let opts = ui.add_enabled_ui(is_active && !self.is_running(), |ui| {
                        egui::Grid::new("cfg_grid")
                            .num_columns(2)
                            .spacing([14.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(s.master_exe);
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("master_pick")
                                        .selected_text(s.pick_detected)
                                        .show_ui(ui, |ui| {
                                            for t in &self.discovered {
                                                if ui
                                                    .selectable_label(
                                                        self.cfg.master_terminal_path == t.exe_path,
                                                        &t.exe_path,
                                                    )
                                                    .clicked()
                                                {
                                                    self.cfg.master_terminal_path = t.exe_path.clone();
                                                }
                                            }
                                        });
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.cfg.master_terminal_path)
                                            .desired_width(360.0),
                                    );
                                    ui.checkbox(&mut self.cfg.master_portable, s.portable);
                                });
                                ui.end_row();

                                ui.label(s.copier_exe);
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("copier_pick")
                                        .selected_text(s.pick_detected)
                                        .show_ui(ui, |ui| {
                                            for t in &self.discovered {
                                                if ui
                                                    .selectable_label(
                                                        self.cfg.copier_terminal_path == t.exe_path,
                                                        &t.exe_path,
                                                    )
                                                    .clicked()
                                                {
                                                    self.cfg.copier_terminal_path = t.exe_path.clone();
                                                }
                                            }
                                        });
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.cfg.copier_terminal_path)
                                            .desired_width(360.0),
                                    );
                                    ui.checkbox(&mut self.cfg.copier_portable, s.portable);
                                });
                                ui.end_row();

                                ui.label(s.bridge_type_lbl);
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("bridge_mode")
                                        .selected_text(self.cfg.bridge_mode.label_lang(lang))
                                        .show_ui(ui, |ui| {
                                            for bm in [
                                                BridgeMode::Auto,
                                                BridgeMode::NativeBridge,
                                                BridgeMode::PythonOnly,
                                            ] {
                                                ui.selectable_value(
                                                    &mut self.cfg.bridge_mode,
                                                    bm,
                                                    bm.label_lang(lang),
                                                );
                                            }
                                        });
                                });
                                ui.end_row();

                                ui.label(s.lot_sizing_mode);
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("lot_mode")
                                        .selected_text(self.cfg.lot_mode.label_lang(lang))
                                        .show_ui(ui, |ui| {
                                            for mode in [
                                                LotMode::ProportionalEquity,
                                                LotMode::ProportionalBalance,
                                                LotMode::Multiplier,
                                                LotMode::Fixed,
                                            ] {
                                                ui.selectable_value(
                                                    &mut self.cfg.lot_mode,
                                                    mode,
                                                    mode.label_lang(lang),
                                                );
                                            }
                                        });
                                    let copier_pal = crate::theme::ThemePalette::for_theme(if ui.visuals().dark_mode {
                                        crate::theme::AppTheme::Dark
                                    } else {
                                        crate::theme::AppTheme::Light
                                    });
                                    ui.label(s.risk_mult);
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "copier_risk_mult",
                                        &copier_pal,
                                        &mut self.cfg.risk_multiplier,
                                        |v| egui::DragValue::new(v).speed(0.05).range(0.01..=100.0),
                                        0.05,
                                        0.01,
                                        100.0,
                                    );
                                    ui.label(s.fx_scale);
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "copier_fx_scale",
                                        &copier_pal,
                                        &mut self.cfg.master_to_copier_fx,
                                        |v| egui::DragValue::new(v).speed(0.01).range(0.01..=100.0),
                                        0.01,
                                        0.01,
                                        100.0,
                                    );
                                    ui.label(s.fixed_lot);
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "copier_fixed_lot",
                                        &copier_pal,
                                        &mut self.cfg.fixed_lot,
                                        |v| egui::DragValue::new(v).speed(0.01).range(0.01..=100.0),
                                        0.01,
                                        0.01,
                                        100.0,
                                    );
                                });
                                ui.end_row();

                                ui.label(s.symbol_mapping);
                                ui.horizontal(|ui| {
                                    ui.label(s.master_suffix);
                                    ui.add(egui::TextEdit::singleline(&mut self.cfg.master_suffix).desired_width(60.0));
                                    ui.label(s.copier_suffix);
                                    ui.add(egui::TextEdit::singleline(&mut self.cfg.copier_suffix).desired_width(60.0));
                                    ui.label(s.map_lbl);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.symbol_map_text)
                                            .hint_text("XAUUSD=GOLD;US30=DJ30")
                                            .desired_width(180.0),
                                    );
                                    ui.checkbox(&mut self.cfg.auto_match_symbol, s.auto_match);
                                });
                                ui.end_row();

                                ui.label(s.safety_filters);
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.cfg.copy_existing_on_start, s.copy_existing);
                                    ui.checkbox(&mut self.cfg.copy_sl_tp, s.copy_sltp);
                                    ui.checkbox(&mut self.cfg.copy_pending_orders, s.copy_pending);
                                    ui.checkbox(&mut self.cfg.close_on_master_close, s.close_on_master);
                                    ui.checkbox(&mut self.cfg.min_lot_clamp, s.min_lot_clamp);
                                });
                                ui.end_row();

                                ui.label(s.limits_bridge);
                                ui.horizontal(|ui| {
                                    let copier_pal = crate::theme::ThemePalette::for_theme(if ui.visuals().dark_mode {
                                        crate::theme::AppTheme::Dark
                                    } else {
                                        crate::theme::AppTheme::Light
                                    });
                                    ui.label(s.poll_ms);
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "copier_poll_ms",
                                        &copier_pal,
                                        &mut self.cfg.poll_interval_ms,
                                        |v| egui::DragValue::new(v).range(50..=5000),
                                        10.0,
                                        50.0,
                                        5000.0,
                                    );
                                    ui.label(s.slippage_pts);
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "copier_slippage",
                                        &copier_pal,
                                        &mut self.cfg.max_slippage_points,
                                        |v| egui::DragValue::new(v).range(0..=500),
                                        1.0,
                                        0.0,
                                        500.0,
                                    );
                                    ui.label(s.max_lot_cap);
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "copier_max_lot",
                                        &copier_pal,
                                        &mut self.cfg.max_lot_cap,
                                        |v| egui::DragValue::new(v).speed(0.1).range(0.0..=1000.0),
                                        0.1,
                                        0.0,
                                        1000.0,
                                    );
                                    ui.label(s.magic_filter);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.magic_filter_text)
                                            .hint_text(s.blank_all)
                                            .desired_width(80.0),
                                    );
                                });
                                ui.end_row();
                            });
                    });
                    if !is_active {
                        opts.response.on_hover_text(s.enable_to_edit);
                    }
                });
                ui.add_space(8.0);
            }

            // Active Positions Table
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.strong(s.synced_positions);
                ui.separator();
                if view.rows.is_empty() {
                    ui.weak(s.no_open_positions);
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("pos_scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            egui::Grid::new("pos_grid")
                                .striped(true)
                                .num_columns(10)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    for hdr in [
                                        s.col_master_id,
                                        s.col_m_symbol,
                                        s.col_side,
                                        s.col_m_lot,
                                        s.col_copier_id,
                                        s.col_c_symbol,
                                        s.col_c_lot,
                                        s.col_sl,
                                        s.col_tp,
                                        s.col_status,
                                    ] {
                                        ui.strong(hdr);
                                    }
                                    ui.end_row();

                                    for r in &view.rows {
                                        ui.label(r.master_pos_id.to_string());
                                        ui.label(&r.master_symbol);
                                        ui.label(translate_side(&r.side, lang));
                                        ui.label(format!("{:.2}", r.master_vol));
                                        ui.label(if r.copier_pos_id > 0 {
                                            r.copier_pos_id.to_string()
                                        } else {
                                            "-".to_string()
                                        });
                                        ui.label(if r.copier_symbol.is_empty() {
                                            "-"
                                        } else {
                                            &r.copier_symbol
                                        });
                                        ui.label(format!("{:.2}", r.copier_vol));
                                        ui.label(format!("{:.5}", r.sl));
                                        ui.label(format!("{:.5}", r.tp));
                                        ui.label(translate_row_status(&r.status, lang));
                                        ui.end_row();
                                    }
                                });
                        });
                }
            });

            ui.add_space(8.0);

            // Activity Log
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(s.activity_log);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(s.clear).clicked() {
                            if let Ok(mut st) = self.shared.lock() {
                                st.logs.clear();
                            }
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("log_scroll")
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if logs.is_empty() {
                            ui.weak(s.ready_msg);
                        } else {
                            for line in &logs {
                                ui.monospace(line);
                            }
                        }
                    });
            });
        }
        lang_changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(enabled: bool) -> CopyTraderPanel {
        CopyTraderPanel {
            cfg: CopierConfig { enabled, ..Default::default() },
            cfg_path: std::env::temp_dir().join("copy_trader_main_switch_test.json"),
            symbol_map_text: String::new(),
            magic_filter_text: String::new(),
            discovered: Vec::new(),
            show_settings: false,
            shared: Arc::new(Mutex::new(SharedUiState::default())),
            cmd_tx: None,
            worker_thread: None,
            paused_new_entries: false,
            guardian_blocked: false,
            guardian_remaining_budget: None,
            tick_specs: HashMap::new(),
            save_banner: None,
            restricted: None,
        }
    }

    #[test]
    fn disabled_main_switch_blocks_start() {
        let mut p = panel(false);
        p.cfg.master_terminal_path = "a".into();
        p.cfg.copier_terminal_path = "b".into();
        p.start(&egui::Context::default());
        assert!(!p.is_running());
        assert!(p.shared.lock().unwrap().last_error.is_none());
    }

    #[test]
    fn enabled_main_switch_reaches_start_validation() {
        let mut p = panel(true);
        p.start(&egui::Context::default());
        assert!(p.shared.lock().unwrap().last_error.is_some()); // empty paths rejected
    }

    #[test]
    fn enabled_flag_round_trips_and_defaults_on() {
        let json = serde_json::to_string(&CopierConfig { enabled: false, ..Default::default() }).unwrap();
        assert!(!serde_json::from_str::<CopierConfig>(&json).unwrap().enabled);
        assert!(serde_json::from_str::<CopierConfig>("{}").unwrap().enabled);
    }
}
