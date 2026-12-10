use chrono::DateTime;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};

use crate::drawings::{
    apply_drawing_drag, hit_test_drawings, render_all_drawings, ChartDrawing, ChartPoint,
    ChartTransform, DrawingDragState, DrawingGeometry, DrawingManager, DrawingTool,
    MeasureOverlay, PendingDrawing,
};
use crate::indicators::compute_ema;
use crate::protocol::{
    candle_countdown_seconds, estimate_price_pnl, format_candle_countdown, format_pnl_badge,
    BarItem, OrderItem, PositionItem, TickItem, Timeframe,
};
use crate::theme::{contrast_text, AppTheme, ThemePalette};
use crate::toolbox::{AlertCondition, PriceAlert};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ChartStyle {
    Bars,
    #[default]
    Candlesticks,
    Line,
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

    pub fn label(self) -> &'static str {
        match self {
            ChartLayout::Single => "1 Chart",
            ChartLayout::TwoColumns => "2 Charts (Side by Side)",
            ChartLayout::TwoRows => "2 Charts (Stacked)",
            ChartLayout::Three => "3 Charts (2+1)",
            ChartLayout::FourGrid => "4 Charts (2x2)",
            ChartLayout::Five => "5 Charts (3+2)",
            ChartLayout::SixGrid => "6 Charts (2x3)",
            ChartLayout::Seven => "7 Charts (4+3)",
            ChartLayout::EightGrid => "8 Charts (2x4)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            ChartLayout::Single => "1",
            ChartLayout::TwoColumns => "2 Cols",
            ChartLayout::TwoRows => "2 Rows",
            ChartLayout::Three => "3",
            ChartLayout::FourGrid => "4 (2x2)",
            ChartLayout::Five => "5",
            ChartLayout::SixGrid => "6 (2x3)",
            ChartLayout::Seven => "7",
            ChartLayout::EightGrid => "8 (2x4)",
        }
    }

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
    pub hovered_crosshair: Option<SharedCrosshair>,
    pub add_alert: Option<(f64, AlertCondition)>,
    pub move_alert: Option<(u64, f64)>,
    pub toggle_alert: Option<u64>,
    pub delete_alert: Option<u64>,
    pub open_settings: bool,
    pub open_order_ticket: bool,
    pub refresh_chart: bool,
}

fn show_chart_context_menu(
    response: &egui::Response,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    hovered_alarm: Option<AlarmDragState>,
    hover_price: Option<f64>,
    out: &mut ChartOutput,
) {
    response.context_menu(|ui| {
        if let Some(al) = hovered_alarm {
            let is_enabled = params
                .alerts
                .iter()
                .find(|a| a.id == al.alert_id)
                .is_some_and(|a| a.enabled);
            let lbl = if is_enabled {
                format!("Pause Alarm ({})", fmt_price(al.orig_price, params.digits))
            } else {
                format!("Arm Alarm ({})", fmt_price(al.orig_price, params.digits))
            };
            if ui.button(lbl).clicked() {
                out.toggle_alert = Some(al.alert_id);
                ui.close();
            }
            if ui
                .button(format!("Delete Alarm ({})", fmt_price(al.orig_price, params.digits)))
                .clicked()
            {
                out.delete_alert = Some(al.alert_id);
                ui.close();
            }
            ui.separator();
        }
        if let Some(p) = hover_price {
            if ui
                .button(format!("Add Alarm at {}", fmt_price(p, params.digits)))
                .clicked()
            {
                let ref_bid = params
                    .latest_tick
                    .map(|t| t.bid)
                    .or_else(|| params.bars.last().map(|b| b.close));
                out.add_alert = Some((p, alert_condition_for_price(p, ref_bid)));
                ui.close();
            }
        }
        if ui.button("New Order (F9)").clicked() {
            out.open_order_ticket = true;
            ui.close();
        }
        if ui.button("Reset Chart View").clicked() {
            state.bar_spacing = 9.0;
            state.right_offset_bars = if state.chart_shift { -4.0 } else { 0.0 };
            state.auto_price_scale = true;
            ui.close();
        }
        if ui.button("Refresh").clicked() {
            out.refresh_chart = true;
            ui.close();
        }
        let drawing_count = state.drawings.count_for(params.symbol);
        if ui
            .add_enabled(drawing_count > 0, egui::Button::new("Clear Drawings"))
            .clicked()
        {
            state.drawings.clear_symbol(params.symbol);
            ui.close();
        }
        ui.separator();
        if ui.button("Settings...").clicked() {
            out.open_settings = true;
            ui.close();
        }
    });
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
    pub alarm_drag: Option<AlarmDragState>,
    pub context_menu_price: Option<f64>,
    pub context_menu_alarm: Option<AlarmDragState>,
    pub drawings: DrawingManager,
    pub last_dataset_key: String,
    pub prev_bar_count: usize,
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
            alarm_drag: None,
            context_menu_price: None,
            context_menu_alarm: None,
            drawings: DrawingManager::default(),
            last_dataset_key: String::new(),
            prev_bar_count: 0,
        }
    }
}

pub struct ChartParams<'a> {
    pub pane_id: u64,
    pub symbol: &'a str,
    pub timeframe: Timeframe,
    pub digits: usize,
    pub bars: &'a [BarItem],
    pub latest_tick: Option<&'a TickItem>,
    pub server_now_sec: i64,
    pub positions: &'a [PositionItem],
    pub orders: &'a [OrderItem],
    pub alerts: &'a [PriceAlert],
    pub synced_crosshair: Option<&'a SharedCrosshair>,
    pub chart_style: ChartStyle,
    pub show_grid: bool,
    pub show_volume: bool,
    pub show_ema20: bool,
    pub show_ema50: bool,
    pub show_trade_lines: bool,
    pub hide_sensitive_info: bool,
    pub loading_history: bool,
    pub empty_status: Option<&'a str>,
    pub can_retry: bool,
    pub theme: AppTheme,
}

fn fmt_price(v: f64, digits: usize) -> String {
    format!("{v:.digits$}")
}

fn fmt_time(ts: i64, tf: Timeframe) -> String {
    let Some(dt) = DateTime::from_timestamp(ts, 0) else {
        return String::new();
    };
    if tf.seconds() >= 86400 {
        dt.format("%Y-%m-%d").to_string()
    } else {
        dt.format("%m-%d %H:%M").to_string()
    }
}

fn nice_step(range: f64, target_ticks: usize) -> f64 {
    if range <= 0.0 || target_ticks == 0 {
        return 1.0;
    }
    let rough = range / target_ticks as f64;
    let mag = 10.0_f64.powf(rough.log10().floor());
    let norm = rough / mag;
    let nice = if norm < 1.5 {
        1.0
    } else if norm < 3.5 {
        2.0
    } else if norm < 7.5 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

fn draw_dashed_hline(
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    stroke: Stroke,
) {
    let mut x = x0;
    let dash = 5.0;
    let gap = 4.0;
    while x < x1 {
        let end = (x + dash).min(x1);
        painter.line_segment([Pos2::new(x, y), Pos2::new(end, y)], stroke);
        x += dash + gap;
    }
}

fn round_price(price: f64, digits: usize) -> f64 {
    let factor = 10.0_f64.powi(digits as i32);
    ((price * factor).round() / factor).max(1.0 / factor)
}

pub fn alert_condition_for_price(price: f64, ref_bid: Option<f64>) -> AlertCondition {
    if ref_bid.is_some_and(|bid| price < bid) {
        AlertCondition::BidLte
    } else {
        AlertCondition::BidGte
    }
}

pub fn should_show_synced_horizontal(synced: &SharedCrosshair, chart_symbol: &str) -> bool {
    synced.symbol.eq_ignore_ascii_case(chart_symbol)
}

fn plus_button_rect(plot_rect: Rect, y: f32) -> Rect {
    let cy = y.clamp(plot_rect.min.y + 10.0, (plot_rect.max.y - 10.0).max(plot_rect.min.y + 10.0));
    Rect::from_min_max(
        Pos2::new((plot_rect.max.x - 21.0).max(plot_rect.min.x + 2.0), cy - 9.0),
        Pos2::new((plot_rect.max.x - 3.0).max(plot_rect.min.x + 20.0), cy + 9.0),
    )
}

fn find_hovered_alarm_line(
    pos: Pos2,
    plot_rect: Rect,
    min_p: f64,
    max_p: f64,
    alerts: &[PriceAlert],
    symbol: &str,
) -> Option<AlarmDragState> {
    if !plot_rect.contains(pos) || max_p <= min_p {
        return None;
    }
    let span = (max_p - min_p).max(1e-9);
    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot_rect.max.y - ratio * plot_rect.height()
    };

    const HIT_RADIUS_PX: f32 = 6.5;
    let mut best: Option<(f32, AlarmDragState)> = None;
    for a in alerts {
        if !a.symbol.eq_ignore_ascii_case(symbol)
            || a.condition == AlertCondition::SpreadGte
            || a.value <= 0.0
        {
            continue;
        }
        let dist = (pos.y - price_to_y(a.value)).abs();
        if dist <= HIT_RADIUS_PX && best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
            best = Some((
                dist,
                AlarmDragState {
                    alert_id: a.id,
                    orig_price: a.value,
                    preview_price: a.value,
                },
            ));
        }
    }
    best.map(|(_, st)| st)
}

fn bar_x_signed(plot_rect: Rect, right_idx_f: f32, bar_spacing: f32, idx: isize) -> f32 {
    plot_rect.max.x - (right_idx_f - idx as f32) * bar_spacing - bar_spacing * 0.5
}

fn bar_time_signed(bars: &[BarItem], tf: Timeframe, idx: isize) -> Option<i64> {
    if bars.is_empty() {
        return None;
    }
    let n = bars.len() as isize;
    if idx >= 0 && idx < n {
        return Some(bars[idx as usize].time);
    }
    let tf_sec = tf.seconds().max(1);
    if idx < 0 {
        Some(bars[0].time + (idx as i64) * tf_sec)
    } else {
        Some(bars[bars.len() - 1].time + ((idx - (n - 1)) as i64) * tf_sec)
    }
}

fn find_hovered_trade_line(
    pos: Pos2,
    plot_rect: Rect,
    min_p: f64,
    max_p: f64,
    positions: &[PositionItem],
    orders: &[OrderItem],
    symbol: &str,
) -> Option<TradeDragState> {
    if !plot_rect.contains(pos) || max_p <= min_p {
        return None;
    }
    let span = (max_p - min_p).max(1e-9);
    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot_rect.max.y - ratio * plot_rect.height()
    };

    const HIT_RADIUS_PX: f32 = 6.5;
    let mut best: Option<(f32, u8, TradeDragState)> = None;

    let mut consider = |dist: f32, priority: u8, candidate: TradeDragState| {
        if dist > HIT_RADIUS_PX {
            return;
        }
        let replace = match &best {
            None => true,
            Some((best_d, best_p, _)) => {
                dist + 0.5 < *best_d || ((dist - *best_d).abs() <= 0.5 && priority < *best_p)
            }
        };
        if replace {
            best = Some((dist, priority, candidate));
        }
    };

    let mut check_levels = |ticket: u64, is_order: bool, is_buy: bool, entry: f64, sl: f64, tp: f64| {
        if sl > 0.0 {
            consider(
                (pos.y - price_to_y(sl)).abs(),
                0,
                TradeDragState {
                    ticket,
                    is_order,
                    is_buy,
                    open_price: entry,
                    orig_sl: sl,
                    orig_tp: tp,
                    kind: TradeDragKind::Sl,
                    preview_price: sl,
                },
            );
        }
        if tp > 0.0 {
            consider(
                (pos.y - price_to_y(tp)).abs(),
                0,
                TradeDragState {
                    ticket,
                    is_order,
                    is_buy,
                    open_price: entry,
                    orig_sl: sl,
                    orig_tp: tp,
                    kind: TradeDragKind::Tp,
                    preview_price: tp,
                },
            );
        }
        if entry > 0.0 {
            consider(
                (pos.y - price_to_y(entry)).abs(),
                1,
                TradeDragState {
                    ticket,
                    is_order,
                    is_buy,
                    open_price: entry,
                    orig_sl: sl,
                    orig_tp: tp,
                    kind: TradeDragKind::FromEntry,
                    preview_price: entry,
                },
            );
        }
    };

    for p in positions {
        if p.symbol == symbol {
            check_levels(p.ticket, false, p.side.eq_ignore_ascii_case("BUY"), p.open_price, p.sl, p.tp);
        }
    }
    for o in orders {
        if o.symbol == symbol {
            check_levels(o.ticket, true, o.order_type.starts_with("BUY"), o.price, o.sl, o.tp);
        }
    }

    best.map(|(_, _, td)| td)
}

fn commit_trade_drag(td: &TradeDragState, digits: usize) -> Option<(u64, f64, f64)> {
    let eps = 10.0_f64.powi(-(digits as i32)) * 0.5;
    let p = round_price(td.preview_price, digits);
    match td.kind {
        TradeDragKind::Sl => {
            if (p - td.orig_sl).abs() < eps {
                None
            } else {
                Some((td.ticket, p, td.orig_tp))
            }
        }
        TradeDragKind::Tp => {
            if (p - td.orig_tp).abs() < eps {
                None
            } else {
                Some((td.ticket, td.orig_sl, p))
            }
        }
        TradeDragKind::FromEntry => {
            if (p - td.open_price).abs() < eps {
                return None;
            }
            let is_tp = if td.is_buy {
                p > td.open_price
            } else {
                p < td.open_price
            };
            if is_tp {
                Some((td.ticket, td.orig_sl, p))
            } else {
                Some((td.ticket, p, td.orig_tp))
            }
        }
    }
}

fn line_price_at(p1: ChartPoint, p2: ChartPoint, t: i64) -> f64 {
    let dt = p2.time - p1.time;
    if dt == 0 {
        p2.price
    } else {
        p1.price + (p2.price - p1.price) * ((t - p1.time) as f64 / dt as f64)
    }
}

fn build_two_point_geometry(tool: DrawingTool, p1: ChartPoint, p2: ChartPoint) -> Option<DrawingGeometry> {
    match tool {
        DrawingTool::TrendLine => Some(DrawingGeometry::TrendLine { p1, p2 }),
        DrawingTool::Ray => Some(DrawingGeometry::Ray { p1, p2 }),
        DrawingTool::FibRetracement => Some(DrawingGeometry::FibRetracement { p1, p2 }),
        DrawingTool::Rectangle => Some(DrawingGeometry::Rectangle { p1, p2 }),
        _ => None,
    }
}

pub fn sync_chart_dataset_state(
    state: &mut ChartState,
    symbol: &str,
    timeframe: Timeframe,
    bar_count: usize,
) {
    let dataset_key = format!("{}:{}", symbol, timeframe.as_str());
    let is_switch = state.last_dataset_key != dataset_key;
    let default_shift = if state.chart_shift { -4.0 } else { 0.0 };
    if is_switch && bar_count > 0 {
        state.last_dataset_key = dataset_key;
        state.right_offset_bars = default_shift;
        state.bar_spacing = 9.0;
        state.auto_price_scale = true;
        state.drag_mode = DragMode::None;
        state.trade_drag = None;
        state.alarm_drag = None;
        state.context_menu_price = None;
        state.context_menu_alarm = None;
    }
    state.prev_bar_count = bar_count;
}

/// Renders the interactive candlestick chart and returns pagination & SL/TP modification events.
pub fn render_chart(
    ui: &mut egui::Ui,
    state: &mut ChartState,
    params: ChartParams<'_>,
) -> ChartOutput {
    let mut out = ChartOutput::default();
    sync_chart_dataset_state(state, params.symbol, params.timeframe, params.bars.len());

    let avail = ui.available_size();
    let (full_rect, _) = ui.allocate_exact_size(avail, Sense::hover());
    // Leave panel resize borders (left/right/bottom) unoccluded so adjacent Panel handles always win hit-testing.
    let grab_pad = ui.style().interaction.resize_grab_radius_side;
    let interact_rect = Rect::from_min_max(
        Pos2::new(full_rect.min.x + grab_pad, full_rect.min.y),
        Pos2::new(
            (full_rect.max.x - grab_pad).max(full_rect.min.x + grab_pad + 1.0),
            (full_rect.max.y - grab_pad).max(full_rect.min.y + 1.0),
        ),
    );
    let response = ui.interact(
        interact_rect,
        ui.scope_id().with("chart_interact"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(full_rect);
    let pal = ThemePalette::for_theme(params.theme);

    painter.rect_filled(full_rect, 0.0, pal.chart_bg);

    let sample_price = params
        .latest_tick
        .map(|t| t.bid)
        .filter(|&p| p > 0.0)
        .or_else(|| params.bars.last().map(|b| b.close))
        .unwrap_or(1.0);
    let sample_price_str = fmt_price(sample_price, params.digits);
    let price_text_w = painter
        .layout_no_wrap(
            sample_price_str,
            FontId::monospace(12.0),
            Color32::TRANSPARENT,
        )
        .size()
        .x;
    let cd_sample = if params.timeframe.seconds() >= 604800 {
        ("6d 23:59:59", 10.5)
    } else if params.timeframe.seconds() >= 3600 {
        ("23:59:59", 11.5)
    } else {
        ("59:59", 11.5)
    };
    let cd_text_w = painter
        .layout_no_wrap(
            cd_sample.0.to_string(),
            FontId::monospace(cd_sample.1),
            Color32::TRANSPARENT,
        )
        .size()
        .x;
    let axis_right_w = (price_text_w.max(cd_text_w) + 10.0).clamp(58.0, 86.0);
    let axis_bottom_h = 24.0;
    let plot_rect = Rect::from_min_max(
        full_rect.min,
        Pos2::new(
            (full_rect.max.x - axis_right_w).max(full_rect.min.x + 80.0),
            (full_rect.max.y - axis_bottom_h).max(full_rect.min.y + 80.0),
        ),
    );
    let price_axis_rect = Rect::from_min_max(
        Pos2::new(plot_rect.max.x, plot_rect.min.y),
        Pos2::new(full_rect.max.x, plot_rect.max.y),
    );
    let time_axis_rect = Rect::from_min_max(
        Pos2::new(plot_rect.min.x, plot_rect.max.y),
        Pos2::new(plot_rect.max.x, full_rect.max.y),
    );
    let corner_rect = Rect::from_min_max(
        Pos2::new(plot_rect.max.x, plot_rect.max.y),
        full_rect.max,
    );

    // Axis borders
    let border_stroke = Stroke::new(1.0, pal.chart_border);
    painter.line_segment(
        [
            Pos2::new(plot_rect.max.x, plot_rect.min.y),
            Pos2::new(plot_rect.max.x, full_rect.max.y),
        ],
        border_stroke,
    );
    painter.line_segment(
        [
            Pos2::new(full_rect.min.x, plot_rect.max.y),
            Pos2::new(full_rect.max.x, plot_rect.max.y),
        ],
        border_stroke,
    );

    if params.bars.is_empty() {
        let msg = params.empty_status.map(str::to_string).unwrap_or_else(|| {
            format!(
                "Waiting for {} ({}) candles...\nEnsure MetaTrader 5 is running.",
                params.symbol,
                params.timeframe.as_str()
            )
        });
        let text_pos = if params.can_retry {
            plot_rect.center() - egui::Vec2::new(0.0, 14.0)
        } else {
            plot_rect.center()
        };
        painter.text(
            text_pos,
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(13.0),
            pal.empty_text,
        );
        if params.can_retry {
            let btn_rect = Rect::from_center_size(
                plot_rect.center() + egui::Vec2::new(0.0, 22.0),
                egui::Vec2::new(112.0, 24.0),
            );
            let mut btn_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(btn_rect)
                    .id_salt(("chart_retry_btn", params.pane_id)),
            );
            if btn_ui.button("Retry Load").clicked() {
                out.refresh_chart = true;
            }
        }
        show_chart_context_menu(&response, state, &params, None, None, &mut out);
        return out;
    }

    let n = params.bars.len();
    let hover_pos = response.hover_pos();

    // Cancel pending drawing / exit active drawing tool on Escape or right-click; Delete selected on Del/Backspace
    let wants_kbd = ui.ctx().egui_wants_keyboard_input();
    let (esc_pressed, del_pressed) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            !wants_kbd && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)),
        )
    });
    if esc_pressed || response.secondary_clicked() {
        if state.drawings.pending.is_some()
            || state.drawings.measure.is_some()
            || state.drawings.active_tool != DrawingTool::Cursor
        {
            state.drawings.select_tool(DrawingTool::Cursor);
        } else {
            state.drawings.selected_id = None;
        }
        state.drawings.active_drag = None;
        if state.drag_mode == DragMode::Drawing {
            state.drag_mode = DragMode::None;
        }
    } else if del_pressed && state.drawings.selected_id.is_some() {
        state.drawings.delete_selected_or_clear(params.symbol);
    }

    let prev_xf = (state.last_max_price > state.last_min_price).then(|| ChartTransform {
        plot_rect,
        bars: params.bars,
        timeframe: params.timeframe,
        right_idx_f: state.last_right_idx_f,
        bar_spacing: state.bar_spacing,
        min_p: state.last_min_price,
        max_p: state.last_max_price,
    });

    let hovered_plus_rect = if state.drag_mode == DragMode::None {
        hover_pos.and_then(|pos| {
            if plot_rect.contains(pos) || price_axis_rect.contains(pos) {
                let r = plus_button_rect(plot_rect, pos.y);
                r.contains(pos).then_some(r)
            } else {
                None
            }
        })
    } else {
        None
    };

    let hovered_trade_line = if state.drawings.active_tool == DrawingTool::Cursor
        && hovered_plus_rect.is_none()
        && params.show_trade_lines
        && state.last_max_price > state.last_min_price
    {
        hover_pos.and_then(|p| {
            find_hovered_trade_line(
                p,
                plot_rect,
                state.last_min_price,
                state.last_max_price,
                params.positions,
                params.orders,
                params.symbol,
            )
        })
    } else {
        None
    };

    let hovered_alarm_line = if state.drawings.active_tool == DrawingTool::Cursor
        && hovered_plus_rect.is_none()
        && hovered_trade_line.is_none()
        && state.last_max_price > state.last_min_price
    {
        hover_pos.and_then(|p| {
            find_hovered_alarm_line(
                p,
                plot_rect,
                state.last_min_price,
                state.last_max_price,
                params.alerts,
                params.symbol,
            )
        })
    } else {
        None
    };

    if response.secondary_clicked() {
        state.context_menu_price = hover_pos
            .zip(prev_xf.as_ref())
            .filter(|(p, _)| plot_rect.contains(*p))
            .map(|(p, xf)| round_price(xf.y_to_price(p.y), params.digits));
        state.context_menu_alarm = hovered_alarm_line;
    }

    if del_pressed && state.drawings.selected_id.is_none() {
        if let Some(al) = hovered_alarm_line {
            out.delete_alert = Some(al.alert_id);
        }
    }

    let hovered_drawing = if state.drawings.active_tool == DrawingTool::Cursor
        && hovered_plus_rect.is_none()
        && state.drawings.show_drawings
        && hovered_trade_line.is_none()
        && hovered_alarm_line.is_none()
    {
        hover_pos.zip(prev_xf.as_ref()).and_then(|(p, xf)| {
            if plot_rect.contains(p) {
                hit_test_drawings(
                    p,
                    state.drawings.drawings_for(params.symbol),
                    state.drawings.selected_id,
                    xf,
                )
            } else {
                None
            }
        })
    } else {
        None
    };

    // Single-click placement / step completion for drawing tools & selection for Cursor
    if response.clicked() {
        if let (Some(pos), Some(xf)) = (hover_pos, prev_xf.as_ref()) {
            if hovered_plus_rect.is_some() {
                let price = round_price(xf.y_to_price(pos.y), params.digits);
                let ref_bid = params
                    .latest_tick
                    .map(|t| t.bid)
                    .or_else(|| params.bars.last().map(|b| b.close));
                out.add_alert = Some((price, alert_condition_for_price(price, ref_bid)));
            } else if plot_rect.contains(pos) {
                let pt = xf.pos_to_chart_point(pos, params.digits);
                let tool = state.drawings.active_tool;
                match tool {
                    DrawingTool::Cursor => {
                        state.drawings.selected_id = hovered_drawing.map(|(id, _)| id);
                        if state.drawings.measure.as_ref().is_some_and(|m| !m.active) {
                            state.drawings.measure = None;
                        }
                    }
                    DrawingTool::HorizontalLine => {
                        let id = state.drawings.alloc_id();
                        state.drawings.add_drawing(
                            params.symbol,
                            ChartDrawing {
                                id,
                                color: tool.color(),
                                geometry: DrawingGeometry::HorizontalLine { price: pt.price },
                            },
                        );
                    }
                    DrawingTool::VerticalLine => {
                        let id = state.drawings.alloc_id();
                        state.drawings.add_drawing(
                            params.symbol,
                            ChartDrawing {
                                id,
                                color: tool.color(),
                                geometry: DrawingGeometry::VerticalLine { time: pt.time },
                            },
                        );
                    }
                    DrawingTool::TrendLine
                    | DrawingTool::Ray
                    | DrawingTool::FibRetracement
                    | DrawingTool::Rectangle => {
                        let completed = match state.drawings.pending.take() {
                            Some(PendingDrawing::TwoPoint {
                                tool: p_tool,
                                p1,
                                drag_gesture: false,
                                ..
                            }) if p_tool == tool => build_two_point_geometry(tool, p1, pt),
                            _ => {
                                state.drawings.pending = Some(PendingDrawing::TwoPoint {
                                    tool,
                                    p1: pt,
                                    p2: pt,
                                    drag_gesture: false,
                                });
                                None
                            }
                        };
                        if let Some(geometry) = completed {
                            let id = state.drawings.alloc_id();
                            state.drawings.add_drawing(
                                params.symbol,
                                ChartDrawing {
                                    id,
                                    color: tool.color(),
                                    geometry,
                                },
                            );
                        }
                    }
                    DrawingTool::Channel => {
                        let completed = match state.drawings.pending.take() {
                            Some(PendingDrawing::Channel {
                                p1,
                                stage: 1,
                                drag_gesture: false,
                                ..
                            }) => {
                                state.drawings.pending = Some(PendingDrawing::Channel {
                                    p1,
                                    p2: pt,
                                    p3_offset: 0.0,
                                    stage: 2,
                                    drag_gesture: false,
                                });
                                None
                            }
                            Some(PendingDrawing::Channel { p1, p2, stage: 2, .. }) => {
                                let dp = pt.price - line_price_at(p1, p2, pt.time);
                                Some(DrawingGeometry::Channel {
                                    p1,
                                    p2,
                                    price_offset: dp,
                                })
                            }
                            _ => {
                                state.drawings.pending = Some(PendingDrawing::Channel {
                                    p1: pt,
                                    p2: pt,
                                    p3_offset: 0.0,
                                    stage: 1,
                                    drag_gesture: false,
                                });
                                None
                            }
                        };
                        if let Some(geometry) = completed {
                            let id = state.drawings.alloc_id();
                            state.drawings.add_drawing(
                                params.symbol,
                                ChartDrawing {
                                    id,
                                    color: tool.color(),
                                    geometry,
                                },
                            );
                        }
                    }
                    DrawingTool::Measure => {
                        if let Some(m) = state.drawings.measure.as_mut().filter(|m| m.active) {
                            m.p2 = pt;
                            m.active = false;
                        } else {
                            state.drawings.measure = Some(MeasureOverlay {
                                p1: pt,
                                p2: pt,
                                active: true,
                            });
                        }
                    }
                    DrawingTool::Brush => {}
                }
            }
        }
    }

    // Determine active drag zone (lock on drag_started so leaving strip mid-drag stays smooth)
    if response.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin()).or(hover_pos);
        if let Some(p) = origin {
            if price_axis_rect.contains(p) {
                state.drag_mode = DragMode::PriceAxis;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            } else if time_axis_rect.contains(p) {
                state.drag_mode = DragMode::TimeAxis;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            } else if hovered_plus_rect.is_some() || plus_button_rect(plot_rect, p.y).contains(p) {
                state.drag_mode = DragMode::None;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            } else if plot_rect.contains(p) {
                let tool = state.drawings.active_tool;
                if tool != DrawingTool::Cursor {
                    if let Some(xf) = prev_xf.as_ref() {
                        let pt = xf.pos_to_chart_point(p, params.digits);
                        match tool {
                            DrawingTool::Brush => {
                                state.drag_mode = DragMode::Drawing;
                                state.drawings.pending = Some(PendingDrawing::Brush {
                                    points: vec![pt],
                                });
                            }
                            DrawingTool::TrendLine
                            | DrawingTool::Ray
                            | DrawingTool::FibRetracement
                            | DrawingTool::Rectangle => {
                                state.drag_mode = DragMode::Drawing;
                                if state.drawings.pending.is_none() {
                                    state.drawings.pending = Some(PendingDrawing::TwoPoint {
                                        tool,
                                        p1: pt,
                                        p2: pt,
                                        drag_gesture: true,
                                    });
                                }
                            }
                            DrawingTool::Channel => {
                                state.drag_mode = DragMode::Drawing;
                                if state.drawings.pending.is_none() {
                                    state.drawings.pending = Some(PendingDrawing::Channel {
                                        p1: pt,
                                        p2: pt,
                                        p3_offset: 0.0,
                                        stage: 1,
                                        drag_gesture: true,
                                    });
                                }
                            }
                            DrawingTool::Measure => {
                                state.drag_mode = DragMode::Drawing;
                                state.drawings.measure = Some(MeasureOverlay {
                                    p1: pt,
                                    p2: pt,
                                    active: true,
                                });
                            }
                            DrawingTool::HorizontalLine | DrawingTool::VerticalLine | DrawingTool::Cursor => {
                                state.drag_mode = DragMode::Plot;
                            }
                        }
                    } else {
                        state.drag_mode = DragMode::Plot;
                    }
                    state.trade_drag = None;
                    state.alarm_drag = None;
                } else if let Some(td) = (params.show_trade_lines && state.last_max_price > state.last_min_price)
                    .then(|| {
                        find_hovered_trade_line(
                            p,
                            plot_rect,
                            state.last_min_price,
                            state.last_max_price,
                            params.positions,
                            params.orders,
                            params.symbol,
                        )
                    })
                    .flatten()
                {
                    state.drag_mode = DragMode::TradeLine;
                    state.trade_drag = Some(td);
                    state.alarm_drag = None;
                    state.drawings.active_drag = None;
                } else if let Some(al) = (state.last_max_price > state.last_min_price)
                    .then(|| {
                        find_hovered_alarm_line(
                            p,
                            plot_rect,
                            state.last_min_price,
                            state.last_max_price,
                            params.alerts,
                            params.symbol,
                        )
                    })
                    .flatten()
                {
                    state.drag_mode = DragMode::AlarmLine;
                    state.alarm_drag = Some(al);
                    state.trade_drag = None;
                    state.drawings.active_drag = None;
                } else if let (Some((id, handle)), Some(xf)) = (hovered_drawing, prev_xf.as_ref()) {
                    if let Some(orig) = state
                        .drawings
                        .drawings_for(params.symbol)
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.geometry.clone())
                    {
                        state.drag_mode = DragMode::Drawing;
                        state.drawings.selected_id = Some(id);
                        state.drawings.active_drag = Some(DrawingDragState {
                            id,
                            handle,
                            start_pointer: xf.pos_to_chart_point(p, params.digits),
                            original: orig,
                        });
                    } else {
                        state.drag_mode = DragMode::Plot;
                    }
                    state.trade_drag = None;
                    state.alarm_drag = None;
                } else {
                    state.drag_mode = DragMode::Plot;
                    state.trade_drag = None;
                    state.alarm_drag = None;
                    state.drawings.active_drag = None;
                }
            } else {
                state.drag_mode = DragMode::None;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            }
        } else {
            state.drag_mode = DragMode::None;
            state.trade_drag = None;
            state.alarm_drag = None;
            state.drawings.active_drag = None;
        }
    } else if !response.dragged() {
        if let Some(td) = state.trade_drag.take() {
            if let Some((ticket, sl, tp)) = commit_trade_drag(&td, params.digits) {
                if td.is_order {
                    out.modify_order = Some((ticket, td.open_price, sl, tp));
                } else {
                    out.modify_position = Some((ticket, sl, tp));
                }
            }
        }
        if let Some(ad) = state.alarm_drag.take() {
            let eps = 10.0_f64.powi(-(params.digits as i32)) * 0.5;
            let p = round_price(ad.preview_price, params.digits);
            if (p - ad.orig_price).abs() >= eps {
                out.move_alert = Some((ad.alert_id, p));
            }
        }
        if state.drag_mode == DragMode::Drawing {
            if let Some(xf) = prev_xf.as_ref() {
                let mut completed_drawing: Option<ChartDrawing> = None;
                let mut next_pending: Option<PendingDrawing> = None;
                match state.drawings.pending.take() {
                    Some(PendingDrawing::Brush { points }) => {
                        if points.len() >= 2 {
                            let id = state.drawings.alloc_id();
                            completed_drawing = Some(ChartDrawing {
                                id,
                                color: DrawingTool::Brush.color(),
                                geometry: DrawingGeometry::Brush { points },
                            });
                        }
                    }
                    Some(PendingDrawing::TwoPoint {
                        tool,
                        p1,
                        p2,
                        drag_gesture: true,
                    }) => {
                        let dist = xf.chart_point_to_pos(p1).distance(xf.chart_point_to_pos(p2));
                        if dist > 8.0 {
                            if let Some(geometry) = build_two_point_geometry(tool, p1, p2) {
                                let id = state.drawings.alloc_id();
                                completed_drawing = Some(ChartDrawing {
                                    id,
                                    color: tool.color(),
                                    geometry,
                                });
                            }
                        } else {
                            next_pending = Some(PendingDrawing::TwoPoint {
                                tool,
                                p1,
                                p2,
                                drag_gesture: false,
                            });
                        }
                    }
                    Some(PendingDrawing::Channel {
                        p1,
                        p2,
                        p3_offset,
                        stage: 1,
                        drag_gesture: true,
                    }) => {
                        let dist = xf.chart_point_to_pos(p1).distance(xf.chart_point_to_pos(p2));
                        if dist > 8.0 {
                            next_pending = Some(PendingDrawing::Channel {
                                p1,
                                p2,
                                p3_offset,
                                stage: 2,
                                drag_gesture: false,
                            });
                        } else {
                            next_pending = Some(PendingDrawing::Channel {
                                p1,
                                p2,
                                p3_offset,
                                stage: 1,
                                drag_gesture: false,
                            });
                        }
                    }
                    other => next_pending = other,
                }
                if let Some(d) = completed_drawing {
                    state.drawings.add_drawing(params.symbol, d);
                } else {
                    state.drawings.pending = next_pending;
                }
            }
            if let (Some(m), Some(xf)) = (state.drawings.measure.as_mut(), prev_xf.as_ref()) {
                if m.active
                    && xf
                        .chart_point_to_pos(m.p1)
                        .distance(xf.chart_point_to_pos(m.p2))
                        > 8.0
                {
                    m.active = false;
                }
            }
            state.drawings.active_drag = None;
        }
        state.drag_mode = DragMode::None;
    }

    // Cursor hints for axes, '+' alert button, SL/TP trade lines, alarms, drawings, plot hover crosshair, and panning
    if state.drag_mode == DragMode::None && hovered_plus_rect.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    } else if state.drag_mode == DragMode::PriceAxis
        || (state.drag_mode == DragMode::None && hover_pos.is_some_and(|p| price_axis_rect.contains(p)))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    } else if state.drag_mode == DragMode::TimeAxis
        || (state.drag_mode == DragMode::None && hover_pos.is_some_and(|p| time_axis_rect.contains(p)))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    } else if state.drag_mode == DragMode::TradeLine
        || state.drag_mode == DragMode::AlarmLine
        || (state.drag_mode == DragMode::None && (hovered_trade_line.is_some() || hovered_alarm_line.is_some()))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    } else if state.drag_mode == DragMode::Drawing {
        if state.drawings.active_drag.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    } else if state.drag_mode == DragMode::None && hovered_drawing.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    } else if state.drag_mode == DragMode::Plot {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if state.drag_mode == DragMode::None && hover_pos.is_some_and(|p| plot_rect.contains(p)) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }

    let visible_bars_f = plot_rect.width() / state.bar_spacing.max(1.0);
    // Allow shifting the chart all the way across the viewport in either direction while keeping >= 2 bars visible.
    let min_scroll = -(visible_bars_f - 2.0).max(25.0);
    let max_scroll = (n as f32 - 2.0).max(0.0);

    // Bottom time-axis drag (horizontal zoom) & Plot horizontal pan
    if response.dragged() {
        let delta = response.drag_delta();
        match state.drag_mode {
            DragMode::Plot => {
                state.right_offset_bars += delta.x / state.bar_spacing.max(1.0);
                state.right_offset_bars = state.right_offset_bars.clamp(min_scroll, max_scroll);
            }
            DragMode::TimeAxis => {
                let factor = (1.0 + delta.x * 0.008).clamp(0.6, 1.6);
                state.bar_spacing = (state.bar_spacing * factor).clamp(2.5, 42.0);
            }
            DragMode::PriceAxis
            | DragMode::TradeLine
            | DragMode::AlarmLine
            | DragMode::Drawing
            | DragMode::None => {}
        }
    }

    if response.double_clicked() {
        if hover_pos.is_some_and(|p| price_axis_rect.contains(p)) {
            state.auto_price_scale = true;
        } else if hover_pos.is_some_and(|p| time_axis_rect.contains(p)) {
            state.bar_spacing = 9.0;
            state.right_offset_bars = -4.0;
        } else {
            state.right_offset_bars = -4.0;
            state.auto_price_scale = true;
        }
    }

    if response.clicked() && hover_pos.is_some_and(|p| corner_rect.contains(p)) {
        state.auto_price_scale = !state.auto_price_scale;
    }

    if let Some(pos) = hover_pos {
        if plot_rect.contains(pos) {
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.1 {
                let old_spacing = state.bar_spacing;
                let factor = (1.0 + scroll_y * 0.0025).clamp(0.75, 1.35);
                let new_spacing = (old_spacing * factor).clamp(2.5, 42.0);
                if (new_spacing - old_spacing).abs() > 0.001 {
                    let dist_from_right_px = plot_rect.max.x - pos.x;
                    let bars_from_right_old = dist_from_right_px / old_spacing;
                    let bars_from_right_new = dist_from_right_px / new_spacing;
                    state.right_offset_bars += bars_from_right_old - bars_from_right_new;
                    state.bar_spacing = new_spacing;
                }
            }
        }
    }

    let visible_bars_f = plot_rect.width() / state.bar_spacing.max(1.0);
    let min_scroll = -(visible_bars_f - 2.0).max(25.0);
    state.right_offset_bars = state.right_offset_bars.clamp(min_scroll, max_scroll);
    let right_idx_f = (n as f32 - 1.0) - state.right_offset_bars;
    let left_idx_f = right_idx_f - visible_bars_f;

    let start_idx = (left_idx_f.floor() as isize).max(0) as usize;
    let end_idx = ((right_idx_f.ceil() as isize) + 1).clamp(0, n as isize) as usize;
    out.need_more = start_idx < 25;

    if start_idx >= end_idx {
        return out;
    }

    let bar_x = |idx: usize| -> f32 {
        bar_x_signed(plot_rect, right_idx_f, state.bar_spacing, idx as isize)
    };

    // Visible price range (auto-scale baseline)
    let mut auto_min_p = f64::MAX;
    let mut auto_max_p = f64::MIN;
    let mut max_vol = 1_u64;
    for b in &params.bars[start_idx..end_idx] {
        auto_min_p = auto_min_p.min(b.low);
        auto_max_p = auto_max_p.max(b.high);
        max_vol = max_vol.max(b.volume);
    }

    let ema20 = if params.show_ema20 {
        Some(compute_ema(params.bars, 20))
    } else {
        None
    };
    let ema50 = if params.show_ema50 {
        Some(compute_ema(params.bars, 50))
    } else {
        None
    };

    if let Some(ref e20) = ema20 {
        for v in e20[start_idx..end_idx].iter().flatten() {
            auto_min_p = auto_min_p.min(*v);
            auto_max_p = auto_max_p.max(*v);
        }
    }
    if let Some(ref e50) = ema50 {
        for v in e50[start_idx..end_idx].iter().flatten() {
            auto_min_p = auto_min_p.min(*v);
            auto_max_p = auto_max_p.max(*v);
        }
    }

    let raw_span = (auto_max_p - auto_min_p).max(10.0_f64.powi(-(params.digits as i32)) * 10.0);
    auto_min_p -= raw_span * 0.12;
    auto_max_p += raw_span * 0.08;

    // Apply right price-axis vertical drag scaling and unlocked vertical panning
    if response.dragged() {
        let dy = response.drag_delta().y;
        if state.drag_mode == DragMode::PriceAxis && dy.abs() > 0.01 {
            if state.auto_price_scale {
                state.auto_price_scale = false;
                state.manual_min_price = auto_min_p;
                state.manual_max_price = auto_max_p;
            }
            let mid = (state.manual_min_price + state.manual_max_price) * 0.5;
            let half = ((state.manual_max_price - state.manual_min_price) * 0.5).max(1e-9);
            let scale = (1.0 + dy as f64 * 0.008).clamp(0.5, 2.0);
            let min_half = 10.0_f64.powi(-(params.digits as i32)) * 4.0;
            let new_half = (half * scale).max(min_half);
            state.manual_min_price = mid - new_half;
            state.manual_max_price = mid + new_half;
        } else if state.drag_mode == DragMode::Plot && !state.auto_price_scale && dy.abs() > 0.01 {
            let cur_span = state.manual_max_price - state.manual_min_price;
            let shift = (dy as f64 / plot_rect.height().max(1.0) as f64) * cur_span;
            state.manual_min_price += shift;
            state.manual_max_price += shift;
        }
    }

    let (min_p, max_p) = if state.auto_price_scale {
        (auto_min_p, auto_max_p)
    } else {
        (state.manual_min_price, state.manual_max_price)
    };
    state.last_min_price = min_p;
    state.last_max_price = max_p;
    state.last_right_idx_f = right_idx_f;
    let span = (max_p - min_p).max(1e-9);

    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot_rect.max.y - ratio * plot_rect.height()
    };
    let y_to_price = |y: f32| -> f64 {
        let ratio = ((plot_rect.max.y - y) / plot_rect.height().max(1.0)) as f64;
        min_p + ratio * span
    };

    let cur_xf = ChartTransform {
        plot_rect,
        bars: params.bars,
        timeframe: params.timeframe,
        right_idx_f,
        bar_spacing: state.bar_spacing,
        min_p,
        max_p,
    };

    // Update live TradeLine drag, AlarmLine drag, Drawing drag, Pending preview, and Measure preview
    if state.drag_mode == DragMode::TradeLine && response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos().or(hover_pos) {
            if let Some(td) = state.trade_drag.as_mut() {
                let clamped_y = pointer.y.clamp(plot_rect.min.y, plot_rect.max.y);
                td.preview_price = round_price(y_to_price(clamped_y), params.digits);
            }
        }
    } else if state.drag_mode == DragMode::AlarmLine && response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos().or(hover_pos) {
            if let Some(ad) = state.alarm_drag.as_mut() {
                let clamped_y = pointer.y.clamp(plot_rect.min.y, plot_rect.max.y);
                ad.preview_price = round_price(y_to_price(clamped_y), params.digits);
            }
        }
    } else if let Some(pointer) = response.interact_pointer_pos().or(hover_pos) {
        let clamped = Pos2::new(
            pointer.x.clamp(plot_rect.min.x, plot_rect.max.x),
            pointer.y.clamp(plot_rect.min.y, plot_rect.max.y),
        );
        let pt = cur_xf.pos_to_chart_point(clamped, params.digits);

        if state.drag_mode == DragMode::Drawing && response.dragged() {
            if let Some(drag) = state.drawings.active_drag.as_ref() {
                if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
                    if let Some(item) = list.iter_mut().find(|d| d.id == drag.id) {
                        apply_drawing_drag(
                            &mut item.geometry,
                            &drag.original,
                            drag.handle,
                            drag.start_pointer,
                            pt,
                        );
                    }
                }
            }
        }

        match state.drawings.pending.as_mut() {
            Some(PendingDrawing::TwoPoint { p2, .. }) => {
                *p2 = pt;
            }
            Some(PendingDrawing::Channel {
                p1,
                p2,
                p3_offset,
                stage,
                ..
            }) => {
                if *stage == 1 {
                    *p2 = pt;
                } else {
                    *p3_offset = pt.price - line_price_at(*p1, *p2, pt.time);
                }
            }
            Some(PendingDrawing::Brush { points }) if response.dragged() => {
                let add = points
                    .last()
                    .map(|last| cur_xf.chart_point_to_pos(*last).distance(clamped) >= 3.0)
                    .unwrap_or(true);
                if add {
                    points.push(pt);
                }
            }
            _ => {}
        }

        if let Some(m) = state.drawings.measure.as_mut().filter(|m| m.active) {
            m.p2 = pt;
        }
    }

    let plot_painter = painter.with_clip_rect(plot_rect);

    // Horizontal grid & right price labels
    let grid_color = pal.chart_grid;
    let text_muted = pal.axis_text;
    let step = nice_step(span, 7);
    let first_grid = (min_p / step).ceil() * step;
    let mut g = first_grid;
    let mut guard = 0;
    while g <= max_p && guard < 20 {
        let y = price_to_y(g);
        if y >= plot_rect.min.y + 8.0 && y <= plot_rect.max.y - 8.0 {
            if params.show_grid {
                plot_painter.line_segment(
                    [Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)],
                    Stroke::new(1.0, grid_color),
                );
            }
            painter.text(
                Pos2::new(plot_rect.max.x + 5.0, y),
                Align2::LEFT_CENTER,
                fmt_price(g, params.digits),
                FontId::monospace(12.0),
                text_muted,
            );
        }
        g += step;
        guard += 1;
    }

    // Vertical grid & bottom time labels (extending into future space past the last bar)
    let min_label_px = 95.0;
    let idx_step = ((min_label_px / state.bar_spacing).ceil() as isize).max(1);
    let vis_start_idx = left_idx_f.floor() as isize;
    let vis_end_idx = (right_idx_f.ceil() as isize) + 1;
    let mut idx = vis_start_idx.div_euclid(idx_step) * idx_step;
    while idx <= vis_end_idx {
        let x = bar_x_signed(plot_rect, right_idx_f, state.bar_spacing, idx);
        if x >= plot_rect.min.x && x <= plot_rect.max.x {
            if params.show_grid {
                plot_painter.line_segment(
                    [Pos2::new(x, plot_rect.min.y), Pos2::new(x, plot_rect.max.y)],
                    Stroke::new(1.0, grid_color),
                );
            }
            if x >= plot_rect.min.x + 25.0 && x <= plot_rect.max.x - 25.0 {
                if let Some(ts) = bar_time_signed(params.bars, params.timeframe, idx) {
                    painter.text(
                        Pos2::new(x, plot_rect.max.y + 12.0),
                        Align2::CENTER_CENTER,
                        fmt_time(ts, params.timeframe),
                        FontId::monospace(10.0),
                        text_muted,
                    );
                }
            }
        }
        idx += idx_step;
    }

    let up_color = pal.up_candle;
    let down_color = pal.down_candle;
    let body_w = (state.bar_spacing * 0.68).clamp(1.5, 24.0);

    // Volume histogram at bottom 18%
    if params.show_volume {
        let vol_max_h = plot_rect.height() * 0.18;
        for i in start_idx..end_idx {
            let b = &params.bars[i];
            let x = bar_x(i);
            let h = (b.volume as f32 / max_vol as f32) * vol_max_h;
            let base = if b.close >= b.open { up_color } else { down_color };
            let color = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 58);
            plot_painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(x - body_w * 0.5, plot_rect.max.y - h),
                    Pos2::new(x + body_w * 0.5, plot_rect.max.y),
                ),
                0.0,
                color,
            );
        }
    }

    // Price series (Bars / Candlesticks / Line) + geometry for progressive label transparency
    let mut candle_shapes: Vec<(Rect, f32)> = Vec::with_capacity(end_idx.saturating_sub(start_idx) * 2);
    match params.chart_style {
        ChartStyle::Candlesticks => {
            for i in start_idx..end_idx {
                let b = &params.bars[i];
                let x = bar_x(i);
                let color = if b.close >= b.open { up_color } else { down_color };
                let y_high = price_to_y(b.high);
                let y_low = price_to_y(b.low);
                let y_open = price_to_y(b.open);
                let y_close = price_to_y(b.close);

                let wick_min_y = y_high.min(y_low);
                let wick_max_y = y_high.max(y_low);
                plot_painter.line_segment(
                    [Pos2::new(x, y_high), Pos2::new(x, y_low)],
                    Stroke::new(1.0, color),
                );
                let top = y_open.min(y_close);
                let bot = y_open.max(y_close).max(top + 1.2);
                let body_rect = Rect::from_min_max(
                    Pos2::new(x - body_w * 0.5, top),
                    Pos2::new(x + body_w * 0.5, bot),
                );
                plot_painter.rect_filled(body_rect, 0.0, color);
                candle_shapes.push((body_rect, 1.0));
                if wick_min_y < top {
                    candle_shapes.push((
                        Rect::from_min_max(Pos2::new(x - 1.5, wick_min_y), Pos2::new(x + 1.5, top)),
                        0.45,
                    ));
                }
                if wick_max_y > bot {
                    candle_shapes.push((
                        Rect::from_min_max(Pos2::new(x - 1.5, bot), Pos2::new(x + 1.5, wick_max_y)),
                        0.45,
                    ));
                }
            }
        }
        ChartStyle::Bars => {
            let tick_w = (body_w * 0.48).max(2.0);
            for i in start_idx..end_idx {
                let b = &params.bars[i];
                let x = bar_x(i);
                let color = if b.close >= b.open { up_color } else { down_color };
                let y_high = price_to_y(b.high);
                let y_low = price_to_y(b.low);
                let y_open = price_to_y(b.open);
                let y_close = price_to_y(b.close);
                let stroke = Stroke::new(1.2, color);
                plot_painter.line_segment([Pos2::new(x, y_high), Pos2::new(x, y_low)], stroke);
                plot_painter.line_segment([Pos2::new(x - tick_w, y_open), Pos2::new(x, y_open)], stroke);
                plot_painter.line_segment([Pos2::new(x, y_close), Pos2::new(x + tick_w, y_close)], stroke);
                candle_shapes.push((
                    Rect::from_min_max(
                        Pos2::new(x - tick_w, y_high.min(y_low)),
                        Pos2::new(x + tick_w, y_high.max(y_low)),
                    ),
                    0.75,
                ));
            }
        }
        ChartStyle::Line => {
            let mut pts = Vec::with_capacity(end_idx - start_idx);
            for i in start_idx..end_idx {
                let p = Pos2::new(bar_x(i), price_to_y(params.bars[i].close));
                if let Some(&prev) = pts.last() {
                    let seg = Rect::from_two_pos(prev, p).expand(2.0);
                    candle_shapes.push((seg, 0.70));
                }
                pts.push(p);
            }
            if pts.len() >= 2 {
                plot_painter.line(pts, Stroke::new(1.7, pal.line_series));
            }
        }
    }

    // EMA overlays
    let draw_ema_line = |vals: &[Option<f64>], color: Color32| {
        let mut pts = Vec::with_capacity(end_idx - start_idx);
        for (offset, val_opt) in vals[start_idx..end_idx].iter().enumerate() {
            if let Some(val) = val_opt {
                pts.push(Pos2::new(bar_x(start_idx + offset), price_to_y(*val)));
            } else if pts.len() >= 2 {
                plot_painter.line(std::mem::take(&mut pts), Stroke::new(1.4, color));
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            plot_painter.line(pts, Stroke::new(1.4, color));
        }
    };
    if let Some(ref e20) = ema20 {
        draw_ema_line(e20, pal.ema20);
    }
    if let Some(ref e50) = ema50 {
        draw_ema_line(e50, pal.ema50);
    }

    // User drawings (Trend lines, Rays, H/V lines, Channels, Fibs, Rectangles, Brush, Measure)
    render_all_drawings(
        &plot_painter,
        &painter,
        full_rect,
        &state.drawings,
        params.symbol,
        params.digits,
        &cur_xf,
        params.theme,
    );

    // Price lines for positions, SL/TP, and pending orders
    let placed_label_rects = std::cell::RefCell::new(Vec::<Rect>::new());
    let draw_tagged_line = |price: f64, color: Color32, dashed: bool, thickness: f32, label: String| {
        if price <= 0.0 || price < min_p || price > max_p {
            return;
        }
        let y = price_to_y(price);
        let stroke = Stroke::new(thickness, color);
        if dashed {
            draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, y, stroke);
        } else {
            plot_painter.line_segment(
                [Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)],
                stroke,
            );
        }
        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 1.0, y - 10.0),
            Pos2::new(full_rect.max.x, y + 10.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(3), color);
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            fmt_price(price, params.digits),
            FontId::monospace(12.0),
            contrast_text(color),
        );
        let size_galley = plot_painter.layout_no_wrap(label.clone(), FontId::proportional(13.0), color);
        let pill_rect = resolve_right_label_rect(
            plot_rect,
            y,
            size_galley.size(),
            &mut placed_label_rects.borrow_mut(),
        );
        let opacity = candle_overlap_opacity(pill_rect, &candle_shapes);
        let text_color = if opacity < 0.999 {
            color.linear_multiply(opacity)
        } else {
            color
        };
        let galley = if opacity < 0.999 {
            plot_painter.layout_no_wrap(label, FontId::proportional(13.0), text_color)
        } else {
            size_galley
        };
        plot_painter.rect_filled(pill_rect, CornerRadius::same(4), pal.hud_bg.linear_multiply(opacity));
        plot_painter.rect_stroke(
            pill_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, color.linear_multiply(0.75 * opacity)),
            egui::StrokeKind::Inside,
        );
        let text_pos = Pos2::new(
            pill_rect.min.x + 6.0,
            pill_rect.center().y - galley.size().y * 0.5,
        );
        plot_painter.galley(text_pos, galley, text_color);
    };

    if params.show_trade_lines {
        let sl_color = pal.sl_line;
        let tp_color = pal.tp_line;
        let drag_eps = 10.0_f64.powi(-(params.digits as i32)) * 0.5;

        let draw_stops_and_preview =
            |_ticket: u64,
             sl: f64,
             tp: f64,
             spec: TradeLineSpec,
             active_drag: Option<TradeDragState>,
             hovered: Option<TradeDragState>| {
                let sl_label = |price: f64, preview: bool| {
                    format_stop_line_label(
                        "SL",
                        price,
                        preview,
                        params.digits,
                        spec,
                        params.hide_sensitive_info,
                    )
                };
                let tp_label = |price: f64, preview: bool| {
                    format_stop_line_label(
                        "TP",
                        price,
                        preview,
                        params.digits,
                        spec,
                        params.hide_sensitive_info,
                    )
                };
                match active_drag {
                    Some(td) if td.kind == TradeDragKind::Sl => {
                        draw_tagged_line(
                            td.preview_price,
                            sl_color,
                            true,
                            1.8,
                            sl_label(td.preview_price, true),
                        );
                        if tp > 0.0 {
                            draw_tagged_line(tp, tp_color, true, 1.0, tp_label(tp, false));
                        }
                    }
                    Some(td) if td.kind == TradeDragKind::Tp => {
                        if sl > 0.0 {
                            draw_tagged_line(sl, sl_color, true, 1.0, sl_label(sl, false));
                        }
                        draw_tagged_line(
                            td.preview_price,
                            tp_color,
                            true,
                            1.8,
                            tp_label(td.preview_price, true),
                        );
                    }
                    Some(td) if td.kind == TradeDragKind::FromEntry => {
                        if sl > 0.0 {
                            draw_tagged_line(sl, sl_color, true, 1.0, sl_label(sl, false));
                        }
                        if tp > 0.0 {
                            draw_tagged_line(tp, tp_color, true, 1.0, tp_label(tp, false));
                        }
                        if (td.preview_price - td.open_price).abs() >= drag_eps {
                            let is_tp = if td.is_buy {
                                td.preview_price > td.open_price
                            } else {
                                td.preview_price < td.open_price
                            };
                            let (preview_color, kind_tag) = if is_tp {
                                (tp_color, "SET TP")
                            } else {
                                (sl_color, "SET SL")
                            };
                            let pnl = estimate_price_pnl(
                                spec.open_price,
                                td.preview_price,
                                spec.is_buy,
                                spec.volume,
                                spec.tick_value,
                                spec.tick_size,
                                spec.live_price,
                                spec.live_profit,
                            );
                            let pnl_badge = format_pnl_badge(pnl, params.hide_sensitive_info);
                            draw_tagged_line(
                                td.preview_price,
                                preview_color,
                                true,
                                1.8,
                                format!(
                                    "{kind_tag} ({}){}",
                                    fmt_price(td.preview_price, params.digits),
                                    pnl_badge
                                ),
                            );
                        }
                    }
                    _ => {
                        if sl > 0.0 {
                            let sl_thick = if hovered.is_some_and(|td| td.kind == TradeDragKind::Sl) {
                                1.8
                            } else {
                                1.0
                            };
                            draw_tagged_line(sl, sl_color, true, sl_thick, sl_label(sl, false));
                        }
                        if tp > 0.0 {
                            let tp_thick = if hovered.is_some_and(|td| td.kind == TradeDragKind::Tp) {
                                1.8
                            } else {
                                1.0
                            };
                            draw_tagged_line(tp, tp_color, true, tp_thick, tp_label(tp, false));
                        }
                    }
                }
            };

        for pos in params.positions {
            if pos.symbol != params.symbol {
                continue;
            }
            let active_drag = state.trade_drag.filter(|td| !td.is_order && td.ticket == pos.ticket);
            let hovered = hovered_trade_line.filter(|td| !td.is_order && td.ticket == pos.ticket);

            let c = if pos.side == "BUY" { up_color } else { down_color };
            let entry_thick = if hovered.is_some_and(|td| td.kind == TradeDragKind::FromEntry) {
                2.0
            } else {
                1.0
            };
            draw_tagged_line(
                pos.open_price,
                c,
                false,
                entry_thick,
                format_position_line_label(pos, params.hide_sensitive_info),
            );
            let spec = TradeLineSpec {
                open_price: pos.open_price,
                is_buy: pos.side.eq_ignore_ascii_case("BUY"),
                volume: pos.volume,
                tick_value: pos.tick_value,
                tick_size: pos.tick_size,
                live_price: Some(pos.current_price),
                live_profit: Some(pos.profit),
            };
            draw_stops_and_preview(pos.ticket, pos.sl, pos.tp, spec, active_drag, hovered);
        }
        for ord in params.orders {
            if ord.symbol != params.symbol {
                continue;
            }
            let active_drag = state.trade_drag.filter(|td| td.is_order && td.ticket == ord.ticket);
            let hovered = hovered_trade_line.filter(|td| td.is_order && td.ticket == ord.ticket);
            let entry_thick = if hovered.is_some_and(|td| td.kind == TradeDragKind::FromEntry) {
                2.0
            } else {
                1.0
            };
            draw_tagged_line(
                ord.price,
                pal.pending_order,
                true,
                entry_thick,
                format_order_line_label(ord, params.hide_sensitive_info),
            );
            let spec = TradeLineSpec {
                open_price: ord.price,
                is_buy: ord.order_type.to_uppercase().contains("BUY"),
                volume: ord.volume,
                tick_value: ord.tick_value,
                tick_size: ord.tick_size,
                live_price: None,
                live_profit: None,
            };
            draw_stops_and_preview(ord.ticket, ord.sl, ord.tp, spec, active_drag, hovered);
        }
    }

    // Draggable price alarm lines
    for a in params.alerts {
        if !a.symbol.eq_ignore_ascii_case(params.symbol)
            || a.condition == AlertCondition::SpreadGte
            || a.value <= 0.0
        {
            continue;
        }
        let active_drag = state.alarm_drag.filter(|ad| ad.alert_id == a.id);
        let hovered = hovered_alarm_line.is_some_and(|ad| ad.alert_id == a.id);
        let display_price = active_drag.map(|ad| ad.preview_price).unwrap_or(a.value);
        if display_price < min_p || display_price > max_p {
            continue;
        }
        let y = price_to_y(display_price);
        let col = if a.enabled || active_drag.is_some() {
            pal.warn_fg
        } else {
            pal.muted_fg
        };
        let thick = if active_drag.is_some() || hovered { 1.8 } else { 1.1 };
        draw_dashed_hline(&plot_painter, plot_rect.min.x, plot_rect.max.x, y, Stroke::new(thick, col));

        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 2.0, y - 8.0),
            Pos2::new(full_rect.max.x - 2.0, y + 8.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(3), col);
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            fmt_price(display_price, params.digits),
            FontId::monospace(9.5),
            contrast_text(col),
        );

        let tag = if let Some(ad) = active_drag {
            format!("Alarm -> {}", fmt_price(ad.preview_price, params.digits))
        } else if a.enabled {
            format!("Alarm {} {}", a.condition.label(), fmt_price(display_price, params.digits))
        } else {
            format!("Alarm (Paused) {}", fmt_price(display_price, params.digits))
        };
        plot_painter.text(
            Pos2::new((plot_rect.max.x - 26.0).max(plot_rect.min.x + 8.0), y - 6.0),
            Align2::RIGHT_BOTTOM,
            tag,
            FontId::proportional(10.0),
            col,
        );
    }

    // Live Bid line
    if let Some(tk) = params.latest_tick {
        if tk.bid >= min_p && tk.bid <= max_p {
            let y = price_to_y(tk.bid);
            draw_dashed_hline(
                &plot_painter,
                plot_rect.min.x,
                plot_rect.max.x,
                y,
                Stroke::new(1.0, pal.bid_line),
            );
            let show_countdown = y + 26.0 <= plot_rect.max.y;
            let box_bottom = if show_countdown { y + 26.0 } else { y + 10.0 };
            let badge_rect = Rect::from_min_max(
                Pos2::new(plot_rect.max.x + 1.0, y - 10.0),
                Pos2::new(full_rect.max.x, box_bottom),
            );
            painter.rect_filled(badge_rect, CornerRadius::same(3), pal.bid_badge_bg);
            painter.text(
                Pos2::new(badge_rect.center().x, y),
                Align2::CENTER_CENTER,
                fmt_price(tk.bid, params.digits),
                FontId::monospace(12.0),
                pal.bid_badge_fg,
            );
            if show_countdown {
                let rem_sec = candle_countdown_seconds(
                    params.timeframe,
                    params.bars.last().map(|b| b.time),
                    params.server_now_sec,
                );
                let cd_text = format_candle_countdown(params.timeframe, rem_sec);
                let cd_font = if cd_text.len() > 8 { 10.5 } else { 11.5 };
                painter.text(
                    Pos2::new(badge_rect.center().x, y + 16.0),
                    Align2::CENTER_CENTER,
                    cd_text,
                    FontId::monospace(cd_font),
                    pal.bid_badge_fg,
                );
            }
        }
    }

    // Crosshair + synced crosshair + hovered candle lookup + '+' alarm button left of price
    let mut hud_bar = params.bars.last().copied();
    let mut own_plot_hover = false;
    if state.drag_mode != DragMode::TradeLine && state.drag_mode != DragMode::AlarmLine {
        if let Some(pos) = hover_pos {
            let in_plot = plot_rect.contains(pos);
            let in_price_axis = state.drag_mode == DragMode::None && price_axis_rect.contains(pos);
            if in_plot || in_price_axis {
                let ch_stroke = Stroke::new(1.0, pal.crosshair_stroke);
                if in_plot {
                    own_plot_hover = true;
                    let rel_idx = ((pos.x - plot_rect.max.x) / state.bar_spacing + right_idx_f + 0.5).round() as isize;
                    if rel_idx >= 0 && (rel_idx as usize) < n {
                        hud_bar = Some(params.bars[rel_idx as usize]);
                    }
                    let snap_x = bar_x_signed(plot_rect, right_idx_f, state.bar_spacing, rel_idx)
                        .clamp(plot_rect.min.x, plot_rect.max.x);
                    plot_painter.line_segment(
                        [Pos2::new(snap_x, plot_rect.min.y), Pos2::new(snap_x, plot_rect.max.y)],
                        ch_stroke,
                    );
                    if let Some(ts) = bar_time_signed(params.bars, params.timeframe, rel_idx) {
                        let badge_cx = snap_x.clamp(
                            plot_rect.min.x + 46.0,
                            (plot_rect.max.x - 46.0).max(plot_rect.min.x + 46.0),
                        );
                        let time_badge = Rect::from_min_max(
                            Pos2::new(badge_cx - 46.0, plot_rect.max.y + 2.0),
                            Pos2::new(badge_cx + 46.0, full_rect.max.y - 2.0),
                        );
                        painter.rect_filled(time_badge, CornerRadius::same(3), pal.crosshair_badge_bg);
                        painter.text(
                            time_badge.center(),
                            Align2::CENTER_CENTER,
                            fmt_time(ts, params.timeframe),
                            FontId::monospace(9.5),
                            pal.crosshair_badge_fg,
                        );
                        let p_hover_exact = round_price(y_to_price(pos.y), params.digits);
                        out.hovered_crosshair = Some(SharedCrosshair {
                            source_pane_id: params.pane_id,
                            symbol: params.symbol.to_string(),
                            time: ts,
                            price: p_hover_exact,
                        });
                    }
                }

                let plus_rect = plus_button_rect(plot_rect, pos.y);
                let hline_end_x = (plus_rect.min.x - 2.0).max(plot_rect.min.x);
                plot_painter.line_segment(
                    [Pos2::new(plot_rect.min.x, pos.y), Pos2::new(hline_end_x, pos.y)],
                    ch_stroke,
                );

                let p_hover = y_to_price(pos.y);
                let p_badge = Rect::from_min_max(
                    Pos2::new(plot_rect.max.x + 1.0, pos.y - 10.0),
                    Pos2::new(full_rect.max.x, pos.y + 10.0),
                );
                painter.rect_filled(p_badge, CornerRadius::same(3), pal.crosshair_badge_bg);
                painter.text(
                    p_badge.center(),
                    Align2::CENTER_CENTER,
                    fmt_price(p_hover, params.digits),
                    FontId::monospace(12.0),
                    pal.crosshair_badge_fg,
                );

                let plus_hovered = hovered_plus_rect.is_some();
                let plus_bg = if plus_hovered {
                    pal.warn_fg
                } else {
                    pal.crosshair_badge_bg
                };
                let plus_fg = if plus_hovered {
                    contrast_text(plus_bg)
                } else {
                    pal.crosshair_badge_fg
                };
                painter.rect_filled(plus_rect, CornerRadius::same(3), plus_bg);
                let pc = plus_rect.center();
                painter.line_segment(
                    [Pos2::new(pc.x - 4.0, pc.y), Pos2::new(pc.x + 4.0, pc.y)],
                    Stroke::new(1.5, plus_fg),
                );
                painter.line_segment(
                    [Pos2::new(pc.x, pc.y - 4.0), Pos2::new(pc.x, pc.y + 4.0)],
                    Stroke::new(1.5, plus_fg),
                );
                if plus_hovered {
                    let hint_rect = Rect::from_min_max(
                        Pos2::new((plus_rect.min.x - 66.0).max(plot_rect.min.x + 2.0), plus_rect.min.y),
                        Pos2::new(plus_rect.min.x - 3.0, plus_rect.max.y),
                    );
                    painter.rect_filled(hint_rect, CornerRadius::same(3), pal.crosshair_badge_bg);
                    painter.text(
                        hint_rect.center(),
                        Align2::CENTER_CENTER,
                        "Add Alarm",
                        FontId::proportional(9.5),
                        pal.crosshair_badge_fg,
                    );
                }
            }
        }
    }

    if !own_plot_hover {
        if let Some(synced) = params.synced_crosshair {
            if synced.source_pane_id != params.pane_id {
                let ch_stroke = Stroke::new(1.0, pal.crosshair_stroke);
                let sync_x = cur_xf.time_to_x(synced.time);
                if sync_x >= plot_rect.min.x && sync_x <= plot_rect.max.x {
                    plot_painter.line_segment(
                        [Pos2::new(sync_x, plot_rect.min.y), Pos2::new(sync_x, plot_rect.max.y)],
                        ch_stroke,
                    );
                    let badge_cx = sync_x.clamp(
                        plot_rect.min.x + 46.0,
                        (plot_rect.max.x - 46.0).max(plot_rect.min.x + 46.0),
                    );
                    let time_badge = Rect::from_min_max(
                        Pos2::new(badge_cx - 46.0, plot_rect.max.y + 2.0),
                        Pos2::new(badge_cx + 46.0, full_rect.max.y - 2.0),
                    );
                    painter.rect_filled(time_badge, CornerRadius::same(3), pal.crosshair_badge_bg);
                    painter.text(
                        time_badge.center(),
                        Align2::CENTER_CENTER,
                        fmt_time(synced.time, params.timeframe),
                        FontId::monospace(9.5),
                        pal.crosshair_badge_fg,
                    );
                }
                if should_show_synced_horizontal(synced, params.symbol) {
                    let sync_y = price_to_y(synced.price);
                    if sync_y >= plot_rect.min.y && sync_y <= plot_rect.max.y {
                        plot_painter.line_segment(
                            [Pos2::new(plot_rect.min.x, sync_y), Pos2::new(plot_rect.max.x, sync_y)],
                            ch_stroke,
                        );
                        let p_badge = Rect::from_min_max(
                            Pos2::new(plot_rect.max.x + 1.0, sync_y - 10.0),
                            Pos2::new(full_rect.max.x, sync_y + 10.0),
                        );
                        painter.rect_filled(p_badge, CornerRadius::same(3), pal.crosshair_badge_bg);
                        painter.text(
                            p_badge.center(),
                            Align2::CENTER_CENTER,
                            fmt_price(synced.price, params.digits),
                            FontId::monospace(12.0),
                            pal.crosshair_badge_fg,
                        );
                    }
                }
            }
        }
    }

    // Top-left OHLCV HUD
    let hud_rect = Rect::from_min_size(
        Pos2::new(plot_rect.min.x + 10.0, plot_rect.min.y + 10.0),
        Vec2::new(470.0_f32.min(plot_rect.width() - 20.0), 42.0),
    );
    painter.rect_filled(
        hud_rect,
        CornerRadius::same(6),
        pal.hud_bg,
    );
    painter.rect_stroke(
        hud_rect,
        CornerRadius::same(6),
        Stroke::new(1.0, pal.hud_border),
        egui::StrokeKind::Inside,
    );

    let spread_txt = params
        .latest_tick
        .filter(|t| t.ask > 0.0 && t.bid > 0.0)
        .map(|t| {
            let pts = ((t.ask - t.bid) * 10.0_f64.powi(params.digits as i32)).round() as i64;
            format!(
                "  Bid {}  Ask {}  Spread {} pts",
                fmt_price(t.bid, params.digits),
                fmt_price(t.ask, params.digits),
                pts
            )
        })
        .unwrap_or_default();
    let loading_txt = if params.loading_history {
        "  [Loading history...]"
    } else {
        ""
    };
    painter.text(
        Pos2::new(hud_rect.min.x + 10.0, hud_rect.min.y + 12.0),
        Align2::LEFT_CENTER,
        format!(
            "{}  {}{}{}",
            params.symbol,
            params.timeframe.as_str(),
            spread_txt,
            loading_txt
        ),
        FontId::proportional(12.0),
        pal.hud_title,
    );

    if let Some(b) = hud_bar {
        painter.text(
            Pos2::new(hud_rect.min.x + 10.0, hud_rect.min.y + 30.0),
            Align2::LEFT_CENTER,
            format!(
                "O {}   H {}   L {}   C {}   V {}",
                fmt_price(b.open, params.digits),
                fmt_price(b.high, params.digits),
                fmt_price(b.low, params.digits),
                fmt_price(b.close, params.digits),
                b.volume
            ),
            FontId::monospace(11.0),
            pal.hud_subtitle,
        );
    }

    // Bottom-right Auto-scale pill inside axis corner
    let auto_bg = if state.auto_price_scale {
        pal.auto_pill_bg_on
    } else {
        pal.auto_pill_bg_off
    };
    let auto_fg = if state.auto_price_scale {
        pal.auto_pill_fg_on
    } else {
        pal.auto_pill_fg_off
    };
    let pill_rect = corner_rect.shrink(3.0);
    painter.rect_filled(pill_rect, CornerRadius::same(3), auto_bg);
    painter.text(
        pill_rect.center(),
        Align2::CENTER_CENTER,
        "AUTO",
        FontId::monospace(9.5),
        auto_fg,
    );

    show_chart_context_menu(
        &response,
        state,
        &params,
        state.context_menu_alarm,
        state.context_menu_price,
        &mut out,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_position(side: &str, open_price: f64, sl: f64, tp: f64) -> PositionItem {
        PositionItem {
            ticket: 42,
            symbol: "EURUSD".into(),
            side: side.into(),
            volume: 0.1,
            open_price,
            current_price: open_price,
            sl,
            tp,
            profit: 0.0,
            swap: 0.0,
            open_time: 1_700_000_000,
            comment: String::new(),
            tick_value: 1.0,
            tick_size: 1e-5,
        }
    }

    #[test]
    fn commit_trade_drag_maps_sl_tp_and_from_entry() {
        let buy_from_entry_tp = TradeDragState {
            ticket: 42,
            is_order: false,
            is_buy: true,
            open_price: 1.10000,
            orig_sl: 1.09500,
            orig_tp: 0.0,
            kind: TradeDragKind::FromEntry,
            preview_price: 1.10504,
        };
        assert_eq!(commit_trade_drag(&buy_from_entry_tp, 5), Some((42, 1.09500, 1.10504)));

        let buy_from_entry_sl = TradeDragState {
            preview_price: 1.09800,
            ..buy_from_entry_tp
        };
        assert_eq!(commit_trade_drag(&buy_from_entry_sl, 5), Some((42, 1.09800, 0.0)));

        let sell_from_entry_tp = TradeDragState {
            ticket: 99,
            is_order: false,
            is_buy: false,
            open_price: 1.10000,
            orig_sl: 1.10500,
            orig_tp: 0.0,
            kind: TradeDragKind::FromEntry,
            preview_price: 1.09400,
        };
        assert_eq!(commit_trade_drag(&sell_from_entry_tp, 5), Some((99, 1.10500, 1.09400)));

        let move_sl = TradeDragState {
            kind: TradeDragKind::Sl,
            orig_sl: 1.09500,
            orig_tp: 1.10800,
            preview_price: 1.09650,
            ..buy_from_entry_tp
        };
        assert_eq!(commit_trade_drag(&move_sl, 5), Some((42, 1.09650, 1.10800)));

        let unchanged = TradeDragState {
            preview_price: 1.10000,
            ..buy_from_entry_tp
        };
        assert_eq!(commit_trade_drag(&unchanged, 5), None);
    }

    #[test]
    fn hovered_trade_line_prefers_sl_tp_over_entry_and_detects_orders() {
        let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0));
        let positions = vec![sample_position("BUY", 1.10000, 1.09990, 1.10500)];
        let orders = vec![OrderItem {
            ticket: 77,
            symbol: "EURUSD".into(),
            order_type: "BUY_LIMIT".into(),
            volume: 0.2,
            price: 1.09500,
            sl: 1.09200,
            tp: 1.10200,
            time_setup: 1_700_000_000,
            comment: String::new(),
            tick_value: 1.0,
            tick_size: 1e-5,
        }];
        let span = 0.02000;
        let min_p = 1.09000;
        let max_p = min_p + span;
        let y_sl = plot_rect.max.y - (((1.09990 - min_p) / span) as f32) * plot_rect.height();

        let hit = find_hovered_trade_line(
            Pos2::new(200.0, y_sl),
            plot_rect,
            min_p,
            max_p,
            &positions,
            &orders,
            "EURUSD",
        )
        .expect("should hit trade line");
        assert_eq!(hit.kind, TradeDragKind::Sl);
        assert_eq!(hit.ticket, 42);
        assert!(!hit.is_order);

        let y_ord_sl = plot_rect.max.y - (((1.09200 - min_p) / span) as f32) * plot_rect.height();
        let ord_hit = find_hovered_trade_line(
            Pos2::new(200.0, y_ord_sl),
            plot_rect,
            min_p,
            max_p,
            &positions,
            &orders,
            "EURUSD",
        )
        .expect("should hit pending order SL line");
        assert_eq!(ord_hit.kind, TradeDragKind::Sl);
        assert_eq!(ord_hit.ticket, 77);
        assert!(ord_hit.is_order);
    }

    #[test]
    fn future_grid_and_crosshair_time_extrapolate_beyond_last_bar() {
        let bars = vec![
            BarItem {
                time: 1_700_000_000,
                open: 1.10,
                high: 1.11,
                low: 1.09,
                close: 1.105,
                volume: 10,
            },
            BarItem {
                time: 1_700_000_300,
                open: 1.105,
                high: 1.115,
                low: 1.10,
                close: 1.11,
                volume: 12,
            },
        ];
        assert_eq!(bar_time_signed(&bars, Timeframe::M5, 0), Some(1_700_000_000));
        assert_eq!(bar_time_signed(&bars, Timeframe::M5, 1), Some(1_700_000_300));
        // 5 bars into the future past index 1 (6 * 300 = +1800s from index 1 -> index 7 = 6 bars after 1)
        assert_eq!(bar_time_signed(&bars, Timeframe::M5, 7), Some(1_700_000_300 + 6 * 300));
        assert_eq!(bar_time_signed(&bars, Timeframe::M5, -1), Some(1_700_000_000 - 300));

        let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0));
        let x1 = bar_x_signed(plot_rect, 11.0, 10.0, 1);
        let x7 = bar_x_signed(plot_rect, 11.0, 10.0, 7);
        assert!((x7 - x1 - 60.0).abs() < 1e-3);
        assert!(x7 > x1 && x7 < plot_rect.max.x);
    }

    #[test]
    fn chart_layout_counts_cover_one_through_eight() {
        for (layout, expected) in [
            (ChartLayout::Single, 1usize),
            (ChartLayout::TwoColumns, 2),
            (ChartLayout::TwoRows, 2),
            (ChartLayout::Three, 3),
            (ChartLayout::FourGrid, 4),
            (ChartLayout::Five, 5),
            (ChartLayout::SixGrid, 6),
            (ChartLayout::Seven, 7),
            (ChartLayout::EightGrid, 8),
        ] {
            assert_eq!(layout.pane_count(), expected);
        }
        for count in 1..=8 {
            assert_eq!(ChartLayout::for_count(count).pane_count(), count);
        }
    }

    #[test]
    fn synced_crosshair_shows_horizontal_only_for_same_symbol() {
        let ch = SharedCrosshair {
            source_pane_id: 1,
            symbol: "EURUSD".into(),
            time: 1_700_000_300,
            price: 1.10250,
        };
        assert!(should_show_synced_horizontal(&ch, "EURUSD"));
        assert!(should_show_synced_horizontal(&ch, "eurusd"));
        assert!(!should_show_synced_horizontal(&ch, "GBPUSD"));
    }

    #[test]
    fn chart_alarm_hit_test_and_condition_direction_work() {
        assert_eq!(alert_condition_for_price(1.1050, Some(1.1000)), AlertCondition::BidGte);
        assert_eq!(alert_condition_for_price(1.0950, Some(1.1000)), AlertCondition::BidLte);
        assert_eq!(alert_condition_for_price(1.0950, None), AlertCondition::BidGte);

        let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0));
        let alerts = vec![
            PriceAlert {
                id: 10,
                symbol: "EURUSD".into(),
                condition: AlertCondition::BidGte,
                value: 1.10500,
                note: String::new(),
                enabled: true,
                hits: 0,
                last_triggered: String::new(),
            },
            PriceAlert {
                id: 11,
                symbol: "EURUSD".into(),
                condition: AlertCondition::SpreadGte,
                value: 1.10500,
                note: String::new(),
                enabled: true,
                hits: 0,
                last_triggered: String::new(),
            },
            PriceAlert {
                id: 12,
                symbol: "GBPUSD".into(),
                condition: AlertCondition::BidLte,
                value: 1.10500,
                note: String::new(),
                enabled: true,
                hits: 0,
                last_triggered: String::new(),
            },
        ];
        let min_p = 1.09000;
        let max_p = 1.11000;
        let y = plot_rect.max.y - (((1.10500 - min_p) / (max_p - min_p)) as f32) * plot_rect.height();
        let hit = find_hovered_alarm_line(
            Pos2::new(300.0, y + 2.0),
            plot_rect,
            min_p,
            max_p,
            &alerts,
            "EURUSD",
        )
        .expect("should hit EURUSD price alert");
        assert_eq!(hit.alert_id, 10);
        assert!((hit.orig_price - 1.10500).abs() < 1e-6);
    }

    #[test]
    fn grid_split_weights_normalize_and_drag_preserves_total() {
        let mut weights = normalize_split_weights(&[], 3);
        assert_eq!(weights.len(), 3);
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);

        let sizes = compute_split_sizes(910.0, 5.0, &weights);
        assert_eq!(sizes.len(), 3);
        assert!((sizes.iter().sum::<f32>() - 900.0).abs() < 1e-3);

        drag_split_pair(&mut weights, 0, 910.0, 5.0, 0.0, 450.0, 100.0);
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        let new_sizes = compute_split_sizes(910.0, 5.0, &weights);
        assert!((new_sizes[0] - 447.5).abs() < 1.5);
        assert!((new_sizes[2] - 300.0).abs() < 1.5);
    }

    #[test]
    fn privacy_mode_masks_chart_trade_line_labels() {
        let pos = PositionItem {
            ticket: 101,
            symbol: "EURUSD".into(),
            side: "BUY".into(),
            volume: 0.75,
            open_price: 1.1000,
            current_price: 1.1050,
            sl: 0.0,
            tp: 0.0,
            profit: 375.0,
            swap: -2.0,
            open_time: 1_700_000_000,
            comment: String::new(),
            tick_value: 1.0,
            tick_size: 1e-5,
        };
        assert_eq!(format_position_line_label(&pos, false), "BUY 0.75 (+375.00)");
        let masked_pos = format_position_line_label(&pos, true);
        assert_eq!(masked_pos, "BUY •••• (••••)");
        assert!(!masked_pos.contains("0.75"));
        assert!(!masked_pos.contains("375"));

        let ord = OrderItem {
            ticket: 202,
            symbol: "EURUSD".into(),
            order_type: "BUY_LIMIT".into(),
            volume: 1.50,
            price: 1.0950,
            sl: 0.0,
            tp: 0.0,
            time_setup: 1_700_000_000,
            comment: String::new(),
            tick_value: 1.0,
            tick_size: 1e-5,
        };
        assert_eq!(format_order_line_label(&ord, false), "BUY_LIMIT 1.5 #202");
        let masked_ord = format_order_line_label(&ord, true);
        assert_eq!(masked_ord, "BUY_LIMIT •••• #202");
        assert!(!masked_ord.contains("1.5"));

        let spec = TradeLineSpec {
            open_price: 1.08453,
            is_buy: false,
            volume: 0.10,
            tick_value: 1.0,
            tick_size: 1e-5,
            live_price: Some(1.08596),
            live_profit: Some(-14.30),
        };
        assert_eq!(
            format_stop_line_label("SL", 1.08656, false, 5, spec, false),
            "SL (-20.30)"
        );
        assert_eq!(
            format_stop_line_label("TP", 1.07897, false, 5, spec, false),
            "TP (+55.60)"
        );
        assert_eq!(
            format_stop_line_label("SL", 1.08656, true, 5, spec, true),
            "SL -> 1.08656 (••••)"
        );
    }

    #[test]
    fn new_candles_preserve_manual_price_scale_and_offset() {
        let mut st = ChartState::default();
        sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::M15, 500);
        assert!(st.auto_price_scale);

        // User switches to manual scale and custom offset
        st.auto_price_scale = false;
        st.manual_min_price = 1.0700;
        st.manual_max_price = 1.0950;
        st.right_offset_bars = -11.5;
        st.bar_spacing = 14.0;

        // New candle arrives on the same symbol & timeframe
        sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::M15, 501);
        assert!(!st.auto_price_scale);
        assert_eq!(st.right_offset_bars, -11.5);
        assert_eq!(st.bar_spacing, 14.0);
        assert_eq!(st.manual_min_price, 1.0700);
        assert_eq!(st.manual_max_price, 1.0950);
    }

    #[test]
    fn same_level_sl_tp_labels_do_not_overlap() {
        let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(600.0, 400.0));
        let mut placed = Vec::new();
        let sz = Vec2::new(90.0, 15.0);

        let r1 = resolve_right_label_rect(plot_rect, 200.0, sz, &mut placed);
        let r2 = resolve_right_label_rect(plot_rect, 200.0, sz, &mut placed);
        let r3 = resolve_right_label_rect(plot_rect, 204.0, sz, &mut placed);

        assert!(!r1.intersects(r2));
        assert!(!r1.intersects(r3));
        assert!(!r2.intersects(r3));
        assert_eq!(r1.max.y, r2.max.y);
        assert!(r2.max.x < r1.min.x);
        for r in [r1, r2, r3] {
            assert!(plot_rect.contains_rect(r));
        }
    }

    #[test]
    fn label_transparency_increases_with_candle_overlap() {
        let pill = Rect::from_min_max(Pos2::new(400.0, 180.0), Pos2::new(500.0, 200.0));
        let empty = candle_overlap_opacity(pill, &[]);
        assert!((empty - 1.0).abs() < 1e-6);

        let far = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(110.0, 220.0));
        assert!((candle_overlap_opacity(pill, &[(far, 1.0)]) - 1.0).abs() < 1e-6);

        let one_candle = vec![(Rect::from_min_max(Pos2::new(440.0, 170.0), Pos2::new(446.0, 210.0)), 1.0)];
        let a1 = candle_overlap_opacity(pill, &one_candle);

        let three_candles = vec![
            (Rect::from_min_max(Pos2::new(430.0, 170.0), Pos2::new(438.0, 210.0)), 1.0),
            (Rect::from_min_max(Pos2::new(442.0, 170.0), Pos2::new(450.0, 210.0)), 1.0),
            (Rect::from_min_max(Pos2::new(454.0, 170.0), Pos2::new(462.0, 210.0)), 1.0),
        ];
        let a3 = candle_overlap_opacity(pill, &three_candles);

        let heavy = vec![(Rect::from_min_max(Pos2::new(410.0, 175.0), Pos2::new(490.0, 205.0)), 1.0)];
        let a_heavy = candle_overlap_opacity(pill, &heavy);

        assert!(a1 < 1.0 && a1 > a3);
        assert!(a3 > a_heavy && a_heavy >= 0.03);
    }
}

fn candle_overlap_opacity(pill_rect: Rect, candle_shapes: &[(Rect, f32)]) -> f32 {
    let area = (pill_rect.width() * pill_rect.height()).max(1.0);
    let mut weighted_overlap = 0.0_f32;
    for &(shape, weight) in candle_shapes {
        if shape.max.x < pill_rect.min.x
            || shape.min.x > pill_rect.max.x
            || shape.max.y < pill_rect.min.y
            || shape.min.y > pill_rect.max.y
        {
            continue;
        }
        let inter = pill_rect.intersect(shape);
        if inter.is_positive() {
            weighted_overlap += inter.width() * inter.height() * weight;
        }
    }
    if weighted_overlap <= 0.0 {
        return 1.0;
    }
    let ratio = (weighted_overlap / area).clamp(0.0, 1.0);
    let t = (ratio / 0.45).clamp(0.0, 1.0).powf(0.55);
    (1.0 - 0.97 * t).clamp(0.03, 1.0)
}

fn resolve_right_label_rect(
    plot_rect: Rect,
    y: f32,
    text_size: Vec2,
    placed: &mut Vec<Rect>,
) -> Rect {
    let pill_w = (text_size.x + 12.0).min((plot_rect.width() - 12.0).max(24.0));
    let pill_h = (text_size.y + 4.0).max(16.0);
    let min_x = plot_rect.min.x + 6.0;
    let base_max_x = (plot_rect.max.x - 8.0).max(min_x + pill_w);
    let base_max_y = (y - 3.0).clamp(
        plot_rect.min.y + pill_h + 2.0,
        (plot_rect.max.y - 2.0).max(plot_rect.min.y + pill_h + 2.0),
    );

    let mut candidate = Rect::from_min_max(
        Pos2::new((base_max_x - pill_w).max(min_x), base_max_y - pill_h),
        Pos2::new(base_max_x, base_max_y),
    );

    for _ in 0..32 {
        let Some(hit) = placed
            .iter()
            .copied()
            .find(|r| r.expand2(Vec2::new(4.0, 2.0)).intersects(candidate))
        else {
            break;
        };
        let shifted_max_x = hit.min.x - 6.0;
        if shifted_max_x - pill_w >= min_x {
            candidate = Rect::from_min_max(
                Pos2::new(shifted_max_x - pill_w, candidate.min.y),
                Pos2::new(shifted_max_x, candidate.max.y),
            );
        } else {
            let next_max_y = candidate.min.y - 3.0;
            if next_max_y - pill_h >= plot_rect.min.y + 2.0 {
                candidate = Rect::from_min_max(
                    Pos2::new((base_max_x - pill_w).max(min_x), next_max_y - pill_h),
                    Pos2::new(base_max_x, next_max_y),
                );
            } else {
                let alt_min_y = candidate.max.y + 3.0;
                if alt_min_y + pill_h <= plot_rect.max.y - 2.0 {
                    candidate = Rect::from_min_max(
                        Pos2::new((base_max_x - pill_w).max(min_x), alt_min_y),
                        Pos2::new(base_max_x, alt_min_y + pill_h),
                    );
                } else {
                    break;
                }
            }
        }
    }

    placed.push(candidate);
    candidate
}

#[derive(Clone, Copy)]
struct TradeLineSpec {
    open_price: f64,
    is_buy: bool,
    volume: f64,
    tick_value: f64,
    tick_size: f64,
    live_price: Option<f64>,
    live_profit: Option<f64>,
}

fn format_stop_line_label(
    kind: &str,
    target_price: f64,
    preview: bool,
    digits: usize,
    spec: TradeLineSpec,
    hide_sensitive: bool,
) -> String {
    let pnl = estimate_price_pnl(
        spec.open_price,
        target_price,
        spec.is_buy,
        spec.volume,
        spec.tick_value,
        spec.tick_size,
        spec.live_price,
        spec.live_profit,
    );
    let badge = format_pnl_badge(pnl, hide_sensitive);
    if preview {
        format!("{kind} -> {}{badge}", fmt_price(target_price, digits))
    } else {
        format!("{kind}{badge}")
    }
}

fn format_position_line_label(pos: &PositionItem, hide_sensitive: bool) -> String {
    if hide_sensitive {
        format!("{} •••• (••••)", pos.side)
    } else {
        format!("{} {} ({:+.2})", pos.side, pos.volume, pos.profit)
    }
}

fn format_order_line_label(ord: &OrderItem, hide_sensitive: bool) -> String {
    if hide_sensitive {
        format!("{} •••• #{}", ord.order_type, ord.ticket)
    } else {
        format!("{} {} #{}", ord.order_type, ord.volume, ord.ticket)
    }
}
