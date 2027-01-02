mod accounts;
mod agenda;
mod chart_grid;
mod events;
mod guardian;
mod menu_commands;
mod native_titlebar;
mod news;
pub(crate) mod notifications;
pub(crate) use news::impact_color;
use notifications::NotificationCenter;
mod order_ticket;
mod overlay;
mod pane;
mod persistence;
mod shell;
pub(crate) mod side_panels;
mod symbol_search;
mod timeframe_bar;
mod timeframe_search;
mod toolbox_panel;
mod trade_match;
mod tray;

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Local, Utc};
use eframe::egui;

use crate::chart::{ChartLayout, ChartStyle, SharedCrosshair};
use crate::config::{
    ChartHoverStyle, GuardianConfig, OrderKind, PaneConfig, RightDrawerTab, WorkspaceConfig,
};
use crate::multi_account::{AccountSlotState, BroadcastLotMode, MultiAccountBridge};
use crate::protocol::{
    AccountPayload, ActiveBridge, BridgeMode, CalendarItem, CodebaseItem, DriverCommand,
    ExposureItem, HelloPayload, HistoryDealItem, HistoryOrderItem, NewsItem, OrderItem,
    PositionItem, TerminalLogLine, TickItem, Timeframe,
};
use crate::i18n::{Language, Strings};
use crate::theme::{apply_native_window_theme, apply_theme, AppTheme, CustomThemeConfig, ThemePalette};
use crate::toolbox::{LogEntry, MailboxMessage, PriceAlert, ToolboxUiState};
use crate::worker::{discover_mt5_terminals, Mt5TerminalInfo, WorkerBridge};

use guardian::GuardianRuntimeState;
use pane::ChartPane;
use side_panels::{load_alerts, load_watchlist_data, WatchlistGroup};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsTab {
    General,
    Theme,
    Chart,
    Workspace,
    Performance,
    Connection,
}

impl SettingsTab {
    pub(super) const ALL: [SettingsTab; 6] = [
        SettingsTab::General,
        SettingsTab::Theme,
        SettingsTab::Chart,
        SettingsTab::Workspace,
        SettingsTab::Performance,
        SettingsTab::Connection,
    ];
}

pub(super) struct ChartTabState {
    pub(super) name: String,
    pub(super) chart_layout: ChartLayout,
    pub(super) chart_row_weights: Vec<f32>,
    pub(super) chart_col_weights: Vec<Vec<f32>>,
    pub(in crate::app) panes: Vec<ChartPane>,
    pub(super) active_pane: usize,
    pub(super) layout_pane_cache: Vec<(ChartLayout, Vec<PaneConfig>)>,
}

pub struct AdvancedMetaApp {
    worker: WorkerBridge,
    multi_bridge: MultiAccountBridge,
    terminals: Vec<Mt5TerminalInfo>,
    selected_terminal: String,
    primary_terminal: String,
    prev_terminal_for_remap: Option<(String, i64)>,
    bridge_mode: BridgeMode,
    active_primary_bridge: ActiveBridge,
    multi_slots: Vec<AccountSlotState>,
    multi_enabled: HashMap<String, bool>,
    multi_copy_enabled: bool,
    broadcast_all_accounts: bool,
    sync_linked_sltp_close: bool,
    manual_ticket_links: Vec<crate::multi_account::ManualTicketLink>,
    last_sent_manual_links: Vec<crate::multi_account::ManualTicketLink>,
    /// Trade Match System picker state: (primary ticket, (target exe, target ticket, target symbol)).
    tm_primary_pick: Option<i64>,
    tm_target_pick: Option<(String, i64, String)>,
    broadcast_lot_mode: BroadcastLotMode,
    faster_meta_copy: bool,
    show_faster_meta_copy_warning: bool,
    saved_pair_matches: Vec<crate::multi_account::SavedPairMatch>,
    pair_match_ui: accounts::PairMatchUiState,

    mt5_connected: bool,
    terminal_switching: bool,
    mt5_wait_dismissed: bool,
    mt5_startup_aot_active: bool,
    mt5_startup_aot_deadline: Instant,

    hello: Option<HelloPayload>,
    account: Option<AccountPayload>,
    watchlist: Vec<String>,
    watchlist_groups: Vec<WatchlistGroup>,
    new_watchlist_group: String,

    tab_size: f32,
    chart_tabs: Vec<ChartTabState>,
    active_chart_tab: usize,
    renaming_chart_tab: Option<(usize, String)>,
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
    universal_drawings: HashMap<String, Vec<crate::drawings::ChartDrawing>>,
    active_pane: usize,
    /// Per-layout saved pane configs (symbol/timeframe/view), restored when switching
    /// back to a layout that was already set up before, so layout switches don't
    /// reset the user's chosen tickers.
    layout_pane_cache: Vec<(ChartLayout, Vec<PaneConfig>)>,
    ticks: HashMap<String, TickItem>,
    bar_cache: HashMap<(String, crate::protocol::Timeframe), (Vec<crate::protocol::BarItem>, usize)>,
    daily_ref_prices: HashMap<String, f64>,
    /// Lazily-fetched tick_value/tick_size/volume spec per symbol, for risk-based lot
    /// sizing where there's no open position/order to read it from already.
    symbol_specs: HashMap<String, SymbolSpecCached>,
    /// Symbols for which a `GetSymbolInfo` request is already in flight (with when it
    /// was sent, so a lost/failed response doesn't permanently block a retry) --
    /// avoids spamming duplicate requests every frame while waiting on the response.
    symbol_spec_pending: HashMap<String, Instant>,
    unavailable_symbols: std::collections::HashSet<String>,
    symbol_scan_ui: SymbolScanUiState,

    positions: Vec<PositionItem>,
    orders: Vec<OrderItem>,
    exposure: Vec<ExposureItem>,
    history_deals: Vec<HistoryDealItem>,
    history_orders: Vec<HistoryOrderItem>,
    history_days: u32,
    history_loading: bool,
    history_fetched_once: bool,
    last_positions_count: usize,
    initial_risk_by_account_ticket: HashMap<(String, u64), f64>,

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
    hovered_alarm_id: Option<u64>,

    chart_style: ChartStyle,
    renko_brick_size: f64,
    show_grid: bool,
    show_volume: bool,
    show_ema20: bool,
    show_ema50: bool,
    indicators: Vec<crate::indicators::ChartIndicator>,
    indicator_search: String,
    editing_indicator_id: Option<u64>,
    next_indicator_id: u64,
    show_trade_lines: bool,
    show_bid_ask_lines: bool,
    show_chart_ohlc: bool,
    show_chart_bid_ask: bool,
    chart_hover_mode: bool,
    chart_hover_style: ChartHoverStyle,
    chart_hover_deadzone_px: f32,
    hide_sensitive_info: bool,
    restricted_mode: bool,
    hide_mt5_windows: bool,
    shown_mt5_overrides: std::collections::HashSet<String>,
    hidden_mt5_exes: std::collections::HashSet<String>,
    last_mt5_hide_sweep: Option<Instant>,
    show_restricted_warning: bool,
    show_restricted_disclaimer: bool,
    show_algo_trading_warning: bool,
    algo_warning_shown_for_run: bool,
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
    custom_theme: CustomThemeConfig,
    language: Language,
    alarm_sound: bool,
    alarm_display: crate::toolbox::AlarmDisplay,
    notification_position: crate::config::NotificationPosition,
    alarm_notification_position: crate::config::NotificationPosition,
    notifications: NotificationCenter,
    pending_focus_alarm_symbol: Option<String>,
    show_order_window: bool,
    show_toolbox: bool,
    toolbox_minimized: bool,
    toolbox_height: f32,
    fullscreen: bool,
    show_about_modal: bool,
    last_seen_version: String,
    show_welcome_changelog: bool,
    welcome_step: WelcomeStep,
    timezone_auto: bool,
    timezone_offset_minutes: i32,
    renderer_preference: crate::config::RendererPreference,
    cached_best_renderer: Option<crate::config::RendererPreference>,
    active_renderer: crate::config::RendererPreference,
    dynamic_indicator_calculation: bool,
    indicator_draft: Option<crate::indicators::ChartIndicator>,
    donation_qr_idx: Option<usize>,
    donation_copied_until: Option<(usize, Instant)>,
    author_avatar_tex: Option<egui::TextureHandle>,
    author_avatar_rx: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,
    author_avatar_attempted: bool,
    update_check_rx: Option<std::sync::mpsc::Receiver<Option<UpdateAvailable>>>,
    update_available: Option<UpdateAvailable>,
    show_update_modal: bool,
    manual_update_check: bool,
    up_to_date_notice: bool,
    settings_tab: SettingsTab,
    symbol_search: Option<symbol_search::SymbolSearch>,
    timeframe_search: Option<timeframe_search::TimeframeSearch>,
    top_bar_timeframes: Vec<crate::protocol::Timeframe>,
    timeframe_bar_mode: crate::config::TimeframeBarMode,
    /// Text in the top-bar menu's "add timeframe" field.
    tf_add_input: String,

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
    always_on_top: bool,
    window_opacity: f32,
    magnifier_diameter: f32,
    magnifier_ltf_by_tf: std::collections::BTreeMap<String, crate::protocol::Timeframe>,
    favorite_tools: Vec<crate::drawings::DrawingTool>,
    tool_defaults: std::collections::BTreeMap<
        crate::drawings::DrawingTool,
        crate::drawings::ToolDrawingDefaults,
    >,
    show_favorites_bar: bool,
    favorites_bar_vertical: bool,
    click_through: bool,
    overlay_focus: crate::config::OverlayFocus,
    last_applied_overlay: Option<crate::config::OverlaySettings>,
    font_preset: crate::config::FontPreset,
    last_applied_font_preset: crate::config::FontPreset,
    font_size: f32,
    last_applied_font_size: f32,
    prev_click_through_hotkey: bool,
    native_theme_sync_frames: u8,
    theme_blend: f32,
    theme_anim: Option<(Instant, f32, f32)>,
    last_saved_split: crate::config::SplitWorkspaceJsons,
    last_config_save_at: Instant,
    last_drawings_save_at: Instant,
    drawings_possibly_dirty: bool,
    last_sent_sync_sig: String,
    server_clock_ref: Option<(i64, Instant)>,
    was_window_minimized: bool,
    last_candle_verify_at: Instant,

    auto_copy_enabled: bool,
    multi_account_order: Vec<String>,
    lock_account_order: bool,
    copy_trader_panel: crate::multi_account::copier::gui::CopyTraderPanel,
    extra_copiers: HashMap<String, crate::multi_account::copier::gui::CopyTraderPanel>,

    guardian_config: GuardianConfig,
    guardian_accounts: HashMap<String, bool>,
    guardian_state: GuardianRuntimeState,
    new_account_name: String,
    agenda: agenda::AgendaState,
    news_state: news::NewsState,

    /// Lazily-created egui texture for the custom titlebar's app icon (there's no
    /// native OS titlebar anymore, so the icon is drawn as part of the menu bar).
    titlebar_icon: Option<egui::TextureHandle>,

    /// System tray icon, present while Guardian or Multi Accounts copy is active (see `tray.rs`).
    tray_icon: Option<tray_icon::TrayIcon>,
    tray_menu_handles: Option<tray::TrayMenuHandles>,
    tray_actions: Arc<std::sync::Mutex<Vec<tray::TrayMenuAction>>>,
    show_tray_exit_warning: bool,
    /// Set by the tray menu's own "Exit" item (after confirmation if active) to bypass
    /// the minimize-to-tray redirect and let a pending `ViewportCommand::Close` quit.
    tray_allow_exit: Arc<AtomicBool>,
    tray_hidden: Arc<AtomicBool>,
    tray_was_maximized: Arc<AtomicBool>,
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

#[derive(Default)]
pub(super) struct SymbolScanUiState {
    pub(super) open: bool,
    pub(super) missing_symbol: String,
    pub(super) target_price: Option<f64>,
    pub(super) confirmed_prompt: bool,
    pub(super) scanning: bool,
    pub(super) filter: String,
    pub(super) selected_symbol: Option<String>,
    pub(super) candidates: Vec<crate::protocol::BrokerSymbolCandidate>,
    pub(super) error: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct UpdateAvailable {
    pub latest_tag: String,
    pub release_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WelcomeStep {
    Changelog,
    Donation,
}

impl AdvancedMetaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let cfg = WorkspaceConfig::load();
        let theme = cfg.theme;
        let active_font_preset = if cfg.font_preset.supports_language(cfg.language) {
            cfg.font_preset
        } else {
            crate::config::FontPreset::preferred_for_language(cfg.language)
        };
        apply_theme(&cc.egui_ctx, theme);
        crate::theme::apply_fonts(&cc.egui_ctx, active_font_preset, cfg.font_size);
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

        let app = Self::build(cc, cfg, terminals, worker, multi_bridge);
        tray::start_single_instance_listener(
            cc.egui_ctx.clone(),
            Arc::clone(&app.tray_hwnd),
            Arc::clone(&app.tray_hidden),
            Arc::clone(&app.tray_was_maximized),
        );
        app
    }

    /// State assembly only; tests pass inert bridges so nothing connects to a terminal.
    fn build(
        cc: &eframe::CreationContext<'_>,
        cfg: WorkspaceConfig,
        terminals: Vec<Mt5TerminalInfo>,
        worker: WorkerBridge,
        multi_bridge: MultiAccountBridge,
    ) -> Self {
        let theme = cfg.theme;
        let mut multi_enabled = cfg.multi_enabled.clone();
        for t in &terminals {
            multi_enabled.entry(t.exe_path.clone()).or_insert(true);
        }

        let (watchlist, watchlist_groups) = load_watchlist_data();
        let mut next_id = 1u64;
        let mut chart_tabs: Vec<ChartTabState> = cfg
            .chart_tabs
            .iter()
            .map(|tab| {
                let tab_panes = tab
                    .panes
                    .iter()
                    .map(|p| {
                        let id = next_id;
                        next_id += 1;
                        ChartPane::from_config(id, p)
                    })
                    .collect();
                ChartTabState {
                    name: tab.name.clone(),
                    chart_layout: tab.chart_layout,
                    chart_row_weights: tab.chart_row_weights.clone(),
                    chart_col_weights: tab.chart_col_weights.clone(),
                    panes: tab_panes,
                    active_pane: tab.active_pane,
                    layout_pane_cache: tab.layout_panes.clone(),
                }
            })
            .collect();
        let active_chart_tab = cfg.active_chart_tab.min(chart_tabs.len().saturating_sub(1));
        let active_tab_state = &mut chart_tabs[active_chart_tab];
        let chart_layout = active_tab_state.chart_layout;
        let chart_row_weights = std::mem::take(&mut active_tab_state.chart_row_weights);
        let chart_col_weights = std::mem::take(&mut active_tab_state.chart_col_weights);
        let panes = std::mem::take(&mut active_tab_state.panes);
        let active_pane = active_tab_state.active_pane;
        let layout_pane_cache = std::mem::take(&mut active_tab_state.layout_pane_cache);

        let mut toolbox_state = ToolboxUiState::default();
        toolbox_state.active_tab = cfg.toolbox_tab;
        toolbox_state.col_widths = cfg.toolbox_col_widths.clone();
        if let Some(first_pane) = panes.get(active_pane.min(panes.len().saturating_sub(1))) {
            toolbox_state.alert_symbol = first_pane.symbol.clone();
        }

        let alerts = load_alerts();
        worker.sync_alarms(&alerts, cfg.alarm_sound);
        let next_id = next_id.max(alerts.iter().map(|a| a.id).max().unwrap_or(0) + 1);
        let initial_split = cfg.to_split_jsons();
        // Built before `cfg`'s fields are moved into the app.
        let news = news::NewsState::new(&cfg);
        let update_check_rx = Some(shell::spawn_update_check(cc.egui_ctx.clone()));

        let active_font_preset = if cfg.font_preset.supports_language(cfg.language) {
            cfg.font_preset
        } else {
            crate::config::FontPreset::preferred_for_language(cfg.language)
        };
        let mut app = Self {
            worker,
            multi_bridge,
            terminals,
            selected_terminal: cfg.selected_terminal,
            primary_terminal: cfg.primary_terminal,
            prev_terminal_for_remap: None,
            bridge_mode: cfg.bridge_mode,
            active_primary_bridge: ActiveBridge::None,
            multi_slots: Vec::new(),
            multi_enabled,
            multi_copy_enabled: cfg.multi_copy_enabled,
            broadcast_all_accounts: cfg.broadcast_all_accounts,
            sync_linked_sltp_close: cfg.sync_linked_sltp_close,
            manual_ticket_links: cfg.manual_ticket_links.clone(),
            last_sent_manual_links: Vec::new(),
            tm_primary_pick: None,
            tm_target_pick: None,
            broadcast_lot_mode: cfg.broadcast_lot_mode,
            faster_meta_copy: cfg.faster_meta_copy,
            show_faster_meta_copy_warning: false,
            saved_pair_matches: crate::multi_account::load_pair_matches(),
            pair_match_ui: accounts::PairMatchUiState::default(),
            mt5_connected: false,
            terminal_switching: false,
            mt5_wait_dismissed: false,
            mt5_startup_aot_active: matches!(
                cfg.bridge_mode,
                crate::protocol::BridgeMode::NativeBridge
            ),
            mt5_startup_aot_deadline: Instant::now() + Duration::from_secs(45),
            hello: None,
            account: None,
            watchlist,
            watchlist_groups,
            new_watchlist_group: String::new(),
            tab_size: cfg.tab_size,
            chart_tabs,
            active_chart_tab,
            renaming_chart_tab: None,
            chart_layout,
            chart_row_weights: chart_row_weights.clone(),
            chart_col_weights: chart_col_weights.clone(),
            hover_row_weights: chart_row_weights,
            hover_col_weights: chart_col_weights,
            universal_drawings: HashMap::new(),
            last_hovered_pane: None,
            last_hover_anim_at: Instant::now(),
            hover_popup_pane: None,
            hover_popup_rect: None,
            panes,
            active_pane,
            layout_pane_cache,
            ticks: HashMap::new(),
            bar_cache: HashMap::new(),
            daily_ref_prices: HashMap::new(),
            symbol_specs: HashMap::new(),
            symbol_spec_pending: HashMap::new(),
            unavailable_symbols: std::collections::HashSet::new(),
            symbol_scan_ui: SymbolScanUiState::default(),
            positions: Vec::new(),
            orders: Vec::new(),
            exposure: Vec::new(),
            history_deals: Vec::new(),
            history_orders: Vec::new(),
            history_days: cfg.history_days,
            history_loading: false,
            history_fetched_once: false,
            last_positions_count: 0,
            initial_risk_by_account_ticket: HashMap::new(),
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
            hovered_alarm_id: None,
            chart_style: cfg.chart_style,
            renko_brick_size: cfg.renko_brick_size,
            show_grid: cfg.show_grid,
            show_volume: cfg.show_volume,
            show_ema20: cfg.show_ema20,
            show_ema50: cfg.show_ema50,
            next_indicator_id: cfg.indicators.iter().map(|i| i.id).max().unwrap_or(0) + 1,
            indicators: cfg.indicators,
            indicator_search: String::new(),
            editing_indicator_id: None,
            show_trade_lines: cfg.show_trade_lines,
            show_bid_ask_lines: cfg.show_bid_ask_lines,
            show_chart_ohlc: cfg.show_chart_ohlc,
            show_chart_bid_ask: cfg.show_chart_bid_ask,
            chart_hover_mode: cfg.chart_hover_mode,
            chart_hover_style: cfg.chart_hover_style,
            chart_hover_deadzone_px: cfg.chart_hover_deadzone_px,
            hide_sensitive_info: cfg.hide_sensitive_info,
            restricted_mode: cfg.restricted_mode,
            hide_mt5_windows: cfg.hide_mt5_windows,
            shown_mt5_overrides: std::collections::HashSet::new(),
            hidden_mt5_exes: std::collections::HashSet::new(),
            last_mt5_hide_sweep: None,
            show_restricted_warning: false,
            show_restricted_disclaimer: false,
            show_algo_trading_warning: false,
            algo_warning_shown_for_run: false,
            // Always on: it holds the chart tabs and nothing can re-show it.
            show_toolbar: true,
            show_drawing_toolbar: cfg.show_drawing_toolbar,
            show_status_bar: cfg.show_status_bar,
            right_drawer: cfg.right_drawer,
            right_drawer_width: cfg.right_drawer_width,
            wide_mode: cfg.wide_mode,
            wide_mode_hide_top: cfg.wide_mode_hide_top,
            wide_mode_hide_left: cfg.wide_mode_hide_left,
            wide_mode_hide_right: cfg.wide_mode_hide_right,
            theme,
            custom_theme: cfg.custom_theme,
            language: cfg.language,
            alarm_sound: cfg.alarm_sound,
            alarm_display: cfg.alarm_display,
            notification_position: cfg.notification_position,
            alarm_notification_position: cfg.alarm_notification_position,
            notifications: NotificationCenter::default(),
            pending_focus_alarm_symbol: None,
            show_order_window: false,
            show_toolbox: cfg.show_toolbox,
            toolbox_minimized: cfg.toolbox_minimized,
            toolbox_height: cfg.toolbox_height,
            fullscreen: false,
            show_about_modal: false,
            last_seen_version: cfg.last_seen_version.clone(),
            show_welcome_changelog: cfg.last_seen_version != crate::config::APP_VERSION,
            welcome_step: WelcomeStep::Changelog,
            timezone_auto: cfg.timezone_auto,
            timezone_offset_minutes: cfg.timezone_offset_minutes,
            renderer_preference: cfg.renderer_preference,
            cached_best_renderer: cfg.cached_best_renderer,
            active_renderer: if cc.wgpu_render_state.is_some() {
                crate::config::RendererPreference::Wgpu
            } else {
                crate::config::RendererPreference::Glow
            },
            dynamic_indicator_calculation: cfg.dynamic_indicator_calculation,
            indicator_draft: None,
            donation_qr_idx: None,
            donation_copied_until: None,
            author_avatar_tex: None,
            author_avatar_rx: None,
            author_avatar_attempted: false,
            update_check_rx,
            update_available: None,
            show_update_modal: false,
            manual_update_check: false,
            up_to_date_notice: false,
            symbol_search: None,
            timeframe_search: None,
            top_bar_timeframes: cfg.top_bar_timeframes,
            timeframe_bar_mode: cfg.timeframe_bar_mode,
            tf_add_input: String::new(),
            settings_tab: SettingsTab::General,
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
            always_on_top: cfg.always_on_top,
            window_opacity: cfg.window_opacity,
            magnifier_diameter: cfg.magnifier_diameter,
            magnifier_ltf_by_tf: cfg.magnifier_ltf_by_tf,
            favorite_tools: cfg.favorite_tools,
            tool_defaults: cfg.tool_defaults,
            show_favorites_bar: cfg.show_favorites_bar,
            favorites_bar_vertical: cfg.favorites_bar_vertical,
            click_through: false,
            overlay_focus: crate::config::OverlayFocus::default(),
            last_applied_overlay: None,
            font_preset: active_font_preset,
            last_applied_font_preset: active_font_preset,
            font_size: cfg.font_size,
            last_applied_font_size: cfg.font_size,
            prev_click_through_hotkey: false,
            native_theme_sync_frames: 4,
            theme_blend: if theme.is_dark() { 0.0 } else { 1.0 },
            theme_anim: None,
            last_saved_split: initial_split,
            last_config_save_at: Instant::now(),
            last_drawings_save_at: Instant::now(),
            drawings_possibly_dirty: false,
            last_sent_sync_sig: String::new(),
            server_clock_ref: None,
            was_window_minimized: false,
            last_candle_verify_at: Instant::now() - Duration::from_secs(5),
            auto_copy_enabled: cfg.auto_copy_enabled,
            multi_account_order: cfg.multi_account_order,
            lock_account_order: cfg.lock_account_order,
            copy_trader_panel: crate::multi_account::copier::gui::CopyTraderPanel::new(false),
            extra_copiers: HashMap::new(),
            guardian_config: cfg.guardian_config,
            guardian_accounts: cfg.guardian_accounts,
            guardian_state: GuardianRuntimeState::default(),
            new_account_name: String::new(),
            agenda: Default::default(),
            news_state: news,
            titlebar_icon: None,
            tray_icon: None,
            tray_menu_handles: None,
            tray_actions: Arc::new(std::sync::Mutex::new(Vec::new())),
            show_tray_exit_warning: false,
            tray_allow_exit: Arc::new(AtomicBool::new(false)),
            tray_hidden: Arc::new(AtomicBool::new(false)),
            tray_was_maximized: Arc::new(AtomicBool::new(cfg.window_maximized)),
            tray_hwnd: Arc::new(AtomicIsize::new(tray::extract_hwnd(cc))),
            tray_menu_on_left_click: true,
            right_overlay_tab: None,
            right_overlay_locked: false,
            active_hover_bar: None,
            top_overlay_grace_until: None,
            top_overlay_locked: false,
        };
        app.init_universal_drawings();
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

    pub(super) fn palette(&self) -> ThemePalette {
        if self.theme_anim.is_some() {
            let dark = ThemePalette::for_theme_with_custom(AppTheme::Dark, &self.custom_theme);
            let light = ThemePalette::for_theme_with_custom(AppTheme::Light, &self.custom_theme);
            ThemePalette::lerp(&dark, &light, self.theme_blend)
        } else {
            ThemePalette::for_theme_with_custom(self.theme, &self.custom_theme)
        }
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
        if self.unavailable_symbols.contains(symbol) {
            return None;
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
    // Runs even while the window is hidden or minimized, unlike `ui`.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events();
        self.drain_bg_fired_alarms();
        self.drain_multi_events();
        self.sync_multi_config_if_changed();
        self.sync_auto_copier(ctx);
        self.poll_guardian();
        if self.guardian_config.enabled
            && self.guardian_config.mode == crate::config::GuardianMode::Block
            && self.guardian_config.max_risk_per_trade_enabled
        {
            let active_sym = self.active_symbol().to_string();
            if !active_sym.is_empty() {
                let _ = self.symbol_spec_or_fetch(&active_sym);
            }
        }
        self.poll_news(ctx);
        self.sync_mt5_window_visibility();
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_native_theme_and_viewport(&ctx, frame);
        self.sync_tray_icon(&ctx);
        self.sync_tray_click_mode(&ctx);
        self.intercept_close_request(&ctx);

        self.verify_pane_candles(&ctx);
        self.handle_shortcuts(&ctx);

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

        let pal = self.palette();

        self.render_top_toolbar(ui);
        self.hovered_alarm_id = None;
        self.render_right_rail_and_drawer(ui, &pal, &all_symbols);
        self.render_drawing_toolbar_panel(ui, &pal);
        self.render_status_bar(ui, &pal);
        self.render_toolbox_panel(ui, &pal, &all_symbols);

        // Center Multi-Chart Grid + Scroll-Left Pagination Trigger
        let wide_margin = egui::Margin {
            left: if self.wide_mode && self.wide_mode_hide_left && self.show_drawing_toolbar {
                3
            } else {
                0
            },
            right: if self.wide_mode
                && self.wide_mode_hide_right
                && self.right_drawer == RightDrawerTab::None
            {
                3
            } else {
                0
            },
            top: if self.wide_mode && self.wide_mode_hide_top && self.show_toolbar {
                3
            } else {
                0
            },
            bottom: 0,
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.panel_fill).inner_margin(wide_margin))
            .show(ui, |ui| {
                self.render_chart_grid_panel(ui, &all_symbols, &pal);
            });

        self.render_order_modal(&ctx);
        self.render_restricted_warning(&ctx);
        self.render_algo_trading_warning(&ctx);
        self.render_about_modal(&ctx);
        self.render_mt5_connecting_popup(&ctx, &pal);
        self.render_welcome_changelog_modal(&ctx, &pal);
        self.render_update_modal(&ctx, &pal);
        self.render_restricted_disclaimer(&ctx);
        self.render_faster_meta_copy_warning(&ctx);
        self.render_pair_match_window(&ctx, &pal);
        self.render_symbol_scan_window(&ctx, &pal);
        self.render_tray_exit_warning(&ctx, &pal);
        self.render_symbol_search(&ctx, &all_symbols, &pal);
        self.render_timeframe_search(&ctx, &pal);
        if let Some(sym) = self.pending_focus_alarm_symbol.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.focus_or_open_chart_for_symbol(&sym);
        }
        self.render_notifications(&ctx, &pal);

        // A drag or a text edit in progress becomes one undo step when it ends.
        let had_input = ctx.input(|i| {
            i.pointer.any_down()
                || i.pointer.any_released()
                || i.events.iter().any(|e| {
                    !matches!(
                        e,
                        egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)
                    )
                })
        });
        if had_input {
            self.drawings_possibly_dirty = true;
        }
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input() {
            for pane in &mut self.panes {
                pane.chart_state.drawings.record_history(&pane.symbol);
            }
        }

        self.capture_window_geometry(&ctx);
        self.maybe_save_workspace_config(false);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.maybe_save_workspace_config(true);
    }
}

/// Draws a custom title bar for modal `egui::Window`s with `.title_bar(false)`.
/// Paints a rounded red box around the `X` close button when hovered.
pub(super) fn modal_title_bar(ui: &mut egui::Ui, title: &str, open: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let size = egui::vec2(20.0, 20.0);
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            let hovered = resp.hovered();
            if hovered {
                let bg = if resp.is_pointer_button_down_on() {
                    egui::Color32::from_rgb(185, 35, 45)
                } else {
                    egui::Color32::from_rgb(220, 50, 60)
                };
                ui.painter().rect_filled(rect, egui::CornerRadius::same(4), bg);
            }
            let x_col = if hovered {
                egui::Color32::WHITE
            } else {
                ui.visuals().text_color()
            };
            let r = rect.shrink(5.5);
            let stroke = egui::Stroke::new(1.5, x_col);
            ui.painter().line_segment([r.left_top(), r.right_bottom()], stroke);
            ui.painter().line_segment([r.right_top(), r.left_bottom()], stroke);
            if resp.clicked() {
                *open = false;
            }
        });
    });
    ui.separator();
}

/// Renders a header row with the title on the left and a visual pill toggle switch on the right.
pub(super) fn main_toggle_switch(
    ui: &mut egui::Ui,
    on: &mut bool,
    label: &str,
    status_text: Option<(&str, egui::Color32)>,
    pal: &crate::theme::ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).strong());
        if let Some((txt, col)) = status_text {
            ui.colored_label(col, egui::RichText::new(txt).strong());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let desired_size = egui::vec2(38.0, 20.0);
            let (rect, resp) = ui.allocate_exact_size(desired_size, egui::Sense::click());
            if resp.clicked() {
                *on = !*on;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let anim = ui.ctx().animate_bool_responsive(resp.id, *on);
            let radius = rect.height() * 0.5;
            let track_bg = if *on {
                pal.ok_fg
            } else if resp.hovered() {
                pal.widget_hovered_bg
            } else {
                pal.widget_inactive_bg
            };
            let border_col = if *on {
                pal.ok_fg
            } else if resp.hovered() {
                pal.accent
            } else {
                pal.muted_fg
            };
            ui.painter().rect(
                rect,
                egui::CornerRadius::same(radius.round() as u8),
                track_bg,
                egui::Stroke::new(1.2, border_col),
                egui::StrokeKind::Inside,
            );
            let pad = 3.0;
            let knob_r = radius - pad;
            let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), anim);
            ui.painter().circle_filled(
                egui::pos2(knob_x, rect.center().y),
                knob_r,
                egui::Color32::WHITE,
            );
        });
    });
}

impl AdvancedMetaApp {
    pub(super) fn restore_all_hidden_mt5_windows(&mut self) {
        let targets: Vec<(String, bool)> = self
            .hidden_mt5_exes
            .drain()
            .map(|exe| (exe, true))
            .collect();
        if !targets.is_empty() {
            crate::worker::apply_mt5_window_visibility(&targets);
        }
    }

    pub(super) fn sync_mt5_window_visibility(&mut self) {
        if !self.hide_mt5_windows {
            if !self.hidden_mt5_exes.is_empty() {
                let targets: Vec<(String, bool)> = self
                    .hidden_mt5_exes
                    .drain()
                    .map(|exe| (exe, true))
                    .collect();
                std::thread::spawn(move || {
                    crate::worker::apply_mt5_window_visibility(&targets);
                });
            }
            self.shown_mt5_overrides.clear();
            return;
        }

        let primary_exe = self.active_terminal_exe();
        let mut exes: Vec<String> = Vec::new();
        for slot in &self.multi_slots {
            if slot.connected && slot.account.as_ref().is_some_and(|a| a.login > 0) {
                exes.push(slot.exe_path.clone());
            }
        }
        if self.mt5_connected && !primary_exe.is_empty() && self.account.is_some() {
            if !exes.iter().any(|e| e.eq_ignore_ascii_case(&primary_exe)) {
                exes.push(primary_exe);
            }
        }

        let periodic_due = self
            .last_mt5_hide_sweep
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(10));
        let mut targets: Vec<(String, bool)> = Vec::new();
        for exe in exes {
            let key = exe.to_ascii_lowercase();
            if self.shown_mt5_overrides.contains(&key) {
                if self.hidden_mt5_exes.remove(&key) {
                    targets.push((exe, true));
                }
            } else {
                let newly_hidden = self.hidden_mt5_exes.insert(key);
                if newly_hidden || periodic_due {
                    targets.push((exe, false));
                }
            }
        }
        if periodic_due {
            self.last_mt5_hide_sweep = Some(Instant::now());
        }
        if !targets.is_empty() {
            std::thread::spawn(move || {
                crate::worker::apply_mt5_window_visibility(&targets);
            });
        }
    }
}

impl Drop for AdvancedMetaApp {
    fn drop(&mut self) {
        self.restore_all_hidden_mt5_windows();
    }
}
