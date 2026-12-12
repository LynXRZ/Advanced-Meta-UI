mod accounts;
mod chart_grid;
mod copy_trader;
mod events;
mod guardian;
mod menu_commands;
mod native_titlebar;
mod order_ticket;
mod overlay;
mod pane;
mod persistence;
mod shell;
mod side_panels;
mod toolbox_panel;
mod tray;

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Local, Utc};
use eframe::egui;

use crate::chart::{ChartLayout, ChartStyle, SharedCrosshair};
use crate::config::{ChartHoverStyle, GuardianConfig, OrderKind, PaneConfig, RightDrawerTab, WorkspaceConfig};
use crate::multi_account::{AccountSlotState, BroadcastLotMode, MultiAccountBridge};
use crate::protocol::{
    AccountPayload, ActiveBridge, BridgeMode, CalendarItem, CodebaseItem, DriverCommand,
    ExposureItem, HelloPayload, HistoryDealItem, HistoryOrderItem, NewsItem, OrderItem,
    PositionItem, TerminalLogLine, TickItem, Timeframe,
};
use crate::i18n::{Language, Strings};
use crate::theme::{apply_native_window_theme, apply_theme, AppTheme};
use crate::toolbox::{LogEntry, MailboxMessage, PriceAlert, ToolboxUiState};
use crate::worker::{discover_mt5_terminals, Mt5TerminalInfo, WorkerBridge};

use guardian::GuardianRuntimeState;
use pane::ChartPane;
use side_panels::{load_alerts, load_watchlist};

fn clock_now() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

/// On-demand symbol spec cache (see `DriverEvent::SymbolSpec`) used for risk-based lot
/// sizing -- e.g. the trade Setup tool -- on symbols that may have no open
/// position/order yet (the only other place `tick_value`/`tick_size` get cached).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SymbolSpecCached {
    pub(super) digits: i32,
    pub(super) tick_value: f64,
    pub(super) tick_size: f64,
    pub(super) volume_min: f64,
    pub(super) volume_max: f64,
    pub(super) volume_step: f64,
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
    /// Per-layout saved pane configs (symbol/timeframe/view), restored when switching
    /// back to a layout that was already set up before, so layout switches don't
    /// reset the user's chosen tickers.
    layout_pane_cache: Vec<(ChartLayout, Vec<PaneConfig>)>,
    ticks: HashMap<String, TickItem>,
    /// Lazily-fetched tick_value/tick_size/volume spec per symbol, for risk-based lot
    /// sizing where there's no open position/order to read it from already.
    symbol_specs: HashMap<String, SymbolSpecCached>,
    /// Symbols for which a `GetSymbolInfo` request is already in flight (with when it
    /// was sent, so a lost/failed response doesn't permanently block a retry) --
    /// avoids spamming duplicate requests every frame while waiting on the response.
    symbol_spec_pending: HashMap<String, Instant>,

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
    show_chart_ohlc: bool,
    show_chart_bid_ask: bool,
    chart_hover_mode: bool,
    chart_hover_style: ChartHoverStyle,
    hide_sensitive_info: bool,
    show_toolbar: bool,
    show_drawing_toolbar: bool,
    show_status_bar: bool,
    right_drawer: RightDrawerTab,
    right_drawer_width: f32,
    wide_mode: bool,
    wide_mode_hide_top: bool,
    wide_mode_hide_left: bool,
    wide_mode_hide_right: bool,
    theme: AppTheme,
    language: Language,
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

    copy_trader_activated: bool,
    copy_trader_status: Option<copy_trader::CopyTraderStatusView>,
    last_copy_trader_poll_at: Instant,

    guardian_config: GuardianConfig,
    guardian_state: GuardianRuntimeState,

    /// Lazily-created egui texture for the custom titlebar's app icon (there's no
    /// native OS titlebar anymore, so the icon is drawn as part of the menu bar).
    titlebar_icon: Option<egui::TextureHandle>,

    /// System tray icon, present only while Guardian is enabled (see `tray.rs`).
    tray_icon: Option<tray_icon::TrayIcon>,
    tray_show_item: Option<tray_icon::menu::MenuItem>,
    tray_exit_item: Option<tray_icon::menu::MenuItem>,
    /// Set by the tray menu's own "Exit" item to bypass the minimize-to-tray redirect
    /// and let a pending `ViewportCommand::Close` actually close the app.
    tray_allow_exit: Arc<AtomicBool>,
    tray_hidden: Arc<AtomicBool>,
    tray_hwnd: Arc<AtomicIsize>,
    tray_menu_on_left_click: bool,

    /// Hover-triggered floating preview of the right rail's drawer content,
    /// independent of `right_drawer` (the classic docked drawer) -- see
    /// `render_right_overlay_preview` in `shell.rs`. Transient UI state, not
    /// persisted.
    right_overlay_tab: Option<RightDrawerTab>,
    /// Set once a click lands inside the floating preview; keeps it open
    /// regardless of hover until the same rail icon is clicked again.
    right_overlay_locked: bool,
    /// Which of the top/left/right hover-reveal bars currently owns the
    /// screen -- only one may be open at a time. See `overlay::HoverBar`.
    active_hover_bar: Option<overlay::HoverBar>,
    /// Logical time (`ctx.input(|i| i.time)`) until which the top drawer
    /// stays open even though the pointer isn't over it -- refreshed to
    /// "now + grace period" every frame the pointer *is* over it. Covers
    /// brief excursions in general; `top_overlay_locked` (below) is the
    /// hard guarantee for an open combo box/dropdown specifically.
    top_overlay_grace_until: Option<f64>,
    /// Set true the moment a combo box/dropdown opens inside the top
    /// drawer (`ctx.any_popup_open()`) and force-keeps the drawer open
    /// every frame while true, which is what makes checking
    /// `any_popup_open()` reliable here: the drawer no longer stops
    /// rendering mid-selection (which would stop the combo box from
    /// rendering too, and with it any chance of it re-asserting "I'm still
    /// open" for a later frame -- the race that broke the plain-grace-period
    /// attempt). Cleared once a frame reports no popup open anymore, i.e.
    /// once a selection is actually made.
    top_overlay_locked: bool,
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

        let mut app = Self {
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
            layout_pane_cache: cfg.layout_panes,
            ticks: HashMap::new(),
            symbol_specs: HashMap::new(),
            symbol_spec_pending: HashMap::new(),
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
            show_chart_ohlc: cfg.show_chart_ohlc,
            show_chart_bid_ask: cfg.show_chart_bid_ask,
            chart_hover_mode: cfg.chart_hover_mode,
            chart_hover_style: cfg.chart_hover_style,
            hide_sensitive_info: cfg.hide_sensitive_info,
            show_toolbar: cfg.show_toolbar,
            show_drawing_toolbar: cfg.show_drawing_toolbar,
            show_status_bar: cfg.show_status_bar,
            right_drawer: cfg.right_drawer,
            right_drawer_width: cfg.right_drawer_width,
            wide_mode: cfg.wide_mode,
            wide_mode_hide_top: cfg.wide_mode_hide_top,
            wide_mode_hide_left: cfg.wide_mode_hide_left,
            wide_mode_hide_right: cfg.wide_mode_hide_right,
            theme,
            language: cfg.language,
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
            copy_trader_activated: cfg.copy_trader_activated,
            copy_trader_status: None,
            last_copy_trader_poll_at: Instant::now() - Duration::from_secs(5),
            guardian_config: cfg.guardian_config,
            guardian_state: GuardianRuntimeState::default(),
            titlebar_icon: None,
            tray_icon: None,
            tray_show_item: None,
            tray_exit_item: None,
            tray_allow_exit: Arc::new(AtomicBool::new(false)),
            tray_hidden: Arc::new(AtomicBool::new(false)),
            tray_hwnd: Arc::new(AtomicIsize::new(tray::extract_hwnd(cc))),
            tray_menu_on_left_click: true,
            right_overlay_tab: None,
            right_overlay_locked: false,
            active_hover_bar: None,
            top_overlay_grace_until: None,
            top_overlay_locked: false,
        };
        // Config says Copy Trader should be running -> relaunch it minimized to tray
        // (it's an independent process so this app closing never takes it down).
        if app.copy_trader_activated {
            app.activate_copy_trader();
        }
        app
    }

    fn current_server_now_sec(&self) -> i64 {
        match self.server_clock_ref {
            Some((base_sec, at)) => base_sec + at.elapsed().as_secs() as i64,
            None => Utc::now().timestamp(),
        }
    }

    fn next_req_id(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        format!("{prefix}-{id}")
    }

    pub(super) fn s(&self) -> &'static Strings {
        self.language.strings()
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

    /// Returns the cached spec if available, otherwise kicks off a `GetSymbolInfo`
    /// request (once -- subsequent calls while it's in flight are no-ops) and returns
    /// `None` until the response lands. Used for risk-based lot sizing (the trade
    /// Setup tool) on symbols with no open position/order to read tick_value from.
    pub(super) fn symbol_spec_or_fetch(&mut self, symbol: &str) -> Option<SymbolSpecCached> {
        if let Some(spec) = self.symbol_specs.get(symbol) {
            return Some(*spec);
        }
        let stale = self
            .symbol_spec_pending
            .get(symbol)
            .is_none_or(|at| at.elapsed() > Duration::from_secs(5));
        if self.mt5_connected && stale {
            self.symbol_spec_pending.insert(symbol.to_string(), Instant::now());
            let req_id = self.next_req_id("sym");
            self.worker.send(&DriverCommand::GetSymbolInfo {
                request_id: req_id,
                symbol: symbol.to_string(),
            });
        }
        None
    }
}

impl eframe::App for AdvancedMetaApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_native_theme_and_viewport(&ctx, frame);
        self.sync_tray_icon(&ctx);
        self.sync_tray_click_mode(&ctx);
        self.intercept_close_request(&ctx);

        self.drain_worker_events();
        self.drain_multi_events();
        self.sync_multi_config_if_changed();
        self.poll_copy_trader_status();
        self.poll_guardian();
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

        self.render_menu_bar(&ctx);

        let pal = crate::theme::ThemePalette::for_theme(self.theme);

        self.render_top_toolbar(ui, &all_symbols);
        self.render_right_rail_and_drawer(ui, &pal, &all_symbols);
        self.render_drawing_toolbar_panel(ui, &pal);
        self.render_status_bar(ui, &pal);
        self.render_toolbox_panel(ui, &pal, &all_symbols);

        // Center Multi-Chart Grid + Scroll-Left Pagination Trigger
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.panel_fill))
            .show(ui, |ui| {
                self.render_chart_grid_panel(ui, &all_symbols, &pal);
            });

        self.render_order_modal(&ctx);
        self.render_about_modal(&ctx);
        self.render_settings_window(&ctx);

        self.capture_window_geometry(&ctx);
        self.maybe_save_workspace_config(false);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.maybe_save_workspace_config(true);
    }
}
