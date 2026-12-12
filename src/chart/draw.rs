use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke};

use crate::i18n::{
    chart_alarm_armed_label, chart_alarm_drag_label, chart_alarm_paused_label, chart_auto_pill_label,
    chart_magnifier_loading, chart_magnifier_no_data, chart_market_closed_label, Language,
};
use crate::protocol::{
    candle_countdown_seconds, format_candle_countdown, is_market_closed, BarItem, TickItem, Timeframe,
};
use crate::theme::{contrast_text, ThemePalette};
use crate::toolbox::{AlertCondition, PriceAlert};

use super::geometry::{
    bar_time_signed, bar_x_signed, draw_dashed_hline, fmt_price, fmt_time, nice_step,
};
use super::{AlarmDragState, ChartStyle};

pub(crate) fn draw_axis_borders(painter: &egui::Painter, full_rect: Rect, plot_rect: Rect, pal: &ThemePalette) {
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
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_price_grid(
    plot_painter: &egui::Painter,
    painter: &egui::Painter,
    plot_rect: Rect,
    min_p: f64,
    max_p: f64,
    digits: usize,
    show_grid: bool,
    pal: &ThemePalette,
) {
    let span = (max_p - min_p).max(1e-9);
    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot_rect.max.y - ratio * plot_rect.height()
    };
    let grid_color = pal.chart_grid;
    let text_muted = pal.axis_text;
    let step = nice_step(span, 7);
    let first_grid = (min_p / step).ceil() * step;
    let mut g = first_grid;
    let mut guard = 0;
    while g <= max_p && guard < 20 {
        let y = price_to_y(g);
        if y >= plot_rect.min.y + 8.0 && y <= plot_rect.max.y - 8.0 {
            if show_grid {
                plot_painter.line_segment(
                    [Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)],
                    Stroke::new(1.0, grid_color),
                );
            }
            painter.text(
                Pos2::new(plot_rect.max.x + 5.0, y),
                Align2::LEFT_CENTER,
                fmt_price(g, digits),
                FontId::monospace(12.0),
                text_muted,
            );
        }
        g += step;
        guard += 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_time_grid(
    plot_painter: &egui::Painter,
    painter: &egui::Painter,
    plot_rect: Rect,
    right_idx_f: f32,
    bar_spacing: f32,
    left_idx_f: f32,
    bars: &[BarItem],
    timeframe: Timeframe,
    show_grid: bool,
    pal: &ThemePalette,
) {
    let grid_color = pal.chart_grid;
    let text_muted = pal.axis_text;
    let min_label_px = 95.0;
    let idx_step = ((min_label_px / bar_spacing).ceil() as isize).max(1);
    let vis_start_idx = left_idx_f.floor() as isize;
    let vis_end_idx = (right_idx_f.ceil() as isize) + 1;
    let mut idx = vis_start_idx.div_euclid(idx_step) * idx_step;
    while idx <= vis_end_idx {
        let x = bar_x_signed(plot_rect, right_idx_f, bar_spacing, idx);
        if x >= plot_rect.min.x && x <= plot_rect.max.x {
            if show_grid {
                plot_painter.line_segment(
                    [Pos2::new(x, plot_rect.min.y), Pos2::new(x, plot_rect.max.y)],
                    Stroke::new(1.0, grid_color),
                );
            }
            if x >= plot_rect.min.x + 25.0 && x <= plot_rect.max.x - 25.0 {
                if let Some(ts) = bar_time_signed(bars, timeframe, idx) {
                    painter.text(
                        Pos2::new(x, plot_rect.max.y + 12.0),
                        Align2::CENTER_CENTER,
                        fmt_time(ts, timeframe),
                        FontId::monospace(10.0),
                        text_muted,
                    );
                }
            }
        }
        idx += idx_step;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_volume_histogram<F: Fn(usize) -> f32>(
    plot_painter: &egui::Painter,
    plot_rect: Rect,
    bars: &[BarItem],
    start_idx: usize,
    end_idx: usize,
    max_vol: u64,
    body_w: f32,
    bar_x: F,
    up_color: Color32,
    down_color: Color32,
) {
    let vol_max_h = plot_rect.height() * 0.18;
    for i in start_idx..end_idx {
        let b = &bars[i];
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_price_series<FX: Fn(usize) -> f32, FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    bars: &[BarItem],
    start_idx: usize,
    end_idx: usize,
    bar_x: FX,
    price_to_y: FY,
    chart_style: ChartStyle,
    up_color: Color32,
    down_color: Color32,
    line_color: Color32,
    body_w: f32,
) -> Vec<(Rect, f32)> {
    let mut candle_shapes: Vec<(Rect, f32)> = Vec::with_capacity(end_idx.saturating_sub(start_idx) * 2);
    match chart_style {
        ChartStyle::Candlesticks => {
            for i in start_idx..end_idx {
                let b = &bars[i];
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
                let b = &bars[i];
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
                let p = Pos2::new(bar_x(i), price_to_y(bars[i].close));
                if let Some(&prev) = pts.last() {
                    let seg = Rect::from_two_pos(prev, p).expand(2.0);
                    candle_shapes.push((seg, 0.70));
                }
                pts.push(p);
            }
            if pts.len() >= 2 {
                plot_painter.line(pts, Stroke::new(1.7, line_color));
            }
        }
    }
    candle_shapes
}

/// Returns the micro-candle (single vertical line) width for this zoom level -- a
/// fixed 1px, never varying -- or `None` once there's enough room (>= 4px) for a real
/// body+wick candle, however small (see `candle_body_width_for_spacing`). The gap
/// between adjacent lines is simply `bar_spacing - 1.0`, shrinking naturally as the
/// view zooms out and reaching exactly 0 (fully merged, touching) at the zoom floor
/// (`MIN_BAR_SPACING`) -- deliberately NOT held at intermediate fixed gap values by
/// varying the line width instead, since that produced its own wobble (the line width
/// visibly growing and snapping back at each gap-tier boundary) right before the jump
/// to a real 3px candle. One clean jump -- 1px line straight to 3px candle -- is the
/// whole point.
pub(crate) fn micro_line_width_for_spacing(bar_spacing: f32) -> Option<f32> {
    if bar_spacing < 4.0 {
        Some(1.0)
    } else {
        None
    }
}

/// Fixed body-width tiers (1px / 3px / 5px, per the product spec) for zoomed-out
/// candlesticks that still draw a real wick, handing off to the continuously-scaled
/// width (`bar_spacing * 0.68`) once there's enough room (>= 11px of bar spacing) for
/// that to look clean on its own. Below 4px this isn't used at all -- see
/// `micro_line_width_for_spacing`, which switches to a single line instead.
pub(crate) fn candle_body_width_for_spacing(bar_spacing: f32) -> f32 {
    if bar_spacing < 7.0 {
        3.0
    } else if bar_spacing < 11.0 {
        5.0
    } else {
        (bar_spacing * 0.68).clamp(1.5, 24.0)
    }
}

/// Deliberate tiered micro-candle rendering for zoomed-out views (see
/// `micro_line_width_for_spacing`): one filled vertical line per bar, from high to low,
/// colored by direction, at a fixed pixel width -- avoids the merged/gapped artifacts
/// `draw_price_series`'s normal candlestick body+wick rendering gets at sub-pixel widths.
pub(crate) fn draw_price_series_micro<FX: Fn(usize) -> f32, FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    bars: &[BarItem],
    start_idx: usize,
    end_idx: usize,
    bar_x: FX,
    price_to_y: FY,
    up_color: Color32,
    down_color: Color32,
    line_width: f32,
) -> Vec<(Rect, f32)> {
    let mut candle_shapes: Vec<(Rect, f32)> = Vec::with_capacity(end_idx.saturating_sub(start_idx));
    let half_w = line_width * 0.5;
    for i in start_idx..end_idx {
        let b = &bars[i];
        let x = bar_x(i);
        let color = if b.close >= b.open { up_color } else { down_color };
        let y_high = price_to_y(b.high);
        let y_low = price_to_y(b.low);
        let rect = Rect::from_min_max(
            Pos2::new(x - half_w, y_high.min(y_low)),
            Pos2::new(x + half_w, y_high.max(y_low).max(y_high.min(y_low) + 1.0)),
        );
        plot_painter.rect_filled(rect, 0.0, color);
        candle_shapes.push((rect, 1.0));
    }
    candle_shapes
}

pub(crate) fn draw_ema_overlays<FX: Fn(usize) -> f32, FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    ema20: Option<&[Option<f64>]>,
    ema50: Option<&[Option<f64>]>,
    start_idx: usize,
    end_idx: usize,
    bar_x: FX,
    price_to_y: FY,
    pal: &ThemePalette,
) {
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
    if let Some(e20) = ema20 {
        draw_ema_line(e20, pal.ema20);
    }
    if let Some(e50) = ema50 {
        draw_ema_line(e50, pal.ema50);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_alarm_lines<FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    painter: &egui::Painter,
    plot_rect: Rect,
    full_rect: Rect,
    alerts: &[PriceAlert],
    symbol: &str,
    alarm_drag: Option<AlarmDragState>,
    hovered_alarm: Option<AlarmDragState>,
    min_p: f64,
    max_p: f64,
    digits: usize,
    price_to_y: FY,
    pal: &ThemePalette,
    lang: Language,
) {
    for a in alerts {
        if !a.symbol.eq_ignore_ascii_case(symbol)
            || a.condition == AlertCondition::SpreadGte
            || a.value <= 0.0
        {
            continue;
        }
        let active_drag = alarm_drag.filter(|ad| ad.alert_id == a.id);
        let hovered = hovered_alarm.is_some_and(|ad| ad.alert_id == a.id);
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
        draw_dashed_hline(plot_painter, plot_rect.min.x, plot_rect.max.x, y, Stroke::new(thick, col));

        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 2.0, y - 8.0),
            Pos2::new(full_rect.max.x - 2.0, y + 8.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(3), col);
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            fmt_price(display_price, digits),
            FontId::monospace(9.5),
            contrast_text(col),
        );

        let tag = if let Some(ad) = active_drag {
            chart_alarm_drag_label(lang, &fmt_price(ad.preview_price, digits))
        } else if a.enabled {
            chart_alarm_armed_label(lang, a.condition.label(), &fmt_price(display_price, digits))
        } else {
            chart_alarm_paused_label(lang, &fmt_price(display_price, digits))
        };
        plot_painter.text(
            Pos2::new((plot_rect.max.x - 26.0).max(plot_rect.min.x + 8.0), y - 6.0),
            Align2::RIGHT_BOTTOM,
            tag,
            FontId::proportional(10.0),
            col,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_live_bid_line<FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    painter: &egui::Painter,
    plot_rect: Rect,
    full_rect: Rect,
    tick: Option<&TickItem>,
    min_p: f64,
    max_p: f64,
    digits: usize,
    timeframe: Timeframe,
    bars: &[BarItem],
    server_now_sec: i64,
    price_to_y: FY,
    pal: &ThemePalette,
    lang: Language,
) {
    if let Some(tk) = tick {
        if tk.bid >= min_p && tk.bid <= max_p {
            let y = price_to_y(tk.bid);
            draw_dashed_hline(plot_painter, plot_rect.min.x, plot_rect.max.x, y, Stroke::new(1.0, pal.bid_line));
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
                fmt_price(tk.bid, digits),
                FontId::monospace(12.0),
                pal.bid_badge_fg,
            );
            if show_countdown {
                let cd_text = if is_market_closed(tk.time_msc, server_now_sec) {
                    chart_market_closed_label(lang).to_string()
                } else {
                    let rem_sec =
                        candle_countdown_seconds(timeframe, bars.last().map(|b| b.time), server_now_sec);
                    format_candle_countdown(timeframe, rem_sec)
                };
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
}

pub(crate) fn draw_auto_pill(
    painter: &egui::Painter,
    corner_rect: Rect,
    auto_price_scale: bool,
    pal: &ThemePalette,
    lang: Language,
) {
    let auto_bg = if auto_price_scale { pal.auto_pill_bg_on } else { pal.auto_pill_bg_off };
    let auto_fg = if auto_price_scale { pal.auto_pill_fg_on } else { pal.auto_pill_fg_off };
    let pill_rect = corner_rect.shrink(3.0);
    painter.rect_filled(pill_rect, CornerRadius::same(3), auto_bg);
    painter.text(
        pill_rect.center(),
        Align2::CENTER_CENTER,
        chart_auto_pill_label(lang),
        FontId::monospace(9.5),
        auto_fg,
    );
}

/// Magnifier: a small, non-interactive inset showing a window of `bars` (already the
/// next timeframe down, pre-selected by the caller) near `anchor` (the hover point),
/// clamped to stay fully inside `full_rect`. Draws its own local price range and
/// candlesticks -- not a reuse of `draw_price_series`, since this needs its own
/// closures/scale scoped to the small inset rather than the main plot.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_magnifier(
    painter: &egui::Painter,
    anchor: Pos2,
    full_rect: Rect,
    bars: &[BarItem],
    lower_tf: Timeframe,
    loading: bool,
    digits: usize,
    up_color: Color32,
    down_color: Color32,
    pal: &ThemePalette,
    lang: Language,
) {
    const W: f32 = 200.0;
    const H: f32 = 130.0;
    const GAP: f32 = 16.0;
    const LABEL_H: f32 = 16.0;

    // Prefer above-right of the cursor; flip to whichever side keeps the whole inset
    // inside full_rect instead of letting it spill off the pane.
    let mut min_x = anchor.x + GAP;
    if min_x + W > full_rect.max.x {
        min_x = anchor.x - GAP - W;
    }
    min_x = min_x.clamp(full_rect.min.x, (full_rect.max.x - W).max(full_rect.min.x));

    let mut min_y = anchor.y - GAP - H;
    if min_y < full_rect.min.y {
        min_y = anchor.y + GAP;
    }
    min_y = min_y.clamp(full_rect.min.y, (full_rect.max.y - H).max(full_rect.min.y));

    let inset = Rect::from_min_size(Pos2::new(min_x, min_y), egui::Vec2::new(W, H));

    painter.rect_filled(inset, CornerRadius::same(5), pal.hud_bg);
    painter.rect_stroke(
        inset,
        CornerRadius::same(5),
        Stroke::new(1.2, pal.chart_border),
        egui::StrokeKind::Inside,
    );

    let label_rect = Rect::from_min_size(inset.min, egui::Vec2::new(W, LABEL_H));
    painter.text(
        Pos2::new(label_rect.min.x + 6.0, label_rect.center().y),
        Align2::LEFT_CENTER,
        lower_tf.as_str(),
        FontId::monospace(10.5),
        pal.axis_text,
    );

    let plot = Rect::from_min_max(
        Pos2::new(inset.min.x + 4.0, label_rect.max.y + 2.0),
        Pos2::new(inset.max.x - 4.0, inset.max.y - 4.0),
    );

    if bars.is_empty() {
        let msg = if loading {
            chart_magnifier_loading(lang, lower_tf.as_str())
        } else {
            chart_magnifier_no_data(lang, lower_tf.as_str())
        };
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(11.0),
            pal.empty_text,
        );
        return;
    }

    let mut min_p = f64::MAX;
    let mut max_p = f64::MIN;
    for b in bars {
        min_p = min_p.min(b.low);
        max_p = max_p.max(b.high);
    }
    if !(max_p > min_p) {
        max_p = min_p + 1.0;
    }
    let pad = (max_p - min_p) * 0.08;
    min_p -= pad;
    max_p += pad;
    let span = (max_p - min_p).max(1e-9);

    let n = bars.len().max(1);
    let col_w = plot.width() / n as f32;
    let body_w = (col_w * 0.6).clamp(1.0, 10.0);
    let bar_x = |i: usize| -> f32 { plot.min.x + (i as f32 + 0.5) * col_w };
    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot.max.y - ratio * plot.height()
    };

    for (i, b) in bars.iter().enumerate() {
        let x = bar_x(i);
        let color = if b.close >= b.open { up_color } else { down_color };
        let y_high = price_to_y(b.high);
        let y_low = price_to_y(b.low);
        let y_open = price_to_y(b.open);
        let y_close = price_to_y(b.close);
        painter.line_segment([Pos2::new(x, y_high), Pos2::new(x, y_low)], Stroke::new(1.0, color));
        let top = y_open.min(y_close);
        let bot = y_open.max(y_close).max(top + 1.0);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x - body_w * 0.5, top), Pos2::new(x + body_w * 0.5, bot)),
            0.0,
            color,
        );
    }

    if let Some(last) = bars.last() {
        painter.text(
            Pos2::new(inset.max.x - 4.0, label_rect.center().y),
            Align2::RIGHT_CENTER,
            fmt_price(last.close, digits),
            FontId::monospace(10.0),
            pal.axis_text,
        );
    }
}
