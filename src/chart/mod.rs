mod context_menu;
mod draw;
mod geometry;
mod hit_test;
mod news;
pub use news::NewsOverlay;
mod quick_order;
pub use quick_order::toggle_button as quick_order_toggle;
mod render;
mod trade_lines;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

pub use render::render_chart;

use serde::{Deserialize, Serialize};

use crate::drawings::{DrawingManager, PlannedOrder};
use crate::protocol::{BarItem, HistoryDealItem, OrderItem, PositionItem, TickItem, Timeframe};
use crate::theme::{AppTheme, ThemePalette};
use crate::toolbox::{AlarmDisplay, PriceAlert};

/// Zoomed all the way out, bars sit exactly as wide as the smallest micro-candle line
/// (see `draw::micro_line_width_for_spacing`), so adjacent bars touch with no gap --
/// the "fully merged" look one more zoom-out step past a visible 1px gap.
pub const MIN_BAR_SPACING: f32 = 0.1;
/// Zoomed all the way in.
pub const MAX_BAR_SPACING: f32 = 42.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartStyle {
    Bars,
    #[default]
    Candlesticks,
    Line,
    Renko,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartLayout {
    #[default]
    Single,
    TwoColumns,
    TwoRows,
    Three,
    FourGrid,
    Five,
    SixGrid,
    Seven,
    EightGrid,
}

impl ChartLayout {
    pub const ALL: [ChartLayout; 9] = [
        ChartLayout::Single,
        ChartLayout::TwoColumns,
        ChartLayout::TwoRows,
        ChartLayout::Three,
        ChartLayout::FourGrid,
        ChartLayout::Five,
        ChartLayout::SixGrid,
        ChartLayout::Seven,
        ChartLayout::EightGrid,
    ];

    pub fn row_counts(self) -> &'static [usize] {
        match self {
            ChartLayout::Single => &[1],
            ChartLayout::TwoColumns => &[2],
            ChartLayout::TwoRows => &[1, 1],
            ChartLayout::Three => &[2, 1],
            ChartLayout::FourGrid => &[2, 2],
            ChartLayout::Five => &[3, 2],
            ChartLayout::SixGrid => &[3, 3],
            ChartLayout::Seven => &[4, 3],
            ChartLayout::EightGrid => &[4, 4],
        }
    }

    pub fn pane_count(self) -> usize {
        self.row_counts().iter().sum()
    }

    pub fn for_count(count: usize) -> Self {
        match count {
            0 | 1 => ChartLayout::Single,
            2 => ChartLayout::TwoColumns,
            3 => ChartLayout::Three,
            4 => ChartLayout::FourGrid,
            5 => ChartLayout::Five,
            6 => ChartLayout::SixGrid,
            7 => ChartLayout::Seven,
            _ => ChartLayout::EightGrid,
        }
    }
}

pub fn normalize_split_weights(weights: &[f32], count: usize) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    if weights.len() != count || weights.iter().any(|w| !w.is_finite() || *w <= 0.0) {
        return vec![1.0 / count as f32; count];
    }
    let sum: f32 = weights.iter().sum();
    if !sum.is_finite() || sum <= 1e-6 {
        return vec![1.0 / count as f32; count];
    }
    let min_w = (0.06_f32).min(0.8 / count as f32);
    let mut out: Vec<f32> = weights.iter().map(|w| (*w / sum).max(min_w)).collect();
    let norm_sum: f32 = out.iter().sum();
    if norm_sum > 1e-6 {
        for w in &mut out {
            *w /= norm_sum;
        }
    }
    out
}

pub fn compute_split_sizes(total_px: f32, gap_px: f32, weights: &[f32]) -> Vec<f32> {
    let n = weights.len();
    if n == 0 {
        return Vec::new();
    }
    let avail = (total_px - gap_px * (n - 1) as f32).max(n as f32 * 20.0);
    let norm = normalize_split_weights(weights, n);
    let mut sizes = Vec::with_capacity(n);
    let mut used = 0.0_f32;
    for (i, w) in norm.iter().enumerate() {
        let sz = if i + 1 == n {
            (avail - used).max(20.0)
        } else {
            (avail * *w).max(20.0)
        };
        used += sz;
        sizes.push(sz);
    }
    sizes
}

pub fn drag_split_pair(
    weights: &mut Vec<f32>,
    pair_idx: usize,
    total_px: f32,
    gap_px: f32,
    origin_px: f32,
    pointer_px: f32,
    min_pane_px: f32,
) {
    let n = weights.len();
    if pair_idx + 1 >= n {
        return;
    }
    let sizes = compute_split_sizes(total_px, gap_px, weights);
    let avail = (total_px - gap_px * (n - 1) as f32).max(n as f32 * 20.0);
    let min_px = min_pane_px.min((avail / n as f32) * 0.65).max(20.0);

    let mut start_px = origin_px;
    for sz in sizes.iter().take(pair_idx) {
        start_px += *sz + gap_px;
    }
    let pair_px = sizes[pair_idx] + sizes[pair_idx + 1];
    let first_px = (pointer_px - start_px - gap_px * 0.5)
        .clamp(min_px, (pair_px - min_px).max(min_px));
    let second_px = (pair_px - first_px).max(min_px);

    let mut next_sizes = sizes;
    next_sizes[pair_idx] = first_px;
    next_sizes[pair_idx + 1] = second_px;
    let sum: f32 = next_sizes.iter().sum::<f32>().max(1.0);
    *weights = next_sizes.into_iter().map(|s| s / sum).collect();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DragMode {
    #[default]
    None,
    Plot,
    PriceAxis,
    TimeAxis,
    TradeLine,
    AlarmLine,
    Drawing,
    SelectionBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SharedCrosshair {
    pub source_pane_id: u64,
    pub symbol: String,
    pub time: i64,
    pub price: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct AlarmDragState {
    pub alert_id: u64,
    pub orig_price: f64,
    pub preview_price: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeDragKind {
    Sl,
    Tp,
    FromEntry,
}

#[derive(Debug, Clone, Copy)]
pub struct TradeDragState {
    pub ticket: u64,
    pub is_order: bool,
    pub is_buy: bool,
    pub open_price: f64,
    pub orig_sl: f64,
    pub orig_tp: f64,
    pub kind: TradeDragKind,
    pub preview_price: f64,
}

#[derive(Debug, Default)]
pub struct ChartOutput {
    pub need_more: bool,
    /// `(ticket, new_sl, new_tp)` emitted on drag release when position SL or TP changed.
    pub modify_position: Option<(u64, f64, f64)>,
    /// `(ticket, price, new_sl, new_tp)` emitted on drag release when pending order SL or TP changed.
    pub modify_order: Option<(u64, f64, f64, f64)>,
    pub close_position: Option<u64>,
    pub cancel_order: Option<u64>,
    pub hovered_crosshair: Option<SharedCrosshair>,
    pub add_alert: Option<f64>,
    pub move_alert: Option<(u64, f64)>,
    pub toggle_alert: Option<u64>,
    pub delete_alert: Option<u64>,
    pub open_settings: bool,
    pub open_order_ticket: bool,
    /// `(side, lots)` market order from the Quick Order widget.
    pub quick_order: Option<(&'static str, f64)>,
    pub refresh_chart: bool,
    pub magnifier_need_older_ts: Option<i64>,
    /// The left+middle chord just turned the magnifier on, so its bars need fetching.
    pub magnifier_turned_on: bool,
    /// Orders to submit for a `TradeSetup`, built by the "Place Order(s)" button in
    /// its context menu -- the app sends one `DriverCommand::PlaceOrder` per entry and
    /// never tracks the setup afterward.
    pub place_setup_orders: Vec<PlannedOrder>,
    pub selected_favorite_tool: Option<crate::drawings::DrawingTool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndicatorCacheKey {
    pub bar_count: usize,
    pub first_time: Option<i64>,
    pub last_time: Option<i64>,
    pub chart_style: ChartStyle,
    pub renko_brick_bits: u64,
    pub indicators: Vec<crate::indicators::ChartIndicator>,
}

#[derive(Debug, Clone)]
pub struct OscillatorSeries {
    pub kind: crate::indicators::IndicatorKind,
    pub title: String,
    pub color: eframe::egui::Color32,
    pub line_width: f32,
    pub primary: Vec<Option<f64>>,
    pub secondary: Vec<Option<f64>>,
    pub hist: Vec<Option<f64>>,
}

#[derive(Debug, Clone)]
pub struct IndicatorCache {
    pub key: IndicatorCacheKey,
    pub last_close_bits: u64,
    pub series: Vec<(Vec<Option<f64>>, eframe::egui::Color32, f32)>,
    pub oscillators: Vec<OscillatorSeries>,
}

pub struct ChartState {
    /// How many bars from the right edge are scrolled off-screen to the right (can be negative for right padding).
    pub right_offset_bars: f32,
    /// Pixels per bar horizontally.
    pub bar_spacing: f32,
    pub auto_price_scale: bool,
    pub auto_scroll: bool,
    pub chart_shift: bool,
    pub manual_min_price: f64,
    pub manual_max_price: f64,
    pub last_min_price: f64,
    pub last_max_price: f64,
    pub last_right_idx_f: f32,
    pub drag_mode: DragMode,
    pub trade_drag: Option<TradeDragState>,
    pub trade_pill_hits: Vec<(eframe::egui::Rect, TradeDragState)>,
    pub alarm_drag: Option<AlarmDragState>,
    pub context_menu_price: Option<f64>,
    pub context_menu_alarm: Option<AlarmDragState>,
    pub context_menu_trade: Option<TradeDragState>,
    /// Id of the `TradeSetup` drawing that was right-clicked to open the context
    /// menu, if any -- lets `show_chart_context_menu` render that setup's risk/entry
    /// config instead of (or alongside) the generic chart menu.
    pub context_menu_setup: Option<u64>,
    pub drawing_settings_id: Option<u64>,
    pub drawing_settings_tab: DrawingSettingsTab,
    pub drawings: DrawingManager,
    pub last_dataset_key: String,
    pub last_dataset_symbol: String,
    pub prev_bar_count: usize,
    pub osc_height: f32,
    pub indicator_cache: Option<IndicatorCache>,
    pub initial_risk_by_ticket: std::collections::HashMap<u64, f64>,
    /// Whether this pane's magnifier (lower-timeframe detail lens, shown near the
    /// cursor while hovering) is turned on. Per-pane, transient -- not persisted.
    pub magnifier_enabled: bool,
    pub magnifier_diameter: f32,
    /// Set from a left+right chord until the buttons are released.
    pub magnifier_chord_active: bool,
    pub radial_press_pos: Option<eframe::egui::Pos2>,
    pub radial_press_at: Option<std::time::Instant>,
    pub radial_wheel_active: bool,
    pub quick_order: quick_order::QuickOrderState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawingSettingsTab {
    #[default]
    Style,
    Inputs,
    Visibility,
}

pub const DEFAULT_MAGNIFIER_DIAMETER: f32 = 260.0;
pub const MIN_MAGNIFIER_DIAMETER: f32 = 140.0;
pub const MAX_MAGNIFIER_DIAMETER: f32 = 520.0;

impl ChartState {
    /// Toggles the magnifier on "left held + right pressed". Returns true while the chord
    /// owns the mouse (until both buttons are up), so nothing else may act on it.
    pub(crate) fn apply_magnifier_chord(
        &mut self,
        pointer: &eframe::egui::PointerState,
        over_plot: bool,
    ) -> bool {
        use eframe::egui::PointerButton::{Primary, Secondary};
        // A fresh left press clears a stale chord, but not while right is still held.
        if pointer.button_pressed(Primary) && !pointer.secondary_down() {
            self.magnifier_chord_active = false;
        }
        if over_plot && pointer.primary_down() && pointer.button_pressed(Secondary) {
            self.magnifier_enabled = !self.magnifier_enabled;
            self.magnifier_chord_active = true;
        }
        let owned = self.magnifier_chord_active;
        if !pointer.any_down() {
            self.magnifier_chord_active = false;
        }
        owned
    }
}

impl Default for ChartState {
    fn default() -> Self {
        Self {
            right_offset_bars: -4.0,
            bar_spacing: 9.0,
            auto_price_scale: true,
            auto_scroll: true,
            chart_shift: true,
            manual_min_price: 0.0,
            manual_max_price: 0.0,
            last_min_price: 0.0,
            last_max_price: 0.0,
            last_right_idx_f: 0.0,
            drag_mode: DragMode::None,
            trade_drag: None,
            trade_pill_hits: Vec::new(),
            alarm_drag: None,
            context_menu_price: None,
            context_menu_alarm: None,
            context_menu_trade: None,
            context_menu_setup: None,
            drawing_settings_id: None,
            drawing_settings_tab: DrawingSettingsTab::Style,
            drawings: DrawingManager::default(),
            last_dataset_key: String::new(),
            last_dataset_symbol: String::new(),
            prev_bar_count: 0,
            osc_height: 140.0,
            indicator_cache: None,
            initial_risk_by_ticket: std::collections::HashMap::new(),
            magnifier_enabled: false,
            magnifier_diameter: DEFAULT_MAGNIFIER_DIAMETER,
            magnifier_chord_active: false,
            radial_press_pos: None,
            radial_press_at: None,
            radial_wheel_active: false,
            quick_order: Default::default(),
        }
    }
}

pub struct ChartParams<'a> {
    pub pane_id: u64,
    pub is_active: bool,
    pub symbol: &'a str,
    pub timeframe: Timeframe,
    pub digits: usize,
    pub bars: &'a [BarItem],
    pub latest_tick: Option<&'a TickItem>,
    pub server_now_sec: i64,
    pub server_offset: i64,
    pub positions: &'a [PositionItem],
    pub orders: &'a [OrderItem],
    pub initial_risk_by_ticket: &'a std::collections::HashMap<u64, f64>,
    pub history_deals: &'a [HistoryDealItem],
    pub alerts: &'a [PriceAlert],
    pub hovered_alarm_id: Option<u64>,
    pub alarm_display: AlarmDisplay,
    pub synced_crosshair: Option<&'a SharedCrosshair>,
    pub chart_style: ChartStyle,
    pub renko_brick_size: f64,
    pub show_grid: bool,
    pub show_volume: bool,
    pub indicators: &'a [crate::indicators::ChartIndicator],
    pub show_trade_lines: bool,
    pub show_bid_ask_lines: bool,
    pub hide_sensitive_info: bool,
    pub empty_status: Option<&'a str>,
    pub can_retry: bool,
    pub theme: AppTheme,
    pub palette: ThemePalette,
    /// Lower-timeframe bars for the magnifier (see `ChartState::magnifier_enabled`).
    /// Empty when the magnifier is off or its fetch hasn't landed yet.
    pub magnifier_bars: &'a [BarItem],
    pub magnifier_timeframe: Option<Timeframe>,
    pub magnifier_loading: bool,
    pub magnifier_diameter: f32,
    pub favorite_tools: &'a [crate::drawings::DrawingTool],
    /// Account equity, for the Setup tool's `RiskMode::Percent` sizing.
    pub account_equity: f64,
    /// This pane's symbol spec, for the Setup tool's risk-based lot sizing. Zeroed
    /// when not yet fetched (see `AdvancedMetaApp::symbol_spec_or_fetch`), in which
    /// case the Setup context menu shows a "fetching symbol info..." placeholder
    /// instead of a lot size.
    pub setup_tick_value: f64,
    pub setup_tick_size: f64,
    pub setup_volume_min: f64,
    pub setup_volume_max: f64,
    pub setup_volume_step: f64,
    pub lang: crate::i18n::Language,
    /// `None` when the news clock is turned off.
    pub news: Option<NewsOverlay<'a>>,
}
