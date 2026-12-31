//! Multi-language (i18n) support. Hand-rolled and embedded in the binary -- no new
//! crate dependency, consistent with this project's minimal-dependency style.
//!
//! [`Language`] mirrors [`crate::theme::AppTheme`]'s shape: a small `Copy` enum with a
//! `strings()` accessor returning a `&'static` [`Strings`] built from one of two
//! `const` tables ([`ENGLISH`], [`TURKISH`]). [`Strings`] is a nested struct of
//! sub-structs, one per UI area, so each area's literal block stays manageable and the
//! mapping from "file being edited" to "sub-struct being filled in" stays obvious.
//! Every field is required in both tables (no `Option`/defaulting), so a missing
//! translation is a compile error rather than a silent runtime fallback.
//!
//! Interpolated/dynamic strings (built with `format!`) can't be plain `&'static str`
//! fields, since `format!` requires a literal format string. Those get small free
//! functions below instead, taking `Language` plus the dynamic arguments and
//! returning `String`; each is a `match` over every `Language` arm with no catch-all,
//! so the compiler forces every arm to be updated if a language is ever added.
//!
//! Out of scope (left untranslated, deliberately): symbol names (EURUSD, XAUUSD, ...),
//! broker/server names, raw MT5-passthrough text (anything arriving via `DriverEvent`
//! from the bridge/worker rather than authored by this app), numeric/price formatting,
//! and code comments.

use serde::{Deserialize, Serialize};

mod de;
mod es;
mod fr;
mod hi;
mod it;
mod pt;
mod ru;
mod ur;

/// Forwards a dynamic string to its per-language module. English and Turkish are
/// matched inline by every caller before this is reached.
macro_rules! foreign {
    ($lang:expr, $f:ident $(, $a:expr)*) => {
        match $lang {
            Language::German => de::$f($($a),*),
            Language::French => fr::$f($($a),*),
            Language::Spanish => es::$f($($a),*),
            Language::Italian => it::$f($($a),*),
            Language::Portuguese => pt::$f($($a),*),
            Language::Hindi => hi::$f($($a),*),
            Language::Russian => ru::$f($($a),*),
            Language::Urdu => ur::$f($($a),*),
            Language::English | Language::Turkish => unreachable!(),
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Turkish,
    German,
    French,
    Spanish,
    Italian,
    Portuguese,
    Hindi,
    Russian,
    Urdu,
}

impl Language {
    /// Dropdown order: alphabetical by Latin display name.
    pub const ALL: [Language; 10] = [
        Language::German,
        Language::English,
        Language::Spanish,
        Language::French,
        Language::Hindi,
        Language::Italian,
        Language::Portuguese,
        Language::Russian,
        Language::Turkish,
        Language::Urdu,
    ];

    /// Values are ordered as the variants: en, tr, de, fr, es, it, pt, hi, ru, ur.
    pub fn pick<T: Copy>(self, all: [T; 10]) -> T {
        all[self as usize]
    }

    pub fn detect_system() -> Self {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
            let primary = unsafe { GetUserDefaultUILanguage() } & 0x03FF;
            match primary {
                0x1F => Self::Turkish,
                0x07 => Self::German,
                0x0C => Self::French,
                0x0A => Self::Spanish,
                0x10 => Self::Italian,
                0x16 => Self::Portuguese,
                0x39 => Self::Hindi,
                0x19 => Self::Russian,
                0x20 => Self::Urdu,
                _ => Self::English,
            }
        }
        #[cfg(not(windows))]
        {
            Self::English
        }
    }

    pub fn display_name(self) -> &'static str {
        self.pick([
            "English",
            "Türkçe",
            "Deutsch",
            "Français",
            "Español",
            "Italiano",
            "Português",
            "Hindi",
            "Russian",
            "Urdu",
        ])
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Self::English => &ENGLISH,
            Self::Turkish => &TURKISH,
            Self::German => &de::STRINGS,
            Self::French => &fr::STRINGS,
            Self::Spanish => &es::STRINGS,
            Self::Italian => &it::STRINGS,
            Self::Portuguese => &pt::STRINGS,
            Self::Hindi => &hi::STRINGS,
            Self::Russian => &ru::STRINGS,
            Self::Urdu => &ur::STRINGS,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub menu: MenuStrings,
    pub shell: ShellStrings,
    pub settings: SettingsStrings,
    pub about: AboutStrings,
    pub welcome: WelcomeStrings,
    pub order_ticket: OrderTicketStrings,
    pub accounts: AccountsStrings,
    pub watchlist: WatchlistStrings,
    pub alarms: AlarmsStrings,
    pub guardian: GuardianStrings,
    pub agenda: AgendaStrings,
    pub news: NewsStrings,
    pub toolbox: ToolboxStrings,
    pub events: EventsStrings,
    pub setup_menu: SetupMenuStrings,
    pub tags: LogTagStrings,
    pub symbol_search: SymbolSearchStrings,
    pub timeframe_search: TimeframeSearchStrings,
}

/// Monthly PnL calendar drawer (src/app/agenda.rs). Weekdays start on Monday.
#[derive(Debug, Clone, Copy)]
pub struct AgendaStrings {
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
    pub prev_month: &'static str,
    pub next_month: &'static str,
    pub today: &'static str,
    pub load_failed: &'static str,
    pub net_pnl: &'static str,
    pub total_win: &'static str,
    pub total_loss: &'static str,
    pub trading_days: &'static str,
    pub trades: &'static str,
    pub win_days: &'static str,
    pub loss_days: &'static str,
    pub no_trades: &'static str,
    pub realized: &'static str,
    pub floating: &'static str,
    pub return_label: &'static str,
    pub performance: &'static str,
    pub win_rate: &'static str,
    pub wins: &'static str,
    pub losses: &'static str,
    pub breakeven: &'static str,
    pub profit_factor: &'static str,
    pub expectancy: &'static str,
    pub risk_reward: &'static str,
    pub avg_win: &'static str,
    pub avg_loss: &'static str,
    pub best_trade: &'static str,
    pub worst_trade: &'static str,
    pub max_drawdown: &'static str,
    pub sharpe: &'static str,
    pub tip_profit_factor: &'static str,
    pub tip_expectancy: &'static str,
    pub tip_risk_reward: &'static str,
    pub tip_max_drawdown: &'static str,
    pub tip_sharpe: &'static str,
}

const AGENDA_EN: AgendaStrings = AgendaStrings {
    months: [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ],
    weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    prev_month: "Previous month",
    next_month: "Next month",
    today: "Today",
    load_failed: "Could not load history, retrying shortly",
    net_pnl: "MONTHLY NET PnL",
    total_win: "GROSS PROFIT",
    total_loss: "GROSS LOSS",
    trading_days: "trading days",
    trades: "trades",
    win_days: "Win days",
    loss_days: "Loss days",
    no_trades: "No trades on this day",
    realized: "Realized",
    floating: "Floating",
    return_label: "Return",
    performance: "PERFORMANCE",
    win_rate: "Win rate",
    wins: "Wins",
    losses: "Losses",
    breakeven: "Breakeven",
    profit_factor: "Profit factor",
    expectancy: "Expectancy",
    risk_reward: "Risk / reward",
    avg_win: "Average win",
    avg_loss: "Average loss",
    best_trade: "Best trade",
    worst_trade: "Worst trade",
    max_drawdown: "Max drawdown",
    sharpe: "Sharpe ratio",
    tip_profit_factor: "Gross profit / gross loss",
    tip_expectancy: "Net PnL (with commission and swap) per closed trade",
    tip_risk_reward: "Average win / average loss",
    tip_max_drawdown: "Largest fall from a peak of this month's realized PnL",
    tip_sharpe: "Daily PnL over trading days, annualized (√252), risk-free 0",
};

const AGENDA_TR: AgendaStrings = AgendaStrings {
    months: [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül",
        "Ekim", "Kasım", "Aralık",
    ],
    weekdays: ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"],
    prev_month: "Önceki ay",
    next_month: "Sonraki ay",
    today: "Bugün",
    load_failed: "Geçmiş yüklenemedi, birazdan tekrar denenecek",
    net_pnl: "AYLIK NET K/Z",
    total_win: "BRÜT KÂR",
    total_loss: "BRÜT ZARAR",
    trading_days: "işlem günü",
    trades: "işlem",
    win_days: "Kârlı gün",
    loss_days: "Zararlı gün",
    no_trades: "Bu günde işlem yok",
    realized: "Gerçekleşen",
    floating: "Açık K/Z",
    return_label: "Getiri",
    performance: "PERFORMANS",
    win_rate: "Kazanma oranı",
    wins: "Kazanan",
    losses: "Kaybeden",
    breakeven: "Başabaş",
    profit_factor: "Kâr faktörü",
    expectancy: "Beklenti",
    risk_reward: "Risk / ödül",
    avg_win: "Ort. kazanç",
    avg_loss: "Ort. kayıp",
    best_trade: "En iyi işlem",
    worst_trade: "En kötü işlem",
    max_drawdown: "Maks. düşüş",
    sharpe: "Sharpe oranı",
    tip_profit_factor: "Brüt kâr / brüt zarar",
    tip_expectancy: "Kapanan işlem başına net K/Z (komisyon ve swap dahil)",
    tip_risk_reward: "Ortalama kazanç / ortalama kayıp",
    tip_max_drawdown: "Bu ayın gerçekleşen K/Z zirvesinden en büyük geri çekilme",
    tip_sharpe: "İşlem günlerinin günlük K/Z'si, yıllıklandırılmış (√252), risksiz faiz 0",
};

/// Economic calendar drawer (src/app/news.rs).
#[derive(Debug, Clone, Copy)]
pub struct NewsStrings {
    pub refresh: &'static str,
    pub loading: &'static str,
    pub updated: &'static str,
    pub failed: &'static str,
    pub high: &'static str,
    pub medium: &'static str,
    pub low: &'static str,
    pub symbol_only: &'static str,
    pub show_past: &'static str,
    pub search: &'static str,
    pub show_on_chart: &'static str,
    pub sound_alert: &'static str,
    pub no_events: &'static str,
    /// `{}` is the remaining time.
    pub countdown: &'static str,
    pub actual: &'static str,
    pub forecast: &'static str,
    pub previous: &'static str,
}

const NEWS_EN: NewsStrings = NewsStrings {
    refresh: "Refresh",
    loading: "Loading news...",
    updated: "Updated",
    failed: "Could not load news",
    high: "High",
    medium: "Medium",
    low: "Low",
    symbol_only: "Chart symbol only",
    show_past: "Show past news",
    search: "Currency or event...",
    show_on_chart: "Show news on the chart",
    sound_alert: "Sound 5m before high impact",
    no_events: "No matching events",
    countdown: "in {}",
    actual: "Act",
    forecast: "Fcst",
    previous: "Prev",
};

const NEWS_TR: NewsStrings = NewsStrings {
    refresh: "Yenile",
    loading: "Haberler yükleniyor...",
    updated: "Güncellendi",
    failed: "Haberler yüklenemedi",
    high: "Yüksek",
    medium: "Orta",
    low: "Düşük",
    symbol_only: "Yalnız grafik sembolü",
    show_past: "Geçmiş haberleri göster",
    search: "Para birimi veya haber...",
    show_on_chart: "Haberleri grafikte göster",
    sound_alert: "Yüksek etkiden 5 dk önce sesli uyarı",
    no_events: "Eşleşen haber yok",
    countdown: "{} sonra",
    actual: "Açık.",
    forecast: "Bekl.",
    previous: "Önc.",
};

/// Digit-triggered timeframe switcher (src/app/timeframe_search.rs). Units are (one, many).
#[derive(Debug, Clone, Copy)]
pub struct TimeframeSearchStrings {
    pub title: &'static str,
    pub unsupported: &'static str,
    pub minute: (&'static str, &'static str),
    pub hour: (&'static str, &'static str),
    pub day: (&'static str, &'static str),
    pub week: (&'static str, &'static str),
    pub month: (&'static str, &'static str),
}

/// Type-to-search symbol popup (src/app/symbol_search.rs).
#[derive(Debug, Clone, Copy)]
pub struct SymbolSearchStrings {
    pub title: &'static str,
    pub hint: &'static str,
    pub no_matches: &'static str,
    pub current: &'static str,
    pub navigate: &'static str,
    pub switch: &'static str,
    pub close: &'static str,
}

/// Short category tags used as the `source` argument of `push_log` across the app
/// (e.g. "Guardian"). More of a label than a sentence, but still something the user
/// reads in the Toolbox log, so these are translated too for consistency. Feature/
/// product-style proper nouns (Guardian, Copy Trader, MT5 IPC) are kept as-is; only
/// generic category words get translated.
#[derive(Debug, Clone, Copy)]
pub struct LogTagStrings {
    pub guardian: &'static str,
    #[allow(dead_code)]
    pub bridge: &'static str,
    pub mt5_ipc: &'static str,
    pub system: &'static str,
    pub tools: &'static str,
    pub alert: &'static str,
    pub trade: &'static str,
    pub worker: &'static str,
}

const TAGS_EN: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Bridge",
    mt5_ipc: "MT5 IPC",
    system: "System",
    tools: "Tools",
    alert: "Alert",
    trade: "Trade",
    worker: "Worker",
};
const TAGS_TR: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Bağlantı",
    mt5_ipc: "MT5 IPC",
    system: "Sistem",
    tools: "Araçlar",
    alert: "Alarm",
    trade: "İşlem",
    worker: "Arka Plan",
};

// ---------------------------------------------------------------------------
// Menu bar (src/menubar.rs) + custom titlebar (src/app/menu_commands.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct MenuStrings {
    // File
    pub file: &'static str,
    pub file_new_chart: &'static str,
    pub file_more_symbols: &'static str,
    pub file_open_deleted: &'static str,
    pub file_no_closed_charts: &'static str,
    pub file_profiles: &'static str,
    pub file_default: &'static str,
    pub file_save_as: &'static str,
    pub file_remove: &'static str,
    pub file_close: &'static str,
    pub file_save: &'static str,
    pub file_save_as_picture: &'static str,
    pub file_open_data_folder: &'static str,
    pub file_print_setup: &'static str,
    pub file_print_preview: &'static str,
    pub file_print: &'static str,
    pub file_switch_primary_account: &'static str,
    pub file_auto_mt5_terminal: &'static str,
    pub file_login_to_trade_account: &'static str,
    pub file_exit: &'static str,

    // View
    pub view: &'static str,
    pub view_theme: &'static str,
    pub view_dark_theme: &'static str,
    pub view_light_theme: &'static str,
    pub view_languages: &'static str,
    pub view_toolbars: &'static str,
    pub view_standard_timeframes: &'static str,
    pub view_line_studies: &'static str,
    pub view_status_bar: &'static str,
    pub view_charts_bar: &'static str,
    pub view_symbols: &'static str,
    pub view_depth_of_market: &'static str,
    pub view_market_watch: &'static str,
    pub view_multi_account_pipes: &'static str,
    pub view_data_window: &'static str,
    pub view_navigator: &'static str,
    pub view_toolbox: &'static str,
    pub view_strategy_tester: &'static str,
    pub view_full_screen: &'static str,

    // Insert
    pub insert: &'static str,
    pub insert_indicators: &'static str,
    pub insert_trend: &'static str,
    pub insert_ma_ema20: &'static str,
    pub insert_ma_ema50: &'static str,
    pub insert_bollinger_bands: &'static str,
    pub insert_ichimoku: &'static str,
    pub insert_parabolic_sar: &'static str,
    pub insert_oscillators: &'static str,
    pub insert_rsi: &'static str,
    pub insert_macd: &'static str,
    pub insert_stochastic: &'static str,
    pub insert_cci: &'static str,
    pub insert_volumes: &'static str,
    pub insert_volumes_histogram: &'static str,
    pub insert_accum_dist: &'static str,
    pub insert_money_flow_index: &'static str,
    pub insert_bill_williams: &'static str,
    pub insert_alligator: &'static str,
    pub insert_awesome_oscillator: &'static str,
    pub insert_fractals: &'static str,
    pub insert_custom: &'static str,
    pub insert_no_custom_indicators: &'static str,
    pub insert_objects: &'static str,
    pub insert_lines: &'static str,
    pub insert_vertical_line: &'static str,
    pub insert_horizontal_line: &'static str,
    pub insert_trendline: &'static str,
    pub insert_ray: &'static str,
    pub insert_channels: &'static str,
    pub insert_equidistant_channel: &'static str,
    pub insert_linear_regression_channel: &'static str,
    pub insert_gann: &'static str,
    pub insert_gann_line: &'static str,
    pub insert_gann_fan: &'static str,
    pub insert_gann_grid: &'static str,
    pub insert_fibonacci: &'static str,
    pub insert_fib_retracement: &'static str,
    pub insert_fib_expansion: &'static str,
    pub insert_shapes: &'static str,
    pub insert_rectangle: &'static str,
    pub insert_triangle: &'static str,
    pub insert_ellipse: &'static str,
    pub insert_arrows: &'static str,
    pub insert_arrow_up: &'static str,
    pub insert_arrow_down: &'static str,
    pub insert_check_sign: &'static str,
    pub insert_experts: &'static str,
    pub insert_run_inside_mt5: &'static str,
    pub insert_scripts: &'static str,

    // Charts
    pub charts: &'static str,
    pub charts_indicator_list: &'static str,
    pub charts_ema20: &'static str,
    pub charts_ema50: &'static str,
    pub charts_volumes: &'static str,
    pub charts_object_list: &'static str,
    pub charts_delete_all_objects: &'static str,
    pub charts_bar_chart: &'static str,
    pub charts_candlesticks: &'static str,
    pub charts_line_chart: &'static str,
    pub charts_renko_chart: &'static str,
    pub charts_timeframes: &'static str,
    pub charts_m45_synthetic: &'static str,
    pub charts_templates: &'static str,
    pub charts_save_template: &'static str,
    pub charts_load_template: &'static str,
    pub charts_remove_template: &'static str,
    pub charts_grid: &'static str,
    pub charts_auto_scroll: &'static str,
    pub charts_chart_shift: &'static str,
    pub charts_trade_levels: &'static str,
    pub charts_zoom_in: &'static str,
    pub charts_zoom_out: &'static str,
    pub charts_reset_view: &'static str,
    pub charts_step_by_step: &'static str,
    pub charts_refresh: &'static str,
    pub charts_properties: &'static str,

    // Tools
    pub tools: &'static str,
    pub tools_new_order: &'static str,
    pub tools_global_variables: &'static str,
    pub tools_metaquotes_editor: &'static str,
    pub tools_task_manager: &'static str,
    pub tools_settings: &'static str,

    // Window
    pub window: &'static str,
    pub window_chart_layout: &'static str,
    pub window_show_all_panels: &'static str,
    pub window_focus_chart_only: &'static str,

    // Help
    pub help: &'static str,
    pub help_topics: &'static str,
    pub help_video_guides: &'static str,
    pub help_mql5_docs: &'static str,
    pub help_mql5_community: &'static str,
    pub help_check_updates: &'static str,
    pub help_about: &'static str,

    // Custom titlebar window controls (src/app/menu_commands.rs)
    pub titlebar_close: &'static str,
    pub titlebar_restore: &'static str,
    pub titlebar_maximize: &'static str,
    pub titlebar_minimize: &'static str,
}

const MENU_EN: MenuStrings = MenuStrings {
    file: "File",
    file_new_chart: "New Chart",
    file_more_symbols: "More Symbols",
    file_open_deleted: "Open Deleted",
    file_no_closed_charts: "No closed charts",
    file_profiles: "Profiles",
    file_default: "Default",
    file_save_as: "Save As...",
    file_remove: "Remove",
    file_close: "Close",
    file_save: "Save",
    file_save_as_picture: "Save As Picture...",
    file_open_data_folder: "Open Data Folder",
    file_print_setup: "Print Setup...",
    file_print_preview: "Print Preview",
    file_print: "Print...",
    file_switch_primary_account: "Switch Primary Account",
    file_auto_mt5_terminal: "Auto MT5 Terminal",
    file_login_to_trade_account: "Login to Trade Account...",
    file_exit: "Exit",

    view: "View",
    view_theme: "Theme",
    view_dark_theme: "Dark Theme",
    view_light_theme: "Light Theme",
    view_languages: "Languages",
    view_toolbars: "Toolbars",
    view_standard_timeframes: "Standard / Timeframes",
    view_line_studies: "Line Studies (Drawing Tools)",
    view_status_bar: "Status Bar",
    view_charts_bar: "Charts Bar",
    view_symbols: "Symbols",
    view_depth_of_market: "Depth of Market",
    view_market_watch: "Market Watch",
    view_multi_account_pipes: "Multi-Account Pipes",
    view_data_window: "Data Window",
    view_navigator: "Navigator",
    view_toolbox: "Toolbox",
    view_strategy_tester: "Strategy Tester",
    view_full_screen: "Full Screen",

    insert: "Insert",
    insert_indicators: "Indicators",
    insert_trend: "Trend",
    insert_ma_ema20: "Moving Average (EMA 20)",
    insert_ma_ema50: "Moving Average (EMA 50)",
    insert_bollinger_bands: "Bollinger Bands",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "Parabolic SAR",
    insert_oscillators: "Oscillators",
    insert_rsi: "Relative Strength Index (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Stochastic Oscillator",
    insert_cci: "Commodity Channel Index (CCI)",
    insert_volumes: "Volumes",
    insert_volumes_histogram: "Volumes (Histogram)",
    insert_accum_dist: "Accumulation/Distribution",
    insert_money_flow_index: "Money Flow Index",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Fractals",
    insert_custom: "Custom",
    insert_no_custom_indicators: "No custom indicators loaded",
    insert_objects: "Objects",
    insert_lines: "Lines",
    insert_vertical_line: "Vertical Line",
    insert_horizontal_line: "Horizontal Line",
    insert_trendline: "Trendline",
    insert_ray: "Ray",
    insert_channels: "Channels",
    insert_equidistant_channel: "Equidistant Channel",
    insert_linear_regression_channel: "Linear Regression Channel",
    insert_gann: "Gann",
    insert_gann_line: "Gann Line",
    insert_gann_fan: "Gann Fan",
    insert_gann_grid: "Gann Grid",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Fibonacci Retracement",
    insert_fib_expansion: "Fibonacci Expansion",
    insert_shapes: "Shapes",
    insert_rectangle: "Rectangle",
    insert_triangle: "Triangle",
    insert_ellipse: "Ellipse",
    insert_arrows: "Arrows",
    insert_arrow_up: "Arrow Up",
    insert_arrow_down: "Arrow Down",
    insert_check_sign: "Check Sign",
    insert_experts: "Experts",
    insert_run_inside_mt5: "Run inside MT5 terminal",
    insert_scripts: "Scripts",

    charts: "Charts",
    charts_indicator_list: "Indicator List",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Volumes",
    charts_object_list: "Object List",
    charts_delete_all_objects: "Delete All Objects",
    charts_bar_chart: "Bar Chart",
    charts_candlesticks: "Candlesticks",
    charts_line_chart: "Line Chart",
    charts_renko_chart: "Renko",
    charts_timeframes: "Timeframes",
    charts_m45_synthetic: "45m (Synthetic)",
    charts_templates: "Templates",
    charts_save_template: "Save Template...",
    charts_load_template: "Load Template...",
    charts_remove_template: "Remove Template",
    charts_grid: "Grid",
    charts_auto_scroll: "Auto Scroll",
    charts_chart_shift: "Chart Shift",
    charts_trade_levels: "Trade Levels (Entry / SL / TP)",
    charts_zoom_in: "Zoom In",
    charts_zoom_out: "Zoom Out",
    charts_reset_view: "Reset Scale / View",
    charts_step_by_step: "Step by Step",
    charts_refresh: "Refresh",
    charts_properties: "Properties...",

    tools: "Tools",
    tools_new_order: "New Order",
    tools_global_variables: "Global Variables",
    tools_metaquotes_editor: "MetaQuotes Language Editor",
    tools_task_manager: "Task Manager",
    tools_settings: "Settings...",

    window: "Window",
    window_chart_layout: "Chart Layout (1-8)",
    window_show_all_panels: "Show All Panels",
    window_focus_chart_only: "Chart Focus Mode (Hide Sidebars)",

    help: "Help",
    help_topics: "Help Topics",
    help_video_guides: "Video Guides",
    help_mql5_docs: "MQL5 Documentation",
    help_mql5_community: "MQL5 Community",
    help_check_updates: "Check for Updates",
    help_about: "About...",

    titlebar_close: "Close",
    titlebar_restore: "Restore",
    titlebar_maximize: "Maximize",
    titlebar_minimize: "Minimize",
};

const MENU_TR: MenuStrings = MenuStrings {
    file: "Dosya",
    file_new_chart: "Yeni Grafik",
    file_more_symbols: "Daha Fazla Sembol",
    file_open_deleted: "Silinenleri Aç",
    file_no_closed_charts: "Kapatılmış grafik yok",
    file_profiles: "Profiller",
    file_default: "Varsayılan",
    file_save_as: "Farklı Kaydet...",
    file_remove: "Kaldır",
    file_close: "Kapat",
    file_save: "Kaydet",
    file_save_as_picture: "Resim Olarak Kaydet...",
    file_open_data_folder: "Veri Klasörünü Aç",
    file_print_setup: "Yazdırma Ayarları...",
    file_print_preview: "Baskı Önizleme",
    file_print: "Yazdır...",
    file_switch_primary_account: "Birincil Hesabı Değiştir",
    file_auto_mt5_terminal: "Otomatik MT5 Terminali",
    file_login_to_trade_account: "Ticaret Hesabına Giriş Yap...",
    file_exit: "Çıkış",

    view: "Görünüm",
    view_theme: "Tema",
    view_dark_theme: "Karanlık Tema",
    view_light_theme: "Aydınlık Tema",
    view_languages: "Diller",
    view_toolbars: "Araç Çubukları",
    view_standard_timeframes: "Standart / Zaman Dilimleri",
    view_line_studies: "Çizgi Çalışmaları (Çizim Araçları)",
    view_status_bar: "Durum Çubuğu",
    view_charts_bar: "Grafik Çubuğu",
    view_symbols: "Semboller",
    view_depth_of_market: "Piyasa Derinliği",
    view_market_watch: "Piyasa Gözlemi",
    view_multi_account_pipes: "Çok Hesaplı Bağlantılar",
    view_data_window: "Veri Penceresi",
    view_navigator: "Gezgin",
    view_toolbox: "Araç Kutusu",
    view_strategy_tester: "Strateji Sınayıcı",
    view_full_screen: "Tam Ekran",

    insert: "Ekle",
    insert_indicators: "Göstergeler",
    insert_trend: "Trend",
    insert_ma_ema20: "Hareketli Ortalama (EMA 20)",
    insert_ma_ema50: "Hareketli Ortalama (EMA 50)",
    insert_bollinger_bands: "Bollinger Bantları",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "Parabolik SAR",
    insert_oscillators: "Osilatörler",
    insert_rsi: "Göreceli Güç Endeksi (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Stokastik Osilatör",
    insert_cci: "Emtia Kanal Endeksi (CCI)",
    insert_volumes: "Hacimler",
    insert_volumes_histogram: "Hacimler (Histogram)",
    insert_accum_dist: "Birikim/Dağılım",
    insert_money_flow_index: "Para Akış Endeksi",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Osilatör",
    insert_fractals: "Fraktallar",
    insert_custom: "Özel",
    insert_no_custom_indicators: "Yüklü özel gösterge yok",
    insert_objects: "Nesneler",
    insert_lines: "Çizgiler",
    insert_vertical_line: "Dikey Çizgi",
    insert_horizontal_line: "Yatay Çizgi",
    insert_trendline: "Trend Çizgisi",
    insert_ray: "Işın",
    insert_channels: "Kanallar",
    insert_equidistant_channel: "Eşit Uzaklıklı Kanal",
    insert_linear_regression_channel: "Doğrusal Regresyon Kanalı",
    insert_gann: "Gann",
    insert_gann_line: "Gann Çizgisi",
    insert_gann_fan: "Gann Yelpazesi",
    insert_gann_grid: "Gann Izgarası",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Fibonacci Geri Çekilmesi",
    insert_fib_expansion: "Fibonacci Genişlemesi",
    insert_shapes: "Şekiller",
    insert_rectangle: "Dikdörtgen",
    insert_triangle: "Üçgen",
    insert_ellipse: "Elips",
    insert_arrows: "Oklar",
    insert_arrow_up: "Yukarı Ok",
    insert_arrow_down: "Aşağı Ok",
    insert_check_sign: "Onay İşareti",
    insert_experts: "Uzman Danışmanlar",
    insert_run_inside_mt5: "MT5 terminali içinde çalışır",
    insert_scripts: "Komut Dosyaları",

    charts: "Grafikler",
    charts_indicator_list: "Gösterge Listesi",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Hacimler",
    charts_object_list: "Nesne Listesi",
    charts_delete_all_objects: "Tüm Nesneleri Sil",
    charts_bar_chart: "Çubuk Grafik",
    charts_candlesticks: "Mum Grafiği",
    charts_line_chart: "Çizgi Grafik",
    charts_renko_chart: "Renko",
    charts_timeframes: "Zaman Dilimleri",
    charts_m45_synthetic: "45m (Sentetik)",
    charts_templates: "Şablonlar",
    charts_save_template: "Şablonu Kaydet...",
    charts_load_template: "Şablonu Yükle...",
    charts_remove_template: "Şablonu Kaldır",
    charts_grid: "Izgara",
    charts_auto_scroll: "Otomatik Kaydırma",
    charts_chart_shift: "Grafik Kayması",
    charts_trade_levels: "İşlem Seviyeleri (Giriş / SL / TP)",
    charts_zoom_in: "Yakınlaştır",
    charts_zoom_out: "Uzaklaştır",
    charts_reset_view: "Ölçeği / Görünümü Sıfırla",
    charts_step_by_step: "Adım Adım",
    charts_refresh: "Yenile",
    charts_properties: "Özellikler...",

    tools: "Araçlar",
    tools_new_order: "Yeni Emir",
    tools_global_variables: "Genel Değişkenler",
    tools_metaquotes_editor: "MetaQuotes Dil Düzenleyici",
    tools_task_manager: "Görev Yöneticisi",
    tools_settings: "Ayarlar...",

    window: "Pencere",
    window_chart_layout: "Grafik Düzeni (1-8)",
    window_show_all_panels: "Tüm Panelleri Göster",
    window_focus_chart_only: "Grafik Odak Modu (Kenar Çubuklarını Gizle)",

    help: "Yardım",
    help_topics: "Yardım Konuları",
    help_video_guides: "Video Kılavuzları",
    help_mql5_docs: "MQL5 Belgeleri",
    help_mql5_community: "MQL5 Topluluğu",
    help_check_updates: "Güncellemeleri Kontrol Et",
    help_about: "Hakkında...",

    titlebar_close: "Kapat",
    titlebar_restore: "Geri Yükle",
    titlebar_maximize: "Büyüt",
    titlebar_minimize: "Küçült",
};

// ---------------------------------------------------------------------------
// App shell (src/app/shell.rs): top toolbar, right rail + drawer, status bar
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct ShellStrings {
    pub toolbar_news: &'static str,
    pub toolbar_orders: &'static str,
    pub toolbar_charts_label: &'static str,
    pub toolbar_layout_hover: &'static str,
    pub tf_bar_hover: &'static str,
    pub tf_bar_title: &'static str,
    pub tf_bar_add: &'static str,
    pub tf_bar_add_hint: &'static str,
    pub tf_bar_normal: &'static str,
    pub tf_bar_small: &'static str,

    pub rail_watchlist_hover: &'static str,
    pub rail_drawings_hover: &'static str,
    pub rail_indicators_hover: &'static str,
    pub rail_alarms_hover: &'static str,
    pub rail_accounts_hover: &'static str,
    pub rail_guardian_hover: &'static str,
    pub rail_agenda_hover: &'static str,
    pub drawer_agenda_title: &'static str,
    pub rail_news_hover: &'static str,
    pub drawer_news_title: &'static str,

    pub drawer_watchlist_title: &'static str,
    pub drawer_drawings_title: &'static str,
    pub drawer_indicators_title: &'static str,
    pub drawer_alarms_title: &'static str,
    pub drawer_accounts_title: &'static str,
    pub drawer_guardian_title: &'static str,
    pub drawer_collapse_hover: &'static str,

    pub status_mt5_connected: &'static str,
    pub status_waiting_for_mt5: &'static str,
    pub status_balance_masked: &'static str,
    pub status_pl_masked: &'static str,

    #[allow(dead_code)]
    pub toolbox_btn_close_label: &'static str,
    #[allow(dead_code)]
    pub toolbox_btn_close_hover: &'static str,
    #[allow(dead_code)]
    pub toolbox_btn_open_label: &'static str,
    #[allow(dead_code)]
    pub toolbox_btn_open_hover: &'static str,
}

const SHELL_EN: ShellStrings = ShellStrings {
    toolbar_news: "News",
    toolbar_orders: "Orders",
    toolbar_charts_label: "Charts:",
    toolbar_layout_hover: "Split chart screen into 1-8 independent sections",
    tf_bar_hover: "Right-click to customize timeframes",
    tf_bar_title: "Top-bar timeframes",
    tf_bar_add: "Add",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normal (button row)",
    tf_bar_small: "Small (drop-down)",

    rail_watchlist_hover: "Watchlist (Ctrl+M)",
    rail_drawings_hover: "Drawings",
    rail_indicators_hover: "Indicators",
    rail_alarms_hover: "Alarms / Price Alerts",
    rail_accounts_hover: "Multi-Account MT5 Pipes (Simultaneous Trading)",
    rail_guardian_hover: "Guardian (Account Loss Protection)",
    rail_agenda_hover: "Agenda (Daily PnL Calendar)",
    drawer_agenda_title: "AGENDA",
    rail_news_hover: "News (Economic Calendar)",
    drawer_news_title: "NEWS",

    drawer_watchlist_title: "WATCHLIST",
    drawer_drawings_title: "DRAWINGS",
    drawer_indicators_title: "INDICATORS",
    drawer_alarms_title: "ALARMS",
    drawer_accounts_title: "MULTI-ACCOUNTS",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Collapse panel",

    status_mt5_connected: "MT5 Connected",
    status_waiting_for_mt5: "Waiting for MetaTrader 5 IPC...",
    status_balance_masked: "Balance: ••••   Equity: ••••   Margin: ••••   Free Margin: ••••   Margin Level: ••••",
    status_pl_masked: "PnL: ••••",

    toolbox_btn_close_label: "Toolbox",
    toolbox_btn_close_hover: "Close Toolbox (Ctrl+T)",
    toolbox_btn_open_label: "Toolbox",
    toolbox_btn_open_hover: "Open Toolbox (Ctrl+T)",
};

const SHELL_TR: ShellStrings = ShellStrings {
    toolbar_news: "Haber",
    toolbar_orders: "Emirler",
    toolbar_charts_label: "Grafikler:",
    toolbar_layout_hover: "Grafik ekranını 1-8 bağımsız bölüme ayır",
    tf_bar_hover: "Zaman dilimlerini özelleştirmek için sağ tıklayın",
    tf_bar_title: "Üst çubuk zaman dilimleri",
    tf_bar_add: "Ekle",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normal (düğme sırası)",
    tf_bar_small: "Küçük (açılır liste)",

    rail_watchlist_hover: "İzleme Listesi (Ctrl+M)",
    rail_drawings_hover: "Çizimler",
    rail_indicators_hover: "Göstergeler",
    rail_alarms_hover: "Alarmlar / Fiyat Uyarıları",
    rail_accounts_hover: "Çok Hesaplı MT5 Bağlantıları (Eşzamanlı İşlem)",
    rail_guardian_hover: "Guardian (Hesap Zarar Koruması)",
    rail_agenda_hover: "Ajanda (Günlük K/Z Takvimi)",
    drawer_agenda_title: "AJANDA",
    rail_news_hover: "Haberler (Ekonomik Takvim)",
    drawer_news_title: "HABERLER",

    drawer_watchlist_title: "İZLEME LİSTESİ",
    drawer_drawings_title: "ÇİZİMLER",
    drawer_indicators_title: "GÖSTERGELER",
    drawer_alarms_title: "ALARMLAR",
    drawer_accounts_title: "ÇOKLU HESAP",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Paneli daralt",

    status_mt5_connected: "MT5 Bağlı",
    status_waiting_for_mt5: "MetaTrader 5 IPC bekleniyor...",
    status_balance_masked: "Bakiye: ••••   Varlık: ••••   Teminat: ••••   Serbest Teminat: ••••   Teminat Seviyesi: ••••",
    status_pl_masked: "Kâr/Zarar: ••••",

    toolbox_btn_close_label: "Araç Kutusu",
    toolbox_btn_close_hover: "Araç Kutusunu Kapat (Ctrl+T)",
    toolbox_btn_open_label: "Araç Kutusu",
    toolbox_btn_open_hover: "Araç Kutusunu Aç (Ctrl+T)",
};

/// Account balance/equity/margin/free-margin/margin-level line in the status bar.
pub fn status_balance_line(
    lang: Language,
    balance: f64,
    currency: &str,
    equity: f64,
    margin: f64,
    free_margin: f64,
    margin_level: &str,
) -> String {
    match lang {
        Language::English => format!(
            "Balance: {balance:.2} {currency}   Equity: {equity:.2}   Margin: {margin:.2}   Free Margin: {free_margin:.2}   Margin Level: {margin_level}"
        ),
        Language::Turkish => format!(
            "Bakiye: {balance:.2} {currency}   Varlık: {equity:.2}   Teminat: {margin:.2}   Serbest Teminat: {free_margin:.2}   Teminat Seviyesi: {margin_level}"
        ),
        lang => foreign!(lang, status_balance_line, balance, currency, equity, margin, free_margin, margin_level),
    }
}

/// Account profit/loss line in the status bar.
pub fn status_pl_line(lang: Language, profit: f64) -> String {
    let label = match lang {
        Language::English => "PnL",
        Language::Turkish => "K/Z",
        lang => return foreign!(lang, status_pl_line, profit),
    };
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

// ---------------------------------------------------------------------------
// Settings window (src/app/shell.rs::render_settings_window)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct SettingsStrings {
    pub window_title: &'static str,
    pub tab_general: &'static str,
    pub tab_theme: &'static str,
    pub tab_chart: &'static str,
    pub tab_workspace: &'static str,
    pub tab_connection: &'static str,
    pub theme_heading: &'static str,
    pub theme_dark_label: &'static str,
    pub theme_light_label: &'static str,
    pub font_label: &'static str,
    pub font_default: &'static str,
    pub font_size_label: &'static str,
    pub language_heading: &'static str,
    pub timezone_heading: &'static str,
    pub timezone_auto: &'static str,
    pub timezone_select_label: &'static str,
    pub chart_indicators_heading: &'static str,
    pub style_label: &'static str,
    pub style_bars: &'static str,
    pub style_candles: &'static str,
    pub style_line: &'static str,
    pub style_renko: &'static str,
    pub renko_brick_size_label: &'static str,
    pub renko_brick_size_hover: &'static str,
    pub renko_auto_hint: &'static str,
    pub show_grid: &'static str,
    pub show_volume: &'static str,
    pub show_trade_lines: &'static str,
    pub show_bid_ask_lines: &'static str,
    pub hide_mt5_windows: &'static str,
    pub show_chart_ohlc: &'static str,
    pub show_chart_bid_ask: &'static str,
    pub chart_hover_mode: &'static str,
    pub chart_hover_mode_hover: &'static str,
    pub chart_hover_style_hover: &'static str,
    pub hover_style_classic: &'static str,
    pub hover_style_popup: &'static str,
    pub chart_hover_deadzone_label: &'static str,
    pub chart_hover_deadzone_hover: &'static str,
    pub auto_scroll: &'static str,
    pub chart_shift: &'static str,
    pub workspace_panels_heading: &'static str,
    pub chart_tabs_heading: &'static str,
    pub tab_size_label: &'static str,
    pub top_toolbar: &'static str,
    pub left_drawing_toolbar: &'static str,
    pub bottom_status_bar: &'static str,
    pub bottom_toolbox: &'static str,
    pub wide_mode: &'static str,
    pub wide_mode_hover: &'static str,
    pub wide_mode_hide_top: &'static str,
    pub wide_mode_hide_left: &'static str,
    pub wide_mode_hide_right: &'static str,
    #[allow(dead_code)]
    pub bridge_engine_heading: &'static str,
    pub privacy_heading: &'static str,
    pub hide_sensitive_info: &'static str,
    pub hide_sensitive_info_hover: &'static str,
    pub restricted_mode: &'static str,
    pub restricted_mode_hover: &'static str,
    pub restricted_warning: &'static str,
    pub restricted_open_settings: &'static str,
    pub restricted_disclaimer_title: &'static str,
    pub restricted_disclaimer_body: &'static str,
    pub restricted_disclaimer_accept: &'static str,
    pub restricted_disclaimer_decline: &'static str,
    pub algo_trading_title: &'static str,
    pub algo_trading_warning: &'static str,
    pub algo_trading_ok: &'static str,
}

const SETTINGS_EN: SettingsStrings = SettingsStrings {
    window_title: "Settings",
    tab_general: "General",
    tab_theme: "Theme",
    tab_chart: "Chart",
    tab_workspace: "Workspace",
    tab_connection: "Connection",
    theme_heading: "Theme",
    theme_dark_label: "Dark",
    theme_light_label: "Light",
    font_label: "Font:",
    font_default: "egui Default",
    font_size_label: "Font Size:",
    language_heading: "Language",
    timezone_heading: "Timezone",
    timezone_auto: "Auto (PC Timezone)",
    timezone_select_label: "Timezone:",
    chart_indicators_heading: "Chart & Indicators",
    style_label: "Style:",
    style_bars: "Bars",
    style_candles: "Candles",
    style_line: "Line",
    style_renko: "Renko",
    renko_brick_size_label: "Renko Brick Size:",
    renko_brick_size_hover: "Fixed price size per Renko brick. Set to 0 for automatic ATR-based sizing.",
    renko_auto_hint: "(0 = Auto)",
    show_grid: "Show Grid",
    show_volume: "Show Volume",
    show_trade_lines: "Show Order / Position Lines",
    show_bid_ask_lines: "Show Bid / Ask Price Lines",
    hide_mt5_windows: "Hide MT5 Windows from Taskbar",
    show_chart_ohlc: "Show OHLCV in Chart Header",
    show_chart_bid_ask: "Show Bid/Ask/Spread in Chart Header",
    chart_hover_mode: "Chart Hover Mode (Expand on Hover)",
    chart_hover_mode_hover: "In multi-chart layouts, hovering across charts highlights and expands the active chart.",
    chart_hover_style_hover: "Classic: expands hovered chart while neighbors adjust. Popup: floats the hovered chart larger without shrinking other charts.",
    hover_style_classic: "Classic",
    hover_style_popup: "Popup",
    chart_hover_deadzone_label: "Chart-to-Chart Deadzone:",
    chart_hover_deadzone_hover: "Extra pixels the cursor must cross past a chart's border before switching focus to the neighboring chart.",
    auto_scroll: "Auto Scroll",
    chart_shift: "Chart Shift",
    workspace_panels_heading: "Workspace Panels",
    chart_tabs_heading: "Chart tabs",
    tab_size_label: "Size",
    top_toolbar: "Top Toolbar",
    left_drawing_toolbar: "Left Drawing Toolbar",
    bottom_status_bar: "Bottom Status Bar",
    bottom_toolbox: "Bottom Toolbox",
    wide_mode: "Wide Mode",
    wide_mode_hover: "Hides the selected bars below to maximize chart space; hovering near their edge still reveals them as a floating overlay.",
    wide_mode_hide_top: "Top",
    wide_mode_hide_left: "Left",
    wide_mode_hide_right: "Right",
    bridge_engine_heading: "MT5 Bridge Engine",
    privacy_heading: "Privacy",
    hide_sensitive_info: "Hide Sensitive Information",
    hide_sensitive_info_hover: "Hides account balances, equity, margin, account IDs/servers, profits, and order/position lot sizes across menus, toolbox, and charts.",
    restricted_mode: "Restricted Mode (charting only)",
    restricted_mode_hover: "When on, opening, placing, modifying and closing orders/positions (order ticket, Quick Order, Trade Setup, toolbox, chart lines, Copy Trader) is blocked. Turn off to trade.",
    restricted_warning: "You are in Restricted Mode (charting only). Disable Restricted Mode in Settings to place or close orders.",
    restricted_open_settings: "Open Settings",
    restricted_disclaimer_title: "Trading Disclaimer & Risk Notice",
    restricted_disclaimer_body: "By disabling Restricted Mode, you enable live order placement, modification, closing, Quick Order, Trade Setup, chart order lines, Guardian, and Copy Trader execution.\n\nAdvanced Meta UI is provided \"AS IS\" without any warranty. Trading financial instruments carries high risk, and software or connectivity issues may occur. The authors and contributors accept no responsibility or liability for any financial losses, execution errors, or damages resulting from your use of this software.\n\nDo you accept full responsibility and wish to disable Restricted Mode?",
    restricted_disclaimer_accept: "Accept & Disable Restricted Mode",
    restricted_disclaimer_decline: "Cancel (Keep Restricted Mode)",
    algo_trading_title: "Algo Trading Disabled in MT5",
    algo_trading_warning: "MetaTrader 5 rejected the order because Algo Trading (Auto-Trading) is disabled.\n\nOpen your MetaTrader 5 terminal and click \"Algo Trading\" on the top toolbar (or press Ctrl+E) until it turns green, then try again.",
    algo_trading_ok: "OK",
};

const SETTINGS_TR: SettingsStrings = SettingsStrings {
    window_title: "Ayarlar",
    tab_general: "Genel",
    tab_theme: "Tema",
    tab_chart: "Grafik",
    tab_workspace: "Çalışma Alanı",
    tab_connection: "Bağlantı",
    theme_heading: "Tema",
    theme_dark_label: "Koyu",
    theme_light_label: "Açık",
    font_label: "Yazı Tipi:",
    font_default: "egui Varsayılanı",
    font_size_label: "Yazı Boyutu:",
    language_heading: "Dil",
    timezone_heading: "Saat Dilimi",
    timezone_auto: "Otomatik (Bilgisayar Saat Dilimi)",
    timezone_select_label: "Saat Dilimi:",
    chart_indicators_heading: "Grafik ve Göstergeler",
    style_label: "Stil:",
    style_bars: "Çubuklar",
    style_candles: "Mumlar",
    style_line: "Çizgi",
    style_renko: "Renko",
    renko_brick_size_label: "Renko Tuğla Boyutu:",
    renko_brick_size_hover: "Her Renko tuğlası için sabit fiyat boyutu. Otomatik ATR boyutu için 0 yapın.",
    renko_auto_hint: "(0 = Oto)",
    show_grid: "Izgarayı Göster",
    show_volume: "Hacmi Göster",
    show_trade_lines: "Emir / Pozisyon Çizgilerini Göster",
    show_bid_ask_lines: "Alış / Satış Fiyat Çizgilerini Göster",
    hide_mt5_windows: "MT5 Pencerelerini Görev Çubuğundan Gizle",
    show_chart_ohlc: "Grafik Başlığında OHLCV Göster",
    show_chart_bid_ask: "Grafik Başlığında Alış/Satış/Spread Göster",
    chart_hover_mode: "Grafik Üzerine Gelince Büyütme Modu",
    chart_hover_mode_hover: "Çok grafikli düzenlerde, grafikler üzerinde gezinmek etkin grafiği vurgular ve büyütür.",
    chart_hover_style_hover: "Klasik: üzerine gelinen grafiği, diğerleri uyum sağlayarak büyütür. Açılır: üzerine gelinen grafiği diğerlerini küçültmeden daha büyük şekilde yüzdürür.",
    hover_style_classic: "Klasik",
    hover_style_popup: "Açılır",
    chart_hover_deadzone_label: "Grafikler Arası Ölü Bölge:",
    chart_hover_deadzone_hover: "Komşu grafiğe geçmeden önce imlecin mevcut grafik sınırını geçmesi gereken ek piksel mesafesi.",
    auto_scroll: "Otomatik Kaydırma",
    chart_shift: "Grafik Kayması",
    workspace_panels_heading: "Çalışma Alanı Panelleri",
    chart_tabs_heading: "Grafik sekmeleri",
    tab_size_label: "Boyut",
    top_toolbar: "Üst Araç Çubuğu",
    left_drawing_toolbar: "Sol Çizim Araç Çubuğu",
    bottom_status_bar: "Alt Durum Çubuğu",
    bottom_toolbox: "Alt Araç Kutusu",
    wide_mode: "Geniş Mod",
    wide_mode_hover: "Aşağıda seçilen çubukları gizleyerek grafik alanını en üst düzeye çıkarır; kenarlarının üzerine gelindiğinde yine yüzen bir panel olarak açılırlar.",
    wide_mode_hide_top: "Üst",
    wide_mode_hide_left: "Sol",
    wide_mode_hide_right: "Sağ",
    bridge_engine_heading: "MT5 Bağlantı Motoru",
    privacy_heading: "Gizlilik",
    hide_sensitive_info: "Hassas Bilgileri Gizle",
    hide_sensitive_info_hover: "Menüler, araç kutusu ve grafikler genelinde hesap bakiyelerini, varlığı, teminatı, hesap kimliklerini/sunucularını, kârları ve emir/pozisyon lot büyüklüklerini gizler.",
    restricted_mode: "Kısıtlı Mod (yalnızca grafik)",
    restricted_mode_hover: "Açıkken emir/pozisyon açma, verme, değiştirme ve kapatma (emir penceresi, Hızlı Emir, Trade Setup, araç kutusu, grafik çizgileri, Copy Trader) engellenir. İşlem yapmak için kapatın.",
    restricted_warning: "Kısıtlı Moddasınız (yalnızca grafik). Emir vermek veya kapatmak için Ayarlar'dan Kısıtlı Modu devre dışı bırakın.",
    restricted_open_settings: "Ayarları Aç",
    restricted_disclaimer_title: "İşlem Sorumluluk Reddi ve Risk Bildirimi",
    restricted_disclaimer_body: "Kısıtlı Modu devre dışı bırakarak canlı emir verme, değiştirme, kapatma, Hızlı Emir, Trade Setup, grafik emir çizgileri, Guardian ve Copy Trader işlemlerini etkinleştirmiş olursunuz.\n\nAdvanced Meta UI herhangi bir garanti olmaksızın \"OLDUĞU GİBİ\" sunulmaktadır. Finansal piyasalarda işlem yapmak yüksek risk içerir ve yazılım veya bağlantı sorunları yaşanabilir. Yazarlar ve katkıda bulunanlar, bu yazılımın kullanımından doğabilecek hiçbir mali kayıp, işlem hatası veya zarardan sorumlu tutulamaz.\n\nTüm sorumluluğu kabul ediyor ve Kısıtlı Modu kapatmak istiyor musunuz?",
    restricted_disclaimer_accept: "Kabul Et ve Kısıtlı Modu Kapat",
    restricted_disclaimer_decline: "İptal (Kısıtlı Modda Kal)",
    algo_trading_title: "MT5'te Algo Trading Devre Dışı",
    algo_trading_warning: "MetaTrader 5, Algo Trading (Otomatik İşlem) devre dışı olduğu için emri reddetti.\n\nMetaTrader 5 terminalini açıp üst araç çubuğundaki \"Algo Trading\" düğmesine tıklayın (veya Ctrl+E'ye basın) ve yeşile döndükten sonra tekrar deneyin.",
    algo_trading_ok: "Tamam",
};

/// "Active Primary Bridge: {label}" line in Settings.
#[allow(dead_code)]
pub fn settings_active_bridge_line(lang: Language, bridge_label: &str) -> String {
    match lang {
        Language::English => format!("Active Primary Bridge: {bridge_label}"),
        Language::Turkish => format!("Etkin Birincil Bağlantı: {bridge_label}"),
        lang => foreign!(lang, settings_active_bridge_line, bridge_label),
    }
}

// ---------------------------------------------------------------------------
// About modal (src/app/shell.rs::render_about_modal)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct AboutStrings {
    pub window_title: &'static str,
    pub heading_version: &'static str,
    pub subtitle: &'static str,
    pub bullet_ipc: &'static str,
    pub bullet_m45: &'static str,
    pub bullet_sltp_drag: &'static str,
    pub broker_line_masked: &'static str,
}

const ABOUT_EN: AboutStrings = AboutStrings {
    window_title: "About Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Native Rust (eframe/egui) MetaTrader 5 Desktop Workspace",
    bullet_ipc: "• Native Rust Named Pipe IPC to MetaTrader 5 with automatic Python fallback",
    bullet_m45: "• Synthetic 45m timeframe aggregated cleanly from 15m bars",
    bullet_sltp_drag: "• Interactive SL / TP line dragging & entry-to-stop creation",
    broker_line_masked: "Broker: ••••• | Account #•••• | •••••",
};

const ABOUT_TR: AboutStrings = AboutStrings {
    window_title: "Advanced Meta UI Hakkında",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Yerel Rust (eframe/egui) MetaTrader 5 Masaüstü Çalışma Alanı",
    bullet_ipc: "• MetaTrader 5'e otomatik Python yedeklemeli yerel Rust Named Pipe IPC bağlantısı",
    bullet_m45: "• 15m barlarından temiz şekilde birleştirilmiş sentetik 45m zaman dilimi",
    bullet_sltp_drag: "• Etkileşimli SL / TP çizgisi sürükleme ve girişten zarar durdura oluşturma",
    broker_line_masked: "Broker: ••••• | Hesap #•••• | •••••",
};

/// "Broker: {broker} | Account #{account} | {server}" line in About.
pub fn about_broker_line(lang: Language, broker: &str, account: i64, server: &str) -> String {
    match lang {
        Language::English => format!("Broker: {broker} | Account #{account} | {server}"),
        Language::Turkish => format!("Broker: {broker} | Hesap #{account} | {server}"),
        lang => foreign!(lang, about_broker_line, broker, account, server),
    }
}

/// "Terminal: {path}" line in About.
pub fn about_terminal_line(lang: Language, terminal_path: &str) -> String {
    match lang {
        Language::English => format!("Terminal: {terminal_path}"),
        Language::Turkish => format!("Terminal: {terminal_path}"),
        lang => foreign!(lang, about_terminal_line, terminal_path),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WelcomeStrings {
    pub changelog_title_prefix: &'static str,
    pub continue_btn: &'static str,
    pub donation_title: &'static str,
    pub donation_message: &'static str,
    pub donation_network_note: &'static str,
    pub copy_btn: &'static str,
    pub copied_btn: &'static str,
    pub qr_btn: &'static str,
    pub qr_hide_btn: &'static str,
    pub back_btn: &'static str,
    pub close_btn: &'static str,
    pub added_heading: &'static str,
    pub changed_heading: &'static str,
    pub fixed_heading: &'static str,
    pub added_items: &'static [&'static str],
    pub changed_items: &'static [&'static str],
    pub fixed_items: &'static [&'static str],
}

const WELCOME_EN: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "What's New",
    continue_btn: "Continue",
    donation_title: "Support Advanced Meta UI",
    donation_message: "Thank you for using Advanced Meta UI! If you find this software helpful and would like to support its continued development and improvements, USDT donations are greatly appreciated:",
    donation_network_note: "Please make sure to select the matching network before sending.",
    copy_btn: "Copy",
    copied_btn: "Copied!",
    qr_btn: "QR",
    qr_hide_btn: "Hide QR",
    back_btn: "Back",
    close_btn: "Close",
    added_heading: "Added",
    changed_heading: "Changed",
    fixed_heading: "Fixed",
    added_items: &[
        "RSI & MACD Oscillators: RSI and MACD (12, 26, 9) in resizable sub-panes above the time bar, with customizable periods, colors, and line widths.",
        "Multi-Language Support: 8 new languages, automatic Windows UI language detection on first launch, and per-language font filtering and auto-switching.",
        "Renderer Benchmark & Performance Tab: wgpu (DirectX 12 / Vulkan) alongside OpenGL with a one-time benchmark, a new Settings -> Performance tab, and a Dynamic Indicator Calculation toggle.",
        "Update Checker: Startup release-date check against GitHub Releases and a Check for Updates button in the Information drawer.",
        "Timezone & FX Sessions: Auto/manual UTC offset selection in Settings and hourly markers on the FX Sessions timeline above News.",
        "Chart Trade Actions & Partial Close: SL/TP on hover, right/middle-click close/cancel on trade lines, and Partial Close in Toolbox Trades with Multi-Account copy.",
    ],
    changed_items: &[
        "Split Config Files: workspace.json split into workspace.json, drawings.json, accounts.json, and guardian.json.",
        "Alarms, Toolbar & Right Rail: Alarms standardized on Crosses with Active/Passive toggles, Volume moved to Indicators, News toggle on the top bar, Calendar tab removed, Multi Accounts and Guardian placed between Information and Settings.",
        "Windowed Top Bar & Dragging: Timeframes collapse into a drop-down when windowed, the top bar no longer wraps over window controls, and the window can be dragged from anywhere on it.",
        "Restricted Mode Defaults: Multi Accounts and Guardian now default to off when Restricted Mode is disabled.",
    ],
    fixed_items: &[
        "CPU & Rendering Performance: Removed idle drawings.json serialization, capped background repaints, added indicator caching and line decimation, and fixed the closed-market candle refetch loop.",
        "Candle History & Pipe Stability: Per-call timeouts for MT5 pipe I/O, candle caching with 2,000-candle preloading, and no more disconnects on tab switches or unavailable symbols.",
        "Setup Tool, Toolbox & Oscillators: Auto mode on the last candle defaults to a market order; fixed Toolbox tab hover cursor, Multi-Account partial-close sync, and crosshair time badge bounds.",
    ],
};

const WELCOME_TR: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Yenilikler",
    continue_btn: "Devam Et",
    donation_title: "Advanced Meta UI'ı Destekleyin",
    donation_message: "Advanced Meta UI'ı kullandığınız için teşekkür ederiz! Yazılımı faydalı buluyor ve geliştirilmesine destek olmak istiyorsanız, USDT bağışlarınız çok değerlidir:",
    donation_network_note: "Gönderim yapmadan önce lütfen doğru ağı seçtiğinizden emin olun.",
    copy_btn: "Kopyala",
    copied_btn: "Kopyalandı!",
    qr_btn: "QR",
    qr_hide_btn: "QR Gizle",
    back_btn: "Geri",
    close_btn: "Kapat",
    added_heading: "Eklenenler",
    changed_heading: "Değiştirilenler",
    fixed_heading: "Düzeltilenler",
    added_items: &[
        "RSI ve MACD Osilatörleri: Zaman çubuğunun üstünde boyutlandırılabilir alt panellerde RSI ve MACD (12, 26, 9); periyot, renk ve çizgi kalınlığı ayarlanabilir.",
        "Çoklu Dil Desteği: 8 yeni dil, ilk açılışta Windows arayüz dilinin otomatik algılanması ve dile göre yazı tipi filtreleme ile otomatik geçiş.",
        "Grafik Motoru Testi ve Performans Sekmesi: OpenGL'in yanında wgpu (DirectX 12 / Vulkan) ve tek seferlik hız testi, yeni Ayarlar -> Performans sekmesi ve Dinamik Gösterge Hesaplama seçeneği.",
        "Güncelleme Denetleyicisi: Açılışta GitHub Releases üzerinden sürüm tarihi kontrolü ve Bilgi panelinde Güncellemeleri Kontrol Et butonu.",
        "Saat Dilimi ve FX Seansları: Ayarlar'da otomatik/manuel UTC farkı seçimi ve Haberler üzerindeki FX Seansları çizelgesinde saat işaretleri.",
        "Grafikten İşlem ve Kısmi Kapatma: Üzerine gelince SL/TP görünümü, işlem çizgilerinde sağ/orta tıkla kapatma/iptal ve Araç Kutusu İşlemler'de Çok Hesap kopyalamalı Kısmi Kapatma.",
    ],
    changed_items: &[
        "Ayrılmış Yapılandırma Dosyaları: workspace.json; workspace.json, drawings.json, accounts.json ve guardian.json olarak ayrıldı.",
        "Alarmlar, Araç Çubuğu ve Sağ Şerit: Alarmlar Aktif/Pasif düğmeli Crosses'ta standartlaştı, Hacim Göstergeler'e ve Haberler düğmesi üst çubuğa taşındı, Takvim sekmesi kaldırıldı, Çoklu Hesaplar ve Guardian, Bilgi ile Ayarlar arasına alındı.",
        "Pencereli Üst Çubuk ve Sürükleme: Pencere modunda zaman dilimleri açılır listede toplanır, üst çubuk pencere düğmelerinin üstüne taşmaz ve pencere üst çubuğun her yerinden sürüklenebilir.",
        "Kısıtlı Mod Varsayılanları: Kısıtlı Mod kapalıyken Çoklu Hesaplar ve Guardian artık varsayılan olarak kapalı.",
    ],
    fixed_items: &[
        "CPU ve Çizim Performansı: Boştayken drawings.json yazımı kaldırıldı, arka plan yenilemeleri sınırlandı, gösterge önbelleği ve çizgi seyreltme eklendi, kapalı piyasada mum yeniden çekme döngüsü düzeltildi.",
        "Mum Geçmişi ve Bağlantı Kararlılığı: MT5 pipe işlemlerine zaman aşımı, 2.000 mumluk ön yüklemeli önbellek; sekme değiştirirken ve mevcut olmayan sembollerde bağlantı artık kopmuyor.",
        "Setup Aracı, Araç Kutusu ve Osilatörler: Son mumda Otomatik mod artık piyasa emri açar; Araç Kutusu sekme imleci, Çok Hesap kısmi kapatma eşitlemesi ve artı imleç saat etiketinin sınırları düzeltildi.",
    ],
};

// ---------------------------------------------------------------------------
// Order Ticket window (src/app/order_ticket.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct OrderTicketStrings {
    pub volume_lots: &'static str,
    pub limit_stop_price: &'static str,
    pub entry_price_hint: &'static str,
    pub stop_loss: &'static str,
    pub take_profit: &'static str,
    pub optional_hint: &'static str,
    pub primary_account_label: &'static str,
    pub primary_account_hover: &'static str,
    pub lot_label: &'static str,
    pub sync_sltp_close: &'static str,
    pub primary_btn: &'static str,
    pub set_primary_btn: &'static str,
    pub sell_label: &'static str,
    pub buy_label: &'static str,
    pub need_login_hint: &'static str,
}

const ORDER_TICKET_EN: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Volume (Lots)",
    limit_stop_price: "Limit / Stop Price",
    entry_price_hint: "Entry price",
    stop_loss: "Stop Loss",
    take_profit: "Take Profit",
    optional_hint: "Optional",
    primary_account_label: "Primary Account:",
    primary_account_hover: "Primary account executes single orders (when Broadcast is off) and supplies Reference Equity in Proportional Equity mode.",
    lot_label: "Lot:",
    sync_sltp_close: "Sync SL/TP & Close across linked accounts",
    primary_btn: "Primary",
    set_primary_btn: "Set Primary",
    sell_label: "SELL",
    buy_label: "BUY",
    need_login_hint: "Open & log into MetaTrader 5 to send orders.",
};

const ORDER_TICKET_TR: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Hacim (Lot)",
    limit_stop_price: "Limit / Stop Fiyatı",
    entry_price_hint: "Giriş fiyatı",
    stop_loss: "Zarar Durdur",
    take_profit: "Kâr Al",
    optional_hint: "İsteğe bağlı",
    primary_account_label: "Birincil Hesap:",
    primary_account_hover: "Birincil hesap, tekli emirleri (Yayın kapalıyken) yürütür ve Orantılı Varlık modunda Referans Varlığı sağlar.",
    lot_label: "Lot:",
    sync_sltp_close: "Bağlı hesaplar arasında SL/TP ve Kapatmayı eşzamanla",
    primary_btn: "Birincil",
    set_primary_btn: "Birincil Yap",
    sell_label: "SAT",
    buy_label: "AL",
    need_login_hint: "Emir göndermek için MetaTrader 5'i açıp giriş yapın.",
};

/// Order modal title, e.g. "Order — EURUSD".
pub fn order_title(lang: Language, symbol: &str) -> String {
    match lang {
        Language::English => format!("Order — {symbol}"),
        Language::Turkish => format!("Emir — {symbol}"),
        lang => foreign!(lang, order_title, symbol),
    }
}

/// "Send to All Enabled (N/M)" checkbox label.
pub fn send_to_all_enabled_label(lang: Language, enabled_n: usize, connected_n: usize) -> String {
    match lang {
        Language::English => format!("Send to All Enabled ({enabled_n}/{connected_n})"),
        Language::Turkish => format!("Etkin Olan Tümüne Gönder ({enabled_n}/{connected_n})"),
        lang => foreign!(lang, send_to_all_enabled_label, enabled_n, connected_n),
    }
}

/// Masked per-account row label when sensitive info is hidden, e.g. "Acme (#••••, Eq ••••)".
pub fn account_row_masked(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("{label} (#••••, Eq ••••)"),
        Language::Turkish => format!("{label} (#••••, Öz ••••)"),
        lang => foreign!(lang, account_row_masked, label),
    }
}

/// Per-account row label, e.g. "Acme (#12345, Eq 10000 USD)".
pub fn account_row(lang: Language, label: &str, login: i64, equity: f64, currency: &str) -> String {
    match lang {
        Language::English => format!("{label} (#{login}, Eq {equity:.0} {currency})"),
        Language::Turkish => format!("{label} (#{login}, Öz {equity:.0} {currency})"),
        lang => foreign!(lang, account_row, label, login, equity, currency),
    }
}

/// Per-account row label when the terminal isn't connected, e.g. "Acme (Offline)".
pub fn account_row_offline(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("{label} (Offline)"),
        Language::Turkish => format!("{label} (Çevrimdışı)"),
        lang => foreign!(lang, account_row_offline, label),
    }
}

// ---------------------------------------------------------------------------
// Multi-account panel + Copy Trader summary (src/app/accounts.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct AccountsStrings {
    pub auto_mt5_terminal: &'static str,
    pub scan_pipes_btn: &'static str,
    pub new_order_btn: &'static str,
    pub primary_account_heading: &'static str,
    pub primary_account_hint: &'static str,
    pub broadcast_checkbox: &'static str,
    pub sync_sltp_checkbox: &'static str,
    pub auto_copy_checkbox: &'static str,
    pub copy_switch_label: &'static str,
    pub copy_active: &'static str,
    pub copy_inactive: &'static str,
    pub lot_mode_label: &'static str,
    pub bridge_label: &'static str,
    pub no_terminals_hint: &'static str,
    pub offline_badge: &'static str,
    pub set_as_primary_radio: &'static str,
    pub trade_enabled: &'static str,
    pub trade_disabled: &'static str,
    pub tm_heading: &'static str,
    pub tm_src_tag: &'static str,
    pub tm_src_ticket: &'static str,
    pub tm_non_matching: &'static str,
    pub tm_blocked: &'static str,
    pub tm_match_btn: &'static str,
    pub tm_unmatch_btn: &'static str,
    pub tm_pick_primary: &'static str,
    pub tm_pick_target: &'static str,
    pub tm_no_primary: &'static str,
    pub create_account_hint: &'static str,
    pub create_account_btn: &'static str,
    pub lock_account_order: &'static str,
}

const ACCOUNTS_EN: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Auto MT5 Terminal",
    scan_pipes_btn: "Scan Pipes",
    new_order_btn: "New Order (F9)",
    primary_account_heading: "Primary Account",
    primary_account_hint: "Chart feed, single orders & Proportional Equity reference.",
    broadcast_checkbox: "Broadcast New Orders to All Checked",
    sync_sltp_checkbox: "Sync SL/TP & Close across Linked",
    auto_copy_checkbox: "Auto-Copy Trades (Primary -> Enabled)",
    copy_switch_label: "Multi Accounts (main switch)",
    copy_active: "ACTIVE",
    copy_inactive: "INACTIVE",
    lot_mode_label: "Lot Mode:",
    bridge_label: "Bridge:",
    no_terminals_hint: "No MT5 terminals discovered yet.",
    offline_badge: "Offline",
    set_as_primary_radio: "Set as Primary",
    trade_enabled: "Enabled",
    trade_disabled: "Disabled",
    tm_heading: "Trade Match System",
    tm_src_tag: "Tag",
    tm_src_ticket: "Ticket Match",
    tm_non_matching: "Non-matching",
    tm_blocked: "Non-matching ticket — SL/TP sync blocked",
    tm_match_btn: "Match",
    tm_unmatch_btn: "Unmatch",
    tm_pick_primary: "Primary ticket…",
    tm_pick_target: "Account ticket…",
    tm_no_primary: "No primary account positions.",
    create_account_hint: "New account folder (e.g. Account 2)",
    create_account_btn: "Create MT5 Account",
    lock_account_order: "Lock account order",
};

const ACCOUNTS_TR: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Otomatik MT5 Terminali",
    scan_pipes_btn: "Bağlantıları Tara",
    new_order_btn: "Yeni Emir (F9)",
    primary_account_heading: "Birincil Hesap",
    primary_account_hint: "Grafik beslemesi, tekli emirler ve Orantılı Varlık referansı.",
    broadcast_checkbox: "Yeni Emirleri Seçili Tümüne Yayınla",
    sync_sltp_checkbox: "Bağlı Hesaplar Arasında SL/TP ve Kapatmayı Eşzamanla",
    auto_copy_checkbox: "İşlemleri Otomatik Kopyala (Birincil -> Etkin)",
    copy_switch_label: "Çoklu Hesaplar (ana anahtar)",
    copy_active: "AKTİF",
    copy_inactive: "PASİF",
    lot_mode_label: "Lot Modu:",
    bridge_label: "Bağlantı:",
    no_terminals_hint: "Henüz MT5 terminali bulunamadı.",
    offline_badge: "Çevrimdışı",
    set_as_primary_radio: "Birincil Yap",
    trade_enabled: "Etkin",
    trade_disabled: "Devre Dışı",
    tm_heading: "İşlem Eşleştirme Sistemi",
    tm_src_tag: "Etiket",
    tm_src_ticket: "Bilet Eşleşmesi",
    tm_non_matching: "Eşleşmeyen",
    tm_blocked: "Eşleşmeyen bilet — SL/TP eşzamanlama engellendi",
    tm_match_btn: "Eşleştir",
    tm_unmatch_btn: "Eşleşmeyi Kaldır",
    tm_pick_primary: "Birincil bilet…",
    tm_pick_target: "Hesap bileti…",
    tm_no_primary: "Birincil hesapta pozisyon yok.",
    create_account_hint: "Yeni hesap klasörü (örn. Hesap 2)",
    create_account_btn: "MT5 Hesabı Oluştur",
    lock_account_order: "Hesap sıralamasını kilitle",
};

/// "Auto ({label})" entry in the primary-account combo.
pub fn auto_terminal_with_label(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("Auto ({label})"),
        Language::Turkish => format!("Otomatik ({label})"),
        lang => foreign!(lang, auto_terminal_with_label, label),
    }
}

/// "{label} [Active]" entry in the primary-account combo.
pub fn active_terminal_label(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("{label} [Active]"),
        Language::Turkish => format!("{label} [Etkin]"),
        lang => foreign!(lang, active_terminal_label, label),
    }
}

/// Generic placeholder for a terminal's own label when hiding sensitive
/// info -- the real label is derived from the MT5 install folder name
/// (`origin.txt`), which can itself reveal the broker, so masking just the
/// login/equity numbers around it wasn't enough. `idx` is a stable 0-based
/// position among the currently known terminals, shown 1-based.
pub fn generic_terminal_label(lang: Language, idx: usize) -> String {
    match lang {
        Language::English => format!("Terminal {}", idx + 1),
        Language::Turkish => format!("Terminal {}", idx + 1),
        lang => foreign!(lang, generic_terminal_label, idx),
    }
}

/// Picks the label to actually display for a terminal: the real one, or a
/// [`generic_terminal_label`] placeholder while `hidden` (hide sensitive
/// info) is on.
pub fn terminal_display_label(lang: Language, label: &str, idx: usize, hidden: bool) -> String {
    if hidden {
        generic_terminal_label(lang, idx)
    } else {
        label.to_string()
    }
}

/// Masked short terminal label, e.g. "Acme (#••••)".
pub fn terminal_label_masked(lang: Language, label: &str) -> String {
    match lang {
        Language::English | Language::Turkish => format!("{label} (#••••)"),
        lang => foreign!(lang, terminal_label_masked, label),
    }
}

/// Short terminal label with login, e.g. "Acme (#12345)".
pub fn terminal_label_with_login(lang: Language, label: &str, login: i64) -> String {
    match lang {
        Language::English | Language::Turkish => format!("{label} (#{login})"),
        lang => foreign!(lang, terminal_label_with_login, label, login),
    }
}

/// Masked detailed terminal label, e.g. "Acme (#•••• • Eq ••••)".
pub fn terminal_detail_masked(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("{label} (#•••• • Eq ••••)"),
        Language::Turkish => format!("{label} (#•••• • Öz ••••)"),
        lang => foreign!(lang, terminal_detail_masked, label),
    }
}

/// Detailed terminal label with equity, e.g. "Acme (#12345 • Eq 10000 USD)".
pub fn terminal_detail_with_equity(lang: Language, label: &str, login: i64, equity: f64, currency: &str) -> String {
    match lang {
        Language::English => format!("{label} (#{login} • Eq {equity:.0} {currency})"),
        Language::Turkish => format!("{label} (#{login} • Öz {equity:.0} {currency})"),
        lang => foreign!(lang, terminal_detail_with_equity, label, login, equity, currency),
    }
}

/// `push_log` message when the MT5 bridge mode is switched.
#[allow(dead_code)]
pub fn bridge_mode_switched_msg(lang: Language, mode_label: &str) -> String {
    match lang {
        Language::English => format!("Switched MT5 bridge mode -> {mode_label}"),
        Language::Turkish => format!("MT5 bağlantı modu değiştirildi -> {mode_label}"),
        lang => foreign!(lang, bridge_mode_switched_msg, mode_label),
    }
}

/// `push_log` message when the active terminal is switched.
pub fn switching_terminal_msg(lang: Language, target: &str) -> String {
    match lang {
        Language::English => format!("Switching terminal to {target}"),
        Language::Turkish => format!("Terminal değiştiriliyor: {target}"),
        lang => foreign!(lang, switching_terminal_msg, target),
    }
}

/// Localized "Auto" fallback used in [`switching_terminal_msg`] when no explicit path is set.
pub fn auto_label(lang: Language) -> &'static str {
    match lang {
        Language::English => "Auto",
        Language::Turkish => "Otomatik",
        lang => foreign!(lang, auto_label),
    }
}

/// `push_log` message when opening the MT5 data folder fails.
pub fn open_data_folder_failed_msg(lang: Language, err: &str) -> String {
    match lang {
        Language::English => format!("Failed to open data folder: {err}"),
        Language::Turkish => format!("Veri klasörü açılamadı: {err}"),
        lang => foreign!(lang, open_data_folder_failed_msg, err),
    }
}

/// `push_log` message when the MT5 data folder is opened successfully.
pub fn open_data_folder_opened_msg(lang: Language, path: &str) -> String {
    match lang {
        Language::English => format!("Opened data folder: {path}"),
        Language::Turkish => format!("Veri klasörü açıldı: {path}"),
        lang => foreign!(lang, open_data_folder_opened_msg, path),
    }
}

/// Masked variant of [`open_data_folder_opened_msg`] for hide-sensitive-info
/// mode -- the folder path can itself reveal the broker/install location.
pub fn open_data_folder_opened_msg_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "Opened data folder",
        Language::Turkish => "Veri klasörü açıldı",
        lang => foreign!(lang, open_data_folder_opened_msg_masked),
    }
}

/// `push_log` message when MetaEditor64.exe can't be located.
pub fn metaeditor_not_found_msg(lang: Language) -> &'static str {
    match lang {
        Language::English => "MetaEditor64.exe not found in MT5 installation directory.",
        Language::Turkish => "MetaEditor64.exe, MT5 kurulum dizininde bulunamadı.",
        lang => foreign!(lang, metaeditor_not_found_msg),
    }
}

/// `push_log` message when launching MetaEditor fails.
pub fn launch_metaeditor_failed_msg(lang: Language, err: &str) -> String {
    match lang {
        Language::English => format!("Failed to launch MetaEditor: {err}"),
        Language::Turkish => format!("MetaEditor başlatılamadı: {err}"),
        lang => foreign!(lang, launch_metaeditor_failed_msg, err),
    }
}

/// `push_log` message when MetaEditor launches successfully.
pub fn metaeditor_launched_msg(lang: Language) -> &'static str {
    match lang {
        Language::English => "Launched MetaQuotes Language Editor.",
        Language::Turkish => "MetaQuotes Dil Düzenleyici başlatıldı.",
        lang => foreign!(lang, metaeditor_launched_msg),
    }
}

/// Masked account identity line, e.g. "#•••• • ••••• (1:••)".
pub fn account_identity_masked(lang: Language) -> &'static str {
    match lang {
        Language::English | Language::Turkish => "#•••• • ••••• (1:••)",
        lang => foreign!(lang, account_identity_masked),
    }
}

/// Account identity line, e.g. "#12345 • Acme Broker (1:500)".
pub fn account_identity(lang: Language, login: i64, company: &str, leverage: i64) -> String {
    match lang {
        Language::English | Language::Turkish => format!("#{login} • {company} (1:{leverage})"),
        lang => foreign!(lang, account_identity, login, company, leverage),
    }
}

/// Masked balance/equity line, e.g. "Bal •••• | Eq ••••".
pub fn account_bal_eq_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "Bal •••• | Eq ••••",
        Language::Turkish => "Bak •••• | Öz ••••",
        lang => foreign!(lang, account_bal_eq_masked),
    }
}

/// Balance/equity line, e.g. "Bal 10000.00 | Eq 10200.00 USD".
pub fn account_bal_eq(lang: Language, balance: f64, equity: f64, currency: &str) -> String {
    match lang {
        Language::English => format!("Bal {balance:.2} | Eq {equity:.2} {currency}"),
        Language::Turkish => format!("Bak {balance:.2} | Öz {equity:.2} {currency}"),
        lang => foreign!(lang, account_bal_eq, balance, equity, currency),
    }
}

/// Position/pending/trade-allowed summary line in the multi-account panel.
pub fn account_pos_pending_trade(lang: Language, positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    match lang {
        Language::English => format!("Pos: {positions} | Pending: {pending} | Trade: {trade_allowed_word}"),
        Language::Turkish => format!("Poz: {positions} | Bekleyen: {pending} | İşlem: {trade_allowed_word}"),
        lang => foreign!(lang, account_pos_pending_trade, positions, pending, trade_allowed_word),
    }
}

pub fn trade_match_summary(lang: Language, matched: usize, non: usize) -> String {
    match lang {
        Language::English => format!("Matched: {matched} · Non-matching: {non}"),
        Language::Turkish => format!("Eşleşen: {matched} · Eşleşmeyen: {non}"),
        lang => foreign!(lang, trade_match_summary, matched, non),
    }
}

// ---------------------------------------------------------------------------
// Watchlist panel (src/app/side_panels.rs::render_right_watchlist)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct WatchlistStrings {
    #[allow(dead_code)]
    pub filter_hint: &'static str,
    #[allow(dead_code)]
    pub add_hint: &'static str,
    pub empty_hint: &'static str,
    #[allow(dead_code)]
    pub market_watch_matches: &'static str,
    pub col_symbol: &'static str,
    pub col_bid: &'static str,
    pub col_ask: &'static str,
    pub col_spread: &'static str,
    pub col_change: &'static str,
}

const WATCHLIST_EN: WatchlistStrings = WatchlistStrings {
    filter_hint: "Filter symbols...",
    add_hint: "Add (e.g. US30)",
    empty_hint: "Watchlist empty. Add a symbol above.",
    market_watch_matches: "Market Watch Matches:",
    col_symbol: "Symbol",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Spread",
    col_change: "Chg %",
};

const WATCHLIST_TR: WatchlistStrings = WatchlistStrings {
    filter_hint: "Sembolleri filtrele...",
    add_hint: "Ekle (örn. US30)",
    empty_hint: "İzleme listesi boş. Yukarıdan bir sembol ekleyin.",
    market_watch_matches: "Piyasa Gözlemi Eşleşmeleri:",
    col_symbol: "Sembol",
    col_bid: "Alış",
    col_ask: "Satış",
    col_spread: "Spread",
    col_change: "Değ. %",
};

/// "Remove {sym} from watchlist" hover text.
pub fn remove_from_watchlist_hover(lang: Language, sym: &str) -> String {
    match lang {
        Language::English => format!("Remove {sym} from watchlist"),
        Language::Turkish => format!("{sym}'i izleme listesinden kaldır"),
        lang => foreign!(lang, remove_from_watchlist_hover, sym),
    }
}

/// "Remove {sym}" context-menu item.
pub fn remove_symbol_item(lang: Language, sym: &str) -> String {
    match lang {
        Language::English => format!("Remove {sym}"),
        Language::Turkish => format!("{sym}'i Kaldır"),
        lang => foreign!(lang, remove_symbol_item, sym),
    }
}

/// "{sym}  {bid} / {ask}" watchlist row hover text.
pub fn watchlist_row_hover(lang: Language, sym: &str, bid: &str, ask: &str) -> String {
    match lang {
        Language::English | Language::Turkish => format!("{sym}  {bid} / {ask}"),
        lang => foreign!(lang, watchlist_row_hover, sym, bid, ask),
    }
}

/// "+ {sym}" add-symbol button label.
#[allow(dead_code)]
pub fn add_symbol_btn(lang: Language, sym: &str) -> String {
    match lang {
        Language::English | Language::Turkish => format!("+ {sym}"),
        lang => foreign!(lang, add_symbol_btn, sym),
    }
}

// ---------------------------------------------------------------------------
// Alarms panel (src/app/side_panels.rs::render_right_alarms)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct AlarmsStrings {
    pub price_value_hint: &'static str,
    pub now_btn: &'static str,
    pub now_hover: &'static str,
    pub note_hint: &'static str,
    pub create_alarm_btn: &'static str,
    pub sound_on: &'static str,
    pub sound_muted: &'static str,
    pub sound_toggle_hover: &'static str,
    pub test_sound_btn: &'static str,
    pub test_sound_hover: &'static str,
    pub hide_triggered: &'static str,
    pub show_line: &'static str,
    pub line_style: &'static str,
    pub line_width: &'static str,
    pub line_color: &'static str,
    pub theme_default: &'static str,
    pub no_alarms_hint: &'static str,
    pub delete_alarm_hover: &'static str,
    pub armed_label: &'static str,
    pub paused_label: &'static str,
}

const ALARMS_EN: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Price / Value",
    now_btn: "Now",
    now_hover: "Fill with current quote",
    note_hint: "Note (optional)",
    create_alarm_btn: "+ Create Alarm",
    sound_on: "Sound: On",
    sound_muted: "Sound: Muted",
    sound_toggle_hover: "Toggle alarm notification sound",
    test_sound_btn: "Test Sound",
    test_sound_hover: "Play alarm chime",
    hide_triggered: "Hide alarm from the chart if triggered",
    show_line: "Draw alarm line on the chart",
    line_style: "Line style",
    line_width: "Line width",
    line_color: "Custom color",
    theme_default: "Theme default",
    no_alarms_hint: "No alarms configured.",
    delete_alarm_hover: "Delete alarm",
    armed_label: "Active",
    paused_label: "Passive",
};

const ALARMS_TR: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Fiyat / Değer",
    now_btn: "Şimdi",
    now_hover: "Güncel kotasyonla doldur",
    note_hint: "Not (isteğe bağlı)",
    create_alarm_btn: "+ Alarm Oluştur",
    sound_on: "Ses: Açık",
    sound_muted: "Ses: Kapalı",
    sound_toggle_hover: "Alarm bildirim sesini aç/kapat",
    test_sound_btn: "Sesi Test Et",
    test_sound_hover: "Alarm sesini çal",
    hide_triggered: "Tetiklenen alarmı grafikte gizle",
    show_line: "Grafikte alarm çizgisi çiz",
    line_style: "Çizgi tipi",
    line_width: "Çizgi kalınlığı",
    line_color: "Özel renk",
    theme_default: "Tema varsayılanı",
    no_alarms_hint: "Yapılandırılmış alarm yok.",
    delete_alarm_hover: "Alarmı sil",
    armed_label: "Aktif",
    paused_label: "Pasif",
};

/// "Hits: {n} ({last_triggered})" alarm history line.
pub fn alarm_hits_line(lang: Language, hits: u32, last_triggered: &str) -> String {
    match lang {
        Language::English | Language::Turkish => format!("Hits: {hits} ({last_triggered})"),
        lang => foreign!(lang, alarm_hits_line, hits, last_triggered),
    }
}

// ---------------------------------------------------------------------------
// Guardian panel (src/app/guardian.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct GuardianStrings {
    pub enable_guardian: &'static str,
    pub mode_label: &'static str,
    pub mode_warning: &'static str,
    pub mode_warning_hover: &'static str,
    pub mode_block: &'static str,
    pub mode_block_hover: &'static str,
    pub disabled_hint: &'static str,
    pub all_clear: &'static str,
    pub blocked_heading: &'static str,
    pub warning_heading: &'static str,
    pub daily_loss_heading: &'static str,
    pub enabled_checkbox: &'static str,
    pub percent_label: &'static str,
    pub dollar_label: &'static str,
    pub daily_drawdown_heading: &'static str,
    pub cooldown_heading: &'static str,
    pub minutes_label: &'static str,
    pub require_sl_heading: &'static str,
    pub require_sl_hint: &'static str,
    pub protect_sl_heading: &'static str,
    pub protect_sl_hint: &'static str,
    pub close_reason_breach: &'static str,
    pub close_reason_no_sl: &'static str,
    pub tray_show: &'static str,
    pub tray_exit: &'static str,
    #[allow(dead_code)]
    pub tray_tooltip: &'static str,
    pub minimized_to_tray_log: &'static str,
}

const GUARDIAN_EN: GuardianStrings = GuardianStrings {
    enable_guardian: "Enable Guardian",
    mode_label: "Mode:",
    mode_warning: "Warning",
    mode_warning_hover: "Shows a breach but doesn't stop trading",
    mode_block: "Block",
    mode_block_hover: "Refuses to submit new orders while breached",
    disabled_hint: "Guardian is disabled.",
    all_clear: "All clear",
    blocked_heading: "Blocked:",
    warning_heading: "Warning:",
    daily_loss_heading: "Daily Loss Limit",
    enabled_checkbox: "Enabled",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Daily Floating Drawdown",
    cooldown_heading: "Post-Win Cooldown",
    minutes_label: "Minutes:",
    require_sl_heading: "Require Stop-Loss",
    require_sl_hint: "Block mode only: any open position without an SL is closed ~60s after being noticed, with a warning logged first.",
    protect_sl_heading: "Protect Stop-Loss",
    protect_sl_hint: "Block mode only: if an existing position's SL is loosened or removed, Guardian reverts it back to the last-approved value.",
    close_reason_breach: "a daily loss/drawdown limit was breached",
    close_reason_no_sl: "it had no stop-loss within the grace period",
    tray_show: "Show",
    tray_exit: "Exit",
    tray_tooltip: "Advanced Meta UI (Guardian active)",
    minimized_to_tray_log: "Guardian is active: minimized to tray instead of closing. Use the tray icon's Exit to quit.",
};

const GUARDIAN_TR: GuardianStrings = GuardianStrings {
    enable_guardian: "Guardian'ı Etkinleştir",
    mode_label: "Mod:",
    mode_warning: "Uyarı",
    mode_warning_hover: "Bir ihlali gösterir ama işlemi durdurmaz",
    mode_block: "Engelle",
    mode_block_hover: "İhlal sürerken yeni emir gönderimini reddeder",
    disabled_hint: "Guardian devre dışı.",
    all_clear: "Her şey normal",
    blocked_heading: "Engellendi:",
    warning_heading: "Uyarı:",
    daily_loss_heading: "Günlük Zarar Limiti",
    enabled_checkbox: "Etkin",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Günlük Değişken Düşüş (Drawdown)",
    cooldown_heading: "Kazanç Sonrası Soğuma Süresi",
    minutes_label: "Dakika:",
    require_sl_heading: "Zarar Durdur Zorunlu",
    require_sl_hint: "Sadece Engelle modunda: SL'si olmayan açık pozisyonlar fark edildikten ~60 sn sonra, önce bir uyarı kaydedilerek kapatılır.",
    protect_sl_heading: "Zarar Durdur Koruması",
    protect_sl_hint: "Sadece Engelle modunda: mevcut bir pozisyonun SL'si gevşetilir veya kaldırılırsa, Guardian onu son onaylanan değere geri döndürür.",
    close_reason_breach: "bir günlük zarar/düşüş limiti ihlal edildi",
    close_reason_no_sl: "koruma süresi içinde zarar durdur (SL) ayarlanmadı",
    tray_show: "Göster",
    tray_exit: "Çıkış",
    tray_tooltip: "Advanced Meta UI (Guardian etkin)",
    minimized_to_tray_log: "Guardian etkin: pencere kapatılmak yerine sistem tepsisine küçültüldü. Çıkmak için tepsi simgesindeki Çıkış seçeneğini kullanın.",
};

/// `GuardianBreach::DailyLoss` description, e.g. "daily loss limit reached ($150.00 / $100.00 limit)".
pub fn daily_loss_breach_desc(lang: Language, current: f64, limit: f64) -> String {
    match lang {
        Language::English => format!("daily loss limit reached (${current:.2} / ${limit:.2} limit)"),
        Language::Turkish => format!("günlük zarar limitine ulaşıldı (${current:.2} / ${limit:.2} limit)"),
        lang => foreign!(lang, daily_loss_breach_desc, current, limit),
    }
}

/// `GuardianBreach::DailyDrawdown` description.
pub fn daily_drawdown_breach_desc(lang: Language, current: f64, limit: f64) -> String {
    match lang {
        Language::English => format!("daily drawdown limit reached (${current:.2} / ${limit:.2} limit)"),
        Language::Turkish => format!("günlük düşüş (drawdown) limitine ulaşıldı (${current:.2} / ${limit:.2} limit)"),
        lang => foreign!(lang, daily_drawdown_breach_desc, current, limit),
    }
}

/// Masked [`daily_loss_breach_desc`] for the Guardian panel's status readout
/// while hiding sensitive info -- same wording, no dollar figures.
pub fn daily_loss_breach_desc_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "daily loss limit reached",
        Language::Turkish => "günlük zarar limitine ulaşıldı",
        lang => foreign!(lang, daily_loss_breach_desc_masked),
    }
}

/// Masked [`daily_drawdown_breach_desc`] for the same reason.
pub fn daily_drawdown_breach_desc_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "daily drawdown limit reached",
        Language::Turkish => "günlük düşüş (drawdown) limitine ulaşıldı",
        lang => foreign!(lang, daily_drawdown_breach_desc_masked),
    }
}

/// `GuardianBreach::Cooldown` description, e.g. "post-win cooldown active (5m remaining)".
pub fn cooldown_breach_desc(lang: Language, mins: i64) -> String {
    match lang {
        Language::English => format!("post-win cooldown active ({mins}m remaining)"),
        Language::Turkish => format!("kazanç sonrası soğuma süresi aktif (kalan {mins} dk)"),
        lang => foreign!(lang, cooldown_breach_desc, mins),
    }
}

/// `guardian_block_reason()`'s "Guardian: {joined breach descriptions}" message.
pub fn guardian_block_reason_msg(lang: Language, joined_breaches: &str) -> String {
    match lang {
        Language::English => format!("Guardian: {joined_breaches}"),
        Language::Turkish => format!("Guardian: {joined_breaches}"),
        lang => foreign!(lang, guardian_block_reason_msg, joined_breaches),
    }
}

/// `push_log` warning when a position's missing stop-loss grace period starts.
pub fn no_sl_warning_msg(lang: Language, ticket: u64) -> String {
    match lang {
        Language::English => format!(
            "Position #{ticket} has no stop-loss -- it will be closed automatically in ~60s unless one is set."
        ),
        Language::Turkish => format!(
            "Pozisyon #{ticket}'in zarar durdur (SL) seviyesi yok -- biri ayarlanmazsa ~60 sn içinde otomatik olarak kapatılacak."
        ),
        lang => foreign!(lang, no_sl_warning_msg, ticket),
    }
}

/// `push_log` message when Guardian closes a position.
pub fn closing_position_msg(lang: Language, ticket: u64, reason_txt: &str) -> String {
    match lang {
        Language::English => format!("Closing position #{ticket}: {reason_txt}."),
        Language::Turkish => format!("Pozisyon #{ticket} kapatılıyor: {reason_txt}."),
        lang => foreign!(lang, closing_position_msg, ticket, reason_txt),
    }
}

/// `push_log` message when Guardian reverts a tampered-with stop-loss.
pub fn sl_reverted_msg(lang: Language, ticket: u64, sl: f64) -> String {
    match lang {
        Language::English => format!(
            "Position #{ticket}'s stop-loss was loosened or removed -- reverting it to ${sl:.5}."
        ),
        Language::Turkish => format!(
            "Pozisyon #{ticket}'in zarar durdur (SL) seviyesi gevşetildi veya kaldırıldı -- ${sl:.5} değerine geri döndürülüyor."
        ),
        lang => foreign!(lang, sl_reverted_msg, ticket, sl),
    }
}

/// "Realized today: ${current:.2}  (limit -${limit:.2})" line.
pub fn realized_today_line(lang: Language, current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    match lang {
        Language::English => format!("Realized today: {sign}${cur:.2}  (limit -${lim:.2})"),
        Language::Turkish => format!("Bugün gerçekleşen: {sign}${cur:.2}  (limit -${lim:.2})"),
        lang => foreign!(lang, realized_today_line, current, limit),
    }
}

/// "Daily floating drawdown: ${current:.2}  (limit -${limit:.2})" line.
pub fn floating_drawdown_line(lang: Language, current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    match lang {
        Language::English => format!("Daily floating drawdown: {sign}${cur:.2}  (limit -${lim:.2})"),
        Language::Turkish => format!("Günlük değişken düşüş: {sign}${cur:.2}  (limit -${lim:.2})"),
        lang => foreign!(lang, floating_drawdown_line, current, limit),
    }
}

/// Masked [`realized_today_line`] for hide-sensitive-info mode.
pub fn realized_today_line_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "Realized today: ••••  (limit ••••)",
        Language::Turkish => "Bugün gerçekleşen: ••••  (limit ••••)",
        lang => foreign!(lang, realized_today_line_masked),
    }
}

/// Masked [`floating_drawdown_line`] for hide-sensitive-info mode.
pub fn floating_drawdown_line_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "Daily floating drawdown: ••••  (limit ••••)",
        Language::Turkish => "Günlük değişken düşüş: ••••  (limit ••••)",
        lang => foreign!(lang, floating_drawdown_line_masked),
    }
}

/// "Cooldown active, {mins}m {secs}s remaining" line.
pub fn cooldown_active_line(lang: Language, mins: u64, secs: u64) -> String {
    match lang {
        Language::English => format!("Cooldown active, {mins}m {secs}s remaining"),
        Language::Turkish => format!("Soğuma süresi aktif, kalan {mins} dk {secs} sn"),
        lang => foreign!(lang, cooldown_active_line, mins, secs),
    }
}

/// "  #{ticket}: no SL, closing in {remaining}s" countdown line.
pub fn no_sl_countdown_line(lang: Language, ticket: u64, remaining: u64) -> String {
    match lang {
        Language::English => format!("  #{ticket}: no SL, closing in {remaining}s"),
        Language::Turkish => format!("  #{ticket}: SL yok, {remaining} sn içinde kapatılacak"),
        lang => foreign!(lang, no_sl_countdown_line, ticket, remaining),
    }
}

// ---------------------------------------------------------------------------
// Toolbox panel (src/toolbox.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct ToolboxStrings {
    pub tab_trades: &'static str,
    pub tab_exposure: &'static str,
    pub tab_history: &'static str,
    #[allow(dead_code)]
    pub tab_news: &'static str,
    pub tab_mailbox: &'static str,
    #[allow(dead_code)]
    pub tab_calendar: &'static str,
    pub tab_alerts: &'static str,
    pub tab_articles: &'static str,
    pub tab_codebase: &'static str,
    pub tab_experts: &'static str,
    pub tab_journal: &'static str,

    pub expand_panel_hover: &'static str,
    pub minimize_panel_hover: &'static str,
    pub close_panel_hover: &'static str,

    pub btn_save: &'static str,
    pub btn_cancel: &'static str,
    pub btn_edit: &'static str,
    pub btn_close: &'static str,
    pub btn_partial_close: &'static str,
    pub btn_delete: &'static str,
    pub pending_label: &'static str,

    pub col_ticket: &'static str,
    pub col_symbol: &'static str,
    pub col_type: &'static str,
    pub col_lots: &'static str,
    pub col_open_price: &'static str,
    pub col_current: &'static str,
    pub col_sl: &'static str,
    pub col_tp: &'static str,
    pub col_swap: &'static str,
    pub col_profit: &'static str,
    pub col_actions: &'static str,
    pub trades_empty: &'static str,

    pub col_asset: &'static str,
    pub col_net_volume: &'static str,
    pub col_share_pct: &'static str,
    pub exposure_empty: &'static str,

    pub today_label: &'static str,
    pub loading_label: &'static str,
    pub refresh_btn: &'static str,
    pub col_time: &'static str,
    pub col_entry: &'static str,
    pub col_price: &'static str,
    pub col_comm: &'static str,
    pub col_comment: &'static str,
    pub deals_empty: &'static str,
    pub orders_empty: &'static str,
    pub col_setup: &'static str,
    pub col_state: &'static str,

    #[allow(dead_code)]
    pub news_feed_label: &'static str,
    #[allow(dead_code)]
    pub fetching_label: &'static str,
    #[allow(dead_code)]
    pub refresh_news_btn: &'static str,
    #[allow(dead_code)]
    pub col_published: &'static str,
    #[allow(dead_code)]
    pub col_headline: &'static str,
    #[allow(dead_code)]
    pub col_source: &'static str,
    #[allow(dead_code)]
    pub news_empty: &'static str,

    pub mailbox_label: &'static str,
    pub clear_mailbox_btn: &'static str,
    pub inbox_empty: &'static str,

    #[allow(dead_code)]
    pub currency_label: &'static str,
    #[allow(dead_code)]
    pub refresh_calendar_btn: &'static str,
    #[allow(dead_code)]
    pub col_date: &'static str,
    #[allow(dead_code)]
    pub col_currency: &'static str,
    #[allow(dead_code)]
    pub col_impact: &'static str,
    #[allow(dead_code)]
    pub col_event: &'static str,
    #[allow(dead_code)]
    pub col_forecast: &'static str,
    #[allow(dead_code)]
    pub col_previous: &'static str,
    #[allow(dead_code)]
    pub calendar_empty: &'static str,

    pub create_alert_btn: &'static str,
    pub col_condition: &'static str,
    pub col_target: &'static str,
    pub col_hits: &'static str,
    pub col_last_triggered: &'static str,
    pub col_note: &'static str,
    pub col_action: &'static str,
    pub alerts_empty: &'static str,

    pub filter_label: &'static str,
    pub browse_articles_link: &'static str,
    pub col_category: &'static str,
    pub col_title: &'static str,
    pub col_summary: &'static str,
    pub articles_empty: &'static str,

    pub search_mql5_hint: &'static str,
    pub rescan_mql5_btn: &'static str,
    pub codebase_link_label: &'static str,
    pub col_name: &'static str,
    pub col_relative_path: &'static str,
    pub col_size: &'static str,
    pub col_modified: &'static str,
    pub codebase_empty: &'static str,

    pub filter_logs_hint: &'static str,
    pub refresh_logs_btn: &'static str,
    pub col_message: &'static str,
    pub logs_empty: &'static str,
    pub experts_log_title: &'static str,
    pub journal_log_title: &'static str,
}

const TOOLBOX_EN: ToolboxStrings = ToolboxStrings {
    tab_trades: "Trades",
    tab_exposure: "Exposure",
    tab_history: "History",
    tab_news: "News",
    tab_mailbox: "Mailbox",
    tab_calendar: "Calendar",
    tab_alerts: "Alerts",
    tab_articles: "Articles",
    tab_codebase: "Codebase",
    tab_experts: "Experts",
    tab_journal: "Journal",

    expand_panel_hover: "Expand Bottom Panel",
    minimize_panel_hover: "Minimize Bottom Panel",
    close_panel_hover: "Close Bottom Panel (Ctrl+T)",

    btn_save: "Save",
    btn_cancel: "Cancel",
    btn_edit: "Edit",
    btn_close: "Close",
    btn_partial_close: "Partial",
    btn_delete: "Delete",
    pending_label: "Pending",

    col_ticket: "Ticket",
    col_symbol: "Symbol",
    col_type: "Type",
    col_lots: "Lots",
    col_open_price: "Open/Price",
    col_current: "Current",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Profit",
    col_actions: "Actions",
    trades_empty: "No open positions or pending orders",

    col_asset: "Asset",
    col_net_volume: "Net Volume",
    col_share_pct: "Share (%)",
    exposure_empty: "No exposure data yet.",

    today_label: "Today",
    loading_label: "Loading...",
    refresh_btn: "Refresh",
    col_time: "Time",
    col_entry: "Entry",
    col_price: "Price",
    col_comm: "Comm",
    col_comment: "Comment",
    deals_empty: "No closed deals in this period.",
    orders_empty: "No historical orders in this period.",
    col_setup: "Setup",
    col_state: "State",

    news_feed_label: "Market News Feed (Investing.com Forex RSS)",
    fetching_label: "Fetching...",
    refresh_news_btn: "Refresh News",
    col_published: "Published",
    col_headline: "Headline",
    col_source: "Source",
    news_empty: "No news loaded yet.",

    mailbox_label: "Account, Execution & Alert Notifications",
    clear_mailbox_btn: "Clear Mailbox",
    inbox_empty: "Inbox is empty.",

    currency_label: "Currency:",
    refresh_calendar_btn: "Refresh Calendar",
    col_date: "Date",
    col_currency: "Currency",
    col_impact: "Impact",
    col_event: "Event",
    col_forecast: "Forecast",
    col_previous: "Previous",
    calendar_empty: "No calendar events match this filter.",

    create_alert_btn: "+ Create Alert",
    col_condition: "Condition",
    col_target: "Target",
    col_hits: "Hits",
    col_last_triggered: "Last Triggered",
    col_note: "Note",
    col_action: "Action",
    alerts_empty: "No price alerts created.",

    filter_label: "Filter:",
    browse_articles_link: "Browse All MQL5 Articles",
    col_category: "Category",
    col_title: "Title",
    col_summary: "Summary",
    articles_empty: "No articles match filter.",

    search_mql5_hint: "Search local MQL5...",
    rescan_mql5_btn: "Rescan MQL5 Folder",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "Name",
    col_relative_path: "Relative Path",
    col_size: "Size",
    col_modified: "Modified",
    codebase_empty: "No local MQL5 files found.",

    filter_logs_hint: "Filter logs...",
    refresh_logs_btn: "Refresh Logs",
    col_message: "Message",
    logs_empty: "No log entries.",
    experts_log_title: "MT5 MQL5\\Logs (Experts)",
    journal_log_title: "MT5 Journal & Bridge Events",
};

const TOOLBOX_TR: ToolboxStrings = ToolboxStrings {
    tab_trades: "İşlemler",
    tab_exposure: "Maruziyet",
    tab_history: "Geçmiş",
    tab_news: "Haberler",
    tab_mailbox: "Posta Kutusu",
    tab_calendar: "Takvim",
    tab_alerts: "Alarmlar",
    tab_articles: "Makaleler",
    tab_codebase: "Kod Tabanı",
    tab_experts: "Uzmanlar",
    tab_journal: "Günlük",

    expand_panel_hover: "Alt Paneli Büyüt",
    minimize_panel_hover: "Alt Paneli Küçült",
    close_panel_hover: "Alt Paneli Kapat (Ctrl+T)",

    btn_save: "Kaydet",
    btn_cancel: "Vazgeç",
    btn_edit: "Düzenle",
    btn_close: "Kapat",
    btn_partial_close: "Kısmi",
    btn_delete: "Sil",
    pending_label: "Beklemede",

    col_ticket: "Bilet",
    col_symbol: "Sembol",
    col_type: "Tür",
    col_lots: "Lot",
    col_open_price: "Açılış/Fiyat",
    col_current: "Güncel",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Kâr",
    col_actions: "İşlemler",
    trades_empty: "Açık pozisyon veya bekleyen emir yok",

    col_asset: "Varlık",
    col_net_volume: "Net Hacim",
    col_share_pct: "Pay (%)",
    exposure_empty: "Henüz maruziyet verisi yok.",

    today_label: "Bugün",
    loading_label: "Yükleniyor...",
    refresh_btn: "Yenile",
    col_time: "Zaman",
    col_entry: "Giriş",
    col_price: "Fiyat",
    col_comm: "Kom.",
    col_comment: "Yorum",
    deals_empty: "Bu dönemde kapanmış işlem yok.",
    orders_empty: "Bu dönemde geçmiş emir yok.",
    col_setup: "Kurulum",
    col_state: "Durum",

    news_feed_label: "Piyasa Haber Akışı (Investing.com Forex RSS)",
    fetching_label: "Alınıyor...",
    refresh_news_btn: "Haberleri Yenile",
    col_published: "Yayın",
    col_headline: "Başlık",
    col_source: "Kaynak",
    news_empty: "Henüz haber yüklenmedi.",

    mailbox_label: "Hesap, İşlem ve Alarm Bildirimleri",
    clear_mailbox_btn: "Posta Kutusunu Temizle",
    inbox_empty: "Gelen kutusu boş.",

    currency_label: "Para Birimi:",
    refresh_calendar_btn: "Takvimi Yenile",
    col_date: "Tarih",
    col_currency: "Para Birimi",
    col_impact: "Etki",
    col_event: "Olay",
    col_forecast: "Tahmin",
    col_previous: "Önceki",
    calendar_empty: "Bu filtreyle eşleşen takvim olayı yok.",

    create_alert_btn: "+ Alarm Oluştur",
    col_condition: "Koşul",
    col_target: "Hedef",
    col_hits: "Tetiklenme",
    col_last_triggered: "Son Tetiklenme",
    col_note: "Not",
    col_action: "İşlem",
    alerts_empty: "Oluşturulmuş fiyat alarmı yok.",

    filter_label: "Filtre:",
    browse_articles_link: "Tüm MQL5 Makalelerine Göz At",
    col_category: "Kategori",
    col_title: "Başlık",
    col_summary: "Özet",
    articles_empty: "Filtreyle eşleşen makale yok.",

    search_mql5_hint: "Yerel MQL5'te ara...",
    rescan_mql5_btn: "MQL5 Klasörünü Yeniden Tara",
    codebase_link_label: "MQL5 Kod Tabanı",
    col_name: "Ad",
    col_relative_path: "Bağıl Yol",
    col_size: "Boyut",
    col_modified: "Değiştirilme",
    codebase_empty: "Yerel MQL5 dosyası bulunamadı.",

    filter_logs_hint: "Günlükleri filtrele...",
    refresh_logs_btn: "Günlükleri Yenile",
    col_message: "Mesaj",
    logs_empty: "Günlük kaydı yok.",
    experts_log_title: "MT5 MQL5\\Günlükler (Uzmanlar)",
    journal_log_title: "MT5 Günlüğü ve Bağlantı Olayları",
};

/// "Trades (N)" tab label.
pub fn trades_tab_label(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Trades ({count})"),
        Language::Turkish => format!("İşlemler ({count})"),
        lang => foreign!(lang, trades_tab_label, count),
    }
}

/// "Mailbox (N)" tab label.
pub fn mailbox_tab_label(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Mailbox ({count})"),
        Language::Turkish => format!("Posta Kutusu ({count})"),
        lang => foreign!(lang, mailbox_tab_label, count),
    }
}

/// "Alerts (N)" tab label.
pub fn alerts_tab_label(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Alerts ({count})"),
        Language::Turkish => format!("Alarmlar ({count})"),
        lang => foreign!(lang, alerts_tab_label, count),
    }
}

/// "Rate ({currency})" exposure table column header.
pub fn rate_col_header(lang: Language, currency: &str) -> String {
    match lang {
        Language::English => format!("Rate ({currency})"),
        Language::Turkish => format!("Kur ({currency})"),
        lang => foreign!(lang, rate_col_header, currency),
    }
}

/// "Value ({currency})" exposure table column header.
pub fn value_col_header(lang: Language, currency: &str) -> String {
    match lang {
        Language::English => format!("Value ({currency})"),
        Language::Turkish => format!("Değer ({currency})"),
        lang => foreign!(lang, value_col_header, currency),
    }
}

/// "Deals (N)" history sub-tab label.
pub fn deals_tab_label(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Deals ({count})"),
        Language::Turkish => format!("İşlemler ({count})"),
        lang => foreign!(lang, deals_tab_label, count),
    }
}

/// "Orders (N)" history sub-tab label.
pub fn orders_tab_label(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Orders ({count})"),
        Language::Turkish => format!("Emirler ({count})"),
        lang => foreign!(lang, orders_tab_label, count),
    }
}

/// "News error: {err}" line.
#[allow(dead_code)]
pub fn news_error_line(lang: Language, err: &str) -> String {
    match lang {
        Language::English => format!("News error: {err}"),
        Language::Turkish => format!("Haber hatası: {err}"),
        lang => foreign!(lang, news_error_line, err),
    }
}

/// "Calendar error: {err}" line.
#[allow(dead_code)]
pub fn calendar_error_line(lang: Language, err: &str) -> String {
    match lang {
        Language::English => format!("Calendar error: {err}"),
        Language::Turkish => format!("Takvim hatası: {err}"),
        lang => foreign!(lang, calendar_error_line, err),
    }
}

/// "From: {from} • {time}" mailbox message header.
pub fn mail_from_line(lang: Language, from: &str, time: &str) -> String {
    match lang {
        Language::English | Language::Turkish => format!("From: {from} • {time}"),
        lang => foreign!(lang, mail_from_line, from, time),
    }
}

/// Masked Trades-tab account summary line.
#[cfg(test)]
pub fn trades_account_summary_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => {
            "Balance: ••••   Equity: ••••   Margin: ••••   Free Margin: ••••   Margin Level: ••••   Profit: ••••"
        }
        Language::Turkish => {
            "Bakiye: ••••   Varlık: ••••   Teminat: ••••   Serbest Teminat: ••••   Teminat Seviyesi: ••••   Kâr: ••••"
        }
        lang => foreign!(lang, trades_account_summary_masked),
    }
}

/// Trades-tab account summary line.
#[cfg(test)]
pub fn trades_account_summary(
    lang: Language,
    balance: f64,
    currency: &str,
    equity: f64,
    margin: f64,
    free_margin: f64,
    margin_level: &str,
    profit: f64,
) -> String {
    match lang {
        Language::English => format!(
            "Balance: {balance:.2} {currency}   Equity: {equity:.2}   Margin: {margin:.2}   Free Margin: {free_margin:.2}   Margin Level: {margin_level}   Profit: {profit:+.2}"
        ),
        Language::Turkish => format!(
            "Bakiye: {balance:.2} {currency}   Varlık: {equity:.2}   Teminat: {margin:.2}   Serbest Teminat: {free_margin:.2}   Teminat Seviyesi: {margin_level}   Kâr: {profit:+.2}"
        ),
        lang => foreign!(lang, trades_account_summary, balance, currency, equity, margin, free_margin, margin_level, profit),
    }
}

/// Masked History-tab totals line.
pub fn history_totals_masked(lang: Language) -> &'static str {
    match lang {
        Language::English => "Profit: ••••  Comm: ••••  Swap: ••••  Net: ••••",
        Language::Turkish => "Kâr: ••••  Kom: ••••  Swap: ••••  Net: ••••",
        lang => foreign!(lang, history_totals_masked),
    }
}

/// History-tab totals line.
pub fn history_totals(lang: Language, profit: f64, comm: f64, swap: f64) -> String {
    match lang {
        Language::English => format!(
            "Profit: {profit:+.2}  Comm: {comm:.2}  Swap: {swap:.2}  Net: {:+.2}",
            profit + comm + swap
        ),
        Language::Turkish => format!(
            "Kâr: {profit:+.2}  Kom: {comm:.2}  Swap: {swap:.2}  Net: {:+.2}",
            profit + comm + swap
        ),
        lang => foreign!(lang, history_totals, profit, comm, swap),
    }
}

// ---------------------------------------------------------------------------
// Worker/driver event handling (src/app/events.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct EventsStrings {
    pub price_alert_mail_from: &'static str,
    pub trade_execution_mail_subject: &'static str,
}

const EVENTS_EN: EventsStrings = EventsStrings {
    price_alert_mail_from: "Price Alert",
    trade_execution_mail_subject: "Trade Execution",
};
const EVENTS_TR: EventsStrings = EventsStrings {
    price_alert_mail_from: "Fiyat Alarmı",
    trade_execution_mail_subject: "İşlem Gerçekleşmesi",
};

/// "Alert triggered: {symbol} {condition} {value} (Bid {bid}, Ask {ask})".
pub fn alert_triggered_msg(
    lang: Language,
    symbol: &str,
    condition: &str,
    value: f64,
    bid: f64,
    ask: f64,
) -> String {
    match lang {
        Language::English => format!(
            "Alert triggered: {symbol} {condition} {value} (Bid {bid}, Ask {ask})"
        ),
        Language::Turkish => format!(
            "Alarm tetiklendi: {symbol} {condition} {value} (Alış {bid}, Satış {ask})"
        ),
        lang => foreign!(lang, alert_triggered_msg, symbol, condition, value, bid, ask),
    }
}

/// "{symbol} Alert Triggered" mail subject.
pub fn alert_triggered_mail_subject(lang: Language, symbol: &str) -> String {
    match lang {
        Language::English => format!("{symbol} Alert Triggered"),
        Language::Turkish => format!("{symbol} Alarmı Tetiklendi"),
        lang => foreign!(lang, alert_triggered_mail_subject, symbol),
    }
}

/// "Connected Account #{account} ({broker} • {trade_mode}) [{bridge_tag}]".
pub fn connected_account_msg(
    lang: Language,
    account: i64,
    broker: &str,
    trade_mode: &str,
    bridge_tag: &str,
) -> String {
    match lang {
        Language::English => format!(
            "Connected Account #{account} ({broker} • {trade_mode}) [{bridge_tag}]"
        ),
        Language::Turkish => format!(
            "Hesap Bağlandı #{account} ({broker} • {trade_mode}) [{bridge_tag}]"
        ),
        lang => foreign!(lang, connected_account_msg, account, broker, trade_mode, bridge_tag),
    }
}

/// Mail body for a fresh MT5 connection: server/currency/leverage/terminal path.
pub fn connected_account_mail_body(
    lang: Language,
    server: &str,
    currency: &str,
    leverage: i64,
    terminal_path: &str,
) -> String {
    match lang {
        Language::English => format!(
            "Server: {server}\nCurrency: {currency}\nLeverage: 1:{leverage}\nTerminal: {terminal_path}"
        ),
        Language::Turkish => format!(
            "Sunucu: {server}\nPara Birimi: {currency}\nKaldıraç: 1:{leverage}\nTerminal: {terminal_path}"
        ),
        lang => foreign!(lang, connected_account_mail_body, server, currency, leverage, terminal_path),
    }
}

/// "Order #{ticket}: {comment} (retcode={retcode}, price={price})".
pub fn order_result_msg(lang: Language, ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    match lang {
        Language::English => format!(
            "Order #{ticket}: {comment} (retcode={retcode}, price={price})"
        ),
        Language::Turkish => format!(
            "Emir #{ticket}: {comment} (retcode={retcode}, fiyat={price})"
        ),
        lang => foreign!(lang, order_result_msg, ticket, comment, retcode, price),
    }
}

/// "Order Executed #{ticket}" mail subject.
pub fn order_executed_subject(lang: Language, ticket: u64) -> String {
    match lang {
        Language::English => format!("Order Executed #{ticket}"),
        Language::Turkish => format!("Emir Gerçekleşti #{ticket}"),
        lang => foreign!(lang, order_executed_subject, ticket),
    }
}

/// "Order Rejected ({retcode})" mail subject.
pub fn order_rejected_subject(lang: Language, retcode: u32) -> String {
    match lang {
        Language::English => format!("Order Rejected ({retcode})"),
        Language::Turkish => format!("Emir Reddedildi ({retcode})"),
        lang => foreign!(lang, order_rejected_subject, retcode),
    }
}

/// "Multi • {label}" log tag for a per-terminal multi-account broadcast result.
pub fn multi_log_tag(lang: Language, label: &str) -> String {
    match lang {
        Language::English => format!("Multi • {label}"),
        Language::Turkish => format!("Çoklu • {label}"),
        lang => foreign!(lang, multi_log_tag, label),
    }
}

// ---------------------------------------------------------------------------
// ChartLayout display text (src/chart/mod.rs), used by the top toolbar's
// layout combo and the menu bar's Charts > Chart Layout submenu.
// ---------------------------------------------------------------------------

/// `ChartLayout::label()` full display text ("1 Chart", "2 Charts (Side by Side)", ...).
pub fn chart_layout_label(lang: Language, layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match (lang, layout) {
        (Language::English, ChartLayout::Single) => "1 Chart",
        (Language::English, ChartLayout::TwoColumns) => "2 Charts (Side by Side)",
        (Language::English, ChartLayout::TwoRows) => "2 Charts (Stacked)",
        (Language::English, ChartLayout::Three) => "3 Charts (2+1)",
        (Language::English, ChartLayout::FourGrid) => "4 Charts (2x2)",
        (Language::English, ChartLayout::Five) => "5 Charts (3+2)",
        (Language::English, ChartLayout::SixGrid) => "6 Charts (2x3)",
        (Language::English, ChartLayout::Seven) => "7 Charts (4+3)",
        (Language::English, ChartLayout::EightGrid) => "8 Charts (2x4)",
        (Language::Turkish, ChartLayout::Single) => "1 Grafik",
        (Language::Turkish, ChartLayout::TwoColumns) => "2 Grafik (Yan Yana)",
        (Language::Turkish, ChartLayout::TwoRows) => "2 Grafik (Üst Üste)",
        (Language::Turkish, ChartLayout::Three) => "3 Grafik (2+1)",
        (Language::Turkish, ChartLayout::FourGrid) => "4 Grafik (2x2)",
        (Language::Turkish, ChartLayout::Five) => "5 Grafik (3+2)",
        (Language::Turkish, ChartLayout::SixGrid) => "6 Grafik (2x3)",
        (Language::Turkish, ChartLayout::Seven) => "7 Grafik (4+3)",
        (Language::Turkish, ChartLayout::EightGrid) => "8 Grafik (2x4)",
        (lang, layout) => foreign!(lang, chart_layout_label, layout),
    }
}

/// `ChartLayout::short_label()` compact display text ("1", "2 Cols", "2 Rows", ...).
pub fn chart_layout_short_label(lang: Language, layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match (lang, layout) {
        (Language::English, ChartLayout::Single) => "1",
        (Language::English, ChartLayout::TwoColumns) => "2 Cols",
        (Language::English, ChartLayout::TwoRows) => "2 Rows",
        (Language::English, ChartLayout::Three) => "3",
        (Language::English, ChartLayout::FourGrid) => "4 (2x2)",
        (Language::English, ChartLayout::Five) => "5",
        (Language::English, ChartLayout::SixGrid) => "6 (2x3)",
        (Language::English, ChartLayout::Seven) => "7",
        (Language::English, ChartLayout::EightGrid) => "8 (2x4)",
        (Language::Turkish, ChartLayout::Single) => "1",
        (Language::Turkish, ChartLayout::TwoColumns) => "2 Sütun",
        (Language::Turkish, ChartLayout::TwoRows) => "2 Satır",
        (Language::Turkish, ChartLayout::Three) => "3",
        (Language::Turkish, ChartLayout::FourGrid) => "4 (2x2)",
        (Language::Turkish, ChartLayout::Five) => "5",
        (Language::Turkish, ChartLayout::SixGrid) => "6 (2x3)",
        (Language::Turkish, ChartLayout::Seven) => "7",
        (Language::Turkish, ChartLayout::EightGrid) => "8 (2x4)",
        (lang, layout) => foreign!(lang, chart_layout_short_label, layout),
    }
}

// ---------------------------------------------------------------------------
// Chart right-click context menu & Setup Tool menu (src/chart/context_menu.rs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct SetupMenuStrings {
    pub new_order_f9: &'static str,
    pub reset_chart_view: &'static str,
    pub refresh: &'static str,
    pub clear_drawings: &'static str,
    pub settings_ellipsis: &'static str,
    pub long_setup_label: &'static str,
    pub short_setup_label: &'static str,
    pub risk_label: &'static str,
    pub entry_label: &'static str,
    pub sl_label: &'static str,
    pub tp_label: &'static str,
    pub split_entries_label: &'static str,
    pub extra_tps_label: &'static str,
    pub add_tp_btn: &'static str,
    pub place_orders_btn: &'static str,
    pub delete_setup_btn: &'static str,
    pub fetching_symbol_info: &'static str,
    pub type_label: &'static str,
    pub lot: &'static str,
    pub lot_size_label: &'static str,
}

const SETUP_MENU_EN: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "New Order (F9)",
    reset_chart_view: "Reset Chart View",
    refresh: "Refresh",
    clear_drawings: "Clear Drawings",
    settings_ellipsis: "Settings...",
    long_setup_label: "Long Setup",
    short_setup_label: "Short Setup",
    risk_label: "Risk:",
    entry_label: "Entry:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Split entries:",
    extra_tps_label: "Extra TPs:",
    add_tp_btn: "+ Add TP",
    place_orders_btn: "Place Order(s)",
    delete_setup_btn: "Delete Setup",
    fetching_symbol_info: "Fetching symbol info...",
    type_label: "Type:",
    lot: "Lot",
    lot_size_label: "Lot Size",
};
const SETUP_MENU_TR: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Yeni Emir (F9)",
    reset_chart_view: "Grafik Görünümünü Sıfırla",
    refresh: "Yenile",
    clear_drawings: "Çizimleri Temizle",
    settings_ellipsis: "Ayarlar...",
    long_setup_label: "Long Kurulum",
    short_setup_label: "Short Kurulum",
    risk_label: "Risk:",
    entry_label: "Giriş:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Bölünmüş giriş:",
    extra_tps_label: "Ek TP'ler:",
    add_tp_btn: "+ TP Ekle",
    place_orders_btn: "Emir(leri) Gönder",
    delete_setup_btn: "Kurulumu Sil",
    fetching_symbol_info: "Sembol bilgisi alınıyor...",
    type_label: "Tür:",
    lot: "Lot",
    lot_size_label: "Lot Büyüklüğü",
};

/// "Pause Alarm ({price})" context-menu item.
pub fn pause_alarm_label(lang: Language, price: &str) -> String {
    match lang {
        Language::English => format!("Pause Alarm ({price})"),
        Language::Turkish => format!("Alarmı Duraklat ({price})"),
        lang => foreign!(lang, pause_alarm_label, price),
    }
}

/// "Arm Alarm ({price})" context-menu item.
pub fn arm_alarm_label(lang: Language, price: &str) -> String {
    match lang {
        Language::English => format!("Arm Alarm ({price})"),
        Language::Turkish => format!("Alarmı Kur ({price})"),
        lang => foreign!(lang, arm_alarm_label, price),
    }
}

/// "Delete Alarm ({price})" context-menu item.
pub fn delete_alarm_label(lang: Language, price: &str) -> String {
    match lang {
        Language::English => format!("Delete Alarm ({price})"),
        Language::Turkish => format!("Alarmı Sil ({price})"),
        lang => foreign!(lang, delete_alarm_label, price),
    }
}

/// "Add Alarm at {price}" context-menu item.
pub fn add_alarm_at_label(lang: Language, price: &str) -> String {
    match lang {
        Language::English => format!("Add Alarm at {price}"),
        Language::Turkish => format!("{price} Seviyesine Alarm Ekle"),
        lang => foreign!(lang, add_alarm_at_label, price),
    }
}

// ---------------------------------------------------------------------------
// Left drawing toolbar (src/drawings.rs)
// ---------------------------------------------------------------------------

/// `DrawingTool::label()` hover-text display name.
pub fn drawing_tool_label(lang: Language, tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match (lang, tool) {
        (Language::English, DrawingTool::ExtendedLine) => "Extended Line",
        (Language::English, DrawingTool::HorizontalRay) => "Horizontal Ray",
        (Language::English, DrawingTool::CrossLine) => "Cross Line",
        (Language::English, DrawingTool::FibExtension) => "Fibonacci Extension",
        (Language::English, DrawingTool::PriceRange) => "Price Range",
        (Language::English, DrawingTool::Ellipse) => "Ellipse",
        (Language::English, DrawingTool::Triangle) => "Triangle",
        (Language::English, DrawingTool::ArrowLine) => "Arrow",
        (Language::English, DrawingTool::TextNote) => "Text Note",
        (Language::Turkish, DrawingTool::ExtendedLine) => "Uzatılmış Çizgi",
        (Language::Turkish, DrawingTool::HorizontalRay) => "Yatay Işın",
        (Language::Turkish, DrawingTool::CrossLine) => "Artı Çizgi",
        (Language::Turkish, DrawingTool::FibExtension) => "Fibonacci Uzantısı",
        (Language::Turkish, DrawingTool::PriceRange) => "Fiyat Aralığı",
        (Language::Turkish, DrawingTool::Ellipse) => "Elips",
        (Language::Turkish, DrawingTool::Triangle) => "Üçgen",
        (Language::Turkish, DrawingTool::ArrowLine) => "Ok",
        (Language::Turkish, DrawingTool::TextNote) => "Metin Notu",
        (Language::English, DrawingTool::Cursor) => "Crosshair / Select (Esc)",
        (Language::English, DrawingTool::TrendLine) => "Trend Line",
        (Language::English, DrawingTool::Ray) => "Ray",
        (Language::English, DrawingTool::HorizontalLine) => "Horizontal Line",
        (Language::English, DrawingTool::VerticalLine) => "Vertical Line",
        (Language::English, DrawingTool::Channel) => "Parallel Channel",
        (Language::English, DrawingTool::FibRetracement) => "Fibonacci Retracement",
        (Language::English, DrawingTool::Rectangle) => "Rectangle Zone",
        (Language::English, DrawingTool::Brush) => "Brush",
        (Language::English, DrawingTool::Measure) => "Measure / Ruler",
        (Language::English, DrawingTool::LongSetup) => "Long Setup",
        (Language::English, DrawingTool::ShortSetup) => "Short Setup",
        (Language::Turkish, DrawingTool::Cursor) => "İmleç / Seç (Esc)",
        (Language::Turkish, DrawingTool::TrendLine) => "Trend Çizgisi",
        (Language::Turkish, DrawingTool::Ray) => "Işın",
        (Language::Turkish, DrawingTool::HorizontalLine) => "Yatay Çizgi",
        (Language::Turkish, DrawingTool::VerticalLine) => "Dikey Çizgi",
        (Language::Turkish, DrawingTool::Channel) => "Paralel Kanal",
        (Language::Turkish, DrawingTool::FibRetracement) => "Fibonacci Geri Çekilmesi",
        (Language::Turkish, DrawingTool::Rectangle) => "Dikdörtgen Bölge",
        (Language::Turkish, DrawingTool::Brush) => "Fırça",
        (Language::Turkish, DrawingTool::Measure) => "Ölçüm / Cetvel",
        (Language::Turkish, DrawingTool::LongSetup) => "Long Kurulum",
        (Language::Turkish, DrawingTool::ShortSetup) => "Short Kurulum",
        (Language::English, DrawingTool::Highlighter) => "Highlighter",
        (Language::English, DrawingTool::Callout) => "Callout",
        (Language::Turkish, DrawingTool::Highlighter) => "Vurgulayıcı",
        (Language::Turkish, DrawingTool::Callout) => "Açıklama Balonu",
        (lang, tool) => foreign!(lang, drawing_tool_label, tool),
    }
}

/// Flyout header of each `drawings::TOOL_GROUPS` entry, in the same order.
pub fn drawing_group_name(lang: Language, group: usize) -> &'static str {
    let names = match lang {
        Language::English => {
            ["Lines", "Fibonacci", "Shapes", "Brushes", "Text", "Forecast & Measure"]
        }
        Language::Turkish => {
            ["Çizgiler", "Fibonacci", "Şekiller", "Fırçalar", "Metin", "Tahmin ve Ölçüm"]
        }
        lang => return foreign!(lang, drawing_group_name, group),
    };
    names[group]
}

/// "Stay in Drawing Mode (Lock Tool)" hover text.
pub fn drawing_note_default(lang: Language) -> &'static str {
    match lang {
        Language::English => "Text",
        Language::Turkish => "Metin",
        lang => foreign!(lang, drawing_note_default),
    }
}

pub fn drawing_lock_tool_hover(lang: Language) -> &'static str {
    match lang {
        Language::English => "Stay in Drawing Mode (Lock Tool)",
        Language::Turkish => "Çizim Modunda Kal (Aracı Kilitle)",
        lang => foreign!(lang, drawing_lock_tool_hover),
    }
}

/// "Hide All Drawings" / "Show All Drawings" toggle hover text.
pub fn drawing_toggle_all_hover(lang: Language, currently_shown: bool) -> &'static str {
    match (lang, currently_shown) {
        (Language::English, true) => "Hide All Drawings",
        (Language::English, false) => "Show All Drawings",
        (Language::Turkish, true) => "Tüm Çizimleri Gizle",
        (Language::Turkish, false) => "Tüm Çizimleri Göster",
        (lang, shown) => foreign!(lang, drawing_toggle_all_hover, shown),
    }
}

/// "Remove Selected Drawing (Del)" hover text.
pub fn drawing_remove_selected_hover(lang: Language) -> &'static str {
    match lang {
        Language::English => "Remove Selected Drawing (Del)",
        Language::Turkish => "Seçili Çizimi Kaldır (Del)",
        lang => foreign!(lang, drawing_remove_selected_hover),
    }
}

/// "Remove All Drawings ({count})" hover text.
pub fn drawing_remove_all_hover(lang: Language, count: usize) -> String {
    match lang {
        Language::English => format!("Remove All Drawings ({count})"),
        Language::Turkish => format!("Tüm Çizimleri Kaldır ({count})"),
        lang => foreign!(lang, drawing_remove_all_hover, count),
    }
}

/// "Hide Magnifier" / "Show Magnifier (lower timeframe detail near cursor)" hover text.
pub fn drawing_magnifier_hover(lang: Language, currently_on: bool) -> &'static str {
    match (lang, currently_on) {
        (Language::English, true) => "Hide Magnifier",
        (Language::English, false) => "Show Magnifier (lower timeframe detail near cursor)",
        (Language::Turkish, true) => "Büyüteci Gizle",
        (Language::Turkish, false) => "Büyüteci Göster (imlecin yakınında alt zaman dilimi detayı)",
        (lang, on) => foreign!(lang, drawing_magnifier_hover, on),
    }
}

/// "Disable Magnet Mode" / "Magnet Mode (snap drawings to candle OHLC)" hover text.
pub fn drawing_magnet_hover(lang: Language, currently_on: bool) -> &'static str {
    match (lang, currently_on) {
        (Language::English, true) => "Magnet Mode: ON (snap to OHLC — hold Ctrl to disable)",
        (Language::English, false) => "Magnet Mode: OFF (hold Ctrl to snap to candle OHLC)",
        (Language::Turkish, true) => "Mıknatıs Modu: AÇIK (OHLC'ye yapış — kapatmak için Ctrl basılı tut)",
        (Language::Turkish, false) => "Mıknatıs Modu: KAPALI (OHLC'ye yapışmak için Ctrl basılı tut)",
        (lang, on) => foreign!(lang, drawing_magnet_hover, on),
    }
}

pub fn transparency_hover(lang: Language, currently_on: bool) -> &'static str {
    match (lang, currently_on) {
        (Language::English, true) => "Transparency: ON (right-click for options)",
        (Language::English, false) => "Transparency: OFF (right-click for options)",
        (Language::Turkish, true) => "Saydamlık: AÇIK (seçenekler için sağ tık)",
        (Language::Turkish, false) => "Saydamlık: KAPALI (seçenekler için sağ tık)",
        (lang, on) => foreign!(lang, transparency_hover, on),
    }
}

/// Mode toggle, opacity slider, click-through.
pub fn transparency_menu_labels(lang: Language) -> [&'static str; 3] {
    match lang {
        Language::English => ["Transparency (on top)", "Opacity", "Click-Through (Ctrl+Shift+F12)"],
        Language::Turkish => ["Saydamlık (üstte)", "Opaklık", "Tıklama Geçişi (Ctrl+Shift+F12)"],
        lang => foreign!(lang, transparency_menu_labels),
    }
}

// ---------------------------------------------------------------------------
/// "Search ticker..." hint text in a pane's symbol-switch combo box.
#[allow(dead_code)]
pub fn chart_search_ticker_hint(lang: Language) -> &'static str {
    match lang {
        Language::English => "Search ticker...",
        Language::Turkish => "Sembol ara...",
        lang => foreign!(lang, chart_search_ticker_hint),
    }
}

/// "Add Alarm" hint badge shown next to the chart's plus-button.
pub fn chart_add_alarm_hint(lang: Language) -> &'static str {
    match lang {
        Language::English => "Add Alarm",
        Language::Turkish => "Alarm Ekle",
        lang => foreign!(lang, chart_add_alarm_hint),
    }
}

/// "SET SL" / "SET TP" trade-line drag preview tag.
pub fn chart_set_stop_tag(lang: Language, is_tp: bool) -> &'static str {
    match (lang, is_tp) {
        (Language::English, true) => "SET TP",
        (Language::English, false) => "SET SL",
        (Language::Turkish, true) => "TP AYARLA",
        (Language::Turkish, false) => "SL AYARLA",
        (lang, is_tp) => foreign!(lang, chart_set_stop_tag, is_tp),
    }
}

/// "[Loading history...]" inline chart-header badge.
pub fn chart_loading_history_badge(lang: Language) -> &'static str {
    match lang {
        Language::English => "[Loading history...]",
        Language::Turkish => "[Geçmiş yükleniyor...]",
        lang => foreign!(lang, chart_loading_history_badge),
    }
}

/// "Close chart section" hover text on a multi-pane close button.
pub fn chart_close_section_hover(lang: Language) -> &'static str {
    match lang {
        Language::English => "Close chart section",
        Language::Turkish => "Grafik bölümünü kapat",
        lang => foreign!(lang, chart_close_section_hover),
    }
}

/// "Retry Load" button shown over an empty/errored chart.
pub fn quick_order_open_hover(lang: Language) -> &'static str {
    match lang {
        Language::English => "Quick Order",
        Language::Turkish => "Hızlı Emir",
        lang => foreign!(lang, quick_order_open_hover),
    }
}

pub fn quick_order_close_hover(lang: Language) -> &'static str {
    match lang {
        Language::English => "Collapse Quick Order",
        Language::Turkish => "Hızlı Emri daralt",
        lang => foreign!(lang, quick_order_close_hover),
    }
}

pub fn quick_order_lots_hover(lang: Language) -> &'static str {
    match lang {
        Language::English => "Lot size (drag or type)",
        Language::Turkish => "Lot miktarı (sürükleyin veya yazın)",
        lang => foreign!(lang, quick_order_lots_hover),
    }
}

pub fn quick_order_sell(lang: Language) -> &'static str {
    match lang {
        Language::English => "SELL",
        Language::Turkish => "SAT",
        lang => foreign!(lang, quick_order_sell),
    }
}

pub fn quick_order_buy(lang: Language) -> &'static str {
    match lang {
        Language::English => "BUY",
        Language::Turkish => "AL",
        lang => foreign!(lang, quick_order_buy),
    }
}

pub fn chart_retry_load_btn(lang: Language) -> &'static str {
    match lang {
        Language::English => "Retry Load",
        Language::Turkish => "Yeniden Dene",
        lang => foreign!(lang, chart_retry_load_btn),
    }
}

/// Default empty-chart placeholder: "Waiting for {symbol} ({tf}) candles...\nEnsure MetaTrader 5 is running.".
pub fn chart_waiting_for_candles(lang: Language, symbol: &str, timeframe: &str) -> String {
    match lang {
        Language::English => format!(
            "Waiting for {symbol} ({timeframe}) candles...\nEnsure MetaTrader 5 is running."
        ),
        Language::Turkish => format!(
            "{symbol} ({timeframe}) mumları bekleniyor...\nMetaTrader 5'in çalıştığından emin olun."
        ),
        lang => foreign!(lang, chart_waiting_for_candles, symbol, timeframe),
    }
}

/// Timed-out-loading placeholder: "Timed out loading {symbol} ({tf}) candles.\nClick Retry Load or check MetaTrader 5.".
pub fn chart_timed_out_loading(lang: Language, symbol: &str, timeframe: &str) -> String {
    match lang {
        Language::English => format!(
            "Timed out loading {symbol} ({timeframe}) candles.\nClick Retry Load or check MetaTrader 5."
        ),
        Language::Turkish => format!(
            "{symbol} ({timeframe}) mumları yüklenirken zaman aşımı oluştu.\nYeniden Dene'ye tıklayın veya MetaTrader 5'i kontrol edin."
        ),
        lang => foreign!(lang, chart_timed_out_loading, symbol, timeframe),
    }
}

// ---------------------------------------------------------------------------
// Chart-drawn overlay text (src/chart/draw.rs)
// ---------------------------------------------------------------------------

/// "AUTO" price-scale pill badge drawn on the chart corner.
pub fn chart_auto_pill_label(lang: Language) -> &'static str {
    match lang {
        Language::English => "AUTO",
        Language::Turkish => "OTO",
        lang => foreign!(lang, chart_auto_pill_label),
    }
}

/// Replaces the live-price badge's candle countdown when the symbol's
/// market is detected as closed (stale ticks).
pub fn chart_market_closed_label(lang: Language) -> &'static str {
    match lang {
        Language::English => "Closed",
        Language::Turkish => "Kapalı",
        lang => foreign!(lang, chart_market_closed_label),
    }
}

/// Magnifier "Loading {timeframe}..." placeholder.
pub fn chart_magnifier_loading(lang: Language, timeframe: &str) -> String {
    match lang {
        Language::English => format!("Loading {timeframe}..."),
        Language::Turkish => format!("{timeframe} yükleniyor..."),
        lang => foreign!(lang, chart_magnifier_loading, timeframe),
    }
}

/// Magnifier "No {timeframe} data" placeholder.
pub fn chart_magnifier_no_data(lang: Language, timeframe: &str) -> String {
    match lang {
        Language::English => format!("No {timeframe} data"),
        Language::Turkish => format!("{timeframe} verisi yok"),
        lang => foreign!(lang, chart_magnifier_no_data, timeframe),
    }
}

/// `BroadcastLotMode::label()` (src/multi_account.rs) display text.
pub fn broadcast_lot_mode_label(lang: Language, same_lot: bool) -> &'static str {
    match (lang, same_lot) {
        (Language::English, true) => "Same Lot on All",
        (Language::English, false) => "Proportional Equity",
        (Language::Turkish, true) => "Tümünde Aynı Lot",
        (Language::Turkish, false) => "Özkaynağa Oranlı",
        (lang, same_lot) => foreign!(lang, broadcast_lot_mode_label, same_lot),
    }
}

pub const ENGLISH: Strings = Strings {
    menu: MENU_EN,
    shell: SHELL_EN,
    settings: SETTINGS_EN,
    about: ABOUT_EN,
    welcome: WELCOME_EN,
    order_ticket: ORDER_TICKET_EN,
    accounts: ACCOUNTS_EN,
    watchlist: WATCHLIST_EN,
    alarms: ALARMS_EN,
    guardian: GUARDIAN_EN,
    agenda: AGENDA_EN,
    news: NEWS_EN,
    toolbox: TOOLBOX_EN,
    events: EVENTS_EN,
    setup_menu: SETUP_MENU_EN,
    tags: TAGS_EN,
    symbol_search: SymbolSearchStrings {
        title: "Symbol Search",
        hint: "Type a symbol...",
        no_matches: "No matching symbols",
        current: "CURRENT",
        navigate: "Navigate",
        switch: "Switch",
        close: "Close",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Change Interval",
        unsupported: "not supported",
        minute: ("minute", "minutes"),
        hour: ("hour", "hours"),
        day: ("day", "days"),
        week: ("week", "weeks"),
        month: ("month", "months"),
    },
};

pub const TURKISH: Strings = Strings {
    menu: MENU_TR,
    shell: SHELL_TR,
    settings: SETTINGS_TR,
    about: ABOUT_TR,
    welcome: WELCOME_TR,
    order_ticket: ORDER_TICKET_TR,
    accounts: ACCOUNTS_TR,
    watchlist: WATCHLIST_TR,
    alarms: ALARMS_TR,
    guardian: GUARDIAN_TR,
    agenda: AGENDA_TR,
    news: NEWS_TR,
    toolbox: TOOLBOX_TR,
    events: EVENTS_TR,
    setup_menu: SETUP_MENU_TR,
    tags: TAGS_TR,
    symbol_search: SymbolSearchStrings {
        title: "Sembol Arama",
        hint: "Sembol yazın...",
        no_matches: "Eşleşen sembol yok",
        current: "AKTİF",
        navigate: "Gezin",
        switch: "Geçiş Yap",
        close: "Kapat",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Zaman Dilimi",
        unsupported: "desteklenmiyor",
        minute: ("dakika", "dakika"),
        hour: ("saat", "saat"),
        day: ("gün", "gün"),
        week: ("hafta", "hafta"),
        month: ("ay", "ay"),
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_listed_alphabetically_by_native_name() {
        assert_eq!(
            Language::ALL.map(Language::display_name),
            [
                "Deutsch", "English", "Español", "Français", "Hindi", "Italiano", "Português",
                "Russian", "Türkçe", "Urdu",
            ]
        );
    }

    #[test]
    fn terminal_display_label_masks_the_real_folder_derived_label() {
        let real = "RoboForex MT5 Terminal";
        assert_eq!(terminal_display_label(Language::English, real, 0, false), real);
        let masked = terminal_display_label(Language::English, real, 0, true);
        assert_ne!(masked, real);
        assert!(!masked.contains("RoboForex"));
        assert_eq!(masked, "Terminal 1");
        assert_eq!(terminal_display_label(Language::English, real, 2, true), "Terminal 3");
    }

    #[test]
    fn guardian_masked_lines_drop_the_dollar_figures() {
        let visible = floating_drawdown_line(Language::English, 123.45, 500.0);
        assert!(visible.contains("$123.45"));
        assert!(visible.contains("(limit -$500.00)"));
        assert!(floating_drawdown_line(Language::English, -12.34, 500.0).contains("-$12.34"));
        let masked = floating_drawdown_line_masked(Language::English);
        assert!(!masked.contains("123"));
        assert!(!masked.contains('$'));

        let visible = realized_today_line(Language::English, 50.0, 100.0);
        assert!(visible.contains("$50.00"));
        assert!(visible.contains("(limit -$100.00)"));
        assert!(!realized_today_line_masked(Language::English).contains('$'));

        let visible = daily_drawdown_breach_desc(Language::English, 300.0, 200.0);
        assert!(visible.contains("300.00"));
        assert!(!daily_drawdown_breach_desc_masked(Language::English).contains('$'));
    }
}
