use chrono::{DateTime, Datelike, Weekday};
use eframe::egui::{self, Pos2, Rect, Stroke};

use crate::drawings::{ChartPoint, DrawingGeometry, DrawingTool};
use crate::i18n::Language;
use crate::protocol::{BarItem, Timeframe};
use crate::theme::LineStyle;
use crate::toolbox::AlertCondition;

use super::{ChartState, DragMode, SharedCrosshair};

pub(crate) fn fmt_price(v: f64, digits: usize) -> String {
    format!("{v:.digits$}")
}

fn tr_weekday(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Pazartesi",
        Weekday::Tue => "Salı",
        Weekday::Wed => "Çarşamba",
        Weekday::Thu => "Perşembe",
        Weekday::Fri => "Cuma",
        Weekday::Sat => "Cumartesi",
        Weekday::Sun => "Pazar",
    }
}

fn tr_month_full(m: u32) -> &'static str {
    const MONTHS: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran",
        "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık",
    ];
    MONTHS.get(m.saturating_sub(1) as usize).copied().unwrap_or("")
}

fn tr_month_short(m: u32) -> &'static str {
    const MONTHS: [&str; 12] = [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz",
        "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ];
    MONTHS.get(m.saturating_sub(1) as usize).copied().unwrap_or("")
}

pub(crate) fn fmt_time(ts: i64, _tf: Timeframe, lang: Language) -> String {
    let Some(dt) = DateTime::from_timestamp(ts, 0) else {
        return String::new();
    };
    match lang {
        Language::English => dt.format("%A %d %B %Y %H:%M").to_string(),
        Language::Turkish => format!(
            "{} {:02} {} {} {}",
            tr_weekday(dt.weekday()),
            dt.day(),
            tr_month_full(dt.month()),
            dt.year(),
            dt.format("%H:%M")
        ),
    }
}

pub(crate) fn fmt_axis_time(ts: i64, tf: Timeframe, lang: Language) -> String {
    let Some(dt) = DateTime::from_timestamp(ts, 0) else {
        return String::new();
    };
    match (tf, lang) {
        (Timeframe::D1, Language::English) => dt.format("%d %b").to_string(),
        (Timeframe::D1, Language::Turkish) => {
            format!("{:02} {}", dt.day(), tr_month_short(dt.month()))
        }
        (Timeframe::W1, Language::English) => dt.format("W%V %d %b").to_string(),
        (Timeframe::W1, Language::Turkish) => format!(
            "H{:02} {:02} {}",
            dt.iso_week().week(),
            dt.day(),
            tr_month_short(dt.month())
        ),
        _ => dt.format("%H:%M").to_string(),
    }
}

pub(crate) fn nice_step(range: f64, target_ticks: usize) -> f64 {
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

pub(crate) fn draw_styled_hline(
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    stroke: Stroke,
    style: LineStyle,
) {
    match style {
        LineStyle::Solid => {
            painter.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], stroke);
        }
        LineStyle::Dashed | LineStyle::Dotted => {
            let (dash, gap) = match style {
                LineStyle::Dashed => (6.0, 4.0),
                LineStyle::Dotted => (2.0, 3.0),
                LineStyle::Solid => unreachable!(),
            };
            let mut x = x0;
            while x < x1 {
                let end = (x + dash).min(x1);
                painter.line_segment([Pos2::new(x, y), Pos2::new(end, y)], stroke);
                x += dash + gap;
            }
        }
    }
}

pub(crate) fn draw_dashed_hline(painter: &egui::Painter, x0: f32, x1: f32, y: f32, stroke: Stroke) {
    draw_styled_hline(painter, x0, x1, y, stroke, LineStyle::Dashed);
}

pub(crate) fn draw_dashed_segment(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
) {
    draw_patterned_segment(painter, p0, p1, stroke, 5.0, 4.0);
}

pub(crate) fn draw_dotted_segment(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
) {
    draw_patterned_segment(painter, p0, p1, stroke, 2.0, 3.0);
}

fn draw_patterned_segment(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let diff = p1 - p0;
    let len = diff.length();
    if len <= 1e-3 {
        return;
    }
    let dir = diff / len;
    let mut d = 0.0;
    while d < len {
        let end = (d + dash).min(len);
        painter.line_segment([p0 + dir * d, p0 + dir * end], stroke);
        d += dash + gap;
    }
}

pub(crate) fn round_price(price: f64, digits: usize) -> f64 {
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

pub(crate) fn plus_button_rect(plot_rect: Rect, y: f32) -> Rect {
    let cy = y.clamp(plot_rect.min.y + 10.0, (plot_rect.max.y - 10.0).max(plot_rect.min.y + 10.0));
    Rect::from_min_max(
        Pos2::new((plot_rect.max.x - 21.0).max(plot_rect.min.x + 2.0), cy - 9.0),
        Pos2::new((plot_rect.max.x - 3.0).max(plot_rect.min.x + 20.0), cy + 9.0),
    )
}

pub(crate) fn bar_x_signed(plot_rect: Rect, right_idx_f: f32, bar_spacing: f32, idx: isize) -> f32 {
    plot_rect.max.x - (right_idx_f - idx as f32) * bar_spacing - bar_spacing * 0.5
}

pub(crate) fn bar_time_signed(bars: &[BarItem], tf: Timeframe, idx: isize) -> Option<i64> {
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

pub(crate) fn line_price_at(p1: ChartPoint, p2: ChartPoint, t: i64) -> f64 {
    let dt = p2.time - p1.time;
    if dt == 0 {
        p2.price
    } else {
        p1.price + (p2.price - p1.price) * ((t - p1.time) as f64 / dt as f64)
    }
}

pub(crate) fn build_two_point_geometry(
    tool: DrawingTool,
    p1: ChartPoint,
    p2: ChartPoint,
) -> Option<DrawingGeometry> {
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
    // A symbol change needs a full reset (totally different price range), but a pure
    // timeframe change on the same symbol should not force the price axis back into
    // auto-scale mode if the user had set it manually.
    let is_symbol_switch = state.last_dataset_symbol != symbol;
    let default_shift = if state.chart_shift { -4.0 } else { 0.0 };
    if is_switch && bar_count > 0 {
        state.last_dataset_key = dataset_key;
        state.last_dataset_symbol = symbol.to_string();
        state.right_offset_bars = default_shift;
        state.bar_spacing = 9.0;
        if is_symbol_switch {
            state.auto_price_scale = true;
        }
        state.drag_mode = DragMode::None;
        state.trade_drag = None;
        state.alarm_drag = None;
        state.context_menu_price = None;
        state.context_menu_alarm = None;
    }
    state.prev_bar_count = bar_count;
}
