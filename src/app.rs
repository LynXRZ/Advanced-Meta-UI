use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{Local, Utc};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

use crate::chart::{
    compute_split_sizes, drag_split_pair, normalize_split_weights, render_chart, ChartLayout,
    ChartParams, ChartState, ChartStyle, SharedCrosshair,
};
use crate::config::{
    workspace_file_path, ChartHoverStyle, OrderKind, PaneConfig, RightDrawerTab, SavedDrawing,
    WorkspaceConfig,
};
use crate::drawings::{render_left_drawing_toolbar, ChartDrawing, LeftToolbarAction};
use crate::indicators::{
    infer_digits, merge_latest_bars, merge_tick_into_bars, prepend_historical_bars,
};
use crate::menubar::{render_mt5_menubar, MenuBarState, MenuCommand};
use crate::multi_account::{
    AccountSlotState, BroadcastLotMode, MultiAccountBridge, MultiCommand, MultiEvent,
};
use crate::protocol::{
    candle_countdown_seconds, format_candle_countdown, AccountPayload, ActiveBridge, BarItem,
    BridgeMode, CalendarItem, CodebaseItem, DriverCommand, DriverEvent, ExposureItem, HelloPayload,
    HistoryDealItem, HistoryOrderItem, NewsItem, OrderItem, PositionItem, TerminalLogLine,
    TickItem, Timeframe,
};
use crate::sound;
use crate::theme::{apply_native_window_theme, apply_theme, save_theme, AppTheme, ThemePalette};
use crate::toolbox::{
    render_toolbox, AlertCondition, LogEntry, MailboxMessage, PriceAlert, ToolboxAction,
    ToolboxData, ToolboxPanelAction, ToolboxTab, ToolboxUiState,
};
use crate::worker::{discover_mt5_terminals, Mt5TerminalInfo, WorkerBridge};

const DEFAULT_WATCHLIST: [&str; 5] = ["EURUSD", "GBPUSD", "USDJPY", "XAUUSD", "BTCUSD"];

fn alerts_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("alerts.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_alerts.json")
}

fn load_alerts() -> Vec<PriceAlert> {
    let path = alerts_file_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_alerts(alerts: &[PriceAlert]) {
    if let Ok(json) = serde_json::to_string_pretty(alerts) {
        let _ = fs::write(alerts_file_path(), json);
    }
}

fn watchlist_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("watchlist.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_watchlist.json")
}

fn load_watchlist() -> Vec<String> {
    let path = watchlist_file_path();
    if let Ok(s) = fs::read_to_string(path) {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&s) {
            return list;
        }
    }
    DEFAULT_WATCHLIST.iter().map(|s| (*s).to_string()).collect()
}

fn save_watchlist(watchlist: &[String]) {
    if let Ok(json) = serde_json::to_string_pretty(watchlist) {
        let _ = fs::write(watchlist_file_path(), json);
    }
}

fn clock_now() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

struct ChartPane {
    id: u64,
    symbol: String,
    timeframe: Timeframe,
    digits: usize,
    bars: Vec<BarItem>,
    loading_history: bool,
    has_more_history: bool,
    last_history_req_at: Instant,
    pending_bars_req: Option<(String, Instant)>,
    bars_error: Option<String>,
    symbol_filter: String,
    chart_state: ChartState,
    last_rect: Option<egui::Rect>,
}

impl ChartPane {
    fn new(id: u64, symbol: String, timeframe: Timeframe) -> Self {
        let digits = infer_digits(&symbol, None);
        Self {
            id,
            symbol,
            timeframe,
            digits,
            bars: Vec::new(),
            loading_history: false,
            has_more_history: true,
            last_history_req_at: Instant::now() - Duration::from_secs(10),
            pending_bars_req: None,
            bars_error: None,
            symbol_filter: String::new(),
            chart_state: ChartState::default(),
            last_rect: None,
        }
    }

    fn from_config(id: u64, cfg: &PaneConfig) -> Self {
        let mut pane = Self::new(id, cfg.symbol.clone(), cfg.timeframe);
        pane.chart_state.bar_spacing = cfg.bar_spacing.clamp(2.5, 42.0);
        pane.chart_state.right_offset_bars = cfg.right_offset_bars;
        pane.chart_state.auto_scroll = cfg.auto_scroll;
        pane.chart_state.chart_shift = cfg.chart_shift;
        pane.chart_state.auto_price_scale = cfg.auto_price_scale;
        pane.chart_state.manual_min_price = cfg.manual_min_price;
        pane.chart_state.manual_max_price = cfg.manual_max_price;
        pane.chart_state.drawings.lock_tool = cfg.lock_tool;
        pane.chart_state.drawings.show_drawings = cfg.show_drawings;
        for (sym, list) in &cfg.drawings_by_symbol {
            for sd in list {
                let did = pane.chart_state.drawings.alloc_id();
                let col = Color32::from_rgba_unmultiplied(
                    sd.color[0],
                    sd.color[1],
                    sd.color[2],
                    sd.color[3],
                );
                pane.chart_state.drawings.add_drawing(
                    sym,
                    ChartDrawing {
                        id: did,
                        color: col,
                        geometry: sd.geometry.clone(),
                    },
                );
            }
        }
        pane.chart_state.drawings.selected_id = None;
        pane
    }

    fn to_config(&self) -> PaneConfig {
        let mut drawings_by_symbol = HashMap::new();
        for (sym, list) in &self.chart_state.drawings.drawings_by_symbol {
            if !list.is_empty() {
                drawings_by_symbol.insert(
                    sym.clone(),
                    list.iter()
                        .map(|d| SavedDrawing {
                            color: d.color.to_array(),
                            geometry: d.geometry.clone(),
                        })
                        .collect(),
                );
            }
        }
        PaneConfig {
            symbol: self.symbol.clone(),
            timeframe: self.timeframe,
            bar_spacing: self.chart_state.bar_spacing,
            right_offset_bars: self.chart_state.right_offset_bars,
            auto_scroll: self.chart_state.auto_scroll,
            chart_shift: self.chart_state.chart_shift,
            auto_price_scale: self.chart_state.auto_price_scale,
            manual_min_price: self.chart_state.manual_min_price,
            manual_max_price: self.chart_state.manual_max_price,
            lock_tool: self.chart_state.drawings.lock_tool,
            show_drawings: self.chart_state.drawings.show_drawings,
            drawings_by_symbol,
        }
    }
}

pub struct AdvancedMetaApp {
    worker: WorkerBridge,
    multi_bridge: MultiAccountBridge,
    terminals: Vec<Mt5TerminalInfo>,
    selected_terminal: String,
    bridge_mode: BridgeMode,
    active_primary_bridge: ActiveBridge,
    multi_slots: Vec<AccountSlotState>,
    multi_enabled: HashMap<String, bool>,
    broadcast_all_accounts: bool,
    sync_linked_sltp_close: bool,
    broadcast_lot_mode: BroadcastLotMode,

    mt5_connected: bool,

    hello: Option<HelloPayload>,
    account: Option<AccountPayload>,
    watchlist: Vec<String>,
    watchlist_filter: String,
    custom_symbol_input: String,

    chart_layout: ChartLayout,
    chart_row_weights: Vec<f32>,
    chart_col_weights: Vec<Vec<f32>>,
    hover_row_weights: Vec<f32>,
    hover_col_weights: Vec<Vec<f32>>,
    last_hovered_pane: Option<usize>,
    last_hover_anim_at: Instant,
    hover_popup_pane: Option<usize>,
    hover_popup_rect: Option<egui::Rect>,
    panes: Vec<ChartPane>,
    active_pane: usize,
    ticks: HashMap<String, TickItem>,

    positions: Vec<PositionItem>,
    orders: Vec<OrderItem>,
    exposure: Vec<ExposureItem>,
    history_deals: Vec<HistoryDealItem>,
    history_orders: Vec<HistoryOrderItem>,
    history_days: u32,
    history_loading: bool,

    news: Vec<NewsItem>,
    news_error: String,
    news_loading: bool,

    calendar: Vec<CalendarItem>,
    calendar_error: String,
    calendar_loading: bool,

    codebase: Vec<CodebaseItem>,
    experts_logs: Vec<TerminalLogLine>,
    journal_logs: Vec<TerminalLogLine>,
    app_logs: Vec<LogEntry>,
    mailbox: Vec<MailboxMessage>,
    alerts: Vec<PriceAlert>,

    chart_style: ChartStyle,
    show_grid: bool,
    show_volume: bool,
    show_ema20: bool,
    show_ema50: bool,
    show_trade_lines: bool,
    chart_hover_mode: bool,
    chart_hover_style: ChartHoverStyle,
    hide_sensitive_info: bool,
    show_toolbar: bool,
    show_drawing_toolbar: bool,
    show_status_bar: bool,
    right_drawer: RightDrawerTab,
    right_drawer_width: f32,
    theme: AppTheme,
    alarm_sound: bool,
    show_order_window: bool,
    show_toolbox: bool,
    toolbox_minimized: bool,
    toolbox_height: f32,
    fullscreen: bool,
    show_about_modal: bool,
    show_settings_modal: bool,
    focus_watchlist_filter: bool,

    order_kind: OrderKind,
    order_volume: String,
    order_price: String,
    order_sl: String,
    order_tp: String,

    toolbox_state: ToolboxUiState,
    shared_crosshair: Option<SharedCrosshair>,
    next_id: u64,

    window_width: Option<f32>,
    window_height: Option<f32>,
    window_x: Option<f32>,
    window_y: Option<f32>,
    window_maximized: bool,
    pending_maximize: bool,
    native_theme_sync_frames: u8,
    last_saved_config_json: String,
    last_config_save_at: Instant,
    last_sent_sync_sig: String,
    server_clock_ref: Option<(i64, Instant)>,
}

impl AdvancedMetaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = WorkspaceConfig::load();
        let theme = cfg.theme;
        apply_theme(&cc.egui_ctx, theme);
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::HasWindowHandle as _;
            apply_native_window_theme(cc.window_handle(), theme);
        }

        let terminals = discover_mt5_terminals();
        let worker = WorkerBridge::start(
            cc.egui_ctx.clone(),
            cfg.bridge_mode,
            cfg.selected_terminal.clone(),
            terminals.clone(),
        );
        let multi_bridge =
            MultiAccountBridge::start(terminals.clone(), cfg.bridge_mode, cc.egui_ctx.clone());

        let mut multi_enabled = cfg.multi_enabled.clone();
        for t in &terminals {
            multi_enabled.entry(t.exe_path.clone()).or_insert(true);
        }

        let watchlist = load_watchlist();
        let mut next_id = 1u64;
        let panes: Vec<ChartPane> = cfg
            .panes
            .iter()
            .map(|p| {
                let id = next_id;
                next_id += 1;
                ChartPane::from_config(id, p)
            })
            .collect();

        let mut toolbox_state = ToolboxUiState::default();
        toolbox_state.active_tab = cfg.toolbox_tab;
        toolbox_state.col_widths = cfg.toolbox_col_widths.clone();
        if let Some(first_pane) = panes.get(cfg.active_pane.min(panes.len().saturating_sub(1))) {
            toolbox_state.alert_symbol = first_pane.symbol.clone();
        }

        let alerts = load_alerts();
        let next_id = next_id.max(alerts.iter().map(|a| a.id).max().unwrap_or(0) + 1);
        let initial_json = serde_json::to_string_pretty(&cfg).unwrap_or_default();

        Self {
            worker,
            multi_bridge,
            terminals,
            selected_terminal: cfg.selected_terminal,
            bridge_mode: cfg.bridge_mode,
            active_primary_bridge: ActiveBridge::None,
            multi_slots: Vec::new(),
            multi_enabled,
            broadcast_all_accounts: cfg.broadcast_all_accounts,
            sync_linked_sltp_close: cfg.sync_linked_sltp_close,
            broadcast_lot_mode: cfg.broadcast_lot_mode,
            mt5_connected: false,
            hello: None,
            account: None,
            watchlist,
            watchlist_filter: String::new(),
            custom_symbol_input: String::new(),
            chart_layout: cfg.chart_layout,
            chart_row_weights: cfg.chart_row_weights.clone(),
            chart_col_weights: cfg.chart_col_weights.clone(),
            hover_row_weights: cfg.chart_row_weights,
            hover_col_weights: cfg.chart_col_weights,
            last_hovered_pane: None,
            last_hover_anim_at: Instant::now(),
            hover_popup_pane: None,
            hover_popup_rect: None,
            panes,
            active_pane: cfg.active_pane,
            ticks: HashMap::new(),
            positions: Vec::new(),
            orders: Vec::new(),
            exposure: Vec::new(),
            history_deals: Vec::new(),
            history_orders: Vec::new(),
            history_days: cfg.history_days,
            history_loading: false,
            news: Vec::new(),
            news_error: String::new(),
            news_loading: false,
            calendar: Vec::new(),
            calendar_error: String::new(),
            calendar_loading: false,
            codebase: Vec::new(),
            experts_logs: Vec::new(),
            journal_logs: Vec::new(),
            app_logs: Vec::new(),
            mailbox: Vec::new(),
            alerts,
            chart_style: cfg.chart_style,
            show_grid: cfg.show_grid,
            show_volume: cfg.show_volume,
            show_ema20: cfg.show_ema20,
            show_ema50: cfg.show_ema50,
            show_trade_lines: cfg.show_trade_lines,
            chart_hover_mode: cfg.chart_hover_mode,
            chart_hover_style: cfg.chart_hover_style,
            hide_sensitive_info: cfg.hide_sensitive_info,
            show_toolbar: cfg.show_toolbar,
            show_drawing_toolbar: cfg.show_drawing_toolbar,
            show_status_bar: cfg.show_status_bar,
            right_drawer: cfg.right_drawer,
            right_drawer_width: cfg.right_drawer_width,
            theme,
            alarm_sound: cfg.alarm_sound,
            show_order_window: false,
            show_toolbox: cfg.show_toolbox,
            toolbox_minimized: cfg.toolbox_minimized,
            toolbox_height: cfg.toolbox_height,
            fullscreen: false,
            show_about_modal: false,
            show_settings_modal: false,
            focus_watchlist_filter: false,
            order_kind: cfg.order_kind,
            order_volume: cfg.order_volume,
            order_price: String::new(),
            order_sl: String::new(),
            order_tp: String::new(),
            toolbox_state,
            shared_crosshair: None,
            next_id,
            window_width: cfg.window_width,
            window_height: cfg.window_height,
            window_x: cfg.window_x,
            window_y: cfg.window_y,
            window_maximized: cfg.window_maximized,
            pending_maximize: cfg.window_maximized,
            native_theme_sync_frames: 4,
            last_saved_config_json: initial_json,
            last_config_save_at: Instant::now(),
            last_sent_sync_sig: String::new(),
            server_clock_ref: None,
        }
    }

    fn current_server_now_sec(&self) -> i64 {
        match self.server_clock_ref {
            Some((base_sec, at)) => base_sec + at.elapsed().as_secs() as i64,
            None => Utc::now().timestamp(),
        }
    }

    fn snapshot_config(&self) -> WorkspaceConfig {
        let mut cfg = WorkspaceConfig {
            chart_layout: self.chart_layout,
            chart_row_weights: self.chart_row_weights.clone(),
            chart_col_weights: self.chart_col_weights.clone(),
            active_pane: self.active_pane.min(self.panes.len().saturating_sub(1)),
            panes: self.panes.iter().map(ChartPane::to_config).collect(),
            chart_style: self.chart_style,
            show_grid: self.show_grid,
            show_volume: self.show_volume,
            show_ema20: self.show_ema20,
            show_ema50: self.show_ema50,
            show_trade_lines: self.show_trade_lines,
            chart_hover_mode: self.chart_hover_mode,
            chart_hover_style: self.chart_hover_style,
            hide_sensitive_info: self.hide_sensitive_info,
            selected_terminal: self.selected_terminal.clone(),
            bridge_mode: self.bridge_mode,
            multi_enabled: self.multi_enabled.clone(),
            broadcast_all_accounts: self.broadcast_all_accounts,
            sync_linked_sltp_close: self.sync_linked_sltp_close,
            broadcast_lot_mode: self.broadcast_lot_mode,
            order_kind: self.order_kind,
            order_volume: self.order_volume.clone(),
            theme: self.theme,
            alarm_sound: self.alarm_sound,
            show_toolbar: self.show_toolbar,
            show_drawing_toolbar: self.show_drawing_toolbar,
            show_status_bar: self.show_status_bar,
            right_drawer: self.right_drawer,
            right_drawer_width: self.right_drawer_width,
            show_toolbox: self.show_toolbox,
            toolbox_minimized: self.toolbox_minimized,
            toolbox_height: self.toolbox_height,
            toolbox_tab: self.toolbox_state.active_tab,
            toolbox_col_widths: self.toolbox_state.col_widths.clone(),
            history_days: self.history_days,
            window_width: self.window_width,
            window_height: self.window_height,
            window_x: self.window_x,
            window_y: self.window_y,
            window_maximized: self.window_maximized,
        };
        cfg.sanitize();
        cfg
    }

    fn maybe_save_workspace_config(&mut self, force: bool) {
        if !force && self.last_config_save_at.elapsed() < Duration::from_millis(450) {
            return;
        }
        self.last_config_save_at = Instant::now();
        let cfg = self.snapshot_config();
        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
            if force || json != self.last_saved_config_json {
                WorkspaceConfig::save_json_to_path(&json, &workspace_file_path());
                self.last_saved_config_json = json;
            }
        }
    }

    fn next_req_id(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        format!("{prefix}-{id}")
    }

    fn push_log(&mut self, source: &str, message: impl Into<String>, is_ok: bool, is_error: bool) {
        self.app_logs.insert(
            0,
            LogEntry {
                time: clock_now(),
                source: source.to_string(),
                message: message.into(),
                is_error,
                is_ok,
            },
        );
        self.app_logs.truncate(120);
    }

    fn push_mail(&mut self, from: &str, subject: impl Into<String>, body: impl Into<String>) {
        let id = self.next_id;
        self.next_id += 1;
        self.mailbox.insert(
            0,
            MailboxMessage {
                id,
                time: clock_now(),
                from: from.to_string(),
                subject: subject.into(),
                body: body.into(),
                unread: true,
            },
        );
        self.mailbox.truncate(80);
    }

    fn active_pane(&self) -> &ChartPane {
        let idx = self.active_pane.min(self.panes.len().saturating_sub(1));
        &self.panes[idx]
    }

    fn active_pane_mut(&mut self) -> &mut ChartPane {
        let idx = self.active_pane.min(self.panes.len().saturating_sub(1));
        self.active_pane = idx;
        &mut self.panes[idx]
    }

    fn active_symbol(&self) -> &str {
        &self.active_pane().symbol
    }

    fn active_timeframe(&self) -> Timeframe {
        self.active_pane().timeframe
    }

    fn apply_bridge_mode(&mut self, mode: BridgeMode) {
        if self.bridge_mode == mode {
            return;
        }
        self.bridge_mode = mode;
        self.push_log("Bridge", format!("Switched MT5 bridge mode -> {}", mode.label()), false, false);
        self.worker.send(&DriverCommand::SetBridgeMode { mode });
        self.multi_bridge.send(MultiCommand::SetBridgeMode(mode));
    }

    fn sync_multi_config_if_changed(&mut self) {
        let primary_exe = self.active_terminal_exe();
        let mut enabled_exes: Vec<String> = self
            .multi_enabled
            .iter()
            .filter_map(|(exe, &on)| if on { Some(exe.clone()) } else { None })
            .collect();
        enabled_exes.sort();
        let sig = format!(
            "{}|{}|{}",
            self.sync_linked_sltp_close,
            primary_exe.to_lowercase(),
            enabled_exes.join(",")
        );
        if sig != self.last_sent_sync_sig {
            self.last_sent_sync_sig = sig;
            self.multi_bridge.send(MultiCommand::SetSyncConfig {
                primary_exe,
                enabled_exes,
                sync_linked: self.sync_linked_sltp_close,
            });
        }
    }

    fn sync_subscriptions(&mut self) {
        let mut syms = self.watchlist.clone();
        for pane in &self.panes {
            if !syms.contains(&pane.symbol) {
                syms.push(pane.symbol.clone());
            }
        }
        self.worker.send(&DriverCommand::Subscribe { symbols: syms });
    }

    fn request_pane_bars(&mut self, pane_idx: usize, start_pos: u32) {
        if pane_idx >= self.panes.len() {
            return;
        }
        if !self.mt5_connected {
            if start_pos == 0 {
                self.panes[pane_idx].bars_error =
                    Some("Waiting for MT5 IPC connection...".into());
                self.panes[pane_idx].pending_bars_req = None;
            }
            return;
        }
        let req_id = self.next_req_id("bars");
        let sym = self.panes[pane_idx].symbol.clone();
        let tf = self.panes[pane_idx].timeframe.as_str().to_string();
        if start_pos == 0 {
            self.panes[pane_idx].pending_bars_req = Some((req_id.clone(), Instant::now()));
            self.panes[pane_idx].bars_error = None;
        }
        self.worker.send(&DriverCommand::GetBars {
            request_id: req_id,
            symbol: sym,
            timeframe: tf,
            count: 500,
            start_pos,
        });
    }

    fn request_all_pane_bars(&mut self) {
        if !self.mt5_connected {
            return;
        }
        let mut requested: Vec<(String, String)> = Vec::new();
        for idx in 0..self.panes.len() {
            let key = (
                self.panes[idx].symbol.clone(),
                self.panes[idx].timeframe.as_str().to_string(),
            );
            if !requested.contains(&key) {
                requested.push(key);
                self.request_pane_bars(idx, 0);
            }
        }
    }

    fn set_pane_symbol_or_tf(&mut self, pane_idx: usize, symbol: String, tf: Timeframe) {
        if pane_idx >= self.panes.len() {
            return;
        }
        self.active_pane = pane_idx;
        let same_dataset = self.panes[pane_idx].symbol == symbol
            && self.panes[pane_idx].timeframe == tf
            && !self.panes[pane_idx].bars.is_empty();
        if same_dataset {
            return;
        }
        let changed_sym = self.panes[pane_idx].symbol != symbol;
        {
            let pane = &mut self.panes[pane_idx];
            pane.symbol = symbol.clone();
            pane.timeframe = tf;
            pane.digits = infer_digits(&symbol, None);
            pane.has_more_history = true;
            pane.loading_history = false;
            pane.pending_bars_req = None;
            pane.bars_error = None;
            pane.bars.clear();
            if changed_sym {
                pane.chart_state.auto_price_scale = true;
            }
        }
        if changed_sym {
            self.order_price.clear();
            self.order_sl.clear();
            self.order_tp.clear();
            self.toolbox_state.alert_symbol = symbol;
            self.sync_subscriptions();
        }
        self.request_pane_bars(pane_idx, 0);
    }

    fn switch_symbol_or_tf(&mut self, symbol: String, tf: Timeframe) {
        let idx = self.active_pane.min(self.panes.len().saturating_sub(1));
        self.set_pane_symbol_or_tf(idx, symbol, tf);
    }

    fn ensure_chart_grid_weights(&mut self) {
        let rows = self.chart_layout.row_counts();
        if self.chart_row_weights.len() != rows.len() {
            self.chart_row_weights = normalize_split_weights(&[], rows.len());
        } else {
            self.chart_row_weights = normalize_split_weights(&self.chart_row_weights, rows.len());
        }
        let mut next_cols = Vec::with_capacity(rows.len());
        for (ri, &cols) in rows.iter().enumerate() {
            let cur = self.chart_col_weights.get(ri).map(Vec::as_slice).unwrap_or(&[]);
            next_cols.push(normalize_split_weights(cur, cols));
        }
        self.chart_col_weights = next_cols;

        if self.hover_row_weights.len() != self.chart_row_weights.len() {
            self.hover_row_weights = self.chart_row_weights.clone();
        } else {
            self.hover_row_weights = normalize_split_weights(&self.hover_row_weights, rows.len());
        }
        if self.hover_col_weights.len() != self.chart_col_weights.len() {
            self.hover_col_weights = self.chart_col_weights.clone();
        } else {
            for (ri, base_c) in self.chart_col_weights.iter().enumerate() {
                if self.hover_col_weights[ri].len() != base_c.len() {
                    self.hover_col_weights[ri] = base_c.clone();
                } else {
                    self.hover_col_weights[ri] =
                        normalize_split_weights(&self.hover_col_weights[ri], base_c.len());
                }
            }
        }
        if self.panes.len() <= 1 || self.hover_popup_pane.is_some_and(|i| i >= self.panes.len()) {
            self.hover_popup_pane = None;
            self.hover_popup_rect = None;
        }
    }

    fn set_chart_layout(&mut self, layout: ChartLayout) {
        self.chart_layout = layout;
        let target = layout.pane_count().clamp(1, 8);
        if self.panes.len() < target {
            let mut candidates: Vec<String> = self.watchlist.clone();
            if let Some(h) = &self.hello {
                for s in &h.symbols {
                    if !candidates.contains(s) {
                        candidates.push(s.clone());
                    }
                }
            }
            for fallback in DEFAULT_WATCHLIST {
                let s = fallback.to_string();
                if !candidates.contains(&s) {
                    candidates.push(s);
                }
            }
            if candidates.is_empty() {
                candidates.push("EURUSD".into());
            }

            let active_tf = self.active_timeframe();
            let tool = self.active_pane().chart_state.drawings.active_tool;
            let lock = self.active_pane().chart_state.drawings.lock_tool;
            let show_drawings = self.active_pane().chart_state.drawings.show_drawings;

            let start_len = self.panes.len();
            while self.panes.len() < target {
                let sym = candidates
                    .iter()
                    .find(|c| !self.panes.iter().any(|p| p.symbol == **c))
                    .cloned()
                    .unwrap_or_else(|| candidates[self.panes.len() % candidates.len()].clone());
                let id = self.next_id;
                self.next_id += 1;
                let mut pane = ChartPane::new(id, sym, active_tf);
                pane.chart_state.drawings.select_tool(tool);
                pane.chart_state.drawings.lock_tool = lock;
                pane.chart_state.drawings.show_drawings = show_drawings;
                self.panes.push(pane);
            }
            self.sync_subscriptions();
            for idx in start_len..self.panes.len() {
                self.request_pane_bars(idx, 0);
            }
        } else if self.panes.len() > target {
            self.panes.truncate(target);
            if self.active_pane >= self.panes.len() {
                self.active_pane = self.panes.len().saturating_sub(1);
            }
        }
        self.hover_popup_pane = None;
        self.hover_popup_rect = None;
        self.ensure_chart_grid_weights();
    }

    fn close_chart_pane(&mut self, pane_idx: usize) {
        if self.panes.len() <= 1 || pane_idx >= self.panes.len() {
            return;
        }
        self.panes.remove(pane_idx);
        if self.active_pane >= self.panes.len() {
            self.active_pane = self.panes.len().saturating_sub(1);
        } else if pane_idx < self.active_pane {
            self.active_pane = self.active_pane.saturating_sub(1);
        }
        self.hover_popup_pane = None;
        self.hover_popup_rect = None;
        self.chart_layout = ChartLayout::for_count(self.panes.len());
        self.ensure_chart_grid_weights();
    }

    fn evaluate_alerts(&mut self, tick: &TickItem) {
        let mut triggered = Vec::new();
        let spread = tick.ask - tick.bid;
        for alert in &mut self.alerts {
            if !alert.enabled || alert.symbol != tick.symbol {
                continue;
            }
            let hit = match alert.condition {
                AlertCondition::BidGte => tick.bid >= alert.value,
                AlertCondition::BidLte => tick.bid <= alert.value,
                AlertCondition::AskGte => tick.ask >= alert.value,
                AlertCondition::AskLte => tick.ask <= alert.value,
                AlertCondition::SpreadGte => spread >= alert.value,
            };
            if hit {
                alert.enabled = false;
                alert.hits += 1;
                alert.last_triggered = clock_now();
                triggered.push((
                    alert.symbol.clone(),
                    alert.condition.label(),
                    alert.value,
                    alert.note.clone(),
                ));
            }
        }
        if !triggered.is_empty() {
            if self.alarm_sound {
                sound::play_alarm_sound();
            }
            save_alerts(&self.alerts);
            for (sym, cond, val, note) in triggered {
                let msg = format!(
                    "Alert triggered: {} {} {} (Bid {}, Ask {})",
                    sym, cond, val, tick.bid, tick.ask
                );
                self.push_log("Alert", msg.clone(), true, false);
                let body = if note.is_empty() {
                    msg
                } else {
                    format!("{msg}\nNote: {note}")
                };
                self.push_mail("Price Alert", format!("{sym} Alert Triggered"), body);
            }
        }
    }

    fn drain_worker_events(&mut self) {
        while let Ok(ev) = self.worker.event_rx.try_recv() {
            match ev {
                DriverEvent::IpcStatus {
                    connected,
                    active_bridge,
                    ..
                } => {
                    self.mt5_connected = connected;
                    self.active_primary_bridge = active_bridge;
                    if !connected {
                        self.hello = None;
                        self.account = None;
                        self.positions.clear();
                        self.orders.clear();
                        self.exposure.clear();
                    }
                }
                DriverEvent::Hello(h) => {
                    self.mt5_connected = true;
                    let bridge_tag = self.active_primary_bridge.label();
                    let msg = format!(
                        "Connected Account #{} ({} • {}) [{}]",
                        h.account, h.broker, h.trade_mode, bridge_tag
                    );
                    self.push_log("MT5 IPC", msg.clone(), true, false);
                    self.push_mail(
                        &h.broker,
                        msg,
                        format!(
                            "Server: {}\nCurrency: {}\nLeverage: 1:{}\nTerminal: {}",
                            h.server, h.currency, h.leverage, h.terminal_path
                        ),
                    );
                    self.hello = Some(h);
                    for pane in &mut self.panes {
                        pane.has_more_history = true;
                        pane.loading_history = false;
                        pane.pending_bars_req = None;
                        pane.bars_error = None;
                    }
                    self.sync_subscriptions();
                    self.request_all_pane_bars();
                }
                DriverEvent::Account(a) => {
                    self.account = Some(a);
                }
                DriverEvent::Tick(t) => {
                    if t.time_msc > 0 {
                        let tick_sec = t.time_msc / 1000;
                        let cur = self.current_server_now_sec();
                        if self.server_clock_ref.is_none() || tick_sec > cur || (cur - tick_sec).abs() > 5 {
                            self.server_clock_ref = Some((tick_sec, Instant::now()));
                        }
                    }
                    self.evaluate_alerts(&t);
                    for pane in &mut self.panes {
                        if pane.symbol == t.symbol && !pane.bars.is_empty() {
                            merge_tick_into_bars(
                                &mut pane.bars,
                                t.bid,
                                t.volume,
                                t.time_msc,
                                pane.timeframe,
                            );
                        }
                    }
                    self.ticks.insert(t.symbol.clone(), t);
                }
                DriverEvent::Bars {
                    symbol,
                    timeframe,
                    digits,
                    start_pos,
                    has_more,
                    bars,
                    ..
                } => {
                    for pane in &mut self.panes {
                        if pane.symbol == symbol && pane.timeframe.as_str() == timeframe {
                            pane.digits = infer_digits(&symbol, Some(digits));
                            if start_pos > 0 {
                                let added = prepend_historical_bars(&mut pane.bars, bars.clone());
                                if added == 0 || !has_more {
                                    pane.has_more_history = false;
                                }
                            } else {
                                merge_latest_bars(&mut pane.bars, bars.clone());
                                pane.has_more_history = has_more;
                            }
                            pane.loading_history = false;
                            pane.pending_bars_req = None;
                            pane.bars_error = None;
                        }
                    }
                }
                DriverEvent::Positions { items } => self.positions = items,
                DriverEvent::Orders { items } => self.orders = items,
                DriverEvent::Exposure { items } => self.exposure = items,
                DriverEvent::History { deals, orders, .. } => {
                    self.history_deals = deals;
                    self.history_orders = orders;
                    self.history_loading = false;
                }
                DriverEvent::News { items, error, .. } => {
                    self.news = items;
                    self.news_error = error;
                    self.news_loading = false;
                }
                DriverEvent::Calendar { items, error, .. } => {
                    self.calendar = items;
                    self.calendar_error = error;
                    self.calendar_loading = false;
                }
                DriverEvent::Codebase { items, .. } => {
                    self.codebase = items;
                }
                DriverEvent::TerminalLogs {
                    experts, journal, ..
                } => {
                    self.experts_logs = experts;
                    self.journal_logs = journal;
                }
                DriverEvent::TradeResult {
                    ok,
                    retcode,
                    deal,
                    order,
                    price,
                    comment,
                    ..
                } => {
                    let ticket = if order > 0 { order } else { deal };
                    let summary = format!(
                        "Order #{}: {} (retcode={}, price={})",
                        ticket, comment, retcode, price
                    );
                    self.push_log("Trade", summary.clone(), ok, !ok);
                    self.push_mail(
                        "Trade Execution",
                        if ok {
                            format!("Order Executed #{ticket}")
                        } else {
                            format!("Order Rejected ({retcode})")
                        },
                        summary,
                    );
                }
                DriverEvent::Error {
                    request_id,
                    message,
                } => {
                    for pane in &mut self.panes {
                        pane.loading_history = false;
                        if !request_id.is_empty()
                            && pane
                                .pending_bars_req
                                .as_ref()
                                .is_some_and(|(id, _)| id == &request_id)
                        {
                            pane.bars_error = Some(message.clone());
                            pane.pending_bars_req = None;
                        }
                    }
                    self.history_loading = false;
                    self.push_log("Worker", message, false, true);
                }
                DriverEvent::Pong { .. } => {}
            }
        }
    }

    fn drain_multi_events(&mut self) {
        while let Ok(ev) = self.multi_bridge.event_rx.try_recv() {
            match ev {
                MultiEvent::Snapshot(slots) => {
                    for s in &slots {
                        self.multi_enabled.entry(s.exe_path.clone()).or_insert(true);
                    }
                    self.multi_slots = slots;
                }
                MultiEvent::BatchLog { title, results } => {
                    for r in results {
                        self.push_log(
                            &format!("Multi • {}", r.label),
                            format!("{title}: {}", r.message),
                            r.ok,
                            !r.ok,
                        );
                    }
                }
            }
        }
    }

    fn active_terminal_exe(&self) -> String {
        if !self.selected_terminal.is_empty() {
            return self.selected_terminal.clone();
        }
        if let Some(h) = &self.hello {
            if let Some(slot) = self
                .multi_slots
                .iter()
                .find(|s| s.account.as_ref().is_some_and(|a| a.login == h.account))
            {
                return slot.exe_path.clone();
            }
            if !h.terminal_path.is_empty() {
                if let Some(t) = self.terminals.iter().find(|t| {
                    std::path::Path::new(&t.exe_path)
                        .parent()
                        .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&h.terminal_path))
                }) {
                    return t.exe_path.clone();
                }
            }
        }
        self.terminals
            .first()
            .map(|t| t.exe_path.clone())
            .unwrap_or_default()
    }

    fn terminal_short_label(&self, exe_path: &str, fallback_label: &str) -> String {
        if let Some(slot) = self
            .multi_slots
            .iter()
            .find(|s| s.exe_path.eq_ignore_ascii_case(exe_path))
        {
            if let Some(acct) = &slot.account {
                if self.hide_sensitive_info {
                    return format!("{} (#••••)", slot.label);
                }
                return format!("{} (#{})", slot.label, acct.login);
            }
            return slot.label.clone();
        }
        fallback_label.to_string()
    }

    fn terminal_detail_label(&self, exe_path: &str, fallback_label: &str) -> String {
        if let Some(slot) = self
            .multi_slots
            .iter()
            .find(|s| s.exe_path.eq_ignore_ascii_case(exe_path))
        {
            if let Some(acct) = &slot.account {
                if self.hide_sensitive_info {
                    return format!("{} (#•••• • Eq ••••)", slot.label);
                }
                return format!(
                    "{} (#{} • Eq {:.0} {})",
                    slot.label, acct.login, acct.equity, acct.currency
                );
            }
            if slot.connected {
                return format!("{} ({})", slot.label, slot.active_bridge.label());
            }
            return format!("{} (Offline)", slot.label);
        }
        fallback_label.to_string()
    }

    fn collect_terminal_entries(&self, detailed: bool) -> Vec<(String, String)> {
        let mut entries: Vec<(String, String)> = Vec::new();
        for t in &self.terminals {
            let lbl = if detailed {
                self.terminal_detail_label(&t.exe_path, &t.label)
            } else {
                self.terminal_short_label(&t.exe_path, &t.label)
            };
            entries.push((t.exe_path.clone(), lbl));
        }
        for slot in &self.multi_slots {
            if !entries
                .iter()
                .any(|(exe, _)| exe.eq_ignore_ascii_case(&slot.exe_path))
            {
                let lbl = if detailed {
                    self.terminal_detail_label(&slot.exe_path, &slot.label)
                } else {
                    self.terminal_short_label(&slot.exe_path, &slot.label)
                };
                entries.push((slot.exe_path.clone(), lbl));
            }
        }
        entries
    }

    fn render_primary_account_combo(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &str,
        width: f32,
        detailed: bool,
    ) {
        let primary_exe = self.active_terminal_exe();
        let entries = self.collect_terminal_entries(detailed);

        let selected_text = if self.selected_terminal.is_empty() {
            if let Some((_, lbl)) = entries
                .iter()
                .find(|(exe, _)| !primary_exe.is_empty() && exe.eq_ignore_ascii_case(&primary_exe))
            {
                format!("Auto ({lbl})")
            } else {
                "Auto MT5 Terminal".to_string()
            }
        } else {
            entries
                .iter()
                .find(|(exe, _)| exe.eq_ignore_ascii_case(&self.selected_terminal))
                .map(|(_, lbl)| lbl.clone())
                .unwrap_or_else(|| self.selected_terminal.clone())
        };

        let mut chosen: Option<String> = None;
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(selected_text)
            .width(width)
            .show_ui(ui, |ui| {
                let auto_item = if !primary_exe.is_empty() {
                    if let Some((_, lbl)) = entries
                        .iter()
                        .find(|(exe, _)| exe.eq_ignore_ascii_case(&primary_exe))
                    {
                        format!("Auto ({lbl})")
                    } else {
                        "Auto MT5 Terminal".to_string()
                    }
                } else {
                    "Auto MT5 Terminal".to_string()
                };
                if ui
                    .selectable_label(self.selected_terminal.is_empty(), auto_item)
                    .clicked()
                {
                    chosen = Some(String::new());
                }
                for (exe, lbl) in &entries {
                    let is_primary =
                        !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(exe);
                    let row_lbl = if is_primary && self.selected_terminal.is_empty() {
                        format!("{lbl} [Active]")
                    } else {
                        lbl.clone()
                    };
                    if ui
                        .selectable_label(
                            !self.selected_terminal.is_empty()
                                && self.selected_terminal.eq_ignore_ascii_case(exe),
                            row_lbl,
                        )
                        .clicked()
                    {
                        chosen = Some(exe.clone());
                    }
                }
            });
        if let Some(path) = chosen {
            self.select_terminal(path);
        }
    }

    fn submit_order(&mut self, side: &str) {
        let vol = self.order_volume.trim().parse::<f64>().unwrap_or(0.01).max(0.01);
        let price = if self.order_kind == OrderKind::Market {
            0.0
        } else {
            self.order_price.trim().parse::<f64>().unwrap_or(0.0)
        };
        let sl = self.order_sl.trim().parse::<f64>().unwrap_or(0.0);
        let tp = self.order_tp.trim().parse::<f64>().unwrap_or(0.0);

        let primary_exe = self.active_terminal_exe();
        let target_exes: Vec<String> = if self.broadcast_all_accounts {
            self.multi_slots
                .iter()
                .filter(|s| {
                    s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true)
                })
                .map(|s| s.exe_path.clone())
                .collect()
        } else if !primary_exe.is_empty()
            && self
                .multi_slots
                .iter()
                .any(|s| s.connected && s.exe_path.eq_ignore_ascii_case(&primary_exe))
        {
            vec![primary_exe]
        } else {
            Vec::new()
        };

        if !target_exes.is_empty() {
            let batch_id = self.next_id;
            self.next_id += 1;
            let ref_eq = self.account.as_ref().map(|a| a.equity).unwrap_or(0.0);
            self.multi_bridge.send(MultiCommand::BroadcastOrder {
                batch_id,
                targets: target_exes,
                symbol: self.active_symbol().to_string(),
                side: side.to_string(),
                order_kind: self.order_kind.as_str().to_string(),
                base_volume: vol,
                reference_equity: ref_eq,
                lot_mode: self.broadcast_lot_mode,
                price,
                sl,
                tp,
            });
            self.worker.send(&DriverCommand::SyncState);
            return;
        }

        let req_id = self.next_req_id("ord");
        let order_sym = self.active_symbol().to_string();
        self.worker.send(&DriverCommand::PlaceOrder {
            request_id: req_id,
            symbol: order_sym,
            side: side.to_string(),
            order_kind: self.order_kind.as_str().to_string(),
            volume: vol,
            price,
            sl,
            tp,
            comment: "AdvancedMetaUI".into(),
        });
    }

    fn handle_toolbox_action(&mut self, action: ToolboxAction) {
        match action {
            ToolboxAction::SelectSymbol(sym) => {
                self.add_watchlist_symbol(sym.clone());
                let tf = self.active_timeframe();
                self.switch_symbol_or_tf(sym, tf);
            }
            ToolboxAction::ClosePosition(ticket) => {
                let req_id = self.next_req_id("cls");
                self.worker.send(&DriverCommand::ClosePosition {
                    request_id: req_id,
                    ticket,
                    volume: 0.0,
                });
                if self.sync_linked_sltp_close {
                    self.multi_bridge.send(MultiCommand::ClosePositionAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::ModifyPosition { ticket, sl, tp } => {
                let req_id = self.next_req_id("mod");
                self.worker.send(&DriverCommand::ModifyPosition {
                    request_id: req_id,
                    ticket,
                    sl,
                    tp,
                });
                if self.sync_linked_sltp_close {
                    let sym = self
                        .positions
                        .iter()
                        .find(|p| p.ticket == ticket)
                        .map(|p| p.symbol.clone())
                        .unwrap_or_else(|| self.active_symbol().to_string());
                    self.multi_bridge.send(MultiCommand::ModifyPositionAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        symbol: sym,
                        sl,
                        tp,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::ModifyOrder {
                ticket,
                price,
                sl,
                tp,
            } => {
                let req_id = self.next_req_id("modo");
                self.worker.send(&DriverCommand::ModifyOrder {
                    request_id: req_id,
                    ticket,
                    price,
                    sl,
                    tp,
                });
                if self.sync_linked_sltp_close {
                    let sym = self
                        .orders
                        .iter()
                        .find(|o| o.ticket == ticket)
                        .map(|o| o.symbol.clone())
                        .unwrap_or_else(|| self.active_symbol().to_string());
                    self.multi_bridge.send(MultiCommand::ModifyOrderAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        symbol: sym,
                        price,
                        sl,
                        tp,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::CancelOrder(ticket) => {
                let req_id = self.next_req_id("cnl");
                self.worker.send(&DriverCommand::CancelOrder {
                    request_id: req_id,
                    ticket,
                });
                if self.sync_linked_sltp_close {
                    self.multi_bridge.send(MultiCommand::CancelOrderAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::ChangeHistoryDays(days) => {
                self.history_days = days;
                if self.mt5_connected {
                    self.history_loading = true;
                    let req_id = self.next_req_id("hist");
                    self.worker.send(&DriverCommand::GetHistory {
                        request_id: req_id,
                        days,
                    });
                }
            }
            ToolboxAction::RefreshNews => {
                self.news_loading = true;
                self.news_error.clear();
                let req_id = self.next_req_id("news");
                self.worker.send(&DriverCommand::GetNews { request_id: req_id });
            }
            ToolboxAction::RefreshCalendar => {
                self.calendar_loading = true;
                self.calendar_error.clear();
                let req_id = self.next_req_id("cal");
                self.worker.send(&DriverCommand::GetCalendar { request_id: req_id });
            }
            ToolboxAction::RefreshCodebase => {
                if self.mt5_connected {
                    let req_id = self.next_req_id("cb");
                    self.worker.send(&DriverCommand::GetCodebase { request_id: req_id });
                }
            }
            ToolboxAction::RefreshLogs => {
                if self.mt5_connected {
                    let req_id = self.next_req_id("logs");
                    self.worker.send(&DriverCommand::GetTerminalLogs {
                        request_id: req_id,
                        limit: 120,
                    });
                }
            }
            ToolboxAction::AddAlert {
                symbol,
                condition,
                value,
                note,
            } => {
                let id = self.next_id;
                self.next_id += 1;
                self.alerts.insert(
                    0,
                    PriceAlert {
                        id,
                        symbol: symbol.clone(),
                        condition,
                        value,
                        note,
                        enabled: true,
                        hits: 0,
                        last_triggered: String::new(),
                    },
                );
                save_alerts(&self.alerts);
                self.add_watchlist_symbol(symbol);
            }
            ToolboxAction::ToggleAlert(id) => {
                if let Some(a) = self.alerts.iter_mut().find(|a| a.id == id) {
                    a.enabled = !a.enabled;
                }
                save_alerts(&self.alerts);
            }
            ToolboxAction::MoveAlert { id, value } => {
                if let Some(a) = self.alerts.iter_mut().find(|a| a.id == id) {
                    a.value = value;
                    if let Some(tk) = self.ticks.get(&a.symbol) {
                        a.condition = match a.condition {
                            AlertCondition::BidGte | AlertCondition::BidLte => {
                                if value < tk.bid {
                                    AlertCondition::BidLte
                                } else {
                                    AlertCondition::BidGte
                                }
                            }
                            AlertCondition::AskGte | AlertCondition::AskLte => {
                                if value < tk.ask {
                                    AlertCondition::AskLte
                                } else {
                                    AlertCondition::AskGte
                                }
                            }
                            AlertCondition::SpreadGte => AlertCondition::SpreadGte,
                        };
                    }
                    a.enabled = true;
                }
                save_alerts(&self.alerts);
            }
            ToolboxAction::DeleteAlert(id) => {
                self.alerts.retain(|a| a.id != id);
                save_alerts(&self.alerts);
            }
            ToolboxAction::MarkMailRead(id) => {
                if let Some(m) = self.mailbox.iter_mut().find(|m| m.id == id) {
                    m.unread = false;
                }
            }
            ToolboxAction::ClearMailbox => self.mailbox.clear(),
        }
    }

    fn select_terminal(&mut self, path: String) {
        self.selected_terminal = path.clone();
        for pane in &mut self.panes {
            pane.bars.clear();
        }
        self.positions.clear();
        self.orders.clear();
        self.exposure.clear();
        self.account = None;
        self.hello = None;
        self.worker.send(&DriverCommand::SelectTerminal { path: path.clone() });
        self.push_log(
            "MT5 IPC",
            format!(
                "Switching terminal to {}",
                if path.is_empty() { "Auto" } else { &path }
            ),
            false,
            false,
        );
    }

    fn open_data_folder(&mut self) {
        let Some(appdata) = std::env::var_os("APPDATA") else {
            return;
        };
        let root = PathBuf::from(appdata).join("MetaQuotes").join("Terminal");
        let active_exe = if !self.selected_terminal.is_empty() {
            Some(self.selected_terminal.as_str())
        } else {
            self.hello.as_ref().map(|h| h.terminal_path.as_str())
        };
        let matched = active_exe.and_then(|exe| {
            self.terminals
                .iter()
                .find(|t| t.exe_path.eq_ignore_ascii_case(exe))
                .map(|t| root.join(&t.terminal_id))
        });
        let target = matched
            .filter(|p| p.is_dir())
            .or_else(|| {
                self.terminals
                    .first()
                    .map(|t| root.join(&t.terminal_id))
                    .filter(|p| p.is_dir())
            })
            .unwrap_or(root);

        if let Err(err) = std::process::Command::new("explorer").arg(&target).spawn() {
            self.push_log("System", format!("Failed to open data folder: {err}"), false, true);
        } else {
            self.push_log("System", format!("Opened data folder: {}", target.display()), true, false);
        }
    }

    fn launch_meta_editor(&mut self) {
        let active_exe = if !self.selected_terminal.is_empty() {
            Some(self.selected_terminal.as_str())
        } else {
            self.hello.as_ref().map(|h| h.terminal_path.as_str())
        };
        let candidate = active_exe
            .and_then(|p| PathBuf::from(p).parent().map(|d| d.join("MetaEditor64.exe")))
            .filter(|p| p.is_file())
            .or_else(|| {
                self.terminals
                    .iter()
                    .filter_map(|t| PathBuf::from(&t.exe_path).parent().map(|d| d.join("MetaEditor64.exe")))
                    .find(|p| p.is_file())
            })
            .or_else(|| {
                let fallback = PathBuf::from(r"C:\Program Files\MetaTrader 5\MetaEditor64.exe");
                fallback.is_file().then_some(fallback)
            });

        let Some(editor_path) = candidate else {
            self.push_log("Tools", "MetaEditor64.exe not found in MT5 installation directory.", false, true);
            return;
        };
        if let Err(err) = std::process::Command::new(&editor_path).spawn() {
            self.push_log("Tools", format!("Failed to launch MetaEditor: {err}"), false, true);
        } else {
            self.push_log("Tools", "Launched MetaQuotes Language Editor.", true, false);
        }
    }

    fn add_watchlist_symbol(&mut self, sym: String) {
        if !sym.is_empty() && !self.watchlist.contains(&sym) {
            self.watchlist.push(sym);
            save_watchlist(&self.watchlist);
            self.sync_subscriptions();
        }
    }

    fn remove_watchlist_symbol(&mut self, sym: &str) {
        let before = self.watchlist.len();
        self.watchlist.retain(|s| s != sym);
        if self.watchlist.len() != before {
            save_watchlist(&self.watchlist);
            self.sync_subscriptions();
            if self.active_symbol() == sym {
                if let Some(next_sym) = self.watchlist.first().cloned() {
                    let tf = self.active_timeframe();
                    self.switch_symbol_or_tf(next_sym, tf);
                }
            }
        }
    }

    fn set_theme(&mut self, theme: AppTheme, ctx: &egui::Context) {
        if self.theme != theme {
            self.theme = theme;
            apply_theme(ctx, theme);
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(2);
            save_theme(theme);
        }
    }

    fn handle_menu_command(&mut self, cmd: MenuCommand, ctx: &egui::Context) {
        match cmd {
            MenuCommand::SwitchSymbol(sym) => {
                self.add_watchlist_symbol(sym.clone());
                let tf = self.active_timeframe();
                self.switch_symbol_or_tf(sym, tf);
            }
            MenuCommand::SwitchTimeframe(tf) => {
                let sym = self.active_symbol().to_string();
                self.switch_symbol_or_tf(sym, tf);
            }
            MenuCommand::SelectTerminal(path) => self.select_terminal(path),
            MenuCommand::OpenDataFolder => self.open_data_folder(),
            MenuCommand::LaunchMetaEditor => self.launch_meta_editor(),
            MenuCommand::ExitApp => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            MenuCommand::ToggleToolbar => self.show_toolbar = !self.show_toolbar,
            MenuCommand::ToggleDrawingToolbar => self.show_drawing_toolbar = !self.show_drawing_toolbar,
            MenuCommand::ToggleStatusBar => self.show_status_bar = !self.show_status_bar,
            MenuCommand::ToggleWatchlist => {
                self.right_drawer = if self.right_drawer == RightDrawerTab::Watchlist {
                    RightDrawerTab::None
                } else {
                    RightDrawerTab::Watchlist
                };
            }
            MenuCommand::ToggleAccounts => {
                self.right_drawer = if self.right_drawer == RightDrawerTab::Accounts {
                    RightDrawerTab::None
                } else {
                    RightDrawerTab::Accounts
                };
            }
            MenuCommand::OpenOrderTicket => self.show_order_window = true,
            MenuCommand::ToggleToolbox => {
                if self.show_toolbox && self.toolbox_minimized {
                    self.toolbox_minimized = false;
                } else {
                    self.show_toolbox = !self.show_toolbox;
                    if self.show_toolbox {
                        self.toolbox_minimized = false;
                    }
                }
            }
            MenuCommand::FocusSymbols => {
                self.right_drawer = RightDrawerTab::Watchlist;
                self.focus_watchlist_filter = true;
            }
            MenuCommand::SetTheme(theme) => self.set_theme(theme, ctx),
            MenuCommand::OpenSettings => self.show_settings_modal = true,
            MenuCommand::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            MenuCommand::SetChartLayout(layout) => self.set_chart_layout(layout),
            MenuCommand::SetChartStyle(style) => self.chart_style = style,
            MenuCommand::SelectDrawingTool(tool) => {
                self.show_drawing_toolbar = true;
                for pane in &mut self.panes {
                    pane.chart_state.drawings.select_tool(tool);
                }
            }
            MenuCommand::ClearDrawings => {
                let sym = self.active_symbol().to_string();
                self.active_pane_mut().chart_state.drawings.clear_symbol(&sym);
            }
            MenuCommand::ToggleGrid => self.show_grid = !self.show_grid,
            MenuCommand::ToggleAutoScroll => {
                let pane = self.active_pane_mut();
                pane.chart_state.auto_scroll = !pane.chart_state.auto_scroll;
                if pane.chart_state.auto_scroll {
                    pane.chart_state.right_offset_bars = if pane.chart_state.chart_shift {
                        -4.0
                    } else {
                        0.0
                    };
                }
            }
            MenuCommand::ToggleChartShift => {
                let pane = self.active_pane_mut();
                pane.chart_state.chart_shift = !pane.chart_state.chart_shift;
                pane.chart_state.right_offset_bars = if pane.chart_state.chart_shift {
                    -10.0
                } else {
                    0.0
                };
            }
            MenuCommand::ToggleVolume => self.show_volume = !self.show_volume,
            MenuCommand::ToggleEma20 => self.show_ema20 = !self.show_ema20,
            MenuCommand::ToggleEma50 => self.show_ema50 = !self.show_ema50,
            MenuCommand::ToggleTradeLines => self.show_trade_lines = !self.show_trade_lines,
            MenuCommand::ZoomIn => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = (pane.chart_state.bar_spacing * 1.25).clamp(2.5, 42.0);
            }
            MenuCommand::ZoomOut => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = (pane.chart_state.bar_spacing / 1.25).clamp(2.5, 42.0);
            }
            MenuCommand::ResetView => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = 9.0;
                pane.chart_state.right_offset_bars = if pane.chart_state.chart_shift {
                    -4.0
                } else {
                    0.0
                };
                pane.chart_state.auto_price_scale = true;
            }
            MenuCommand::RefreshChart => {
                if self.mt5_connected {
                    self.worker.send(&DriverCommand::SyncState);
                    self.request_all_pane_bars();
                }
            }
            MenuCommand::ShowAllPanels => {
                self.show_toolbar = true;
                self.show_drawing_toolbar = true;
                self.show_status_bar = true;
                if self.right_drawer == RightDrawerTab::None {
                    self.right_drawer = RightDrawerTab::Watchlist;
                }
                self.show_toolbox = true;
                self.toolbox_minimized = false;
            }
            MenuCommand::FocusChartOnly => {
                self.right_drawer = RightDrawerTab::None;
                self.show_toolbox = false;
            }
            MenuCommand::OpenAbout => self.show_about_modal = true,
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let mut cmd: Option<MenuCommand> = None;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::F11) {
                cmd = Some(MenuCommand::ToggleFullscreen);
            } else if i.key_pressed(egui::Key::F9) {
                cmd = Some(MenuCommand::OpenOrderTicket);
            } else if i.key_pressed(egui::Key::F4) {
                cmd = Some(MenuCommand::LaunchMetaEditor);
            } else if i.key_pressed(egui::Key::F1) {
                ctx.open_url(egui::OpenUrl::new_tab(
                    "https://www.metatrader5.com/en/terminal/help",
                ));
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::M) {
                cmd = Some(MenuCommand::ToggleWatchlist);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::T) {
                cmd = Some(MenuCommand::ToggleToolbox);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::G) {
                cmd = Some(MenuCommand::ToggleGrid);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::U) {
                cmd = Some(MenuCommand::FocusSymbols);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::L) {
                cmd = Some(MenuCommand::ToggleVolume);
            } else if i.modifiers.alt && i.key_pressed(egui::Key::Num1) {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Bars));
            } else if i.modifiers.alt && i.key_pressed(egui::Key::Num2) {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Candlesticks));
            } else if i.modifiers.alt && i.key_pressed(egui::Key::Num3) {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Line));
            } else if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                cmd = Some(MenuCommand::ZoomIn);
            } else if i.key_pressed(egui::Key::Minus) {
                cmd = Some(MenuCommand::ZoomOut);
            }
        });
        if let Some(c) = cmd {
            self.handle_menu_command(c, ctx);
        }
    }
}

impl eframe::App for AdvancedMetaApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let expected_egui_theme = if self.theme.is_dark() {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != expected_egui_theme {
            apply_theme(&ctx, self.theme);
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(2);
        }
        if self.pending_maximize && ctx.cumulative_pass_nr() >= 1 {
            self.pending_maximize = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(3);
            ctx.request_repaint();
        }
        if self.native_theme_sync_frames > 0 {
            self.native_theme_sync_frames -= 1;
            #[cfg(target_os = "windows")]
            {
                use raw_window_handle::HasWindowHandle as _;
                apply_native_window_theme(frame.window_handle(), self.theme);
            }
            if self.native_theme_sync_frames > 0 {
                ctx.request_repaint();
            }
        }
        let _ = frame;
        self.drain_worker_events();
        self.drain_multi_events();
        self.sync_multi_config_if_changed();
        self.handle_shortcuts(&ctx);
        ctx.request_repaint_after(Duration::from_millis(500));

        let all_symbols: Vec<String> = {
            let mut set = BTreeSet::new();
            for s in &self.watchlist {
                set.insert(s.clone());
            }
            if let Some(h) = &self.hello {
                for s in &h.symbols {
                    set.insert(s.clone());
                }
            }
            set.into_iter().collect()
        };

        // 0. MT5 Top Menu Bar (File, View, Insert, Charts, Tools, Window, Help)
        let primary_terminal_exe = self.active_terminal_exe();
        let panes_summary: Vec<(String, Timeframe)> = self
            .panes
            .iter()
            .map(|p| (p.symbol.clone(), p.timeframe))
            .collect();
        let active_pane_idx = self.active_pane.min(self.panes.len().saturating_sub(1));
        let active_sym = self.active_symbol().to_string();
        let active_tf = self.active_timeframe();
        let active_auto_scroll = self.active_pane().chart_state.auto_scroll;
        let active_chart_shift = self.active_pane().chart_state.chart_shift;
        let mut pending_menu_cmd: Option<MenuCommand> = None;
        egui::Panel::top("menubar").show(ui, |ui| {
            let menu_state = MenuBarState {
                active_symbol: &active_sym,
                timeframe: active_tf,
                watchlist: &self.watchlist,
                all_symbols: &all_symbols,
                terminals: &self.terminals,
                selected_terminal: &self.selected_terminal,
                primary_terminal: &primary_terminal_exe,
                multi_slots: &self.multi_slots,
                show_toolbar: self.show_toolbar,
                show_drawing_toolbar: self.show_drawing_toolbar,
                show_status_bar: self.show_status_bar,
                show_watchlist: self.right_drawer == RightDrawerTab::Watchlist,
                show_accounts: self.right_drawer == RightDrawerTab::Accounts,
                show_toolbox: self.show_toolbox,
                theme: self.theme,
                fullscreen: self.fullscreen,
                chart_layout: self.chart_layout,
                panes_summary: &panes_summary,
                active_pane: active_pane_idx,
                chart_style: self.chart_style,
                show_grid: self.show_grid,
                auto_scroll: active_auto_scroll,
                chart_shift: active_chart_shift,
                show_volume: self.show_volume,
                show_ema20: self.show_ema20,
                show_ema50: self.show_ema50,
                show_trade_lines: self.show_trade_lines,
                hide_sensitive_info: self.hide_sensitive_info,
            };
            pending_menu_cmd = render_mt5_menubar(ui, &menu_state);
        });
        if let Some(cmd) = pending_menu_cmd {
            self.handle_menu_command(cmd, &ctx);
        }

        let pal = ThemePalette::for_theme(self.theme);

        // 1. Top Toolbar
        if self.show_toolbar {
            let mut chosen_layout: Option<ChartLayout> = None;
            let mut chosen_tf: Option<Timeframe> = None;
            let cur_tf = self.active_timeframe();
            egui::Panel::top("topbar").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for tf in Timeframe::ALL {
                        if ui
                            .selectable_label(cur_tf == tf, tf.as_str())
                            .clicked()
                        {
                            chosen_tf = Some(tf);
                        }
                    }

                    ui.separator();
                    ui.toggle_value(&mut self.show_volume, "Vol");
                    ui.toggle_value(&mut self.show_trade_lines, "Orders");

                    ui.separator();
                    ui.small("Charts:");
                    egui::ComboBox::from_id_salt("chart_layout_select")
                        .selected_text(self.chart_layout.short_label())
                        .width(86.0)
                        .show_ui(ui, |ui| {
                            for layout in ChartLayout::ALL {
                                if ui
                                    .selectable_label(self.chart_layout == layout, layout.label())
                                    .clicked()
                                {
                                    chosen_layout = Some(layout);
                                }
                            }
                        })
                        .response
                        .on_hover_text("Split chart screen into 1-8 independent sections");

                    if !self.terminals.is_empty() || !self.multi_slots.is_empty() {
                        ui.separator();
                        self.render_primary_account_combo(ui, "term_select", 180.0, false);
                    }
                });
            });
            if let Some(tf) = chosen_tf {
                let sym = self.active_symbol().to_string();
                self.switch_symbol_or_tf(sym, tf);
            }
            if let Some(layout) = chosen_layout {
                self.set_chart_layout(layout);
            }
        }

        // 2a. Right Edge Icon Rail (Watchlist + Alarms under Watchlist)
        egui::Panel::right("right_rail")
            .resizable(false)
            .exact_size(40.0)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .fill(pal.rail_fill)
                    .inner_margin(egui::Margin::same(5)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    let wl_active = self.right_drawer == RightDrawerTab::Watchlist;
                    if draw_right_rail_button(ui, wl_active, false, &pal, paint_watchlist_icon)
                        .on_hover_text("Watchlist (Ctrl+M)")
                        .clicked()
                    {
                        self.right_drawer = if wl_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Watchlist
                        };
                    }

                    ui.add_space(4.0);

                    let al_active = self.right_drawer == RightDrawerTab::Alarms;
                    let has_armed = self.alerts.iter().any(|a| a.enabled);
                    if draw_right_rail_button(ui, al_active, has_armed, &pal, paint_alarm_icon)
                        .on_hover_text("Alarms / Price Alerts")
                        .clicked()
                    {
                        self.right_drawer = if al_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Alarms
                        };
                    }

                    ui.add_space(4.0);

                    let acc_active = self.right_drawer == RightDrawerTab::Accounts;
                    let has_multi_pipe = self.multi_slots.iter().filter(|s| s.connected).count() > 1;
                    if draw_right_rail_button(ui, acc_active, has_multi_pipe, &pal, paint_accounts_icon)
                        .on_hover_text("Multi-Account MT5 Pipes (Simultaneous Trading)")
                        .clicked()
                    {
                        self.right_drawer = if acc_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Accounts
                        };
                    }
                });
            });

        // 2b. Expandable Right Drawer (Watchlist or Alarms)
        if self.right_drawer != RightDrawerTab::None {
            let active_tab = self.right_drawer;
            let mut collapse = false;
            let mut alarm_actions = Vec::new();
            let avail_rect = ui.available_rect_before_wrap();
            let right_edge_x = avail_rect.max.x;
            let max_drawer_w = (avail_rect.width() - 180.0).max(160.0);
            let splitter_id = ui.scope_id().with("right_drawer_splitter");

            // Update width before rendering the panel so dragging tracks 1:1 with zero frame lag.
            if ui.ctx().is_being_dragged(splitter_id)
                && ui.input(|i| i.pointer.primary_down())
            {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    self.right_drawer_width = (right_edge_x - pos.x).clamp(110.0, max_drawer_w);
                }
                ui.ctx().request_repaint();
            } else {
                self.right_drawer_width = self.right_drawer_width.clamp(110.0, max_drawer_w);
            }

            let panel_resp = egui::Panel::right("right_drawer")
                .resizable(false)
                .exact_size(self.right_drawer_width)
                .show_separator_line(true)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.horizontal(|ui| {
                        let title = match active_tab {
                            RightDrawerTab::Watchlist => "WATCHLIST",
                            RightDrawerTab::Alarms => "ALARMS",
                            RightDrawerTab::Accounts => "MULTI-ACCOUNTS",
                            RightDrawerTab::None => "",
                        };
                        ui.strong(title);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("»").on_hover_text("Collapse panel").clicked() {
                                collapse = true;
                            }
                        });
                    });
                    ui.separator();

                    match active_tab {
                        RightDrawerTab::Watchlist => self.render_right_watchlist(ui),
                        RightDrawerTab::Alarms => {
                            alarm_actions = self.render_right_alarms(ui, &all_symbols);
                        }
                        RightDrawerTab::Accounts => self.render_right_accounts(ui),
                        RightDrawerTab::None => {}
                    }
                });

            let panel_rect = panel_resp.response.rect;
            let split_rect = egui::Rect::from_min_max(
                egui::Pos2::new(panel_rect.min.x - 5.0, panel_rect.min.y),
                egui::Pos2::new(panel_rect.min.x + 5.0, panel_rect.max.y),
            );
            let split_resp = ui.interact(split_rect, splitter_id, egui::Sense::click_and_drag());
            if split_resp.hovered() || split_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let col = if split_resp.dragged() {
                    pal.splitter_drag
                } else {
                    pal.splitter_hover
                };
                ui.ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        ui.scope_id().with("right_drawer_splitter_line"),
                    ))
                    .line_segment(
                        [
                            egui::Pos2::new(panel_rect.min.x, panel_rect.min.y),
                            egui::Pos2::new(panel_rect.min.x, panel_rect.max.y),
                        ],
                        Stroke::new(2.0, col),
                    );
            }
            if split_resp.dragged() {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    self.right_drawer_width = (right_edge_x - pos.x).clamp(110.0, max_drawer_w);
                }
                ui.ctx().request_repaint();
            } else if split_resp.double_clicked() {
                self.right_drawer_width = 250.0;
            }
            if collapse {
                self.right_drawer = RightDrawerTab::None;
            }
            for act in alarm_actions {
                self.handle_toolbox_action(act);
            }
        }

        // 2c. TradingView-style Left Drawing Toolbar directly to the left of the chart
        if self.show_drawing_toolbar {
            let active_sym = self.active_symbol().to_string();
            let theme = self.theme;
            let mut cleared = false;
            let mut next_tool = None;
            egui::Panel::left("drawing_tools")
                .resizable(false)
                .exact_size(40.0)
                .frame(
                    egui::Frame::side_top_panel(ui.style())
                        .fill(pal.rail_fill)
                        .inner_margin(egui::Margin::same(5)),
                )
                .show(ui, |ui| {
                    let pane = self.active_pane_mut();
                    let prev_tool = pane.chart_state.drawings.active_tool;
                    if let Some(LeftToolbarAction::DeleteSelectedOrClear) = render_left_drawing_toolbar(
                        ui,
                        &mut pane.chart_state.drawings,
                        &active_sym,
                        theme,
                    ) {
                        pane.chart_state.drawings.delete_selected_or_clear(&active_sym);
                        cleared = true;
                    }
                    if pane.chart_state.drawings.active_tool != prev_tool {
                        next_tool = Some(pane.chart_state.drawings.active_tool);
                    }
                });
            let _ = cleared;
            if let Some(tool) = next_tool {
                for pane in &mut self.panes {
                    pane.chart_state.drawings.select_tool(tool);
                }
            }
        }

        // 3a. Bottom Status Bar (MT5 style)
        if self.show_status_bar {
            egui::Panel::bottom("statusbar").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let conn = if self.mt5_connected {
                        if self.hide_sensitive_info {
                            "MT5 Connected"
                        } else {
                            self.hello
                                .as_ref()
                                .and_then(|h| {
                                    if !h.server.is_empty() {
                                        Some(h.server.as_str())
                                    } else if !h.broker.is_empty() {
                                        Some(h.broker.as_str())
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or("MT5 Connected")
                        }
                    } else {
                        "Waiting for MetaTrader 5 IPC..."
                    };
                    ui.label(egui::RichText::new(conn).size(13.5));
                    ui.separator();
                    let p = self.active_pane();
                    let cd_rem = candle_countdown_seconds(
                        p.timeframe,
                        p.bars.last().map(|b| b.time),
                        self.current_server_now_sec(),
                    );
                    let cd_txt = format_candle_countdown(p.timeframe, cd_rem);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} ({} • {}) • {} bars • {} chart(s)",
                            p.symbol,
                            p.timeframe.as_str(),
                            cd_txt,
                            p.bars.len(),
                            self.panes.len()
                        ))
                        .size(13.5),
                    );
                    if let Some(acct) = &self.account {
                        ui.separator();
                        if self.hide_sensitive_info {
                            ui.label(
                                egui::RichText::new("Bal ••••   Eq ••••   Free ••••")
                                    .monospace()
                                    .size(13.5),
                            );
                            ui.colored_label(
                                pal.muted_fg,
                                egui::RichText::new("P/L ••••").monospace().size(13.5),
                            );
                        } else {
                            let p_col = if acct.profit >= 0.0 {
                                pal.ok_fg
                            } else {
                                pal.err_fg
                            };
                            ui.label(
                                egui::RichText::new(format!(
                                    "Bal {:.2} {}   Eq {:.2}   Free {:.2}",
                                    acct.balance, acct.currency, acct.equity, acct.free_margin
                                ))
                                .monospace()
                                .size(13.5),
                            );
                            ui.colored_label(
                                p_col,
                                egui::RichText::new(format!("P/L {:+.2}", acct.profit))
                                    .monospace()
                                    .size(13.5),
                            );
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_open = self.show_toolbox && !self.toolbox_minimized;
                        let (tb_lbl, tb_tip) = if is_open {
                            ("Toolbox ↓", "Close Toolbox (Ctrl+T)")
                        } else {
                            ("Toolbox ↑", "Open Toolbox (Ctrl+T)")
                        };
                        if ui
                            .button(egui::RichText::new(tb_lbl).size(13.0))
                            .on_hover_text(tb_tip)
                            .clicked()
                        {
                            if is_open {
                                self.show_toolbox = false;
                                self.toolbox_minimized = false;
                            } else {
                                self.show_toolbox = true;
                                self.toolbox_minimized = false;
                            }
                        }
                    });
                });
            });
        }

        // 4b. Bottom 11-Tab MT5 Toolbox (Minimizable, Expandable & Drag-Resizable)
        let mut tab_changed: Option<ToolboxTab> = None;
        let mut actions = Vec::new();
        let mut toolbox_panel_act = ToolboxPanelAction::None;

        if self.show_toolbox {
            let toolbox_data = ToolboxData {
                account: self.account.as_ref(),
                positions: &self.positions,
                orders: &self.orders,
                exposure: &self.exposure,
                history_deals: &self.history_deals,
                history_orders: &self.history_orders,
                history_days: self.history_days,
                history_loading: self.history_loading,
                news: &self.news,
                news_error: &self.news_error,
                news_loading: self.news_loading,
                mailbox: &self.mailbox,
                calendar: &self.calendar,
                calendar_error: &self.calendar_error,
                calendar_loading: self.calendar_loading,
                alerts: &self.alerts,
                symbols: &all_symbols,
                codebase: &self.codebase,
                experts_logs: &self.experts_logs,
                journal_logs: &self.journal_logs,
                app_logs: &self.app_logs,
                hide_sensitive_info: self.hide_sensitive_info,
            };

            if self.toolbox_minimized {
                egui::Panel::bottom("toolbox")
                    .resizable(false)
                    .exact_size(28.0)
                    .show_separator_line(true)
                    .show(ui, |ui| {
                        let (acts, pact) = render_toolbox(
                            ui,
                            &mut self.toolbox_state,
                            toolbox_data,
                            &mut tab_changed,
                            true,
                        );
                        actions = acts;
                        toolbox_panel_act = pact;
                    });
            } else {
                let avail_rect = ui.available_rect_before_wrap();
                let bottom_edge_y = avail_rect.max.y;
                let max_toolbox_h = (avail_rect.height() - 100.0).max(140.0);
                let splitter_id = ui.scope_id().with("toolbox_splitter");

                if ui.ctx().is_being_dragged(splitter_id)
                    && ui.input(|i| i.pointer.primary_down())
                {
                    if let Some(pos) = ui.ctx().pointer_latest_pos() {
                        self.toolbox_height = (bottom_edge_y - pos.y).clamp(90.0, max_toolbox_h);
                    }
                    ui.ctx().request_repaint();
                } else {
                    self.toolbox_height = self.toolbox_height.clamp(90.0, max_toolbox_h);
                }

                let panel_resp = egui::Panel::bottom("toolbox")
                    .resizable(false)
                    .exact_size(self.toolbox_height)
                    .show_separator_line(true)
                    .show(ui, |ui| {
                        let (acts, pact) = render_toolbox(
                            ui,
                            &mut self.toolbox_state,
                            toolbox_data,
                            &mut tab_changed,
                            false,
                        );
                        actions = acts;
                        toolbox_panel_act = pact;
                    });

                let panel_rect = panel_resp.response.rect;
                let split_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(panel_rect.min.x, panel_rect.min.y - 5.0),
                    egui::Pos2::new(panel_rect.max.x, panel_rect.min.y + 5.0),
                );
                let split_resp = ui.interact(split_rect, splitter_id, egui::Sense::click_and_drag());
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    let col = if split_resp.dragged() {
                        pal.splitter_drag
                    } else {
                        pal.splitter_hover
                    };
                    ui.ctx()
                        .layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            ui.scope_id().with("toolbox_splitter_line"),
                        ))
                        .line_segment(
                            [
                                egui::Pos2::new(panel_rect.min.x, panel_rect.min.y),
                                egui::Pos2::new(panel_rect.max.x, panel_rect.min.y),
                            ],
                            Stroke::new(2.0, col),
                        );
                }
                if split_resp.dragged() {
                    if let Some(pos) = ui.ctx().pointer_latest_pos() {
                        self.toolbox_height = (bottom_edge_y - pos.y).clamp(90.0, max_toolbox_h);
                    }
                    ui.ctx().request_repaint();
                } else if split_resp.double_clicked() {
                    self.toolbox_height = 240.0;
                }
            }
        }

        if tab_changed.is_some() && self.toolbox_minimized {
            self.toolbox_minimized = false;
        }
        match toolbox_panel_act {
            ToolboxPanelAction::None => {}
            ToolboxPanelAction::ToggleMinimize => {
                self.toolbox_minimized = !self.toolbox_minimized;
            }
            ToolboxPanelAction::Hide => {
                self.show_toolbox = false;
                self.toolbox_minimized = false;
            }
        }

        if let Some(tab) = tab_changed {
            match tab {
                ToolboxTab::History if self.history_deals.is_empty() && self.history_orders.is_empty() => {
                    actions.push(ToolboxAction::ChangeHistoryDays(self.history_days));
                }
                ToolboxTab::News if self.news.is_empty() && !self.news_loading => {
                    actions.push(ToolboxAction::RefreshNews);
                }
                ToolboxTab::Calendar if self.calendar.is_empty() && !self.calendar_loading => {
                    actions.push(ToolboxAction::RefreshCalendar);
                }
                ToolboxTab::Codebase if self.codebase.is_empty() => {
                    actions.push(ToolboxAction::RefreshCodebase);
                }
                ToolboxTab::Experts | ToolboxTab::Journal => {
                    actions.push(ToolboxAction::RefreshLogs);
                }
                _ => {}
            }
        }
        for act in actions {
            self.handle_toolbox_action(act);
        }

        // 5. Center Multi-Chart Grid + Scroll-Left Pagination Trigger
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.panel_fill))
            .show(ui, |ui| {
                self.render_chart_grid_panel(ui, &all_symbols, &pal);
            });

        if self.show_order_window {
            let mut open = true;
            let title = format!("Order — {}", self.active_symbol());
            egui::Window::new(title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(305.0)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        for kind in [OrderKind::Market, OrderKind::Limit, OrderKind::Stop] {
                            if ui
                                .selectable_label(self.order_kind == kind, kind.as_str())
                                .clicked()
                            {
                                self.order_kind = kind;
                            }
                        }
                    });
                    ui.add_space(6.0);

                    ui.label("Volume (Lots)");
                    ui.add(egui::TextEdit::singleline(&mut self.order_volume).desired_width(f32::INFINITY));
                    ui.horizontal(|ui| {
                        for lot in ["0.01", "0.05", "0.10", "0.50", "1.00"] {
                            if ui.small_button(lot).clicked() {
                                self.order_volume = lot.into();
                            }
                        }
                    });

                    if self.order_kind != OrderKind::Market {
                        ui.add_space(4.0);
                        ui.label("Limit / Stop Price");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.order_price)
                                .hint_text("Entry price")
                                .desired_width(f32::INFINITY),
                        );
                    }

                    ui.add_space(4.0);
                    ui.columns(2, |cols| {
                        cols[0].label("Stop Loss");
                        cols[0].add(
                            egui::TextEdit::singleline(&mut self.order_sl)
                                .hint_text("Optional")
                                .desired_width(f32::INFINITY),
                        );
                        cols[1].label("Take Profit");
                        cols[1].add(
                            egui::TextEdit::singleline(&mut self.order_tp)
                                .hint_text("Optional")
                                .desired_width(f32::INFINITY),
                        );
                    });

                    if !self.multi_slots.is_empty() || !self.terminals.is_empty() {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("Primary Account:");
                            self.render_primary_account_combo(
                                ui,
                                "order_primary_acct",
                                ui.available_width().max(150.0),
                                true,
                            );
                        })
                        .response
                        .on_hover_text(
                            "Primary account executes single orders (when Broadcast is off) and supplies Reference Equity in Proportional Equity mode.",
                        );
                    }

                    if !self.multi_slots.is_empty() {
                        let connected_n = self.multi_slots.iter().filter(|s| s.connected).count();
                        let enabled_n = self
                            .multi_slots
                            .iter()
                            .filter(|s| s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true))
                            .count();
                        ui.horizontal(|ui| {
                            ui.checkbox(
                                &mut self.broadcast_all_accounts,
                                format!("Send to All Enabled ({enabled_n}/{connected_n})"),
                            );
                        });
                        if self.broadcast_all_accounts {
                            ui.horizontal(|ui| {
                                ui.label("Lot:");
                                for mode in [BroadcastLotMode::SameLot, BroadcastLotMode::ProportionalEquity] {
                                    if ui
                                        .selectable_label(self.broadcast_lot_mode == mode, mode.label())
                                        .clicked()
                                    {
                                        self.broadcast_lot_mode = mode;
                                    }
                                }
                            });
                            ui.checkbox(&mut self.sync_linked_sltp_close, "Sync SL/TP & Close across linked accounts");
                            let primary_exe = self.active_terminal_exe();
                            let mut order_switch_primary: Option<String> = None;
                            egui::ScrollArea::vertical()
                                .id_salt("order_targets_scroll")
                                .max_height(88.0)
                                .show(ui, |ui| {
                                    for slot in &self.multi_slots {
                                        let is_primary = !primary_exe.is_empty()
                                            && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                                        let entry = self
                                            .multi_enabled
                                            .entry(slot.exe_path.clone())
                                            .or_insert(true);
                                        let info = match &slot.account {
                                            Some(_) if self.hide_sensitive_info => {
                                                format!("{} (#••••, Eq ••••)", slot.label)
                                            }
                                            Some(a) => format!("{} (#{}, Eq {:.0} {})", slot.label, a.login, a.equity, a.currency),
                                            None => format!("{} (Offline)", slot.label),
                                        };
                                        ui.horizontal(|ui| {
                                            ui.add_enabled_ui(slot.connected, |ui| {
                                                ui.checkbox(entry, info);
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let btn_lbl = if is_primary { "Primary" } else { "Set Primary" };
                                                    if ui
                                                        .selectable_label(is_primary, btn_lbl)
                                                        .clicked()
                                                        && !is_primary
                                                    {
                                                        order_switch_primary = Some(slot.exe_path.clone());
                                                    }
                                                },
                                            );
                                        });
                                    }
                                });
                            if let Some(exe) = order_switch_primary {
                                self.select_terminal(exe);
                            }
                        }
                    }

                    ui.add_space(10.0);
                    let ord_sym = self.active_symbol().to_string();
                    let d = self.active_pane().digits;
                    let tk = self.ticks.get(&ord_sym);
                    let bid_str = tk.map(|t| format!("{:.d$}", t.bid)).unwrap_or_else(|| "---".into());
                    let ask_str = tk.map(|t| format!("{:.d$}", t.ask)).unwrap_or_else(|| "---".into());
                    let has_pipe = self.multi_slots.iter().any(|s| s.connected);
                    let can_trade = self.mt5_connected || has_pipe;

                    ui.columns(2, |cols| {
                        let sell_btn = egui::Button::new(
                            RichText::new(format!("SELL\n{bid_str}"))
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(220, 38, 38))
                        .min_size(Vec2::new(cols[0].available_width(), 44.0));
                        if cols[0].add_enabled(can_trade, sell_btn).clicked() {
                            self.submit_order("SELL");
                        }

                        let buy_btn = egui::Button::new(
                            RichText::new(format!("BUY\n{ask_str}"))
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(22, 163, 74))
                        .min_size(Vec2::new(cols[1].available_width(), 44.0));
                        if cols[1].add_enabled(can_trade, buy_btn).clicked() {
                            self.submit_order("BUY");
                        }
                    });

                    if !can_trade {
                        ui.add_space(8.0);
                        ui.small("Open & log into MetaTrader 5 to send orders.");
                    }
                });
            if !open {
                self.show_order_window = false;
            }
        }

        if self.show_about_modal {
            let mut open = true;
            egui::Window::new("About Advanced Meta UI")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.heading("Advanced Meta UI v0.1.0");
                    ui.label("Native Rust (eframe/egui) MetaTrader 5 Desktop Workspace");
                    ui.separator();
                    ui.label("• Native Rust Named Pipe IPC to MetaTrader 5 with automatic Python fallback");
                    ui.label("• Synthetic M45 timeframe aggregated cleanly from M15 bars");
                    ui.label("• Interactive SL / TP line dragging & entry-to-stop creation");
                    if let Some(h) = &self.hello {
                        ui.separator();
                        if self.hide_sensitive_info {
                            ui.small("Broker: ••••• | Account #•••• | •••••");
                        } else {
                            ui.small(format!("Broker: {} | Account #{} | {}", h.broker, h.account, h.server));
                            ui.small(format!("Terminal: {}", h.terminal_path));
                        }
                    }
                });
            if !open {
                self.show_about_modal = false;
            }
        }

        if self.show_settings_modal {
            self.render_settings_window(&ctx);
        }

        ctx.input(|i| {
            let vp = i.viewport();
            if !self.pending_maximize {
                if let Some(max) = vp.maximized {
                    self.window_maximized = max;
                }
            }
            if !self.window_maximized {
                if let Some(inner) = vp.inner_rect {
                    if inner.width() >= 800.0 && inner.height() >= 500.0 {
                        self.window_width = Some(inner.width());
                        self.window_height = Some(inner.height());
                    }
                }
                if let Some(outer) = vp.outer_rect {
                    if outer.min.x >= -50.0 && outer.min.y >= -50.0 {
                        self.window_x = Some(outer.min.x);
                        self.window_y = Some(outer.min.y);
                    }
                }
            }
        });
        self.maybe_save_workspace_config(false);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.maybe_save_workspace_config(true);
    }
}

impl AdvancedMetaApp {
    fn render_settings_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut chosen_theme: Option<AppTheme> = None;
        let mut chosen_bridge_mode: Option<BridgeMode> = None;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.strong("Theme");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for theme_opt in [AppTheme::Dark, AppTheme::Light] {
                        let selected = self.theme == theme_opt;
                        if ui.radio(selected, theme_opt.label()).clicked() && !selected {
                            chosen_theme = Some(theme_opt);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Chart & Indicators");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Style:");
                    for (style, lbl) in [
                        (ChartStyle::Bars, "Bars"),
                        (ChartStyle::Candlesticks, "Candles"),
                        (ChartStyle::Line, "Line"),
                    ] {
                        if ui.selectable_label(self.chart_style == style, lbl).clicked() {
                            self.chart_style = style;
                        }
                    }
                });
                ui.checkbox(&mut self.show_grid, "Show Grid");
                ui.checkbox(&mut self.show_volume, "Show Volume");
                ui.checkbox(&mut self.show_ema20, "Show EMA 20");
                ui.checkbox(&mut self.show_ema50, "Show EMA 50");
                ui.checkbox(&mut self.show_trade_lines, "Show Order / Position Lines");
                ui.checkbox(&mut self.chart_hover_mode, "Chart Hover Mode (Expand on Hover)")
                    .on_hover_text(
                        "In multi-chart layouts, hovering across charts highlights and expands the active chart.",
                    );
                ui.indent("chart_hover_style_indent", |ui| {
                    ui.add_enabled_ui(self.chart_hover_mode, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Style:");
                            for style in ChartHoverStyle::ALL {
                                if ui
                                    .radio(self.chart_hover_style == style, style.label())
                                    .clicked()
                                {
                                    self.chart_hover_style = style;
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            "Classic: expands hovered chart while neighbors adjust. Popup: floats the hovered chart larger without shrinking other charts.",
                        );
                    });
                });
                let mut auto_scroll = self.active_pane().chart_state.auto_scroll;
                let mut chart_shift = self.active_pane().chart_state.chart_shift;
                if ui.checkbox(&mut auto_scroll, "Auto Scroll").changed() {
                    self.active_pane_mut().chart_state.auto_scroll = auto_scroll;
                }
                if ui.checkbox(&mut chart_shift, "Chart Shift").changed() {
                    let pane = self.active_pane_mut();
                    pane.chart_state.chart_shift = chart_shift;
                    pane.chart_state.right_offset_bars = if chart_shift { -10.0 } else { 0.0 };
                }

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Workspace Panels");
                ui.add_space(4.0);
                ui.checkbox(&mut self.show_toolbar, "Top Toolbar");
                ui.checkbox(&mut self.show_drawing_toolbar, "Left Drawing Toolbar");
                ui.checkbox(&mut self.show_status_bar, "Bottom Status Bar");
                ui.checkbox(&mut self.show_toolbox, "Bottom Toolbox");

                ui.add_space(8.0);
                ui.separator();
                ui.strong("MT5 Bridge Engine");
                ui.add_space(4.0);
                for mode in BridgeMode::ALL {
                    if ui
                        .radio(self.bridge_mode == mode, mode.label())
                        .clicked()
                    {
                        chosen_bridge_mode = Some(mode);
                    }
                }
                ui.small(format!(
                    "Active Primary Bridge: {}",
                    self.active_primary_bridge.label()
                ));

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Privacy");
                ui.add_space(4.0);
                ui.checkbox(&mut self.hide_sensitive_info, "Hide Sensitive Information")
                    .on_hover_text(
                        "Hides account balances, equity, margin, account IDs/servers, profits, and order/position lot sizes across menus, toolbox, and charts.",
                    );
            });

        if let Some(theme) = chosen_theme {
            self.set_theme(theme, ctx);
        }
        if let Some(mode) = chosen_bridge_mode {
            self.apply_bridge_mode(mode);
        }
        if !open {
            self.show_settings_modal = false;
        }
    }

    fn render_chart_grid_panel(
        &mut self,
        ui: &mut egui::Ui,
        all_symbols: &[String],
        pal: &ThemePalette,
    ) {
        let total_rect = ui.available_rect_before_wrap();
        if total_rect.width() < 20.0 || total_rect.height() < 20.0 || self.panes.is_empty() {
            return;
        }

        let rows = self.chart_layout.row_counts();
        let panes_len = self.panes.len();
        let gap = if panes_len > 1 { 5.0 } else { 0.0 };
        let row_count = rows.len().max(1);
        self.ensure_chart_grid_weights();

        // Update active row/column split drags before rendering panes for zero-latency 1:1 resizing.
        let pointer_pos = ui.ctx().pointer_latest_pos();
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let mut dragging_splitter = false;
        for row_i in 0..row_count.saturating_sub(1) {
            let sid = ui.scope_id().with(("grid_row_split", row_i));
            if ui.ctx().is_being_dragged(sid) && primary_down {
                dragging_splitter = true;
                if let Some(pos) = pointer_pos {
                    drag_split_pair(
                        &mut self.chart_row_weights,
                        row_i,
                        total_rect.height(),
                        gap,
                        total_rect.min.y,
                        pos.y,
                        90.0,
                    );
                }
                ui.ctx().request_repaint();
            }
        }
        for (row_i, &cols) in rows.iter().enumerate() {
            let col_count = cols.max(1);
            for col_i in 0..col_count.saturating_sub(1) {
                let sid = ui.scope_id().with(("grid_col_split", row_i, col_i));
                if ui.ctx().is_being_dragged(sid) && primary_down {
                    dragging_splitter = true;
                    if let Some(pos) = pointer_pos {
                        if let Some(col_w) = self.chart_col_weights.get_mut(row_i) {
                            drag_split_pair(
                                col_w,
                                col_i,
                                total_rect.width(),
                                gap,
                                total_rect.min.x,
                                pos.x,
                                130.0,
                            );
                        }
                    }
                    ui.ctx().request_repaint();
                }
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(self.last_hover_anim_at).as_secs_f32();
        self.last_hover_anim_at = now;
        let popup_area_id = ui.scope_id().with("chart_hover_popup_area");
        let over_other_window = pointer_pos.is_some_and(|p| {
            ui.ctx()
                .layer_id_at(p)
                .is_some_and(|lid| lid.order >= egui::Order::Middle && lid.id != popup_area_id)
        });
        let grid_pointer_pos = if over_other_window { None } else { pointer_pos };
        let popup_open = egui::Popup::is_any_open(ui.ctx());
        let dragging_any = ui.ctx().dragged_id().is_some();
        let hover_target_pane = resolve_hovered_pane(
            self.chart_hover_mode,
            &self.panes,
            panes_len,
            total_rect,
            grid_pointer_pos,
            self.last_hovered_pane,
            dragging_splitter,
            popup_open,
            dragging_any,
        );
        self.last_hovered_pane = hover_target_pane;
        if self.chart_hover_mode && panes_len > 1 && !dragging_splitter && !popup_open && !dragging_any {
            if let Some(idx) = hover_target_pane {
                self.active_pane = idx;
            }
        }
        let classic_active = self.chart_hover_mode
            && panes_len > 1
            && self.chart_hover_style == ChartHoverStyle::Classic;
        let popup_active = self.chart_hover_mode
            && panes_len > 1
            && self.chart_hover_style == ChartHoverStyle::Popup;
        if dragging_splitter {
            self.hover_row_weights = self.chart_row_weights.clone();
            self.hover_col_weights = self.chart_col_weights.clone();
            self.hover_popup_pane = None;
            self.hover_popup_rect = None;
        } else if step_hover_weights(
            &mut self.hover_row_weights,
            &mut self.hover_col_weights,
            &self.chart_row_weights,
            &self.chart_col_weights,
            &rows,
            hover_target_pane,
            classic_active,
            dt,
        ) {
            ui.ctx().request_repaint();
        }

        let row_heights = compute_split_sizes(total_rect.height(), gap, &self.hover_row_weights);
        let mut row_bounds = Vec::with_capacity(row_count);
        let mut cur_y = total_rect.min.y;
        for (row_i, &rh) in row_heights.iter().enumerate() {
            let y1 = if row_i + 1 == row_count {
                total_rect.max.y
            } else {
                (cur_y + rh).min(total_rect.max.y)
            };
            row_bounds.push((cur_y, y1));
            cur_y = y1 + gap;
        }

        let mut row_col_bounds: Vec<Vec<(f32, f32)>> = Vec::with_capacity(row_count);
        for (row_i, &cols) in rows.iter().enumerate() {
            let col_count = cols.max(1);
            let col_widths = compute_split_sizes(
                total_rect.width(),
                gap,
                &self.hover_col_weights[row_i],
            );
            let mut cols_b = Vec::with_capacity(col_count);
            let mut cur_x = total_rect.min.x;
            for (col_i, &cw) in col_widths.iter().enumerate() {
                let x1 = if col_i + 1 == col_count {
                    total_rect.max.x
                } else {
                    (cur_x + cw).min(total_rect.max.x)
                };
                cols_b.push((cur_x, x1));
                cur_x = x1 + gap;
            }
            row_col_bounds.push(cols_b);
        }

        // Register splitter handles before rendering panes so dividers keep priority over chart plots.
        let mut hovering_splitter = false;
        let mut reset_rows = false;
        let mut reset_col_row: Option<usize> = None;
        let fg_painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            ui.scope_id().with("grid_split_overlay"),
        ));

        for row_i in 0..row_count.saturating_sub(1) {
            let split_center_y = row_bounds[row_i].1 + gap * 0.5;
            let split_rect = egui::Rect::from_min_max(
                egui::Pos2::new(total_rect.min.x, split_center_y - 4.5),
                egui::Pos2::new(total_rect.max.x, split_center_y + 4.5),
            );
            let sid = ui.scope_id().with(("grid_row_split", row_i));
            let sresp = ui.interact(split_rect, sid, egui::Sense::click_and_drag());
            if sresp.hovered() || sresp.dragged() {
                hovering_splitter = true;
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                let col = if sresp.dragged() {
                    pal.splitter_drag
                } else {
                    pal.splitter_hover
                };
                fg_painter.line_segment(
                    [
                        egui::Pos2::new(total_rect.min.x, split_center_y),
                        egui::Pos2::new(total_rect.max.x, split_center_y),
                    ],
                    Stroke::new(2.0, col),
                );
                if sresp.dragged() {
                    ui.ctx().request_repaint();
                }
            }
            if sresp.double_clicked() {
                reset_rows = true;
            }
        }

        for (row_i, cols_b) in row_col_bounds.iter().enumerate() {
            let (y0, y1) = row_bounds[row_i];
            let col_count = cols_b.len();
            for col_i in 0..col_count.saturating_sub(1) {
                let split_center_x = cols_b[col_i].1 + gap * 0.5;
                let split_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(split_center_x - 4.5, y0),
                    egui::Pos2::new(split_center_x + 4.5, y1),
                );
                let sid = ui.scope_id().with(("grid_col_split", row_i, col_i));
                let sresp = ui.interact(split_rect, sid, egui::Sense::click_and_drag());
                if sresp.hovered() || sresp.dragged() {
                    hovering_splitter = true;
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    let col = if sresp.dragged() {
                        pal.splitter_drag
                    } else {
                        pal.splitter_hover
                    };
                    fg_painter.line_segment(
                        [
                            egui::Pos2::new(split_center_x, y0),
                            egui::Pos2::new(split_center_x, y1),
                        ],
                        Stroke::new(2.0, col),
                    );
                    if sresp.dragged() {
                        ui.ctx().request_repaint();
                    }
                }
                if sresp.double_clicked() {
                    reset_col_row = Some(row_i);
                }
            }
        }

        let mut base_rects = Vec::with_capacity(panes_len);
        for (row_i, cols_b) in row_col_bounds.iter().enumerate() {
            let (y0, y1) = row_bounds[row_i];
            for &(x0, x1) in cols_b {
                if base_rects.len() >= panes_len {
                    break;
                }
                base_rects.push(egui::Rect::from_min_max(
                    egui::Pos2::new(x0, y0),
                    egui::Pos2::new(x1, y1),
                ));
            }
        }

        let (active_popup, popup_animating) = if dragging_splitter {
            (None, false)
        } else {
            step_hover_popup(
                &mut self.hover_popup_pane,
                &mut self.hover_popup_rect,
                &base_rects,
                total_rect,
                if popup_active { hover_target_pane } else { None },
                dt,
            )
        };
        if popup_animating {
            ui.ctx().request_repaint();
        }

        let active_idx = self.active_pane.min(panes_len - 1);
            let mt5_connected = self.mt5_connected;
            let server_now_sec = self.current_server_now_sec();
            let shared = PaneRenderShared {
            positions: &self.positions,
            orders: &self.orders,
            alerts: &self.alerts,
            synced_crosshair: self.shared_crosshair.as_ref(),
            ticks: &self.ticks,
            server_now_sec,
            watchlist: &self.watchlist,
            all_symbols,
            chart_style: self.chart_style,
            show_grid: self.show_grid,
            show_volume: self.show_volume,
            show_ema20: self.show_ema20,
            show_ema50: self.show_ema50,
            show_trade_lines: self.show_trade_lines,
            hide_sensitive_info: self.hide_sensitive_info,
            mt5_connected,
            theme: self.theme,
            pal,
        };
        let mut acts = PaneFrameActions::default();

        for (pane_idx, &cell_rect) in base_rects.iter().enumerate() {
            if active_popup.is_some_and(|(pi, _)| pi == pane_idx) {
                // Keep a clean recessed slot in the underlying grid while the popup card floats above it.
                ui.painter().rect_filled(cell_rect, 0.0, pal.rail_fill);
                ui.painter().rect_stroke(
                    cell_rect,
                    0.0,
                    Stroke::new(1.0, pal.chart_border),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    cell_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{} • Expanded", self.panes[pane_idx].symbol),
                    egui::FontId::proportional(12.0),
                    pal.muted_fg,
                );
                continue;
            }

            self.panes[pane_idx].last_rect = Some(cell_rect);
            let blocked_by_popup = active_popup.is_some_and(|(_, pr)| {
                pointer_pos.is_some_and(|p| pr.contains(p))
            });
            if !blocked_by_popup
                && !hovering_splitter
                && ui.rect_contains_pointer(cell_rect)
                && ui.input(|i| i.pointer.any_pressed())
            {
                acts.clicked_pane = Some(pane_idx);
            }

            render_chart_pane_cell(
                ui,
                cell_rect,
                pane_idx,
                panes_len,
                pane_idx == active_idx,
                &shared,
                &mut self.panes[pane_idx],
                &mut acts,
            );
            if panes_len > 1 {
                let (bw, bcol) = if pane_idx == active_idx {
                    (1.5, pal.accent)
                } else {
                    (1.0, pal.chart_border)
                };
                ui.painter().rect_stroke(
                    cell_rect,
                    0.0,
                    Stroke::new(bw, bcol),
                    egui::StrokeKind::Inside,
                );
            }
        }

        if let Some((pop_idx, pop_rect)) = active_popup {
            self.panes[pop_idx].last_rect = Some(pop_rect);
            let is_active = pop_idx == active_idx;
            let theme = self.theme;
            let panes_ref = &mut self.panes[pop_idx];
            egui::Area::new(popup_area_id)
                .order(egui::Order::Middle)
                .fixed_pos(pop_rect.min)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    ui.set_clip_rect(total_rect);
                    let shadow = egui::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 2,
                        color: Color32::from_black_alpha(if theme.is_dark() { 145 } else { 75 }),
                    };
                    ui.painter()
                        .add(shadow.as_shape(pop_rect, egui::CornerRadius::ZERO));
                    ui.painter().rect_filled(pop_rect, 0.0, pal.panel_fill);

                    if !hovering_splitter
                        && ui.rect_contains_pointer(pop_rect)
                        && ui.input(|i| i.pointer.any_pressed())
                    {
                        acts.clicked_pane = Some(pop_idx);
                    }

                    render_chart_pane_cell(
                        ui,
                        pop_rect,
                        pop_idx,
                        panes_len,
                        is_active,
                        &shared,
                        panes_ref,
                        &mut acts,
                    );

                    ui.painter().rect_stroke(
                        pop_rect,
                        0.0,
                        Stroke::new(2.0, pal.accent),
                        egui::StrokeKind::Inside,
                    );
                    ui.expand_to_include_rect(pop_rect);
                });
        }

        let clicked_pane = acts.clicked_pane;
        let open_settings_pane = acts.open_settings_pane;
        let open_order_pane = acts.open_order_pane;
        let refresh_pane = acts.refresh_pane;
        let frame_crosshair = acts.frame_crosshair;
        let mod_positions = acts.mod_positions;
        let mod_orders = acts.mod_orders;
        let add_alerts = acts.add_alerts;
        let move_alerts = acts.move_alerts;
        let toggle_alerts = acts.toggle_alerts;
        let delete_alerts = acts.delete_alerts;
        let need_more_panes = acts.need_more_panes;
        let sym_change = acts.sym_change;
        let tf_change = acts.tf_change;
        let close_pane = acts.close_pane;

        if reset_rows {
            self.chart_row_weights = normalize_split_weights(&[], row_count);
            if !self.chart_hover_mode {
                self.hover_row_weights = self.chart_row_weights.clone();
            }
        }
        if let Some(ri) = reset_col_row {
            if let Some(col_w) = self.chart_col_weights.get_mut(ri) {
                let cols = col_w.len();
                *col_w = normalize_split_weights(&[], cols);
                if !self.chart_hover_mode {
                    if let Some(hcol) = self.hover_col_weights.get_mut(ri) {
                        *hcol = col_w.clone();
                    }
                }
            }
        }
        if let Some(idx) = clicked_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
        }
        if let Some(idx) = open_settings_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
            self.show_settings_modal = true;
        }
        if let Some(idx) = open_order_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
            self.show_order_window = true;
        }
        if let Some(idx) = refresh_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
            if self.mt5_connected {
                self.worker.send(&DriverCommand::SyncState);
                self.multi_bridge.send(MultiCommand::RefreshNow);
                self.request_pane_bars(self.active_pane, 0);
            } else {
                if let Some(pane) = self.panes.get_mut(self.active_pane) {
                    pane.bars_error = Some("Restarting MT5 IPC connection...".into());
                    pane.pending_bars_req = None;
                }
                self.worker.request_restart();
            }
        }
        if frame_crosshair != self.shared_crosshair {
            self.shared_crosshair = frame_crosshair;
            ui.ctx().request_repaint();
        }
        for (ticket, sl, tp) in mod_positions {
            self.handle_toolbox_action(ToolboxAction::ModifyPosition { ticket, sl, tp });
        }
        for (ticket, price, sl, tp) in mod_orders {
            self.handle_toolbox_action(ToolboxAction::ModifyOrder {
                ticket,
                price,
                sl,
                tp,
            });
        }
        for (symbol, condition, value) in add_alerts {
            self.handle_toolbox_action(ToolboxAction::AddAlert {
                symbol,
                condition,
                value,
                note: String::new(),
            });
        }
        for (id, value) in move_alerts {
            self.handle_toolbox_action(ToolboxAction::MoveAlert { id, value });
        }
        for id in toggle_alerts {
            self.handle_toolbox_action(ToolboxAction::ToggleAlert(id));
        }
        for id in delete_alerts {
            self.handle_toolbox_action(ToolboxAction::DeleteAlert(id));
        }
        for idx in need_more_panes {
            if let Some(pane) = self.panes.get_mut(idx) {
                if !pane.loading_history
                    && pane.has_more_history
                    && !pane.bars.is_empty()
                    && pane.last_history_req_at.elapsed() >= Duration::from_millis(350)
                {
                    pane.last_history_req_at = Instant::now();
                    pane.loading_history = true;
                    let start_pos = pane.bars.len().saturating_sub(10) as u32;
                    self.request_pane_bars(idx, start_pos);
                }
            }
        }

        if let Some((idx, sym)) = sym_change {
            let tf = self.panes.get(idx).map(|p| p.timeframe).unwrap_or(Timeframe::M15);
            self.set_pane_symbol_or_tf(idx, sym, tf);
        } else if let Some((idx, tf)) = tf_change {
            if let Some(sym) = self.panes.get(idx).map(|p| p.symbol.clone()) {
                self.set_pane_symbol_or_tf(idx, sym, tf);
            }
        } else if let Some(idx) = close_pane {
            self.close_chart_pane(idx);
        }
    }

    fn render_right_watchlist(&mut self, ui: &mut egui::Ui) {
        let filter_resp = ui.add(
            egui::TextEdit::singleline(&mut self.watchlist_filter)
                .hint_text("Filter symbols...")
                .desired_width(f32::INFINITY),
        );
        if self.focus_watchlist_filter {
            filter_resp.request_focus();
            self.focus_watchlist_filter = false;
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 28.0).max(20.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.custom_symbol_input)
                    .hint_text("Add (e.g. US30)")
                    .desired_width(w),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("+").clicked() || enter {
                let sym = self.custom_symbol_input.trim().to_uppercase();
                if !sym.is_empty() {
                    self.add_watchlist_symbol(sym.clone());
                    self.custom_symbol_input.clear();
                    let tf = self.active_timeframe();
                    self.switch_symbol_or_tf(sym, tf);
                }
            }
        });
        ui.separator();

        let pal = ThemePalette::for_theme(self.theme);
        let q = self.watchlist_filter.trim().to_lowercase();
        let mut select_sym: Option<String> = None;
        let mut remove_sym: Option<String> = None;
        let mut add_and_select: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("right_watchlist_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                if self.watchlist.is_empty() {
                    ui.weak("Watchlist empty. Add a symbol above.");
                }
                for sym in &self.watchlist {
                    if !q.is_empty() && !sym.to_lowercase().contains(&q) {
                        continue;
                    }
                    let d = infer_digits(sym, None);
                    let tk = self.ticks.get(sym);
                    let bid = tk
                        .map(|t| format!("{:.d$}", t.bid))
                        .unwrap_or_else(|| "—".into());
                    let ask = tk
                        .map(|t| format!("{:.d$}", t.ask))
                        .unwrap_or_else(|| "—".into());
                    let is_active = *sym == self.active_symbol();

                    let row_w = ui.available_width().max(1.0);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::hover());
                    let row_hovered = ui.rect_contains_pointer(rect);
                    let show_del = row_hovered && row_w > 54.0;
                    let del_rect = egui::Rect::from_center_size(
                        egui::Pos2::new(rect.right() - 12.0, rect.center().y),
                        Vec2::splat(16.0),
                    );
                    let main_rect = if show_del {
                        egui::Rect::from_min_max(
                            rect.min,
                            egui::Pos2::new(del_rect.left() - 2.0, rect.max.y),
                        )
                    } else {
                        rect
                    };
                    let row_resp = ui.interact(
                        main_rect,
                        ui.scope_id().with(("wl_row", sym.as_str())),
                        egui::Sense::click(),
                    );

                    if is_active {
                        ui.painter()
                            .rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                    } else if row_hovered {
                        ui.painter()
                            .rect_filled(rect, 3.0, ui.visuals().widgets.hovered.bg_fill);
                    }

                    let inner = if show_del {
                        egui::Rect::from_min_max(
                            egui::Pos2::new(rect.left() + 6.0, rect.top()),
                            egui::Pos2::new((del_rect.left() - 4.0).max(rect.left() + 6.0), rect.bottom()),
                        )
                    } else {
                        rect.shrink2(Vec2::new(6.0, 0.0))
                    };
                    if inner.width() > 2.0 {
                        let sym_font = egui::FontId::monospace(11.5);
                        let quote_font = egui::FontId::monospace(11.0);
                        let sym_col = if is_active {
                            ui.visuals().strong_text_color()
                        } else {
                            ui.visuals().text_color()
                        };
                        let quote_col = if is_active {
                            ui.visuals().strong_text_color()
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        let quote_str = format!("{bid} / {ask}");

                        let (sym_galley, quote_galley) = ui.fonts_mut(|f| {
                            (
                                f.layout_no_wrap(sym.clone(), sym_font, sym_col),
                                f.layout_no_wrap(quote_str, quote_font, quote_col),
                            )
                        });
                        let sym_w = sym_galley.size().x;
                        let quote_w = quote_galley.size().x;
                        let cy = inner.center().y;

                        let sym_pos = egui::Pos2::new(inner.left(), cy - 0.5 * sym_galley.size().y);
                        ui.painter()
                            .with_clip_rect(inner)
                            .galley(sym_pos, sym_galley, sym_col);

                        let quote_min_x = inner.left() + sym_w + 8.0;
                        if quote_min_x < inner.right() {
                            let quote_clip = egui::Rect::from_min_max(
                                egui::Pos2::new(quote_min_x, inner.top()),
                                inner.right_bottom(),
                            );
                            let qx = if quote_min_x + quote_w <= inner.right() {
                                inner.right() - quote_w
                            } else {
                                quote_min_x
                            };
                            let q_pos = egui::Pos2::new(qx, cy - 0.5 * quote_galley.size().y);
                            ui.painter()
                                .with_clip_rect(quote_clip)
                                .galley(q_pos, quote_galley, quote_col);
                        }
                    }

                    if show_del {
                        let del_resp = ui.interact(
                            del_rect,
                            ui.scope_id().with(("wl_del", sym.as_str())),
                            egui::Sense::click(),
                        );
                        let del_hov = del_resp.hovered();
                        if del_hov {
                            ui.painter().rect_filled(
                                del_rect,
                                3.0,
                                Color32::from_rgba_unmultiplied(pal.err_fg.r(), pal.err_fg.g(), pal.err_fg.b(), 36),
                            );
                        }
                        let x_col = if del_hov { pal.err_fg } else { pal.muted_fg };
                        let xr = del_rect.shrink(4.5);
                        ui.painter().line_segment([xr.left_top(), xr.right_bottom()], Stroke::new(1.4, x_col));
                        ui.painter().line_segment([xr.right_top(), xr.left_bottom()], Stroke::new(1.4, x_col));
                        if del_resp
                            .on_hover_text(format!("Remove {sym} from watchlist"))
                            .clicked()
                        {
                            remove_sym = Some(sym.clone());
                        }
                    }

                    row_resp.context_menu(|ui| {
                        if ui.button(format!("Remove {sym}")).clicked() {
                            remove_sym = Some(sym.clone());
                            ui.close();
                        }
                    });
                    if row_resp
                        .on_hover_text(format!("{sym}  {bid} / {ask}"))
                        .clicked()
                    {
                        select_sym = Some(sym.clone());
                    }
                }

                if !q.is_empty() {
                    if let Some(h) = &self.hello {
                        let matches: Vec<String> = h
                            .symbols
                            .iter()
                            .filter(|s| !self.watchlist.contains(s) && s.to_lowercase().contains(&q))
                            .take(8)
                            .cloned()
                            .collect();
                        if !matches.is_empty() {
                            ui.separator();
                            ui.small("Market Watch Matches:");
                            for sym in matches {
                                if ui.button(format!("+ {sym}")).clicked() {
                                    add_and_select = Some(sym);
                                }
                            }
                        }
                    }
                }
            });

        if let Some(sym) = remove_sym {
            self.remove_watchlist_symbol(&sym);
        } else if let Some(sym) = add_and_select {
            self.add_watchlist_symbol(sym.clone());
            self.watchlist_filter.clear();
            let tf = self.active_timeframe();
            self.switch_symbol_or_tf(sym, tf);
        } else if let Some(sym) = select_sym {
            let tf = self.active_timeframe();
            self.switch_symbol_or_tf(sym, tf);
        }
    }

    fn render_right_alarms(&mut self, ui: &mut egui::Ui, all_symbols: &[String]) -> Vec<ToolboxAction> {
        let pal = ThemePalette::for_theme(self.theme);
        let mut actions = Vec::new();
        if self.toolbox_state.alert_symbol.is_empty() {
            self.toolbox_state.alert_symbol = self.active_symbol().to_string();
        }

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                let half_w = ((ui.available_width() - 8.0) * 0.5).max(36.0);
                egui::ComboBox::from_id_salt("right_alert_sym")
                    .selected_text(&self.toolbox_state.alert_symbol)
                    .width(half_w)
                    .show_ui(ui, |ui| {
                        for s in all_symbols {
                            ui.selectable_value(&mut self.toolbox_state.alert_symbol, s.clone(), s);
                        }
                    });
                egui::ComboBox::from_id_salt("right_alert_cond")
                    .selected_text(self.toolbox_state.alert_condition.label())
                    .width(half_w)
                    .show_ui(ui, |ui| {
                        for c in AlertCondition::ALL {
                            ui.selectable_value(&mut self.toolbox_state.alert_condition, c, c.label());
                        }
                    });
            });

            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 48.0).max(20.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.toolbox_state.alert_value)
                        .hint_text("Price / Value")
                        .desired_width(input_w),
                );
                if ui
                    .small_button("Now")
                    .on_hover_text("Fill with current quote")
                    .clicked()
                {
                    if let Some(tk) = self.ticks.get(&self.toolbox_state.alert_symbol) {
                        let d = infer_digits(&self.toolbox_state.alert_symbol, None);
                        let val = match self.toolbox_state.alert_condition {
                            AlertCondition::AskGte | AlertCondition::AskLte => tk.ask,
                            AlertCondition::SpreadGte => (tk.ask - tk.bid).max(0.0),
                            _ => tk.bid,
                        };
                        self.toolbox_state.alert_value = format!("{val:.d$}");
                    }
                }
            });

            ui.add(
                egui::TextEdit::singleline(&mut self.toolbox_state.alert_note)
                    .hint_text("Note (optional)")
                    .desired_width(f32::INFINITY),
            );

            if ui
                .add(egui::Button::new("+ Create Alarm").min_size(Vec2::new(ui.available_width(), 24.0)))
                .clicked()
            {
                if let Ok(val) = self.toolbox_state.alert_value.trim().parse::<f64>() {
                    if val > 0.0 {
                        actions.push(ToolboxAction::AddAlert {
                            symbol: self.toolbox_state.alert_symbol.clone(),
                            condition: self.toolbox_state.alert_condition,
                            value: val,
                            note: self.toolbox_state.alert_note.trim().to_string(),
                        });
                        self.toolbox_state.alert_value.clear();
                        self.toolbox_state.alert_note.clear();
                    }
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let lbl = if self.alarm_sound { "Sound: On" } else { "Sound: Muted" };
                let col = if self.alarm_sound { pal.ok_fg } else { pal.muted_fg };
                if ui
                    .small_button(RichText::new(lbl).color(col))
                    .on_hover_text("Toggle alarm notification sound")
                    .clicked()
                {
                    self.alarm_sound = !self.alarm_sound;
                }
                if ui
                    .small_button("Test Sound")
                    .on_hover_text("Play alarm chime")
                    .clicked()
                {
                    sound::play_alarm_sound();
                }
            });
        });

        ui.add_space(6.0);
        if self.alerts.is_empty() {
            ui.weak("No alarms configured.");
            return actions;
        }

        egui::ScrollArea::vertical()
            .id_salt("right_alarms_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for a in &self.alerts {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&a.symbol);
                            ui.monospace(format!("{} {}", a.condition.label(), a.value));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").on_hover_text("Delete alarm").clicked() {
                                    actions.push(ToolboxAction::DeleteAlert(a.id));
                                }
                                let state_lbl = if a.enabled { "Armed" } else { "Paused" };
                                let state_col = if a.enabled {
                                    pal.ok_fg
                                } else {
                                    pal.muted_fg
                                };
                                if ui
                                    .small_button(RichText::new(state_lbl).color(state_col))
                                    .clicked()
                                {
                                    actions.push(ToolboxAction::ToggleAlert(a.id));
                                }
                            });
                        });
                        if !a.note.is_empty() || a.hits > 0 {
                            ui.horizontal(|ui| {
                                if a.hits > 0 {
                                    ui.small(format!(
                                        "Hits: {} ({})",
                                        a.hits,
                                        if a.last_triggered.is_empty() { "—" } else { &a.last_triggered }
                                    ));
                                }
                                if !a.note.is_empty() {
                                    ui.small(&a.note);
                                }
                            });
                        }
                    });
                    ui.add_space(3.0);
                }
            });

        actions
    }

    fn render_right_accounts(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        ui.horizontal(|ui| {
            if ui.button("Scan Pipes").clicked() {
                self.multi_bridge.send(MultiCommand::RefreshNow);
            }
            if ui.button("New Order (F9)").clicked() {
                self.show_order_window = true;
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Primary Account").strong());
        self.render_primary_account_combo(
            ui,
            "right_accounts_primary",
            ui.available_width().max(160.0),
            true,
        );
        ui.weak("Chart feed, single orders & Proportional Equity reference.");
        ui.add_space(4.0);
        ui.separator();
        ui.checkbox(&mut self.broadcast_all_accounts, "Broadcast New Orders to All Checked");
        ui.checkbox(&mut self.sync_linked_sltp_close, "Sync SL/TP & Close across Linked");
        ui.horizontal(|ui| {
            ui.small("Lot Mode:");
            for mode in [BroadcastLotMode::SameLot, BroadcastLotMode::ProportionalEquity] {
                if ui
                    .selectable_label(self.broadcast_lot_mode == mode, mode.label())
                    .clicked()
                {
                    self.broadcast_lot_mode = mode;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.small("Bridge:");
            let mut next_mode = None;
            for mode in BridgeMode::ALL {
                if ui
                    .selectable_label(self.bridge_mode == mode, mode.short_label())
                    .on_hover_text(mode.label())
                    .clicked()
                {
                    next_mode = Some(mode);
                }
            }
            if let Some(m) = next_mode {
                self.apply_bridge_mode(m);
            }
        });
        ui.separator();

        if self.multi_slots.is_empty() {
            ui.weak("No MT5 terminals discovered yet.");
            return;
        }

        let primary_exe = self.active_terminal_exe();
        let mut switch_to_exe: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("right_accounts_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for slot in &self.multi_slots {
                    let is_primary =
                        !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            let entry = self
                                .multi_enabled
                                .entry(slot.exe_path.clone())
                                .or_insert(true);
                            ui.checkbox(entry, RichText::new(&slot.label).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (col, txt) = if slot.connected {
                                    let c = if slot.active_bridge == ActiveBridge::PythonFallback {
                                        pal.warn_fg
                                    } else {
                                        pal.ok_fg
                                    };
                                    (c, slot.active_bridge.label())
                                } else {
                                    (pal.muted_fg, "Offline")
                                };
                                ui.colored_label(col, txt).on_hover_text(&slot.status);
                            });
                        });

                        if let Some(acct) = &slot.account {
                            if self.hide_sensitive_info {
                                ui.small("#•••• • ••••• (1:••)");
                                ui.monospace("Bal •••• | Eq ••••");
                            } else {
                                ui.small(format!(
                                    "#{} • {} (1:{})",
                                    acct.login, acct.company, acct.leverage
                                ));
                                ui.monospace(format!(
                                    "Bal {:.2} | Eq {:.2} {}",
                                    acct.balance, acct.equity, acct.currency
                                ));
                            }
                            ui.small(format!(
                                "Pos: {} | Pending: {} | Trade: {}",
                                slot.positions.len(),
                                slot.orders.len(),
                                if acct.trade_allowed { "Enabled" } else { "Disabled" }
                            ));
                        } else {
                            ui.small(&slot.status);
                        }

                        ui.horizontal(|ui| {
                            let radio_lbl = if is_primary {
                                RichText::new("Primary Account").color(pal.accent).strong()
                            } else {
                                RichText::new("Set as Primary")
                            };
                            if ui.radio(is_primary, radio_lbl).clicked() && !is_primary {
                                switch_to_exe = Some(slot.exe_path.clone());
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });

        if let Some(exe) = switch_to_exe {
            self.select_terminal(exe);
        }
    }
}

fn draw_right_rail_button(
    ui: &mut egui::Ui,
    active: bool,
    has_badge: bool,
    pal: &ThemePalette,
    paint_icon: fn(&egui::Painter, egui::Rect, Color32),
) -> egui::Response {
    let size = Vec2::splat(28.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let bg = if active {
        pal.rail_btn_active_bg
    } else if hovered {
        pal.rail_btn_hover_bg
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        pal.rail_btn_active_fg
    } else if hovered {
        pal.rail_btn_hover_fg
    } else {
        pal.rail_btn_idle_fg
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(5), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(5),
            Stroke::new(1.0, pal.rail_btn_active_border),
            egui::StrokeKind::Inside,
        );
    }
    paint_icon(ui.painter(), rect.shrink(6.0), fg);
    if has_badge {
        let dot_pos = egui::Pos2::new(rect.max.x - 4.5, rect.min.y + 4.5);
        ui.painter()
            .circle_filled(dot_pos, 2.8, pal.warn_fg);
    }
    resp
}

fn paint_watchlist_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.5, col);
    for row in 0..3 {
        let t = row as f32 / 2.0;
        let y = r.min.y + 2.0 + t * (r.height() - 4.0);
        painter.circle_filled(egui::Pos2::new(r.min.x + 1.5, y), 1.2, col);
        painter.line_segment(
            [
                egui::Pos2::new(r.min.x + 4.8, y),
                egui::Pos2::new(r.max.x - 0.5, y),
            ],
            stroke,
        );
    }
}

fn paint_alarm_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.4, col);
    let cx = r.center().x;
    let top_y = r.min.y + 1.5;
    let base_y = r.max.y - 3.5;
    let mid_y = (top_y + base_y) * 0.55;
    let half_top = r.width() * 0.28;
    let half_bot = r.width() * 0.44;

    // Clapper knob on top & bottom skirt
    painter.circle_filled(egui::Pos2::new(cx, top_y), 1.1, col);
    let pts = [
        egui::Pos2::new(cx - half_bot, base_y),
        egui::Pos2::new(cx - half_top, mid_y),
        egui::Pos2::new(cx - half_top * 0.65, top_y + 2.0),
        egui::Pos2::new(cx + half_top * 0.65, top_y + 2.0),
        egui::Pos2::new(cx + half_top, mid_y),
        egui::Pos2::new(cx + half_bot, base_y),
    ];
    painter.line_segment([pts[0], pts[1]], stroke);
    painter.line_segment([pts[1], pts[2]], stroke);
    painter.line_segment([pts[2], pts[3]], stroke);
    painter.line_segment([pts[3], pts[4]], stroke);
    painter.line_segment([pts[4], pts[5]], stroke);
    painter.line_segment([pts[5], pts[0]], stroke);
    painter.circle_filled(egui::Pos2::new(cx, r.max.y - 1.2), 1.3, col);
}

fn paint_accounts_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.3, col);
    let c = r.center();
    let top = egui::Pos2::new(c.x, r.min.y + 2.5);
    let bot_l = egui::Pos2::new(r.min.x + 2.5, r.max.y - 2.5);
    let bot_r = egui::Pos2::new(r.max.x - 2.5, r.max.y - 2.5);
    painter.line_segment([top, bot_l], stroke);
    painter.line_segment([top, bot_r], stroke);
    painter.line_segment([bot_l, bot_r], stroke);
    painter.circle_filled(top, 2.2, col);
    painter.circle_filled(bot_l, 2.2, col);
    painter.circle_filled(bot_r, 2.2, col);
}

#[allow(clippy::too_many_arguments)]
fn resolve_hovered_pane(
    chart_hover_mode: bool,
    panes: &[ChartPane],
    panes_len: usize,
    total_rect: egui::Rect,
    pointer_pos: Option<egui::Pos2>,
    last_hovered: Option<usize>,
    dragging_splitter: bool,
    popup_open: bool,
    dragging_any: bool,
) -> Option<usize> {
    if !chart_hover_mode || panes_len <= 1 || dragging_splitter {
        return None;
    }
    if popup_open || dragging_any {
        return last_hovered.filter(|&i| i < panes_len);
    }
    let pos = pointer_pos?;
    if !total_rect.contains(pos) {
        return None;
    }
    let kept_prev = last_hovered.filter(|&i| {
        panes
            .get(i)
            .and_then(|p| p.last_rect)
            .is_some_and(|r| r.contains(pos))
    });
    kept_prev
        .or_else(|| {
            panes[..panes_len]
                .iter()
                .position(|p| p.last_rect.is_some_and(|r| r.contains(pos)))
        })
        .or_else(|| last_hovered.filter(|&i| i < panes_len))
}

fn pane_row_col(row_counts: &[usize], pane_idx: usize) -> Option<(usize, usize)> {
    let mut offset = 0usize;
    for (row_i, &cols) in row_counts.iter().enumerate() {
        let col_count = cols.max(1);
        if pane_idx < offset + col_count {
            return Some((row_i, pane_idx - offset));
        }
        offset += col_count;
    }
    None
}

fn build_hover_target_weights(
    base_rows: &[f32],
    base_cols: &[Vec<f32>],
    hovered_rc: Option<(usize, usize)>,
) -> (Vec<f32>, Vec<Vec<f32>>) {
    let mut target_rows = normalize_split_weights(base_rows, base_rows.len());
    let mut target_cols: Vec<Vec<f32>> = base_cols
        .iter()
        .map(|row| normalize_split_weights(row, row.len()))
        .collect();

    if let Some((hr, hc)) = hovered_rc {
        if target_rows.len() > 1 && hr < target_rows.len() {
            let row_boost = if target_rows.len() == 2 { 2.05 } else { 2.35 };
            target_rows[hr] *= row_boost;
            target_rows = normalize_split_weights(&target_rows, target_rows.len());
        }
        if let Some(row_c) = target_cols.get_mut(hr) {
            let col_count = row_c.len();
            if col_count > 1 && hc < col_count {
                let col_boost = 1.85 + 0.25 * (col_count.saturating_sub(2) as f32);
                row_c[hc] *= col_boost;
                *row_c = normalize_split_weights(row_c, col_count);
            }
        }
    }
    (target_rows, target_cols)
}

fn damp_weight_vec(cur: &mut Vec<f32>, target: &[f32], alpha: f32) -> bool {
    if cur.len() != target.len() {
        *cur = target.to_vec();
        return false;
    }
    let mut animating = false;
    for (c, &t) in cur.iter_mut().zip(target.iter()) {
        let diff = t - *c;
        if diff.abs() <= 0.002 {
            *c = t;
        } else {
            *c += diff * alpha;
            animating = true;
        }
    }
    animating
}

#[allow(clippy::too_many_arguments)]
fn step_hover_weights(
    cur_rows: &mut Vec<f32>,
    cur_cols: &mut Vec<Vec<f32>>,
    base_rows: &[f32],
    base_cols: &[Vec<f32>],
    row_counts: &[usize],
    hovered_pane: Option<usize>,
    enabled: bool,
    dt: f32,
) -> bool {
    let hovered_rc = if enabled {
        hovered_pane.and_then(|idx| pane_row_col(row_counts, idx))
    } else {
        None
    };
    let (target_rows, target_cols) =
        build_hover_target_weights(base_rows, base_cols, hovered_rc);

    // Fast, responsive exponential easing (~120-160ms full settle at 20/s).
    let speed = 20.0_f32;
    let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();

    let mut animating = damp_weight_vec(cur_rows, &target_rows, alpha);
    if cur_cols.len() != target_cols.len() {
        *cur_cols = target_cols;
    } else {
        for (c_row, t_row) in cur_cols.iter_mut().zip(target_cols.iter()) {
            if damp_weight_vec(c_row, t_row, alpha) {
                animating = true;
            }
        }
    }
    animating
}

struct PaneRenderShared<'a> {
    positions: &'a [PositionItem],
    orders: &'a [OrderItem],
    alerts: &'a [PriceAlert],
    synced_crosshair: Option<&'a SharedCrosshair>,
    ticks: &'a HashMap<String, TickItem>,
    server_now_sec: i64,
    watchlist: &'a [String],
    all_symbols: &'a [String],
    chart_style: ChartStyle,
    show_grid: bool,
    show_volume: bool,
    show_ema20: bool,
    show_ema50: bool,
    show_trade_lines: bool,
    hide_sensitive_info: bool,
    mt5_connected: bool,
    theme: AppTheme,
    pal: &'a ThemePalette,
}

#[derive(Default)]
struct PaneFrameActions {
    clicked_pane: Option<usize>,
    sym_change: Option<(usize, String)>,
    tf_change: Option<(usize, Timeframe)>,
    close_pane: Option<usize>,
    mod_positions: Vec<(u64, f64, f64)>,
    mod_orders: Vec<(u64, f64, f64, f64)>,
    add_alerts: Vec<(String, AlertCondition, f64)>,
    move_alerts: Vec<(u64, f64)>,
    toggle_alerts: Vec<u64>,
    delete_alerts: Vec<u64>,
    frame_crosshair: Option<SharedCrosshair>,
    need_more_panes: Vec<usize>,
    open_settings_pane: Option<usize>,
    open_order_pane: Option<usize>,
    refresh_pane: Option<usize>,
}

#[allow(clippy::too_many_arguments)]
fn render_chart_pane_cell(
    ui: &mut egui::Ui,
    cell_rect: egui::Rect,
    pane_idx: usize,
    panes_len: usize,
    is_active: bool,
    shared: &PaneRenderShared<'_>,
    pane: &mut ChartPane,
    acts: &mut PaneFrameActions,
) {
    let pal = shared.pal;
    let pane_id = pane.id;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(cell_rect)
            .id_salt(("chart_pane", pane_id)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(cell_rect));
            ui.spacing_mut().item_spacing.y = 0.0;

            let header_resp = egui::Frame::NONE
                .fill(pal.rail_fill)
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new((cell_rect.width() - 12.0).max(1.0), 22.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if panes_len > 1 {
                            let badge = RichText::new(format!("#{}", pane_idx + 1))
                                .small()
                                .strong()
                                .color(if is_active { pal.accent } else { pal.muted_fg });
                            if ui.selectable_label(is_active, badge).clicked() {
                                acts.clicked_pane = Some(pane_idx);
                            }
                        }

                        let sym_combo = egui::ComboBox::from_id_salt(("pane_sym", pane_id))
                            .selected_text(RichText::new(&pane.symbol).strong())
                            .width(88.0)
                            .show_ui(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut pane.symbol_filter)
                                        .hint_text("Search ticker...")
                                        .desired_width(150.0),
                                );
                                let q = pane.symbol_filter.trim().to_lowercase();
                                ui.separator();
                                egui::ScrollArea::vertical()
                                    .id_salt(("pane_sym_scroll", pane_id))
                                    .max_height(230.0)
                                    .show(ui, |ui| {
                                        let mut had_wl = false;
                                        for s in shared.watchlist {
                                            if !q.is_empty() && !s.to_lowercase().contains(&q) {
                                                continue;
                                            }
                                            had_wl = true;
                                            if ui.selectable_label(pane.symbol == *s, s).clicked() {
                                                acts.sym_change = Some((pane_idx, s.clone()));
                                                pane.symbol_filter.clear();
                                                ui.close();
                                            }
                                        }
                                        let mut sep_drawn = false;
                                        for s in shared.all_symbols {
                                            if shared.watchlist.contains(s) {
                                                continue;
                                            }
                                            if !q.is_empty() && !s.to_lowercase().contains(&q) {
                                                continue;
                                            }
                                            if had_wl && !sep_drawn {
                                                ui.separator();
                                                sep_drawn = true;
                                            }
                                            if ui.selectable_label(pane.symbol == *s, s).clicked() {
                                                acts.sym_change = Some((pane_idx, s.clone()));
                                                pane.symbol_filter.clear();
                                                ui.close();
                                            }
                                        }
                                    });
                            });
                        if sym_combo.response.clicked() {
                            acts.clicked_pane = Some(pane_idx);
                        }

                        let tf_combo = egui::ComboBox::from_id_salt(("pane_tf", pane_id))
                            .selected_text(pane.timeframe.as_str())
                            .width(50.0)
                            .show_ui(ui, |ui| {
                                for tf in Timeframe::ALL {
                                    if ui
                                        .selectable_label(pane.timeframe == tf, tf.as_str())
                                        .clicked()
                                    {
                                        acts.tf_change = Some((pane_idx, tf));
                                        ui.close();
                                    }
                                }
                            });
                        if tf_combo.response.clicked() {
                            acts.clicked_pane = Some(pane_idx);
                        }

                        if cell_rect.width() > 260.0 {
                            if let Some(tk) = shared.ticks.get(&pane.symbol) {
                                let d = pane.digits;
                                ui.monospace(
                                    RichText::new(format!("{:.d$} / {:.d$}", tk.bid, tk.ask))
                                        .small()
                                        .color(pal.muted_fg),
                                );
                            }
                        }

                        if panes_len > 1 {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("×")
                                        .on_hover_text("Close chart section")
                                        .clicked()
                                    {
                                        acts.close_pane = Some(pane_idx);
                                    }
                                },
                            );
                        }
                    });
                })
                .response;

            ui.painter().line_segment(
                [
                    egui::Pos2::new(cell_rect.min.x, header_resp.rect.max.y),
                    egui::Pos2::new(cell_rect.max.x, header_resp.rect.max.y),
                ],
                Stroke::new(1.0, pal.chart_border),
            );

            let timed_out_empty = pane.bars.is_empty()
                && pane
                    .pending_bars_req
                    .as_ref()
                    .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(6));
            let timeout_msg;
            let empty_status = if let Some(err) = pane.bars_error.as_deref() {
                Some(err)
            } else if timed_out_empty {
                timeout_msg = format!(
                    "Timed out loading {} ({}) candles.\nClick Retry Load or check MetaTrader 5.",
                    pane.symbol,
                    pane.timeframe.as_str()
                );
                Some(timeout_msg.as_str())
            } else {
                None
            };
            let can_retry = pane.bars_error.is_some() || timed_out_empty || !shared.mt5_connected;

            let chart_out = render_chart(
                ui,
                &mut pane.chart_state,
                ChartParams {
                    pane_id,
                    symbol: &pane.symbol,
                    timeframe: pane.timeframe,
                    digits: pane.digits,
                    bars: &pane.bars,
                    latest_tick: shared.ticks.get(&pane.symbol),
                    server_now_sec: shared.server_now_sec,
                    positions: shared.positions,
                    orders: shared.orders,
                    alerts: shared.alerts,
                    synced_crosshair: shared.synced_crosshair,
                    chart_style: shared.chart_style,
                    show_grid: shared.show_grid,
                    show_volume: shared.show_volume,
                    show_ema20: shared.show_ema20,
                    show_ema50: shared.show_ema50,
                    show_trade_lines: shared.show_trade_lines,
                    hide_sensitive_info: shared.hide_sensitive_info,
                    loading_history: pane.loading_history,
                    empty_status,
                    can_retry,
                    theme: shared.theme,
                },
            );

            if let Some((ticket, sl, tp)) = chart_out.modify_position {
                acts.mod_positions.push((ticket, sl, tp));
            }
            if let Some((ticket, price, sl, tp)) = chart_out.modify_order {
                acts.mod_orders.push((ticket, price, sl, tp));
            }
            if let Some(ch) = chart_out.hovered_crosshair {
                acts.frame_crosshair = Some(ch);
            }
            if let Some((price, condition)) = chart_out.add_alert {
                acts.add_alerts.push((pane.symbol.clone(), condition, price));
            }
            if let Some((id, value)) = chart_out.move_alert {
                acts.move_alerts.push((id, value));
            }
            if let Some(id) = chart_out.toggle_alert {
                acts.toggle_alerts.push(id);
            }
            if let Some(id) = chart_out.delete_alert {
                acts.delete_alerts.push(id);
            }
            if chart_out.open_settings {
                acts.open_settings_pane = Some(pane_idx);
            }
            if chart_out.open_order_ticket {
                acts.open_order_pane = Some(pane_idx);
            }
            if chart_out.refresh_chart {
                acts.refresh_pane = Some(pane_idx);
            }
            if chart_out.need_more {
                acts.need_more_panes.push(pane_idx);
            }
        },
    );
}

fn target_popup_rect(base_rect: egui::Rect, total_rect: egui::Rect) -> egui::Rect {
    let bounds = if total_rect.width() > 16.0 && total_rect.height() > 16.0 {
        total_rect.shrink(4.0)
    } else {
        total_rect
    };
    let bw = bounds.width().max(40.0);
    let bh = bounds.height().max(40.0);

    let target_w = (base_rect.width() * 1.70)
        .clamp((bw * 0.62).min(bw), (bw * 0.80).max(base_rect.width()))
        .min(bw);
    let target_h = (base_rect.height() * 1.55)
        .clamp((bh * 0.72).min(bh), (bh * 0.86).max(base_rect.height()))
        .min(bh);

    let cx = base_rect.center().x;
    let cy = base_rect.center().y;
    let min_x = (cx - target_w * 0.5).clamp(bounds.min.x, (bounds.max.x - target_w).max(bounds.min.x));
    let min_y = (cy - target_h * 0.5).clamp(bounds.min.y, (bounds.max.y - target_h).max(bounds.min.y));

    egui::Rect::from_min_size(
        egui::Pos2::new(min_x, min_y),
        egui::Vec2::new(target_w, target_h),
    )
}

fn damp_rect_toward(cur: &mut egui::Rect, target: egui::Rect, alpha: f32) -> bool {
    let edges = [
        (&mut cur.min.x, target.min.x),
        (&mut cur.min.y, target.min.y),
        (&mut cur.max.x, target.max.x),
        (&mut cur.max.y, target.max.y),
    ];
    let mut animating = false;
    for (c, t) in edges {
        let diff = t - *c;
        if diff.abs() <= 0.75 {
            *c = t;
        } else {
            *c += diff * alpha;
            animating = true;
        }
    }
    animating
}

fn step_hover_popup(
    popup_pane: &mut Option<usize>,
    popup_rect: &mut Option<egui::Rect>,
    base_rects: &[egui::Rect],
    total_rect: egui::Rect,
    target_pane: Option<usize>,
    dt: f32,
) -> (Option<(usize, egui::Rect)>, bool) {
    let speed = 22.0_f32;
    let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();

    if let Some(target_idx) = target_pane.filter(|&i| i < base_rects.len()) {
        let base_r = base_rects[target_idx];
        let target_r = target_popup_rect(base_r, total_rect);
        let mut cur_r = if *popup_pane == Some(target_idx) {
            popup_rect.unwrap_or(base_r)
        } else {
            base_r
        };
        let animating = damp_rect_toward(&mut cur_r, target_r, alpha);
        *popup_pane = Some(target_idx);
        *popup_rect = Some(cur_r);
        return (Some((target_idx, cur_r)), animating);
    }

    if let Some(prev_idx) = *popup_pane {
        if prev_idx < base_rects.len() {
            if let Some(mut cur_r) = *popup_rect {
                let base_r = base_rects[prev_idx];
                if damp_rect_toward(&mut cur_r, base_r, alpha) {
                    *popup_rect = Some(cur_r);
                    return (Some((prev_idx, cur_r)), true);
                }
            }
        }
    }

    *popup_pane = None;
    *popup_rect = None;
    (None, false)
}

#[cfg(test)]
mod hover_tests {
    use super::*;

    #[test]
    fn pane_row_col_maps_asymmetrical_layouts() {
        let rows = [1, 2]; // ThreeLeftTwo / ThreeTopTwo style
        assert_eq!(pane_row_col(&rows, 0), Some((0, 0)));
        assert_eq!(pane_row_col(&rows, 1), Some((1, 0)));
        assert_eq!(pane_row_col(&rows, 2), Some((1, 1)));
        assert_eq!(pane_row_col(&rows, 3), None);
    }

    #[test]
    fn hover_weights_expand_active_pane_quickly_and_restore_when_unhovered() {
        let base_rows = vec![0.5, 0.5];
        let base_cols = vec![vec![0.5, 0.5], vec![0.5, 0.5]];
        let row_counts = [2, 2];

        let mut cur_rows = base_rows.clone();
        let mut cur_cols = base_cols.clone();

        // Step a few 16ms frames hovering pane 2 (row 1, col 0)
        let mut still_moving = false;
        for _ in 0..8 {
            still_moving = step_hover_weights(
                &mut cur_rows,
                &mut cur_cols,
                &base_rows,
                &base_cols,
                &row_counts,
                Some(2),
                true,
                0.016,
            );
        }
        assert!(still_moving || cur_rows[1] > 0.6);
        assert!(cur_rows[1] > cur_rows[0] * 1.6);
        assert!(cur_cols[1][0] > cur_cols[1][1] * 1.5);
        // Unhovered row keeps balanced column proportions
        assert!((cur_cols[0][0] - cur_cols[0][1]).abs() < 1e-4);

        // Settle completely inside ~250ms
        for _ in 0..15 {
            still_moving = step_hover_weights(
                &mut cur_rows,
                &mut cur_cols,
                &base_rows,
                &base_cols,
                &row_counts,
                Some(2),
                true,
                0.016,
            );
        }
        assert!(!still_moving);

        // Moving mouse off charts smoothly restores base equal weights
        for _ in 0..25 {
            still_moving = step_hover_weights(
                &mut cur_rows,
                &mut cur_cols,
                &base_rows,
                &base_cols,
                &row_counts,
                None,
                true,
                0.016,
            );
        }
        assert!(!still_moving);
        assert!((cur_rows[0] - 0.5).abs() < 1e-4);
        assert!((cur_rows[1] - 0.5).abs() < 1e-4);
        assert!((cur_cols[1][0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn popup_hover_mode_grows_card_without_modifying_grid_and_clamps_in_bounds() {
        let total = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1200.0, 600.0));
        let base_rects = vec![
            egui::Rect::from_min_max(egui::Pos2::new(0.0, 0.0), egui::Pos2::new(296.0, 297.0)),
            egui::Rect::from_min_max(egui::Pos2::new(301.0, 0.0), egui::Pos2::new(597.0, 297.0)),
        ];

        let mut popup_pane = None;
        let mut popup_rect = None;

        for _ in 0..8 {
            let (active, _) = step_hover_popup(
                &mut popup_pane,
                &mut popup_rect,
                &base_rects,
                total,
                Some(0),
                0.016,
            );
            let (idx, r) = active.expect("popup pane should be active");
            assert_eq!(idx, 0);
            assert!(r.width() > base_rects[0].width());
            assert!(r.height() > base_rects[0].height());
            assert!(r.min.x >= total.min.x && r.max.x <= total.max.x);
            assert!(r.min.y >= total.min.y && r.max.y <= total.max.y);
        }

        for _ in 0..20 {
            step_hover_popup(&mut popup_pane, &mut popup_rect, &base_rects, total, Some(0), 0.016);
        }
        let settled = popup_rect.expect("settled popup rect");
        assert!(settled.min.x >= total.min.x + 3.9 && settled.max.x <= total.max.x - 3.9);
        assert!(settled.min.y >= total.min.y + 3.9 && settled.max.y <= total.max.y - 3.9);

        // Moving cursor off returns smoothly back to grid slot and clears overlay
        for _ in 0..25 {
            step_hover_popup(&mut popup_pane, &mut popup_rect, &base_rects, total, None, 0.016);
        }
        assert!(popup_pane.is_none());
        assert!(popup_rect.is_none());
    }
}
