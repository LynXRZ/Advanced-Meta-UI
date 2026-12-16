use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chart::{normalize_split_weights, ChartLayout, ChartStyle, MAX_BAR_SPACING, MIN_BAR_SPACING};
use crate::drawings::DrawingGeometry;
use crate::multi_account::BroadcastLotMode;
use crate::protocol::{BridgeMode, Timeframe};
use crate::theme::{load_theme, AppTheme, CustomThemeConfig};
use crate::toolbox::ToolboxTab;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RightDrawerTab {
    None,
    #[default]
    Watchlist,
    Drawings,
    Alarms,
    Accounts,
    Guardian,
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
}

impl Default for SavedDrawing {
    fn default() -> Self {
        Self {
            color: [56, 189, 248, 255],
            geometry: DrawingGeometry::HorizontalLine { price: 0.0 },
            group: None,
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
            name: "Group 1".into(),
            chart_layout: ChartLayout::Single,
            chart_row_weights: vec![1.0],
            chart_col_weights: vec![vec![1.0]],
            active_pane: 0,
            panes: vec![PaneConfig::default()],
            layout_panes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceConfig {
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
    pub show_trade_lines: bool,
    /// Whether the pane header shows O/H/L/C/V for the latest bar.
    pub show_chart_ohlc: bool,
    /// Whether the pane header shows live Bid/Ask/Spread.
    pub show_chart_bid_ask: bool,
    pub chart_hover_mode: bool,
    pub chart_hover_style: ChartHoverStyle,
    #[serde(default = "default_chart_hover_deadzone_px")]
    pub chart_hover_deadzone_px: f32,
    pub hide_sensitive_info: bool,

    pub selected_terminal: String,
    pub bridge_mode: BridgeMode,
    pub multi_enabled: HashMap<String, bool>,
    pub broadcast_all_accounts: bool,
    pub sync_linked_sltp_close: bool,
    pub broadcast_lot_mode: BroadcastLotMode,

    pub order_kind: OrderKind,
    pub order_volume: String,

    pub theme: AppTheme,
    #[serde(default)]
    pub custom_theme: CustomThemeConfig,
    pub language: crate::i18n::Language,
    pub alarm_sound: bool,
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

    /// Whether the detached Copy Trader plugin process should be running; when true,
    /// it's relaunched minimized-to-tray every time Advanced Meta UI starts.
    pub copy_trader_activated: bool,

    /// Guardian account loss-protection settings (daily loss/drawdown limits, cooldown).
    pub guardian_config: GuardianConfig,
    /// Per-terminal toggle of which multi-account slots are guarded by Guardian
    /// (missing keys default to guarded = true).
    pub guardian_accounts: HashMap<String, bool>,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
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
            show_ema20: true,
            show_ema50: false,
            show_trade_lines: true,
            show_chart_ohlc: true,
            show_chart_bid_ask: false,
            chart_hover_mode: false,
            chart_hover_style: ChartHoverStyle::Classic,
            chart_hover_deadzone_px: default_chart_hover_deadzone_px(),
            hide_sensitive_info: false,
            selected_terminal: String::new(),
            bridge_mode: BridgeMode::Auto,
            multi_enabled: HashMap::new(),
            broadcast_all_accounts: true,
            sync_linked_sltp_close: true,
            broadcast_lot_mode: BroadcastLotMode::SameLot,
            order_kind: OrderKind::Market,
            order_volume: "0.10".into(),
            theme: load_theme(),
            custom_theme: CustomThemeConfig::default(),
            language: crate::i18n::Language::default(),
            alarm_sound: true,
            show_toolbar: true,
            show_drawing_toolbar: true,
            show_status_bar: true,
            right_drawer: RightDrawerTab::Watchlist,
            right_drawer_width: 250.0,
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
            window_width: None,
            window_height: None,
            window_x: None,
            window_y: None,
            window_maximized: false,
            always_on_top: false,
            window_opacity: default_window_opacity(),
            magnifier_diameter: default_magnifier_diameter(),
            copy_trader_activated: false,
            guardian_config: GuardianConfig::default(),
            guardian_accounts: HashMap::new(),
        }
    }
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
        || pane.manual_max_price <= pane.manual_min_price
    {
        pane.auto_price_scale = true;
    }
}

fn sanitize_chart_tab(tab: &mut ChartTabConfig, fallback_idx: usize) {
    if tab.name.trim().is_empty() {
        tab.name = format!("Group {}", fallback_idx + 1);
    }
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
}

impl WorkspaceConfig {
    pub fn sanitize(&mut self) {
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
                name: "Group 1".into(),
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
        for (idx, tab) in self.chart_tabs.iter_mut().enumerate() {
            sanitize_chart_tab(tab, idx);
        }
        self.active_chart_tab = self.active_chart_tab.min(self.chart_tabs.len() - 1);
        if self.order_volume.trim().is_empty() {
            self.order_volume = "0.10".into();
        }
        if !self.renko_brick_size.is_finite() || self.renko_brick_size < 0.0 {
            self.renko_brick_size = 0.0;
        }
        if !self.right_drawer_width.is_finite() {
            self.right_drawer_width = 250.0;
        }
        self.right_drawer_width = self.right_drawer_width.clamp(110.0, 900.0);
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
    }

    pub fn load_from_path(path: &Path) -> Self {
        let mut cfg = match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<WorkspaceConfig>(&raw) {
                Ok(parsed) => parsed,
                Err(_) => {
                    let bak = path.with_extension("json.corrupt.bak");
                    let _ = fs::copy(path, bak);
                    WorkspaceConfig::default()
                }
            },
            Err(_) => WorkspaceConfig::default(),
        };
        cfg.sanitize();
        cfg
    }

    pub fn load() -> Self {
        Self::load_from_path(&workspace_file_path())
    }

    pub fn save_json_to_path(json: &str, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_ok() {
            if fs::rename(&tmp, path).is_err() {
                let _ = fs::write(path, json);
                let _ = fs::remove_file(&tmp);
            }
        } else {
            let _ = fs::write(path, json);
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
    use super::*;
    use crate::drawings::ChartPoint;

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
            }],
        );

        let mut multi_enabled = HashMap::new();
        multi_enabled.insert(r"C:\MT5_A\terminal64.exe".to_string(), true);
        multi_enabled.insert(r"C:\MT5_B\terminal64.exe".to_string(), false);

        let cfg = WorkspaceConfig {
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
            show_trade_lines: true,
            show_chart_ohlc: false,
            show_chart_bid_ask: true,
            chart_hover_mode: true,
            chart_hover_style: ChartHoverStyle::Popup,
            chart_hover_deadzone_px: 14.0,
            hide_sensitive_info: true,
            selected_terminal: r"C:\MT5_A\terminal64.exe".into(),
            bridge_mode: BridgeMode::RustOnly,
            multi_enabled,
            broadcast_all_accounts: false,
            sync_linked_sltp_close: false,
            broadcast_lot_mode: BroadcastLotMode::ProportionalEquity,
            order_kind: OrderKind::Limit,
            order_volume: "0.25".into(),
            theme: AppTheme::Light,
            custom_theme: CustomThemeConfig::default(),
            language: crate::i18n::Language::Turkish,
            alarm_sound: false,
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
            window_width: Some(1600.0),
            window_height: Some(920.0),
            window_x: Some(40.0),
            window_y: Some(25.0),
            window_maximized: false,
            always_on_top: false,
            window_opacity: default_window_opacity(),
            magnifier_diameter: default_magnifier_diameter(),
            copy_trader_activated: true,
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
            },
            guardian_accounts: HashMap::new(),
        };

        let tmp_dir = std::env::temp_dir().join("advanced_meta_ui_cfg_test");
        let _ = fs::create_dir_all(&tmp_dir);
        let tmp_file = tmp_dir.join("workspace_test.json");
        let _ = fs::remove_file(&tmp_file);

        assert!(cfg.save_to_path(&tmp_file).is_some());
        let loaded = WorkspaceConfig::load_from_path(&tmp_file);
        let _ = fs::remove_file(&tmp_file);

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
        assert_eq!(loaded.bridge_mode, BridgeMode::RustOnly);
        assert_eq!(
            loaded.multi_enabled.get(r"C:\MT5_B\terminal64.exe"),
            Some(&false)
        );
        assert!(!loaded.broadcast_all_accounts);
        assert!(!loaded.sync_linked_sltp_close);
        assert_eq!(
            loaded.broadcast_lot_mode,
            BroadcastLotMode::ProportionalEquity
        );
        assert_eq!(loaded.order_kind, OrderKind::Limit);
        assert_eq!(loaded.order_volume, "0.25");
        assert_eq!(loaded.theme, AppTheme::Light);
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
        assert_eq!(loaded.history_days, 90);
        assert!(loaded.copy_trader_activated);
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
