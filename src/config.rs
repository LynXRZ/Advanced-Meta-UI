use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chart::{normalize_split_weights, ChartLayout, ChartStyle, MAX_BAR_SPACING, MIN_BAR_SPACING};
use crate::drawings::{
    DrawingGeometry, DrawingStyle, DrawingTool, TimeframeVisibility, ToolDrawingDefaults,
};
use crate::multi_account::{BroadcastLotMode, ManualTicketLink};
use crate::protocol::{BridgeMode, Timeframe};
use crate::theme::{load_theme, AppTheme, CustomThemeConfig};
use crate::toolbox::ToolboxTab;

fn default_dynamic_indicator_calculation() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RendererPreference {
    #[default]
    Auto,
    Glow,
    Wgpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RightDrawerTab {
    None,
    #[default]
    Watchlist,
    Drawings,
    Indicators,
    Alarms,
    Accounts,
    Guardian,
    Agenda,
    News,
    Info,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(from = "String")]
pub enum NewsSource {
    #[default]
    ForexFactory,
    TradingView,
    FxStreet,
}

impl NewsSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::ForexFactory => "ForexFactory",
            Self::TradingView => "TradingView",
            Self::FxStreet => "FXStreet",
        }
    }
}

/// Removed (`Investing`) or unknown sources must not make the whole config fail to load.
impl From<String> for NewsSource {
    fn from(name: String) -> Self {
        match name.as_str() {
            "TradingView" => Self::TradingView,
            "FxStreet" => Self::FxStreet,
            _ => Self::ForexFactory,
        }
    }
}

/// Current release version string used to detect first launch of a new version.
pub const APP_VERSION: &str = "v0.2.2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewsImpact {
    High,
    Medium,
    Low,
    Holiday,
}

/// Overall Guardian behavior when a limit is breached: Warning just flags it,
/// Block refuses to submit new orders (see `AdvancedMetaApp::guardian_block_reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GuardianMode {
    #[default]
    Warning,
    Block,
}

/// A fresh, small enum deliberately kept separate from `drawings::RiskMode` so
/// Guardian (account-protection) doesn't couple to the chart-drawing module.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum GuardianLimitMode {
    Percent(f64),
    Dollar(f64),
}

impl GuardianLimitMode {
    pub fn is_percent(self) -> bool {
        matches!(self, GuardianLimitMode::Percent(_))
    }

    pub fn value(self) -> f64 {
        match self {
            GuardianLimitMode::Percent(v) | GuardianLimitMode::Dollar(v) => v,
        }
    }

    pub fn with_value(self, v: f64) -> Self {
        match self {
            GuardianLimitMode::Percent(_) => GuardianLimitMode::Percent(v),
            GuardianLimitMode::Dollar(_) => GuardianLimitMode::Dollar(v),
        }
    }
}

impl Default for GuardianLimitMode {
    fn default() -> Self {
        GuardianLimitMode::Percent(5.0)
    }
}

/// Persisted Guardian settings: a daily realized-loss limit, a daily floating-
/// drawdown limit, and a post-win cooldown timer -- each independently enabled,
/// in either Warning or Block mode. Everything is off by default, so the feature
/// stays inert until the user opts in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuardianConfig {
    pub enabled: bool,
    pub mode: GuardianMode,
    pub daily_loss_enabled: bool,
    pub daily_loss_mode: GuardianLimitMode,
    pub daily_loss_value: f64,
    pub daily_drawdown_enabled: bool,
    pub daily_drawdown_mode: GuardianLimitMode,
    pub daily_drawdown_value: f64,
    pub cooldown_enabled: bool,
    pub cooldown_minutes: u32,
    /// In Block mode, close any open position that has no stop-loss ~60s after
    /// first being noticed (with a warning logged at the start of the grace period).
    pub require_sl_enabled: bool,
    /// In Block mode, revert a position's stop-loss back to the last-approved value
    /// if it's later removed or moved to a riskier price than that.
    pub protect_sl_enabled: bool,
    /// Also monitor and enforce Guardian rules across enabled multi-account slots.
    pub monitor_multi_accounts: bool,
    /// In Block mode, block new app orders and close/cancel MT5-placed orders/positions
    /// whose SL risk exceeds the remaining daily drawdown or daily loss budget.
    #[serde(default = "default_true")]
    pub max_risk_per_trade_enabled: bool,
}

impl Default for GuardianConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: GuardianMode::Warning,
            daily_loss_enabled: false,
            daily_loss_mode: GuardianLimitMode::Percent(5.0),
            daily_loss_value: 5.0,
            daily_drawdown_enabled: false,
            daily_drawdown_mode: GuardianLimitMode::Percent(5.0),
            daily_drawdown_value: 5.0,
            cooldown_enabled: false,
            cooldown_minutes: 15,
            require_sl_enabled: false,
            protect_sl_enabled: false,
            monitor_multi_accounts: true,
            max_risk_per_trade_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OrderKind {
    #[default]
    Market,
    Limit,
    Stop,
}

impl OrderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OrderKind::Market => "MARKET",
            OrderKind::Limit => "LIMIT",
            OrderKind::Stop => "STOP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartHoverStyle {
    #[default]
    Classic,
    Popup,
}

impl ChartHoverStyle {
    pub const ALL: [ChartHoverStyle; 2] = [ChartHoverStyle::Classic, ChartHoverStyle::Popup];

}

fn default_true() -> bool {
    true
}

fn default_chart_hover_deadzone_px() -> f32 {
    10.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedDrawing {
    pub color: [u8; 4],
    pub geometry: DrawingGeometry,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub style: DrawingStyle,
    #[serde(default)]
    pub visibility: TimeframeVisibility,
}

impl Default for SavedDrawing {
    fn default() -> Self {
        Self {
            color: [56, 189, 248, 255],
            geometry: DrawingGeometry::HorizontalLine { price: 0.0 },
            group: None,
            style: DrawingStyle::default(),
            visibility: TimeframeVisibility::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneConfig {
    pub symbol: String,
    pub timeframe: Timeframe,
    pub bar_spacing: f32,
    pub right_offset_bars: f32,
    pub auto_scroll: bool,
    pub chart_shift: bool,
    pub auto_price_scale: bool,
    pub manual_min_price: f64,
    pub manual_max_price: f64,
    pub lock_tool: bool,
    pub show_drawings: bool,
    pub drawings_by_symbol: HashMap<String, Vec<SavedDrawing>>,
    #[serde(default)]
    pub drawing_groups_by_symbol: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub hidden_drawing_groups: HashMap<String, HashSet<String>>,
}

impl Default for PaneConfig {
    fn default() -> Self {
        Self {
            symbol: "EURUSD".into(),
            timeframe: Timeframe::M15,
            bar_spacing: 9.0,
            right_offset_bars: -4.0,
            auto_scroll: true,
            chart_shift: true,
            auto_price_scale: true,
            manual_min_price: 0.0,
            manual_max_price: 0.0,
            lock_tool: false,
            show_drawings: true,
            drawings_by_symbol: HashMap::new(),
            drawing_groups_by_symbol: HashMap::new(),
            hidden_drawing_groups: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ChartTabConfig {
    pub name: String,
    pub chart_layout: ChartLayout,
    pub chart_row_weights: Vec<f32>,
    pub chart_col_weights: Vec<Vec<f32>>,
    pub active_pane: usize,
    pub panes: Vec<PaneConfig>,
    pub layout_panes: Vec<(ChartLayout, Vec<PaneConfig>)>,
}

impl Default for ChartTabConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            chart_layout: ChartLayout::Single,
            chart_row_weights: vec![1.0],
            chart_col_weights: vec![vec![1.0]],
            active_pane: 0,
            panes: vec![PaneConfig::default()],
            layout_panes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontPreset {
    #[serde(alias = "SharpClassic")]
    Tahoma,
    #[default]
    #[serde(alias = "ModernUi")]
    SegoeUi,
    #[serde(alias = "ArialClean")]
    Arial,
    Consolas,
    #[serde(alias = "PixelTerminal")]
    LucidaConsole,
    Roboto,
    NirmalaUi,
    EguiDefault,
}

impl FontPreset {
    pub const ALL: [Self; 8] = [
        Self::Tahoma,
        Self::SegoeUi,
        Self::Arial,
        Self::Consolas,
        Self::LucidaConsole,
        Self::Roboto,
        Self::NirmalaUi,
        Self::EguiDefault,
    ];

    /// Fonts known to render all glyphs for `lang` cleanly.
    pub fn supported_for_language(lang: crate::i18n::Language) -> &'static [Self] {
        match lang {
            crate::i18n::Language::Hindi => &[Self::NirmalaUi],
            crate::i18n::Language::Urdu => &[Self::Tahoma, Self::SegoeUi, Self::Arial],
            _ => &Self::ALL,
        }
    }

    pub fn supports_language(self, lang: crate::i18n::Language) -> bool {
        Self::supported_for_language(lang).contains(&self)
    }

    pub fn preferred_for_language(lang: crate::i18n::Language) -> Self {
        match lang {
            crate::i18n::Language::Hindi => Self::NirmalaUi,
            _ => Self::SegoeUi,
        }
    }

    /// File name in the Windows font folder; `None` = bundled or egui's own.
    pub fn file(self) -> Option<&'static str> {
        match self {
            Self::Tahoma => Some("tahoma.ttf"),
            Self::SegoeUi => Some("segoeui.ttf"),
            Self::Arial => Some("arial.ttf"),
            Self::Consolas => Some("consola.ttf"),
            Self::LucidaConsole => Some("lucon.ttf"),
            Self::NirmalaUi => Some("Nirmala.ttc"),
            Self::Roboto | Self::EguiDefault => None,
        }
    }

    /// Bundled TTF bytes embedded in the binary when the font is not a Windows system font.
    pub fn bundled_bytes(self) -> Option<(&'static str, &'static [u8])> {
        match self {
            Self::Roboto => Some((
                "roboto",
                include_bytes!("../assets/fonts/Roboto-Regular.ttf"),
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TimeframeBarMode {
    /// A row of buttons.
    #[default]
    Normal,
    /// One button that drops down a vertical list.
    Small,
}

/// Canonicalizes, sorts by duration and dedupes; an empty list becomes the default.
pub fn normalize_timeframes(list: &mut Vec<Timeframe>) {
    // The label round-trip maps hand-edited `Custom` entries to native ones and drops bad counts.
    *list = list.iter().filter_map(|t| Timeframe::from_label(t.as_str())).collect();
    list.sort_by_key(|t| (t.seconds(), t.months().is_some(), t.as_str()));
    list.dedup();
    if list.is_empty() {
        *list = Timeframe::ALL.to_vec();
    }
}

/// Screen placement for toast notifications and alarm popups (4 corners + 2 centers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NotificationPosition {
    TopLeft,
    #[default]
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl NotificationPosition {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub fn label(self, lang: crate::i18n::Language) -> &'static str {
        match self {
            Self::TopLeft => lang.pick([
                "Top Left",
                "Üst Sol",
                "Oben links",
                "Haut gauche",
                "Arriba izquierda",
                "In alto a sinistra",
                "Superior esquerdo",
                "ऊपर बाएँ",
                "Сверху слева",
                "اوپر بائیں",
            ]),
            Self::TopCenter => lang.pick([
                "Top Center",
                "Üst Orta",
                "Oben Mitte",
                "Haut centre",
                "Arriba centro",
                "In alto al centro",
                "Superior centro",
                "ऊपर बीच",
                "Сверху по центру",
                "اوپر درمیان",
            ]),
            Self::TopRight => lang.pick([
                "Top Right",
                "Üst Sağ",
                "Oben rechts",
                "Haut droite",
                "Arriba derecha",
                "In alto a destra",
                "Superior direito",
                "ऊपर दाएँ",
                "Сверху справа",
                "اوپر دائیں",
            ]),
            Self::BottomLeft => lang.pick([
                "Bottom Left",
                "Alt Sol",
                "Unten links",
                "Bas gauche",
                "Abajo izquierda",
                "In basso a sinistra",
                "Inferior esquerdo",
                "नीचे बाएँ",
                "Снизу слева",
                "نیچے بائیں",
            ]),
            Self::BottomCenter => lang.pick([
                "Bottom Center",
                "Alt Orta",
                "Unten Mitte",
                "Bas centre",
                "Abajo centro",
                "In basso al centro",
                "Inferior centro",
                "नीचे बीच",
                "Снизу по центру",
                "نیچے درمیان",
            ]),
            Self::BottomRight => lang.pick([
                "Bottom Right",
                "Alt Sağ",
                "Unten rechts",
                "Bas droite",
                "Abajo derecha",
                "In basso a destra",
                "Inferior direito",
                "नीचे दाएँ",
                "Снизу справа",
                "نیچے دائیں",
            ]),
        }
    }
}

/// Removes `tf` if listed (never the last one), else adds it.
pub fn toggle_timeframe(list: &mut Vec<Timeframe>, tf: Timeframe) {
    if !list.contains(&tf) {
        list.push(tf);
        normalize_timeframes(list);
    } else if list.len() > 1 {
        list.retain(|&t| t != tf);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceConfig {
    pub top_bar_timeframes: Vec<Timeframe>,
    pub timeframe_bar_mode: TimeframeBarMode,
    #[serde(default)]
    pub font_preset: FontPreset,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    /// Chart tab size: the width in points; height and font scale with it.
    #[serde(default = "default_tab_size")]
    pub tab_size: f32,
    #[serde(default)]
    pub chart_tabs: Vec<ChartTabConfig>,
    #[serde(default)]
    pub active_chart_tab: usize,
    pub chart_layout: ChartLayout,
    pub chart_row_weights: Vec<f32>,
    pub chart_col_weights: Vec<Vec<f32>>,
    pub active_pane: usize,
    pub panes: Vec<PaneConfig>,
    /// Per-layout pane memory: each layout the user has used keeps its own saved
    /// tickers/timeframes/view, so switching layouts doesn't reset them.
    pub layout_panes: Vec<(ChartLayout, Vec<PaneConfig>)>,

    pub chart_style: ChartStyle,
    #[serde(default)]
    pub renko_brick_size: f64,
    pub show_grid: bool,
    pub show_volume: bool,
    pub show_ema20: bool,
    pub show_ema50: bool,
    #[serde(default)]
    pub indicators: Vec<crate::indicators::ChartIndicator>,
    pub show_trade_lines: bool,
    /// Whether to draw live Ask and Bid horizontal price lines on the chart.
    #[serde(default = "default_true")]
    pub show_bid_ask_lines: bool,
    /// Whether the pane header shows O/H/L/C/V for the latest bar.
    pub show_chart_ohlc: bool,
    /// Whether the pane header shows live Bid/Ask/Spread.
    pub show_chart_bid_ask: bool,
    pub chart_hover_mode: bool,
    pub chart_hover_style: ChartHoverStyle,
    #[serde(default = "default_chart_hover_deadzone_px")]
    pub chart_hover_deadzone_px: f32,
    pub hide_sensitive_info: bool,
    /// Charting-only mode: blocks every user-initiated open/place/modify/close.
    #[serde(default = "default_true")]
    pub restricted_mode: bool,
    /// Hide running MetaTrader 5 windows from the taskbar once connected.
    #[serde(default)]
    pub hide_mt5_windows: bool,

    pub selected_terminal: String,
    #[serde(default)]
    pub primary_terminal: String,
    pub bridge_mode: BridgeMode,
    pub multi_enabled: HashMap<String, bool>,
    /// Main Copy Trade switch: gates all multi-account syncing/broadcasting.
    pub multi_copy_enabled: bool,
    pub broadcast_all_accounts: bool,
    pub sync_linked_sltp_close: bool,
    /// Trade Match System: explicit primary-ticket <-> account-ticket links.
    pub manual_ticket_links: Vec<ManualTicketLink>,
    pub broadcast_lot_mode: BroadcastLotMode,
    #[serde(default)]
    pub faster_meta_copy: bool,

    pub order_kind: OrderKind,
    pub order_volume: String,

    pub theme: AppTheme,
    #[serde(default)]
    pub custom_theme: CustomThemeConfig,
    #[serde(default = "crate::i18n::Language::detect_system")]
    pub language: crate::i18n::Language,
    pub alarm_sound: bool,
    pub alarm_display: crate::toolbox::AlarmDisplay,
    #[serde(default)]
    pub notification_position: NotificationPosition,
    #[serde(default)]
    pub alarm_notification_position: NotificationPosition,
    pub show_toolbar: bool,
    pub show_drawing_toolbar: bool,
    pub show_status_bar: bool,
    pub right_drawer: RightDrawerTab,
    pub right_drawer_width: f32,
    /// "Wide mode": by default the top toolbar / left drawing toolbar /
    /// right rail-and-drawer are all permanently docked, taking real
    /// layout space (the chart grid resizes to fit around them). Turning
    /// this on switches whichever of `wide_mode_hide_top/left/right` are
    /// set to taking zero permanent space instead, revealed only as a
    /// floating overlay on hover, to free up the maximum chart area.
    /// Purely a render-time override -- doesn't touch
    /// `show_toolbar`/`show_drawing_toolbar`/`right_drawer` itself, so
    /// turning wide mode back off restores whatever those were set to.
    pub wide_mode: bool,
    pub wide_mode_hide_top: bool,
    pub wide_mode_hide_left: bool,
    pub wide_mode_hide_right: bool,
    pub show_toolbox: bool,
    pub toolbox_minimized: bool,
    pub toolbox_height: f32,
    pub toolbox_tab: ToolboxTab,
    pub toolbox_col_widths: HashMap<String, Vec<f32>>,
    pub history_days: u32,
    #[serde(default)]
    pub renderer_preference: RendererPreference,
    #[serde(default)]
    pub cached_best_renderer: Option<RendererPreference>,
    #[serde(default = "default_dynamic_indicator_calculation")]
    pub dynamic_indicator_calculation: bool,

    pub window_width: Option<f32>,
    pub window_height: Option<f32>,
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    pub window_maximized: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_window_opacity")]
    pub window_opacity: f32,
    #[serde(default = "default_magnifier_diameter")]
    pub magnifier_diameter: f32,
    /// Magnifier lower timeframe chosen per chart timeframe; no entry means Auto.
    /// Keyed by `Timeframe::as_str` because a `Custom` timeframe can't be a JSON map key.
    #[serde(default)]
    pub magnifier_ltf_by_tf: std::collections::BTreeMap<String, Timeframe>,
    #[serde(default)]
    pub favorite_tools: Vec<DrawingTool>,
    /// Color, line and visibility last chosen for each drawing tool.
    #[serde(default)]
    pub tool_defaults: std::collections::BTreeMap<DrawingTool, ToolDrawingDefaults>,
    #[serde(default)]
    pub show_favorites_bar: bool,
    #[serde(default)]
    pub favorites_bar_vertical: bool,

    /// Whether Multi Accounts automatically copies trades from Primary to enabled secondary accounts.
    #[serde(default, alias = "copy_trader_activated")]
    pub auto_copy_enabled: bool,
    #[serde(default)]
    pub multi_account_order: Vec<String>,
    #[serde(default)]
    pub lock_account_order: bool,

    /// Guardian account loss-protection settings (daily loss/drawdown limits, cooldown).
    pub guardian_config: GuardianConfig,
    /// Per-terminal toggle of which multi-account slots are guarded by Guardian
    /// (missing keys default to guarded = true).
    pub guardian_accounts: HashMap<String, bool>,

    pub news_source: NewsSource,
    pub news_show_high: bool,
    pub news_show_medium: bool,
    pub news_show_low: bool,
    #[serde(default)]
    pub news_show_past: bool,
    pub news_show_on_chart: bool,
    pub news_sound_alert: bool,
    #[serde(default = "default_true")]
    pub news_pulse_high_impact: bool,
    /// Last observed broker server time minus UTC, for chart news markers.
    pub news_server_offset_sec: i64,
    /// Last version whose startup changelog/donation modal the user dismissed.
    #[serde(default)]
    pub last_seen_version: String,
    /// Automatically follow the PC's local timezone; when false, use `timezone_offset_minutes`.
    #[serde(default = "default_true")]
    pub timezone_auto: bool,
    /// Manual UTC offset in minutes when `timezone_auto` is false (clamped to -720..=840).
    #[serde(default)]
    pub timezone_offset_minutes: i32,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            top_bar_timeframes: Timeframe::ALL.to_vec(),
            timeframe_bar_mode: TimeframeBarMode::Normal,
            font_preset: FontPreset::default(),
            font_size: default_font_size(),
            tab_size: default_tab_size(),
            chart_tabs: Vec::new(),
            active_chart_tab: 0,
            chart_layout: ChartLayout::Single,
            chart_row_weights: vec![1.0],
            chart_col_weights: vec![vec![1.0]],
            active_pane: 0,
            panes: vec![PaneConfig::default()],
            layout_panes: Vec::new(),
            chart_style: ChartStyle::Candlesticks,
            renko_brick_size: 0.0,
            show_grid: true,
            show_volume: true,
            show_ema20: false,
            show_ema50: false,
            indicators: Vec::new(),
            show_trade_lines: true,
            show_bid_ask_lines: true,
            show_chart_ohlc: true,
            show_chart_bid_ask: false,
            chart_hover_mode: false,
            chart_hover_style: ChartHoverStyle::Classic,
            chart_hover_deadzone_px: default_chart_hover_deadzone_px(),
            hide_sensitive_info: false,
            restricted_mode: true,
            hide_mt5_windows: false,
            selected_terminal: String::new(),
            primary_terminal: String::new(),
            bridge_mode: BridgeMode::NativeBridge,
            multi_enabled: HashMap::new(),
            multi_copy_enabled: false,
            broadcast_all_accounts: true,
            sync_linked_sltp_close: true,
            manual_ticket_links: Vec::new(),
            broadcast_lot_mode: BroadcastLotMode::ProportionalEquity,
            faster_meta_copy: false,
            order_kind: OrderKind::Market,
            order_volume: "0.10".into(),
            theme: load_theme(),
            custom_theme: CustomThemeConfig::default(),
            language: crate::i18n::Language::detect_system(),
            alarm_sound: true,
            alarm_display: Default::default(),
            notification_position: NotificationPosition::TopCenter,
            alarm_notification_position: NotificationPosition::TopCenter,
            show_toolbar: true,
            show_drawing_toolbar: true,
            show_status_bar: true,
            right_drawer: RightDrawerTab::Watchlist,
            right_drawer_width: 340.0,
            wide_mode: false,
            wide_mode_hide_top: true,
            wide_mode_hide_left: true,
            wide_mode_hide_right: true,
            show_toolbox: true,
            toolbox_minimized: false,
            toolbox_height: 240.0,
            toolbox_tab: ToolboxTab::Trades,
            toolbox_col_widths: HashMap::new(),
            history_days: 30,
            renderer_preference: RendererPreference::Auto,
            cached_best_renderer: None,
            dynamic_indicator_calculation: true,
            window_width: None,
            window_height: None,
            window_x: None,
            window_y: None,
            window_maximized: false,
            always_on_top: false,
            window_opacity: default_window_opacity(),
            magnifier_diameter: default_magnifier_diameter(),
            magnifier_ltf_by_tf: Default::default(),
            favorite_tools: Vec::new(),
            tool_defaults: Default::default(),
            show_favorites_bar: false,
            favorites_bar_vertical: false,
            auto_copy_enabled: false,
            multi_account_order: Vec::new(),
            lock_account_order: false,
            guardian_config: GuardianConfig::default(),
            guardian_accounts: HashMap::new(),
            news_source: NewsSource::default(),
            news_show_high: true,
            news_show_medium: true,
            news_show_low: true,
            news_show_past: false,
            news_show_on_chart: true,
            news_sound_alert: true,
            news_pulse_high_impact: true,
            news_server_offset_sec: 0,
            last_seen_version: String::new(),
            timezone_auto: true,
            timezone_offset_minutes: 0,
        }
    }
}

pub const TIMEZONE_OFFSETS: &[(i32, &str)] = &[
    (-720, "UTC-12:00"),
    (-660, "UTC-11:00"),
    (-600, "UTC-10:00 (Honolulu)"),
    (-540, "UTC-09:00 (Anchorage)"),
    (-480, "UTC-08:00 (Los Angeles)"),
    (-420, "UTC-07:00 (Denver)"),
    (-360, "UTC-06:00 (Chicago)"),
    (-300, "UTC-05:00 (New York)"),
    (-240, "UTC-04:00 (Halifax / Santiago)"),
    (-210, "UTC-03:30 (St. John's)"),
    (-180, "UTC-03:00 (Sao Paulo)"),
    (-120, "UTC-02:00"),
    (-60, "UTC-01:00 (Azores)"),
    (0, "UTC+00:00 (London / UTC)"),
    (60, "UTC+01:00 (Berlin / Paris)"),
    (120, "UTC+02:00 (Athens / Cairo)"),
    (180, "UTC+03:00 (Istanbul / Moscow)"),
    (210, "UTC+03:30 (Tehran)"),
    (240, "UTC+04:00 (Dubai)"),
    (270, "UTC+04:30 (Kabul)"),
    (300, "UTC+05:00 (Karachi)"),
    (330, "UTC+05:30 (Mumbai)"),
    (345, "UTC+05:45 (Kathmandu)"),
    (360, "UTC+06:00 (Dhaka)"),
    (390, "UTC+06:30 (Yangon)"),
    (420, "UTC+07:00 (Bangkok)"),
    (480, "UTC+08:00 (Singapore / Hong Kong)"),
    (540, "UTC+09:00 (Tokyo / Seoul)"),
    (570, "UTC+09:30 (Adelaide)"),
    (600, "UTC+10:00 (Sydney)"),
    (660, "UTC+11:00 (Noumea)"),
    (720, "UTC+12:00 (Auckland)"),
    (780, "UTC+13:00 (Apia)"),
    (840, "UTC+14:00 (Kiritimati)"),
];

static APP_TZ_AUTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static APP_TZ_OFFSET_MIN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

pub fn set_app_timezone(auto: bool, offset_minutes: i32) {
    APP_TZ_AUTO.store(auto, std::sync::atomic::Ordering::Relaxed);
    APP_TZ_OFFSET_MIN.store(offset_minutes.clamp(-720, 840), std::sync::atomic::Ordering::Relaxed);
}

pub fn pc_local_offset_minutes() -> i32 {
    chrono::Local::now().offset().local_minus_utc() / 60
}

pub fn effective_tz_offset_secs() -> i32 {
    if APP_TZ_AUTO.load(std::sync::atomic::Ordering::Relaxed) {
        chrono::Local::now().offset().local_minus_utc()
    } else {
        APP_TZ_OFFSET_MIN.load(std::sync::atomic::Ordering::Relaxed) * 60
    }
}

pub fn app_tz() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(effective_tz_offset_secs())
        .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap())
}

pub fn now_in_app_tz() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::Utc::now().with_timezone(&app_tz())
}

pub fn ts_in_app_tz(utc_ts: i64) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::from_timestamp(utc_ts, 0).map(|dt| dt.with_timezone(&app_tz()))
}

pub fn format_utc_offset_label(offset_minutes: i32) -> String {
    if let Some((_, lbl)) = TIMEZONE_OFFSETS.iter().find(|(m, _)| *m == offset_minutes) {
        return (*lbl).to_string();
    }
    let sign = if offset_minutes >= 0 { '+' } else { '-' };
    let abs = offset_minutes.abs();
    format!("UTC{}{:02}:{:02}", sign, abs / 60, abs % 60)
}

fn default_font_size() -> f32 {
    13.0
}

fn default_tab_size() -> f32 {
    120.0
}

fn default_window_opacity() -> f32 {
    1.0
}

fn default_magnifier_diameter() -> f32 {
    260.0
}

pub fn workspace_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("workspace.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_workspace.json")
}

/// The saved magnifier choice for `chart_tf`, ignored unless it is actually lower.
pub fn magnifier_override(
    saved: &std::collections::BTreeMap<String, Timeframe>,
    chart_tf: Timeframe,
) -> Option<Timeframe> {
    saved
        .get(chart_tf.as_str())
        .copied()
        .filter(|ltf| ltf.seconds() < chart_tf.seconds())
}

/// Lower timeframe the magnifier shows on a `chart_tf` chart; `None` at the floor (M1).
pub fn magnifier_ltf(
    saved: &std::collections::BTreeMap<String, Timeframe>,
    chart_tf: Timeframe,
) -> Option<Timeframe> {
    magnifier_override(saved, chart_tf).or_else(|| chart_tf.one_step_lower())
}

fn sanitize_pane_config(pane: &mut PaneConfig) {
    if pane.symbol.trim().is_empty() {
        pane.symbol = "EURUSD".into();
    }
    if !pane.bar_spacing.is_finite() {
        pane.bar_spacing = 9.0;
    }
    pane.bar_spacing = pane.bar_spacing.clamp(MIN_BAR_SPACING, MAX_BAR_SPACING);
    if !pane.right_offset_bars.is_finite() {
        pane.right_offset_bars = -4.0;
    }
    if !pane.manual_min_price.is_finite()
        || !pane.manual_max_price.is_finite()
    {
        pane.auto_price_scale = true;
        pane.manual_min_price = 0.0;
        pane.manual_max_price = 0.0;
    } else if pane.manual_max_price <= pane.manual_min_price {
        pane.manual_min_price = 0.0;
        pane.manual_max_price = 0.0;
    }
}

fn sanitize_chart_tab(tab: &mut ChartTabConfig) {
    if tab.panes.is_empty() {
        tab.panes.push(PaneConfig::default());
    }
    if tab.panes.len() > 8 {
        tab.panes.truncate(8);
    }
    if tab.chart_layout.pane_count() != tab.panes.len() {
        tab.chart_layout = ChartLayout::for_count(tab.panes.len());
    }
    let rows = tab.chart_layout.row_counts();
    tab.chart_row_weights = normalize_split_weights(&tab.chart_row_weights, rows.len());
    let mut next_cols = Vec::with_capacity(rows.len());
    for (ri, &cols) in rows.iter().enumerate() {
        let cur = tab.chart_col_weights.get(ri).map(Vec::as_slice).unwrap_or(&[]);
        next_cols.push(normalize_split_weights(cur, cols));
    }
    tab.chart_col_weights = next_cols;
    for pane in &mut tab.panes {
        sanitize_pane_config(pane);
    }
    let mut seen_layouts: Vec<ChartLayout> = Vec::new();
    tab.layout_panes.retain_mut(|(layout, panes)| {
        if panes.is_empty() || panes.len() != layout.pane_count() || seen_layouts.contains(layout) {
            return false;
        }
        seen_layouts.push(*layout);
        if panes.len() > 8 {
            panes.truncate(8);
        }
        for pane in panes.iter_mut() {
            sanitize_pane_config(pane);
        }
        true
    });
    if tab.layout_panes.len() > 9 {
        tab.layout_panes.truncate(9);
    }
    tab.active_pane = tab.active_pane.min(tab.panes.len() - 1);
    if tab.name.trim().is_empty() {
        tab.name = tab.panes[tab.active_pane].symbol.clone();
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct TabDrawingsFile {
    panes: Vec<HashMap<String, Vec<SavedDrawing>>>,
    layout_panes: Vec<Vec<HashMap<String, Vec<SavedDrawing>>>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct DrawingsFile {
    panes: Vec<HashMap<String, Vec<SavedDrawing>>>,
    layout_panes: Vec<Vec<HashMap<String, Vec<SavedDrawing>>>>,
    chart_tabs: Vec<TabDrawingsFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct AccountsFile {
    selected_terminal: String,
    primary_terminal: String,
    bridge_mode: BridgeMode,
    multi_enabled: HashMap<String, bool>,
    multi_copy_enabled: bool,
    broadcast_all_accounts: bool,
    sync_linked_sltp_close: bool,
    manual_ticket_links: Vec<ManualTicketLink>,
    broadcast_lot_mode: BroadcastLotMode,
    faster_meta_copy: bool,
    auto_copy_enabled: bool,
    multi_account_order: Vec<String>,
    lock_account_order: bool,
}

impl Default for AccountsFile {
    fn default() -> Self {
        let w = WorkspaceConfig::default();
        Self {
            selected_terminal: w.selected_terminal,
            primary_terminal: w.primary_terminal,
            bridge_mode: w.bridge_mode,
            multi_enabled: w.multi_enabled,
            multi_copy_enabled: w.multi_copy_enabled,
            broadcast_all_accounts: w.broadcast_all_accounts,
            sync_linked_sltp_close: w.sync_linked_sltp_close,
            manual_ticket_links: w.manual_ticket_links,
            broadcast_lot_mode: w.broadcast_lot_mode,
            faster_meta_copy: w.faster_meta_copy,
            auto_copy_enabled: w.auto_copy_enabled,
            multi_account_order: w.multi_account_order,
            lock_account_order: w.lock_account_order,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct GuardianFile {
    guardian_config: GuardianConfig,
    guardian_accounts: HashMap<String, bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitWorkspaceJsons {
    pub workspace: String,
    pub drawings: String,
    pub accounts: String,
    pub guardian: String,
}

fn load_json_opt<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

impl WorkspaceConfig {
    pub fn sanitize(&mut self) {
        normalize_timeframes(&mut self.top_bar_timeframes);
        if self.panes.is_empty() {
            self.panes.push(PaneConfig::default());
        }
        if self.panes.len() > 8 {
            self.panes.truncate(8);
        }
        if self.chart_layout.pane_count() != self.panes.len() {
            self.chart_layout = ChartLayout::for_count(self.panes.len());
        }
        let rows = self.chart_layout.row_counts();
        self.chart_row_weights = normalize_split_weights(&self.chart_row_weights, rows.len());
        let mut next_cols = Vec::with_capacity(rows.len());
        for (ri, &cols) in rows.iter().enumerate() {
            let cur = self.chart_col_weights.get(ri).map(Vec::as_slice).unwrap_or(&[]);
            next_cols.push(normalize_split_weights(cur, cols));
        }
        self.chart_col_weights = next_cols;
        for pane in &mut self.panes {
            sanitize_pane_config(pane);
        }
        // Keep at most one cached pane set per layout, with a pane count matching
        // that layout, and drop anything stale/corrupt.
        let mut seen_layouts: Vec<ChartLayout> = Vec::new();
        self.layout_panes.retain_mut(|(layout, panes)| {
            if panes.is_empty() || panes.len() != layout.pane_count() || seen_layouts.contains(layout) {
                return false;
            }
            seen_layouts.push(*layout);
            if panes.len() > 8 {
                panes.truncate(8);
            }
            for pane in panes.iter_mut() {
                sanitize_pane_config(pane);
            }
            true
        });
        if self.layout_panes.len() > 9 {
            self.layout_panes.truncate(9);
        }
        if !self.font_size.is_finite() {
            self.font_size = default_font_size();
        }
        self.font_size = self.font_size.clamp(10.0, 18.0);
        if !self.tab_size.is_finite() {
            self.tab_size = default_tab_size();
        }
        self.tab_size = self.tab_size.clamp(60.0, 240.0);
        if !self.window_opacity.is_finite() {
            self.window_opacity = default_window_opacity();
        } else {
            self.window_opacity = self.window_opacity.clamp(0.20, 1.0);
        }
        if !self.magnifier_diameter.is_finite() {
            self.magnifier_diameter = default_magnifier_diameter();
        } else {
            self.magnifier_diameter = self.magnifier_diameter.clamp(140.0, 520.0);
        }
        self.active_pane = self.active_pane.min(self.panes.len() - 1);
        if self.chart_tabs.is_empty() {
            self.chart_tabs.push(ChartTabConfig {
                name: String::new(),
                chart_layout: self.chart_layout,
                chart_row_weights: self.chart_row_weights.clone(),
                chart_col_weights: self.chart_col_weights.clone(),
                active_pane: self.active_pane,
                panes: self.panes.clone(),
                layout_panes: self.layout_panes.clone(),
            });
            self.active_chart_tab = 0;
        }
        if self.chart_tabs.len() > 24 {
            self.chart_tabs.truncate(24);
        }
        for tab in &mut self.chart_tabs {
            sanitize_chart_tab(tab);
        }
        self.active_chart_tab = self.active_chart_tab.min(self.chart_tabs.len() - 1);
        if self.order_volume.trim().is_empty() {
            self.order_volume = "0.10".into();
        }
        if !self.renko_brick_size.is_finite() || self.renko_brick_size < 0.0 {
            self.renko_brick_size = 0.0;
        }
        if !self.right_drawer_width.is_finite() {
            self.right_drawer_width = 340.0;
        }
        self.right_drawer_width = self.right_drawer_width.clamp(110.0, 900.0);
        if self.window_width.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            self.window_width = None;
        }
        if self.window_height.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            self.window_height = None;
        }
        if self.window_x.is_some_and(|v| !v.is_finite()) {
            self.window_x = None;
        }
        if self.window_y.is_some_and(|v| !v.is_finite()) {
            self.window_y = None;
        }
        self.toolbox_col_widths
            .retain(|_, ws| ws.iter().all(|w| w.is_finite() && *w > 0.0));
        for ind in &mut self.indicators {
            ind.period = ind.period.clamp(1, 1000);
            if !ind.line_width.is_finite() {
                ind.line_width = 1.5;
            }
            ind.line_width = ind.line_width.clamp(0.5, 8.0);
            if !ind.deviations.is_finite() || ind.deviations <= 0.0 {
                ind.deviations = 2.0;
            }
            ind.deviations = ind.deviations.clamp(0.1, 10.0);
        }
        if !self.chart_hover_deadzone_px.is_finite() {
            self.chart_hover_deadzone_px = default_chart_hover_deadzone_px();
        }
        self.chart_hover_deadzone_px = self.chart_hover_deadzone_px.clamp(0.0, 50.0);
        if !self.toolbox_height.is_finite() {
            self.toolbox_height = 240.0;
        }
        self.toolbox_height = self.toolbox_height.clamp(90.0, 900.0);

        if !self.guardian_config.daily_loss_value.is_finite()
            || self.guardian_config.daily_loss_value < 0.0
        {
            self.guardian_config.daily_loss_value = 5.0;
        }
        if !self.guardian_config.daily_loss_mode.value().is_finite()
            || self.guardian_config.daily_loss_mode.value() < 0.0
        {
            self.guardian_config.daily_loss_mode = self.guardian_config.daily_loss_mode.with_value(5.0);
        }
        if !self.guardian_config.daily_drawdown_value.is_finite()
            || self.guardian_config.daily_drawdown_value < 0.0
        {
            self.guardian_config.daily_drawdown_value = 5.0;
        }
        if !self.guardian_config.daily_drawdown_mode.value().is_finite()
            || self.guardian_config.daily_drawdown_mode.value() < 0.0
        {
            self.guardian_config.daily_drawdown_mode = self.guardian_config.daily_drawdown_mode.with_value(5.0);
        }
        self.guardian_config.cooldown_minutes = self.guardian_config.cooldown_minutes.clamp(1, 1440);
        self.history_days = self.history_days.min(3650);
        self.timezone_offset_minutes = self.timezone_offset_minutes.clamp(-720, 840);
    }

    pub fn load_from_path(path: &Path) -> Self {
        let mut cfg = match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<WorkspaceConfig>(&raw) {
                Ok(parsed) => parsed,
                Err(_) => {
                    let ts = chrono::Utc::now().timestamp();
                    let bak = path.with_extension(format!("json.corrupt.{ts}.bak"));
                    let _ = fs::copy(path, bak);
                    WorkspaceConfig::default()
                }
            },
            Err(_) => WorkspaceConfig::default(),
        };
        cfg.sanitize();
        // Every launch starts as a normal window; `window_opacity` is kept for the next toggle.
        cfg.always_on_top = false;
        cfg
    }

    /// Loads `workspace.json` and overlays separated `drawings.json`,
    /// `accounts.json`, and `guardian.json` when present (migrating seamlessly
    /// from legacy single-file `workspace.json` when the split files do not exist yet).
    pub fn load_from_dir(dir: &Path) -> Self {
        let mut cfg = Self::load_from_path(&dir.join("workspace.json"));
        if let Some(df) = load_json_opt::<DrawingsFile>(&dir.join("drawings.json")) {
            for (p, d) in cfg.panes.iter_mut().zip(df.panes) {
                p.drawings_by_symbol = d;
            }
            for ((_, panes), d_panes) in cfg.layout_panes.iter_mut().zip(df.layout_panes) {
                for (p, d) in panes.iter_mut().zip(d_panes) {
                    p.drawings_by_symbol = d;
                }
            }
            for (tab, tdf) in cfg.chart_tabs.iter_mut().zip(df.chart_tabs) {
                for (p, d) in tab.panes.iter_mut().zip(tdf.panes) {
                    p.drawings_by_symbol = d;
                }
                for ((_, panes), d_panes) in tab.layout_panes.iter_mut().zip(tdf.layout_panes) {
                    for (p, d) in panes.iter_mut().zip(d_panes) {
                        p.drawings_by_symbol = d;
                    }
                }
            }
        }
        if let Some(af) = load_json_opt::<AccountsFile>(&dir.join("accounts.json")) {
            cfg.selected_terminal = af.selected_terminal;
            cfg.primary_terminal = af.primary_terminal;
            cfg.bridge_mode = af.bridge_mode;
            cfg.multi_enabled = af.multi_enabled;
            cfg.multi_copy_enabled = af.multi_copy_enabled;
            cfg.broadcast_all_accounts = af.broadcast_all_accounts;
            cfg.sync_linked_sltp_close = af.sync_linked_sltp_close;
            cfg.manual_ticket_links = af.manual_ticket_links;
            cfg.broadcast_lot_mode = af.broadcast_lot_mode;
            cfg.faster_meta_copy = af.faster_meta_copy;
            cfg.auto_copy_enabled = af.auto_copy_enabled;
            cfg.multi_account_order = af.multi_account_order;
            cfg.lock_account_order = af.lock_account_order;
        }
        if let Some(gf) = load_json_opt::<GuardianFile>(&dir.join("guardian.json")) {
            cfg.guardian_config = gf.guardian_config;
            cfg.guardian_accounts = gf.guardian_accounts;
        }
        cfg.sanitize();
        cfg.always_on_top = false;
        cfg
    }

    pub fn load() -> Self {
        let ws_path = workspace_file_path();
        let cfg = if let Some(dir) = ws_path.parent() {
            if ws_path.file_name().and_then(|n| n.to_str()) == Some("workspace.json") {
                Self::load_from_dir(dir)
            } else {
                Self::load_from_path(&ws_path)
            }
        } else {
            Self::load_from_path(&ws_path)
        };
        set_app_timezone(cfg.timezone_auto, cfg.timezone_offset_minutes);
        cfg
    }

    pub fn to_split_jsons(&self) -> SplitWorkspaceJsons {
        self.to_split_jsons_ex(true)
    }

    pub fn to_split_jsons_ex(&self, include_drawings: bool) -> SplitWorkspaceJsons {
        let drawings_json = if include_drawings {
            let drawings = DrawingsFile {
                panes: self.panes.iter().map(|p| p.drawings_by_symbol.clone()).collect(),
                layout_panes: self
                    .layout_panes
                    .iter()
                    .map(|(_, panes)| panes.iter().map(|p| p.drawings_by_symbol.clone()).collect())
                    .collect(),
                chart_tabs: self
                    .chart_tabs
                    .iter()
                    .map(|t| TabDrawingsFile {
                        panes: t.panes.iter().map(|p| p.drawings_by_symbol.clone()).collect(),
                        layout_panes: t
                            .layout_panes
                            .iter()
                            .map(|(_, panes)| {
                                panes.iter().map(|p| p.drawings_by_symbol.clone()).collect()
                            })
                            .collect(),
                    })
                    .collect(),
            };
            serde_json::to_string_pretty(&drawings).unwrap_or_default()
        } else {
            String::new()
        };
        let accounts = AccountsFile {
            selected_terminal: self.selected_terminal.clone(),
            primary_terminal: self.primary_terminal.clone(),
            bridge_mode: self.bridge_mode,
            multi_enabled: self.multi_enabled.clone(),
            multi_copy_enabled: self.multi_copy_enabled,
            broadcast_all_accounts: self.broadcast_all_accounts,
            sync_linked_sltp_close: self.sync_linked_sltp_close,
            manual_ticket_links: self.manual_ticket_links.clone(),
            broadcast_lot_mode: self.broadcast_lot_mode,
            faster_meta_copy: self.faster_meta_copy,
            auto_copy_enabled: self.auto_copy_enabled,
            multi_account_order: self.multi_account_order.clone(),
            lock_account_order: self.lock_account_order,
        };
        let guardian = GuardianFile {
            guardian_config: self.guardian_config,
            guardian_accounts: self.guardian_accounts.clone(),
        };
        let mut slim = self.clone();
        for p in &mut slim.panes {
            p.drawings_by_symbol.clear();
        }
        for (_, panes) in &mut slim.layout_panes {
            for p in panes {
                p.drawings_by_symbol.clear();
            }
        }
        for t in &mut slim.chart_tabs {
            for p in &mut t.panes {
                p.drawings_by_symbol.clear();
            }
            for (_, panes) in &mut t.layout_panes {
                for p in panes {
                    p.drawings_by_symbol.clear();
                }
            }
        }
        SplitWorkspaceJsons {
            workspace: serde_json::to_string_pretty(&slim).unwrap_or_default(),
            drawings: drawings_json,
            accounts: serde_json::to_string_pretty(&accounts).unwrap_or_default(),
            guardian: serde_json::to_string_pretty(&guardian).unwrap_or_default(),
        }
    }

    pub fn save_json_to_path(json: &str, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            for attempt in 0..3 {
                if fs::rename(&tmp, path).is_ok() {
                    return;
                }
                if attempt < 2 {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            let _ = fs::remove_file(&tmp);
        }
    }

    #[cfg(test)]
    pub fn save_to_path(&self, path: &Path) -> Option<String> {
        let json = serde_json::to_string_pretty(self).ok()?;
        Self::save_json_to_path(&json, path);
        Some(json)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_default_bridge_is_native() {
        assert_eq!(WorkspaceConfig::default().bridge_mode, BridgeMode::NativeBridge);
    }

    use super::*;
    use crate::drawings::ChartPoint;

    #[test]
    fn tab_size_defaults_and_roundtrips() {
        let mut cfg: WorkspaceConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.tab_size, default_tab_size());
        cfg.tab_size = 175.0;
        let json = serde_json::to_string(&cfg).unwrap();
        let back: WorkspaceConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.tab_size, 175.0);
        cfg.tab_size = 9999.0;
        cfg.sanitize();
        assert_eq!(cfg.tab_size, 240.0);
        assert_eq!(cfg.chart_tabs[0].name, "EURUSD");
    }

    #[test]
    fn multi_copy_enabled_roundtrips_and_defaults_off() {
        let mut cfg = WorkspaceConfig::default();
        assert!(!cfg.multi_copy_enabled);
        cfg.multi_copy_enabled = true;
        let back: WorkspaceConfig =
            serde_json::from_str(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert!(back.multi_copy_enabled);
        let old: WorkspaceConfig = serde_json::from_str("{}").unwrap();
        assert!(!old.multi_copy_enabled);
    }

    #[test]
    fn workspace_config_roundtrip_preserves_charts_and_multi_account() {
        let mut drawings = HashMap::new();
        drawings.insert(
            "XAUUSD".to_string(),
            vec![SavedDrawing {
                color: [245, 158, 11, 255],
                geometry: DrawingGeometry::TrendLine {
                    p1: ChartPoint {
                        time: 1_700_000_000,
                        price: 2610.5,
                    },
                    p2: ChartPoint {
                        time: 1_700_003_600,
                        price: 2635.25,
                    },
                },
                group: None,
                ..Default::default()
            }],
        );

        let mut multi_enabled = HashMap::new();
        multi_enabled.insert(r"C:\MT5_A\terminal64.exe".to_string(), true);
        multi_enabled.insert(r"C:\MT5_B\terminal64.exe".to_string(), false);

        let cfg = WorkspaceConfig {
            font_preset: FontPreset::SegoeUi,
            font_size: 15.5,
            tab_size: 180.0,
            chart_tabs: Vec::new(),
            active_chart_tab: 0,
            chart_layout: ChartLayout::TwoColumns,
            chart_row_weights: vec![1.0],
            chart_col_weights: vec![vec![0.35, 0.65]],
            active_pane: 1,
            panes: vec![
                PaneConfig {
                    symbol: "EURUSD".into(),
                    timeframe: Timeframe::H1,
                    bar_spacing: 14.5,
                    right_offset_bars: -6.0,
                    auto_scroll: false,
                    chart_shift: true,
                    auto_price_scale: true,
                    manual_min_price: 0.0,
                    manual_max_price: 0.0,
                    lock_tool: true,
                    show_drawings: true,
                    drawings_by_symbol: HashMap::new(),
                    ..PaneConfig::default()
                },
                PaneConfig {
                    symbol: "XAUUSD".into(),
                    timeframe: Timeframe::M5,
                    bar_spacing: 8.0,
                    right_offset_bars: 12.0,
                    auto_scroll: true,
                    chart_shift: false,
                    auto_price_scale: false,
                    manual_min_price: 2600.0,
                    manual_max_price: 2650.0,
                    lock_tool: false,
                    show_drawings: false,
                    drawings_by_symbol: drawings,
                    ..PaneConfig::default()
                },
            ],
            layout_panes: vec![(
                ChartLayout::Single,
                vec![PaneConfig {
                    symbol: "BTCUSD".into(),
                    timeframe: Timeframe::D1,
                    ..PaneConfig::default()
                }],
            )],
            chart_style: ChartStyle::Bars,
            renko_brick_size: 0.0,
            show_grid: false,
            show_volume: false,
            show_ema20: false,
            show_ema50: true,
            indicators: Vec::new(),
            show_trade_lines: true,
            show_bid_ask_lines: true,
            show_chart_ohlc: false,
            show_chart_bid_ask: true,
            chart_hover_mode: true,
            chart_hover_style: ChartHoverStyle::Popup,
            chart_hover_deadzone_px: 14.0,
            hide_sensitive_info: true,
            restricted_mode: false,
            hide_mt5_windows: false,
            selected_terminal: r"C:\MT5_A\terminal64.exe".into(),
            primary_terminal: r"C:\MT5_A\terminal64.exe".into(),
            bridge_mode: BridgeMode::NativeBridge,
            multi_enabled,
            multi_copy_enabled: false,
            broadcast_all_accounts: false,
            sync_linked_sltp_close: false,
            manual_ticket_links: Vec::new(),
            broadcast_lot_mode: BroadcastLotMode::ProportionalEquity,
            faster_meta_copy: true,
            order_kind: OrderKind::Limit,
            order_volume: "0.25".into(),
            theme: AppTheme::Light,
            custom_theme: CustomThemeConfig::default(),
            language: crate::i18n::Language::Turkish,
            alarm_sound: false,
            alarm_display: crate::toolbox::AlarmDisplay {
                show_line: true,
                line_style: Some(crate::theme::LineStyle::Dotted),
                line_color: Some([1, 2, 3, 255]),
                line_width: 2.5,
                hide_triggered: true,
            },
            notification_position: NotificationPosition::TopRight,
            alarm_notification_position: NotificationPosition::BottomLeft,
            show_toolbar: false,
            show_drawing_toolbar: false,
            show_status_bar: true,
            right_drawer: RightDrawerTab::Accounts,
            right_drawer_width: 310.0,
            wide_mode: true,
            wide_mode_hide_top: false,
            wide_mode_hide_left: true,
            wide_mode_hide_right: false,
            show_toolbox: true,
            toolbox_minimized: true,
            toolbox_height: 190.0,
            toolbox_tab: ToolboxTab::History,
            toolbox_col_widths: HashMap::new(),
            history_days: 90,
            renderer_preference: RendererPreference::Wgpu,
            cached_best_renderer: Some(RendererPreference::Glow),
            dynamic_indicator_calculation: false,
            window_width: Some(1600.0),
            window_height: Some(920.0),
            window_x: Some(40.0),
            window_y: Some(25.0),
            window_maximized: false,
            always_on_top: false,
            window_opacity: default_window_opacity(),
            magnifier_diameter: default_magnifier_diameter(),
            magnifier_ltf_by_tf: Default::default(),
            favorite_tools: Vec::new(),
            tool_defaults: Default::default(),
            show_favorites_bar: false,
            favorites_bar_vertical: false,
            auto_copy_enabled: true,
            multi_account_order: Vec::new(),
            lock_account_order: false,
            guardian_config: GuardianConfig {
                enabled: true,
                mode: GuardianMode::Block,
                daily_loss_enabled: true,
                daily_loss_mode: GuardianLimitMode::Dollar(250.0),
                daily_loss_value: 250.0,
                daily_drawdown_enabled: true,
                daily_drawdown_mode: GuardianLimitMode::Percent(8.0),
                daily_drawdown_value: 8.0,
                cooldown_enabled: true,
                cooldown_minutes: 20,
                require_sl_enabled: true,
                protect_sl_enabled: true,
                monitor_multi_accounts: true,
                max_risk_per_trade_enabled: true,
            },
            guardian_accounts: HashMap::new(),
            news_source: NewsSource::TradingView,
            news_show_high: true,
            news_show_medium: false,
            news_show_low: false,
            news_show_past: true,
            news_show_on_chart: false,
            news_sound_alert: false,
            news_pulse_high_impact: false,
            news_server_offset_sec: 7200,
            top_bar_timeframes: vec![Timeframe::M15, Timeframe::H1],
            timeframe_bar_mode: TimeframeBarMode::Small,
            last_seen_version: APP_VERSION.to_string(),
            timezone_auto: true,
            timezone_offset_minutes: 0,
        };

        let tmp_dir = std::env::temp_dir().join("advanced_meta_ui_cfg_test");
        let _ = fs::create_dir_all(&tmp_dir);
        let tmp_file = tmp_dir.join("workspace_test.json");
        let _ = fs::remove_file(&tmp_file);

        assert!(cfg.save_to_path(&tmp_file).is_some());
        let loaded = WorkspaceConfig::load_from_path(&tmp_file);
        let _ = fs::remove_file(&tmp_file);

        assert_eq!(loaded.alarm_display, cfg.alarm_display);
        // Configs saved before these options existed load with them off.
        let old: WorkspaceConfig = serde_json::from_str("{\"chart_layout\":\"TwoColumns\"}").unwrap();
        assert_eq!(old.alarm_display, Default::default());
        assert_eq!(loaded.chart_layout, ChartLayout::TwoColumns);
        assert_eq!(loaded.active_pane, 1);
        assert_eq!(loaded.panes.len(), 2);
        assert_eq!(loaded.panes[0].symbol, "EURUSD");
        assert_eq!(loaded.panes[0].timeframe, Timeframe::H1);
        assert!((loaded.panes[0].bar_spacing - 14.5).abs() < 1e-4);
        assert_eq!(loaded.panes[1].symbol, "XAUUSD");
        assert_eq!(loaded.panes[1].timeframe, Timeframe::M5);
        assert!(!loaded.panes[1].auto_price_scale);
        assert_eq!(loaded.layout_panes.len(), 1);
        assert_eq!(loaded.layout_panes[0].0, ChartLayout::Single);
        assert_eq!(loaded.layout_panes[0].1[0].symbol, "BTCUSD");
        assert_eq!(loaded.layout_panes[0].1[0].timeframe, Timeframe::D1);
        assert_eq!(
            loaded.panes[1]
                .drawings_by_symbol
                .get("XAUUSD")
                .map(Vec::len),
            Some(1)
        );
        assert_eq!(loaded.selected_terminal, r"C:\MT5_A\terminal64.exe");
        assert_eq!(loaded.bridge_mode, BridgeMode::NativeBridge);
        assert_eq!(
            loaded.multi_enabled.get(r"C:\MT5_B\terminal64.exe"),
            Some(&false)
        );
        assert!(!loaded.multi_copy_enabled);
        assert!(!loaded.broadcast_all_accounts);
        assert!(!loaded.sync_linked_sltp_close);
        assert_eq!(
            loaded.broadcast_lot_mode,
            BroadcastLotMode::ProportionalEquity
        );
        assert!(loaded.faster_meta_copy);
        assert_eq!(loaded.order_kind, OrderKind::Limit);
        assert_eq!(loaded.order_volume, "0.25");
        assert_eq!(loaded.theme, AppTheme::Light);
        assert_eq!(loaded.font_preset, FontPreset::SegoeUi);
        assert_eq!(loaded.font_size, 15.5);
        assert_eq!(loaded.language, crate::i18n::Language::Turkish);
        assert_eq!(loaded.right_drawer, RightDrawerTab::Accounts);
        assert!((loaded.right_drawer_width - 310.0).abs() < 1e-4);
        assert!(loaded.wide_mode);
        assert!(!loaded.wide_mode_hide_top);
        assert!(loaded.wide_mode_hide_left);
        assert!(!loaded.wide_mode_hide_right);
        assert!(loaded.toolbox_minimized);
        assert_eq!(loaded.toolbox_tab, ToolboxTab::History);
        assert!(!loaded.show_chart_ohlc);
        assert!(loaded.show_chart_bid_ask);
        assert!(loaded.chart_hover_mode);
        assert_eq!(loaded.chart_hover_style, ChartHoverStyle::Popup);
        assert!(loaded.hide_sensitive_info);
        assert!(!loaded.restricted_mode);
        assert_eq!(loaded.history_days, 90);
        assert!(loaded.auto_copy_enabled);
        assert!(loaded.guardian_config.enabled);
        assert_eq!(loaded.guardian_config.mode, GuardianMode::Block);
        assert!(loaded.guardian_config.daily_loss_enabled);
        assert_eq!(
            loaded.guardian_config.daily_loss_mode,
            GuardianLimitMode::Dollar(250.0)
        );
        assert!((loaded.guardian_config.daily_loss_value - 250.0).abs() < 1e-4);
        assert!(loaded.guardian_config.daily_drawdown_enabled);
        assert_eq!(
            loaded.guardian_config.daily_drawdown_mode,
            GuardianLimitMode::Percent(8.0)
        );
        assert!(loaded.guardian_config.cooldown_enabled);
        assert_eq!(loaded.guardian_config.cooldown_minutes, 20);
        assert!(loaded.guardian_config.require_sl_enabled);
        assert!(loaded.guardian_config.protect_sl_enabled);
    }

    #[test]
    fn news_show_on_chart_defaults_on_and_roundtrips() {
        let old: WorkspaceConfig = serde_json::from_str("{}").unwrap();
        assert!(old.news_show_on_chart);
        for value in [true, false] {
            let cfg = WorkspaceConfig { news_show_on_chart: value, ..Default::default() };
            let json = serde_json::to_string(&cfg).unwrap();
            let loaded: WorkspaceConfig = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded.news_show_on_chart, value);
        }
    }

    #[test]
    fn restricted_mode_defaults_on_and_roundtrips() {
        assert!(WorkspaceConfig::default().restricted_mode);
        let old: WorkspaceConfig = serde_json::from_str("{}").unwrap();
        assert!(old.restricted_mode);
        for value in [true, false] {
            let cfg = WorkspaceConfig { restricted_mode: value, ..Default::default() };
            let json = serde_json::to_string(&cfg).unwrap();
            let loaded: WorkspaceConfig = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded.restricted_mode, value);
        }
    }

    #[test]
    fn font_preset_roundtrips_and_defaults_when_missing() {
        for preset in FontPreset::ALL {
            let json = serde_json::to_string(&preset).unwrap();
            assert_eq!(serde_json::from_str::<FontPreset>(&json).unwrap(), preset);
        }
        let old: WorkspaceConfig = serde_json::from_str(r#"{"show_grid":false}"#).unwrap();
        assert_eq!(old.font_preset, FontPreset::SegoeUi);
        assert_eq!(old.font_size, 13.0);
        assert!(!old.show_grid);
        let new = WorkspaceConfig::default();
        assert_eq!((new.font_preset, new.font_size), (FontPreset::SegoeUi, 13.0));
        for size in [10.5, 12.5, 13.0, 17.5] {
            let mut cfg = WorkspaceConfig { font_size: size, ..Default::default() };
            cfg.sanitize();
            let json = serde_json::to_string(&cfg).unwrap();
            let mut back: WorkspaceConfig = serde_json::from_str(&json).unwrap();
            back.sanitize();
            assert_eq!(back.font_size, size);
        }
        for (legacy, preset) in [
            ("SharpClassic", FontPreset::Tahoma),
            ("ModernUi", FontPreset::SegoeUi),
            ("ArialClean", FontPreset::Arial),
            ("PixelTerminal", FontPreset::LucidaConsole),
        ] {
            let json = format!("\"{legacy}\"");
            assert_eq!(serde_json::from_str::<FontPreset>(&json).unwrap(), preset);
        }
        for (input, expected) in [(2.0, 10.0), (99.0, 18.0), (f32::NAN, 13.0)] {
            let mut cfg = WorkspaceConfig { font_size: input, ..Default::default() };
            cfg.sanitize();
            assert_eq!(cfg.font_size, expected);
        }
    }

    #[test]
    fn partial_or_invalid_workspace_json_uses_safe_defaults() {
        let tmp_dir = std::env::temp_dir().join("advanced_meta_ui_cfg_test");
        let _ = fs::create_dir_all(&tmp_dir);
        let tmp_file = tmp_dir.join("workspace_partial.json");

        fs::write(&tmp_file, r#"{"show_grid":false,"panes":[{"symbol":"BTCUSD","timeframe":"H4","bar_spacing":999.0}]}"#)
            .unwrap();
        let loaded = WorkspaceConfig::load_from_path(&tmp_file);
        let _ = fs::remove_file(&tmp_file);

        assert!(!loaded.show_grid);
        assert!(!loaded.chart_hover_mode);
        assert_eq!(loaded.chart_hover_style, ChartHoverStyle::Classic);
        assert!(!loaded.hide_sensitive_info);
        assert_eq!(loaded.panes.len(), 1);
        assert_eq!(loaded.panes[0].symbol, "BTCUSD");
        assert_eq!(loaded.panes[0].timeframe, Timeframe::H4);
        assert!((loaded.panes[0].bar_spacing - 42.0).abs() < 1e-4);
        assert!(loaded.show_toolbar);
        assert!(!loaded.wide_mode);
        assert!(loaded.wide_mode_hide_top);
        assert!(loaded.wide_mode_hide_left);
        assert!(loaded.wide_mode_hide_right);
    }

    #[test]
    fn sanitize_drops_mismatched_and_duplicate_layout_pane_entries() {
        let mut cfg = WorkspaceConfig {
            layout_panes: vec![
                // Wrong pane count for TwoColumns (needs 2) -> dropped.
                (ChartLayout::TwoColumns, vec![PaneConfig::default()]),
                // Valid entry for Single.
                (
                    ChartLayout::Single,
                    vec![PaneConfig {
                        symbol: "BTCUSD".into(),
                        ..PaneConfig::default()
                    }],
                ),
                // Duplicate Single entry -> dropped (first one wins).
                (
                    ChartLayout::Single,
                    vec![PaneConfig {
                        symbol: "ETHUSD".into(),
                        ..PaneConfig::default()
                    }],
                ),
            ],
            ..WorkspaceConfig::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.layout_panes.len(), 1);
        assert_eq!(cfg.layout_panes[0].0, ChartLayout::Single);
        assert_eq!(cfg.layout_panes[0].1[0].symbol, "BTCUSD");
    }
}

/// The window overlay ("transparency") controls: pinned on top, alpha, click-through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlaySettings {
    pub on: bool,
    pub opacity: f32,
    pub click_through: bool,
}

impl OverlaySettings {
    /// The left-bar button: transparent and click-through together, or neither.
    /// An opacity of 100% would look like nothing happened, so pick 70%.
    pub fn toggled(mut self) -> Self {
        self.on = !self.on;
        self.click_through = self.on;
        if self.on && self.opacity >= 0.999 {
            self.opacity = 0.7;
        }
        self
    }

    /// The click-through shortcut and View menu item: turning it off leaves a normal window.
    pub fn click_through_toggled(self) -> Self {
        Self { on: self.click_through, ..self }.toggled()
    }
}

/// Switches transparency off for good when the window regains focus.
#[derive(Debug, Default)]
pub struct OverlayFocus {
    focused: bool,
}

impl OverlayFocus {
    /// Turns `settings` off on focus return (opacity is kept) and returns what to
    /// apply to the native window this frame.
    pub fn update(&mut self, settings: &mut OverlaySettings, focused: bool) -> OverlaySettings {
        // Only the transition: a change made while already focused stays on.
        if focused && !self.focused {
            settings.on = false;
            settings.click_through = false;
        }
        self.focused = focused;
        if settings.on {
            *settings
        } else {
            OverlaySettings { opacity: 1.0, click_through: false, ..*settings }
        }
    }
}

#[cfg(test)]
mod magnifier_tests {
    use super::{magnifier_ltf, WorkspaceConfig};
    use crate::protocol::{CustomTfUnit, Timeframe};

    #[test]
    fn saved_ltf_round_trips_and_survives_timeframe_switches() {
        let custom = Timeframe::new(CustomTfUnit::Minutes, 7).unwrap();
        let mut cfg = WorkspaceConfig::default();
        cfg.magnifier_ltf_by_tf.insert("M45".into(), Timeframe::M5);
        cfg.magnifier_ltf_by_tf.insert(custom.as_str().into(), Timeframe::M1);

        let json = serde_json::to_string(&cfg).unwrap();
        let map = serde_json::from_str::<WorkspaceConfig>(&json).unwrap().magnifier_ltf_by_tf;

        // M45 -> H1 -> back to M45.
        assert_eq!(magnifier_ltf(&map, Timeframe::M45), Some(Timeframe::M5));
        assert_eq!(magnifier_ltf(&map, Timeframe::H1), Timeframe::H1.one_step_lower());
        assert_eq!(magnifier_ltf(&map, Timeframe::M45), Some(Timeframe::M5));
        assert_eq!(magnifier_ltf(&map, custom), Some(Timeframe::M1));
        assert_eq!(magnifier_ltf(&map, Timeframe::M1), None);
    }

    #[test]
    fn missing_field_loads_empty_and_non_lower_entry_is_ignored() {
        let mut json = serde_json::to_value(WorkspaceConfig::default()).unwrap();
        json.as_object_mut().unwrap().remove("magnifier_ltf_by_tf");
        let mut cfg: WorkspaceConfig = serde_json::from_value(json).unwrap();
        assert!(cfg.magnifier_ltf_by_tf.is_empty());

        cfg.magnifier_ltf_by_tf.insert("M15".into(), Timeframe::H4);
        assert_eq!(magnifier_ltf(&cfg.magnifier_ltf_by_tf, Timeframe::M15), Some(Timeframe::M5));
    }
}

#[cfg(test)]
mod timeframe_bar_tests {
    use super::*;
    use Timeframe::*;

    #[test]
    fn default_top_bar_is_m1_to_mn1_with_m45() {
        let cfg = WorkspaceConfig::default();
        assert_eq!(cfg.top_bar_timeframes, [M1, M5, M15, M30, M45, H1, H4, D1, W1, MN1]);
        assert_eq!(cfg.timeframe_bar_mode, TimeframeBarMode::Normal);
    }

    #[test]
    fn toggling_keeps_order_uniqueness_and_one_entry() {
        let mut list = vec![H1, M1];
        toggle_timeframe(&mut list, M10);
        assert_eq!(list, [M1, M10, H1]);
        for tf in [M10, M1, H1, H1] {
            toggle_timeframe(&mut list, tf);
        }
        assert_eq!(list, [H1]);
    }

    #[test]
    fn normalize_sorts_dedupes_canonicalizes_and_refills() {
        let five = Timeframe::Custom { unit: crate::protocol::CustomTfUnit::Minutes, count: 5 };
        let mut list = vec![D1, five, M5, M1];
        normalize_timeframes(&mut list);
        assert_eq!(list, [M1, M5, D1]);
        list.clear();
        normalize_timeframes(&mut list);
        assert_eq!(list, Timeframe::ALL);
    }

    #[test]
    fn top_bar_settings_round_trip() {
        let mut cfg = WorkspaceConfig { timeframe_bar_mode: TimeframeBarMode::Small, ..Default::default() };
        let two_days = Timeframe::from_label("D2").unwrap();
        toggle_timeframe(&mut cfg.top_bar_timeframes, two_days);
        let json = serde_json::to_string(&cfg).unwrap();
        let back: WorkspaceConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.top_bar_timeframes, cfg.top_bar_timeframes);
        assert!(back.top_bar_timeframes.contains(&two_days));
        assert_eq!(back.timeframe_bar_mode, TimeframeBarMode::Small);
        // Configs written before these fields existed get the defaults.
        let old: WorkspaceConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(old.top_bar_timeframes, Timeframe::ALL);
        assert_eq!(old.timeframe_bar_mode, TimeframeBarMode::Normal);
    }
}

#[cfg(test)]
mod overlay_tests {
    #[test]
    fn startup_is_a_normal_window_but_keeps_saved_opacity() {
        let path = std::env::temp_dir().join(format!("amui_overlay_{}.json", std::process::id()));
        let saved = super::WorkspaceConfig { always_on_top: true, window_opacity: 0.4, ..Default::default() };
        saved.save_to_path(&path).unwrap();
        let cfg = super::WorkspaceConfig::load_from_path(&path);
        let _ = std::fs::remove_file(&path);
        // Click-through is never persisted; App::new starts it `false`.
        assert!(!cfg.always_on_top);
        assert_eq!(cfg.window_opacity, 0.4);
    }

    use super::{OverlayFocus, OverlaySettings};

    const ON: OverlaySettings = OverlaySettings { on: true, opacity: 0.5, click_through: true };
    const OFF: OverlaySettings = OverlaySettings { on: false, opacity: 0.5, click_through: false };
    const WINDOW_NORMAL: OverlaySettings = OverlaySettings { on: false, opacity: 1.0, click_through: false };

    /// One frame: (stored settings afterwards, what the window gets).
    fn frame(f: &mut OverlayFocus, s: &mut OverlaySettings, focused: bool) -> (OverlaySettings, OverlaySettings) {
        let applied = f.update(s, focused);
        (*s, applied)
    }

    #[test]
    fn focus_return_turns_transparency_off_and_keeps_opacity() {
        let (mut f, mut s) = (OverlayFocus::default(), OFF);
        frame(&mut f, &mut s, true);
        s = ON;
        assert_eq!(frame(&mut f, &mut s, false), (ON, ON));
        assert_eq!(frame(&mut f, &mut s, true), (OFF, WINDOW_NORMAL));
        assert_eq!(frame(&mut f, &mut s, false), (OFF, WINDOW_NORMAL));
        // Pinned on top without click-through goes off too.
        s = OverlaySettings { click_through: false, ..ON };
        assert_eq!(frame(&mut f, &mut s, true), (OFF, WINDOW_NORMAL));
    }

    #[test]
    fn changing_settings_while_focused_applies_and_stays() {
        let (mut f, mut s) = (OverlayFocus::default(), OFF);
        frame(&mut f, &mut s, true);
        s = s.toggled();
        assert_eq!(frame(&mut f, &mut s, true), (ON, ON));
        assert_eq!(frame(&mut f, &mut s, true), (ON, ON));
    }

    #[test]
    fn button_toggle_enables_and_disables_transparency_with_click_through() {
        let off = OverlaySettings { on: false, opacity: 1.0, click_through: false };
        assert_eq!(off.toggled(), OverlaySettings { on: true, opacity: 0.7, click_through: true });
        assert_eq!(ON.toggled(), OverlaySettings { on: false, opacity: 0.5, click_through: false });
    }

    #[test]
    fn shortcut_toggles_click_through_and_off_is_fully_normal() {
        let transparent_only = OverlaySettings { click_through: false, ..ON };
        assert_eq!(transparent_only.click_through_toggled(), ON);
        assert_eq!(ON.click_through_toggled(), OverlaySettings { on: false, click_through: false, ..ON });
    }

    #[test]
    fn sanitize_clears_non_finite_prices_and_keeps_custom_drawer_width() {
        let mut cfg = super::WorkspaceConfig::default();
        cfg.right_drawer_width = 250.0;
        cfg.panes = vec![super::PaneConfig {
            manual_min_price: f64::NAN,
            manual_max_price: f64::INFINITY,
            auto_price_scale: false,
            ..Default::default()
        }];
        cfg.indicators = vec![crate::indicators::ChartIndicator {
            id: 1,
            kind: crate::indicators::IndicatorKind::Sma,
            enabled: true,
            period: 0,
            color: [1, 2, 3, 255],
            line_width: f32::NAN,
            deviations: 2.0,
            slow_period: 26,
            signal_period: 9,
        }];
        cfg.sanitize();
        assert_eq!(cfg.right_drawer_width, 250.0);
        assert!(cfg.chart_tabs[0].panes[0].auto_price_scale);
        assert_eq!(cfg.chart_tabs[0].panes[0].manual_min_price, 0.0);
        assert_eq!(cfg.chart_tabs[0].panes[0].manual_max_price, 0.0);
        assert!(!cfg.show_ema20);
        assert_eq!(cfg.indicators[0].period, 1);
        assert_eq!(cfg.indicators[0].line_width, 1.5);
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(serde_json::from_str::<super::WorkspaceConfig>(&json).is_ok());
    }

    #[test]
    fn split_workspace_separates_drawings_accounts_and_guardian() {
        use super::{SavedDrawing, WorkspaceConfig};
        use crate::drawings::DrawingGeometry;

        let dir = std::env::temp_dir().join(format!(
            "amui_split_ws_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);

        let mut cfg = WorkspaceConfig::default();
        cfg.multi_copy_enabled = true;
        cfg.guardian_config.enabled = true;
        cfg.panes[0].drawings_by_symbol.insert(
            "EURUSD".into(),
            vec![SavedDrawing {
                geometry: DrawingGeometry::HorizontalLine { price: 1.085 },
                ..Default::default()
            }],
        );
        cfg.sanitize();

        let split = cfg.to_split_jsons();
        WorkspaceConfig::save_json_to_path(&split.workspace, &dir.join("workspace.json"));
        WorkspaceConfig::save_json_to_path(&split.drawings, &dir.join("drawings.json"));
        WorkspaceConfig::save_json_to_path(&split.accounts, &dir.join("accounts.json"));
        WorkspaceConfig::save_json_to_path(&split.guardian, &dir.join("guardian.json"));

        let ws_only = WorkspaceConfig::load_from_path(&dir.join("workspace.json"));
        assert!(ws_only.panes[0].drawings_by_symbol.is_empty());

        let loaded = WorkspaceConfig::load_from_dir(&dir);
        assert!(loaded.multi_copy_enabled);
        assert!(loaded.guardian_config.enabled);
        assert_eq!(loaded.panes[0].drawings_by_symbol["EURUSD"].len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
