use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use crate::engine::CopierEngine;
use crate::i18n::{tr, translate_row_status, translate_side, translate_status};
use crate::icon::render_green_c_rgba;
use crate::mt5_pipe::connect_pair_with_fallback;
use crate::types::{
    ActiveBridge, BridgeMode, CopierConfig, CopierSnapshotView, DiscoveredTerminal, Language,
    LotMode,
};
use crate::worker::discover_terminals;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

enum RunnerCmd {
    Stop,
    SetPaused(bool),
}

struct SharedUiState {
    view: CopierSnapshotView,
    logs: Vec<String>,
    last_error: Option<String>,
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

fn stop_request_path(state_dir: &str) -> PathBuf {
    Path::new(state_dir).join("copier_stop_request.json")
}

fn show_request_path(state_dir: &str) -> PathBuf {
    Path::new(state_dir).join("copier_show_request.json")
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

struct ExternalSentinels {
    hwnd: Arc<AtomicIsize>,
    hidden_to_tray: Arc<AtomicBool>,
    stop_sentinel: PathBuf,
    show_sentinel: PathBuf,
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
    save_banner: Option<String>,
}

struct CopyTraderApp {
    panel: CopyTraderPanel,
    tray_icon: Option<TrayIcon>,
    tray_show_item: MenuItem,
    tray_exit_item: MenuItem,
    allow_exit: Arc<AtomicBool>,
    hidden_to_tray: Arc<AtomicBool>,
    hwnd: Arc<AtomicIsize>,
    menu_on_left_click: bool,
    /// On some Windows/winit combinations, `ViewportBuilder::with_visible(false)` at
    /// creation isn't enough on its own and the window still flashes visible for the
    /// first frame or two. Re-send `Visible(false)` for the first several frames after
    /// a `--start-minimized` launch as a belt-and-braces fix.
    startup_hide_frames: u8,
}

fn install_windows_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    if let Ok(segoe) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), Arc::new(egui::FontData::from_owned(segoe)));
        if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            list.insert(0, "segoe_ui".to_owned());
        }
    }

    if let Ok(consola) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), Arc::new(egui::FontData::from_owned(consola)));
        if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            list.insert(0, "consolas".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

fn extract_hwnd(cc: &eframe::CreationContext<'_>) -> isize {
    #[cfg(windows)]
    {
        if let Ok(handle) = cc.window_handle() {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                return win32.hwnd.get();
            }
        }
    }
    let _ = cc;
    0
}

fn is_window_minimized(hwnd: isize, hidden_to_tray: &AtomicBool) -> bool {
    if hidden_to_tray.load(Ordering::SeqCst) {
        return true;
    }
    #[cfg(windows)]
    {
        if hwnd != 0 {
            unsafe {
                if windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd as _) != 0 {
                    return true;
                }
            }
        }
    }
    let _ = hwnd;
    false
}

fn restore_window(ctx: &egui::Context, hwnd: isize, hidden_to_tray: &AtomicBool) {
    hidden_to_tray.store(false, Ordering::SeqCst);

    #[cfg(windows)]
    {
        if hwnd != 0 {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
                };
                if IsIconic(hwnd as _) != 0 {
                    ShowWindow(hwnd as _, SW_RESTORE);
                } else {
                    ShowWindow(hwnd as _, SW_SHOW);
                }
                SetForegroundWindow(hwnd as _);
            }
        }
    }
    let _ = hwnd;

    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

impl CopyTraderApp {
    fn new(cc: &eframe::CreationContext<'_>, start_minimized: bool) -> Self {
        install_windows_fonts(&cc.egui_ctx);

        let panel = CopyTraderPanel::new(!start_minimized);
        let lang = panel.language();

        let allow_exit = Arc::new(AtomicBool::new(false));
        let hidden_to_tray = Arc::new(AtomicBool::new(start_minimized));
        let hwnd_val = extract_hwnd(cc);
        let hwnd = Arc::new(AtomicIsize::new(hwnd_val));
        let mut tray_guard = None;

        let s = tr(lang);
        let tray_menu = Menu::new();
        let show_item = MenuItem::new(s.tray_show, true, None);
        let exit_item = MenuItem::new(s.tray_exit, true, None);
        let show_id = show_item.id().clone();
        let exit_id = exit_item.id().clone();
        let _ = tray_menu.append(&show_item);
        let _ = tray_menu.append(&PredefinedMenuItem::separator());
        let _ = tray_menu.append(&exit_item);

        let (rgba, w, h) = render_green_c_rgba(32);
        if let Ok(tray_img) = TrayIconImage::from_rgba(rgba, w, h) {
            if let Ok(built) = TrayIconBuilder::new()
                .with_menu(Box::new(tray_menu))
                .with_menu_on_left_click(true)
                .with_tooltip("Advanced Meta UI - Copy Trader")
                .with_icon(tray_img)
                .build()
            {
                tray_guard = Some(built);
            }
        }

        let ctx_tray = cc.egui_ctx.clone();
        let hidden_tray = Arc::clone(&hidden_to_tray);
        let hwnd_tray = Arc::clone(&hwnd);
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    let h = hwnd_tray.load(Ordering::SeqCst);
                    if is_window_minimized(h, &hidden_tray) {
                        restore_window(&ctx_tray, h, &hidden_tray);
                    }
                }
                _ => {}
            }
        }));

        let ctx_menu = cc.egui_ctx.clone();
        let allow_exit_menu = Arc::clone(&allow_exit);
        let hidden_menu = Arc::clone(&hidden_to_tray);
        let hwnd_menu = Arc::clone(&hwnd);
        MenuEvent::set_event_handler(Some(move |event: tray_icon::menu::MenuEvent| {
            if event.id == show_id {
                let h = hwnd_menu.load(Ordering::SeqCst);
                restore_window(&ctx_menu, h, &hidden_menu);
            } else if event.id == exit_id {
                allow_exit_menu.store(true, Ordering::SeqCst);
                let h = hwnd_menu.load(Ordering::SeqCst);
                restore_window(&ctx_menu, h, &hidden_menu);
                ctx_menu.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx_menu.request_repaint();
            }
        }));

        let mut app = Self {
            panel,
            tray_icon: tray_guard,
            tray_show_item: show_item,
            tray_exit_item: exit_item,
            allow_exit,
            hidden_to_tray,
            hwnd,
            menu_on_left_click: true,
            startup_hide_frames: if start_minimized { 15 } else { 0 },
        };
        // Auto-launched (e.g. standalone minimized) -> start copying immediately.
        if start_minimized {
            let sentinels = ExternalSentinels {
                hwnd: Arc::clone(&app.hwnd),
                hidden_to_tray: Arc::clone(&app.hidden_to_tray),
                stop_sentinel: stop_request_path(&app.panel.cfg.state_dir),
                show_sentinel: show_request_path(&app.panel.cfg.state_dir),
            };
            app.panel.start_with_sentinels(&cc.egui_ctx, Some(sentinels));
        }
        app
    }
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
            save_banner: None,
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
        self.start_with_sentinels(ctx, None);
    }

    fn start_with_sentinels(
        &mut self,
        ctx: &egui::Context,
        sentinels: Option<ExternalSentinels>,
    ) {
        if self.is_running() {
            return;
        }
        self.apply_text_fields();
        self.save_config();

        let s = tr(self.cfg.language);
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
                    crate::notify::send_toast(
                        "Copy Trader — Account Closed",
                        "Copy trader account is closed — paused until program opened.",
                    );
                    if let Ok(mut st) = shared.lock() {
                        st.last_error = Some(e.clone());
                        st.view.running = false;
                        st.view.bridge_type = ActiveBridge::None;
                        st.view.status_text = "Stopped (Master connect error)".to_string();
                        st.logs.push(format!("[ERROR] {}", e));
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

            let poll_ms = cfg.poll_interval_ms.max(50);
            let mut engine = CopierEngine::new(cfg, master, copier);
            engine.paused_new_entries = initial_pause;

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
                    }
                }

                // Standalone mode only: external process sentinel requests.
                if let Some(ref sent) = sentinels {
                    if sent.stop_sentinel.exists() {
                        let _ = std::fs::remove_file(&sent.stop_sentinel);
                        if let Ok(mut st) = shared.lock() {
                            st.view.running = false;
                            st.view.bridge_type = ActiveBridge::None;
                            st.view.status_text = "Stopped".to_string();
                            st.logs.push("[UI] Stop requested externally; exiting.".to_string());
                        }
                        write_disconnected_status(&status_file, "Stopped");
                        repaint_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        repaint_ctx.request_repaint();
                        return;
                    }
                    if sent.show_sentinel.exists() {
                        let _ = std::fs::remove_file(&sent.show_sentinel);
                        restore_window(
                            &repaint_ctx,
                            sent.hwnd.load(Ordering::SeqCst),
                            &sent.hidden_to_tray,
                        );
                    }
                }

                engine.step();
                let new_logs = engine.drain_logs();
                for (title, body) in engine.drain_notifications() {
                    crate::notify::send_toast(&title, &body);
                }
                let mut view = engine.last_view.clone();
                view.bridge_type = active_bridge;

                if let Ok(mut st) = shared.lock() {
                    st.view = view.clone();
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

                repaint_ctx.request_repaint();
                thread::sleep(Duration::from_millis(poll_ms));
            }
        });

        self.cmd_tx = Some(tx);
        self.worker_thread = Some(handle);
        self.show_settings = false;
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(RunnerCmd::Stop);
        }
        if let Some(handle) = self.worker_thread.take() {
            let _ = handle.join();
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

impl eframe::App for CopyTraderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Belt-and-braces: keep forcing the window hidden for the first several frames
        // after a --start-minimized launch, in case with_visible(false) at creation
        // didn't fully suppress the initial show on this platform.
        if self.startup_hide_frames > 0 {
            if self.hidden_to_tray.load(Ordering::SeqCst) {
                self.startup_hide_frames -= 1;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                ctx.request_repaint();
            } else {
                self.startup_hide_frames = 0;
            }
        }

        // Minimize to system tray when pressing the window 'X' button
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_exit.load(Ordering::SeqCst)
        {
            self.hidden_to_tray.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // When minimized or hidden to tray, left-click enters the app directly (disable left-click menu).
        // When open/visible, keep the existing left-click menu behavior.
        let h = self.hwnd.load(Ordering::SeqCst);
        let minimized_now = is_window_minimized(h, &self.hidden_to_tray)
            || ctx.input(|i| i.viewport().minimized == Some(true));
        let want_menu_on_left = !minimized_now;
        if want_menu_on_left != self.menu_on_left_click {
            if let Some(ref tray) = self.tray_icon {
                tray.set_show_menu_on_left_click(want_menu_on_left);
            }
            self.menu_on_left_click = want_menu_on_left;
        }

        self.panel.poll_worker_finished();

        egui::CentralPanel::default().show(ui, |ui| {
            let lang_changed = self.panel.render_ui(ui, &ctx, Some(&self.allow_exit));
            if lang_changed {
                let new_s = tr(self.panel.language());
                self.tray_show_item.set_text(new_s.tray_show);
                self.tray_exit_item.set_text(new_s.tray_exit);
            }
        });
    }
}

impl CopyTraderPanel {
    /// Renders the Copy Trader UI inside any `egui::Ui` (embedded window or standalone panel).
    /// Returns `true` if the user changed the Copy Trader language setting.
    pub fn render_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        allow_exit: Option<&Arc<AtomicBool>>,
    ) -> bool {
        self.poll_worker_finished();
        let mut lang_changed = false;

        let (view, logs, last_error) = {
            let st = self.shared.lock().unwrap();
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
                if let Some(flag) = allow_exit {
                    if ui.button(s.exit).clicked() {
                        flag.store(true, Ordering::SeqCst);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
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
                } else if ui.button(s.start_copier).clicked() {
                    self.start(ctx);
                }
            });
        });
        ui.separator();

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
                                for l in [Language::English, Language::Turkish] {
                                    ui.selectable_value(&mut self.cfg.language, l, l.label());
                                }
                            });
                        if self.cfg.language != prev_lang {
                            lang_changed = true;
                            self.save_config();
                        }
                    });
                    ui.add_space(4.0);

                    ui.add_enabled_ui(!self.is_running(), |ui| {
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
                                                BridgeMode::RustOnly,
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
                                    ui.label(s.risk_mult);
                                    ui.add(egui::DragValue::new(&mut self.cfg.risk_multiplier).speed(0.05).range(0.01..=100.0));
                                    ui.label(s.fx_scale);
                                    ui.add(egui::DragValue::new(&mut self.cfg.master_to_copier_fx).speed(0.01).range(0.01..=100.0));
                                    ui.label(s.fixed_lot);
                                    ui.add(egui::DragValue::new(&mut self.cfg.fixed_lot).speed(0.01).range(0.01..=100.0));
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
                                    ui.label(s.poll_ms);
                                    ui.add(egui::DragValue::new(&mut self.cfg.poll_interval_ms).range(50..=5000));
                                    ui.label(s.slippage_pts);
                                    ui.add(egui::DragValue::new(&mut self.cfg.max_slippage_points).range(0..=500));
                                    ui.label(s.max_lot_cap);
                                    ui.add(egui::DragValue::new(&mut self.cfg.max_lot_cap).speed(0.1).range(0.0..=1000.0));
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

pub fn run_gui(start_minimized: bool) -> eframe::Result<()> {

    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance_lock() {
        Some(guard) => guard,
        None => {
            if !start_minimized {
                notify_existing_instance();
            }
            return Ok(());
        }
    };

    let (rgba, width, height) = render_green_c_rgba(64);
    let app_icon = Arc::new(egui::IconData {
        rgba,
        width,
        height,
    });

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([960.0, 720.0])
        .with_min_inner_size([780.0, 560.0])
        .with_icon(app_icon);
    if start_minimized {
        // Never show the window at all (vs. create-then-hide, which can flash).
        viewport = viewport.with_visible(false);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Advanced Meta UI - Copy Trader",
        options,
        Box::new(move |cc| Ok(Box::new(CopyTraderApp::new(cc, start_minimized)))),
    )
}

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn acquire_single_instance_lock() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name = to_wide_null("Local\\AdvancedMetaUI_CopyTrader_SingleInstance");
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return Some(SingleInstanceGuard(std::ptr::null_mut()));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            windows_sys::Win32::Foundation::CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

#[cfg(windows)]
fn notify_existing_instance() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, IsWindowVisible, MessageBoxW, SetForegroundWindow, ShowWindow,
        MB_ICONINFORMATION, MB_OK, SW_RESTORE,
    };

    let title = to_wide_null("Advanced Meta UI - Copy Trader");
    let msg = to_wide_null(
        "Advanced Meta UI Copy Trader is already running.\nCheck your taskbar or system tray.",
    );

    unsafe {
        let existing = FindWindowW(std::ptr::null(), title.as_ptr());
        if !existing.is_null() && IsWindowVisible(existing) != 0 {
            if IsIconic(existing) != 0 {
                ShowWindow(existing, SW_RESTORE);
            }
            SetForegroundWindow(existing);
        }
        MessageBoxW(
            std::ptr::null_mut(),
            msg.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
