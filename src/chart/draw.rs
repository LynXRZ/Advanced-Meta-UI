use std::collections::HashMap;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke};

use crate::drawings::{clip_segment_to_circle, render_all_drawings_in_circle, ChartTransform, DrawingManager};
use crate::i18n::{
    chart_auto_pill_label, chart_magnifier_loading, chart_magnifier_no_data,
    chart_market_closed_label, Language,
};
use crate::protocol::{
    candle_countdown_seconds, format_candle_countdown, is_market_closed, BarItem, HistoryDealItem,
    OrderItem, PositionItem, TickItem, Timeframe,
};
use crate::theme::{contrast_text, rgba_to_c32, AppTheme, LineStyle, ThemePalette};
use crate::toolbox::{AlarmDisplay, PriceAlert};

use super::geometry::{
    bar_time_signed, bar_x_signed, draw_dashed_hline, draw_dashed_segment, draw_styled_hline,
    fmt_axis_time_local, fmt_price, nice_step,
};
use super::{AlarmDragState, ChartStyle, TradeDragKind, TradeDragState};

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
    time_label_y: f32,
    right_idx_f: f32,
    bar_spacing: f32,
    left_idx_f: f32,
    bars: &[BarItem],
    timeframe: Timeframe,
    server_offset: i64,
    show_grid: bool,
    pal: &ThemePalette,
    lang: Language,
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
            if x >= plot_rect.min.x + 30.0 && x <= plot_rect.max.x - 30.0 {
                if let Some(ts) = bar_time_signed(bars, timeframe, idx) {
                    painter.text(
                        Pos2::new(x, time_label_y),
                        Align2::CENTER_CENTER,
                        fmt_axis_time_local(ts, timeframe, lang, server_offset),
                        FontId::monospace(12.5),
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
    let mut last_px: Option<f32> = None;
    for i in start_idx..end_idx {
        let b = &bars[i];
        let px = bar_x(i).floor();
        if body_w <= 1.0 && last_px.is_some_and(|p| (p - px).abs() < 0.5) {
            continue;
        }
        last_px = Some(px);
        let x = px + 0.5;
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
    pal: &ThemePalette,
    body_w: f32,
) -> Vec<(Rect, f32)> {
    let mut candle_shapes: Vec<(Rect, f32)> = Vec::with_capacity(end_idx.saturating_sub(start_idx) * 2);
    match chart_style {
        ChartStyle::Candlesticks | ChartStyle::Renko => {
            for i in start_idx..end_idx {
                let b = &bars[i];
                let raw_x = bar_x(i);
                let x = if body_w <= 5.0 {
                    raw_x.floor() + 0.5
                } else {
                    raw_x
                };
                let is_up = b.close >= b.open;
                let body_col = if is_up { pal.up_candle } else { pal.down_candle };
                let wick_col = if is_up { pal.up_wick } else { pal.down_wick };
                let border_col = if is_up { pal.up_border } else { pal.down_border };
                let y_high = price_to_y(b.high);
                let y_low = price_to_y(b.low);
                let y_open = price_to_y(b.open);
                let y_close = price_to_y(b.close);

                let wick_min_y = y_high.min(y_low);
                let wick_max_y = y_high.max(y_low);
                let top = y_open.min(y_close);
                let bot = y_open.max(y_close).max(top + 1.2);
                let half_w = body_w * 0.5;
                plot_painter.line_segment(
                    [Pos2::new(x, y_high), Pos2::new(x, y_low)],
                    Stroke::new(1.0, wick_col),
                );
                let body_rect = Rect::from_min_max(
                    Pos2::new(x - half_w, top),
                    Pos2::new(x + half_w, bot),
                );
                plot_painter.rect_filled(body_rect, 0.0, body_col);
                if pal.candle_border_width > 0.0 {
                    plot_painter.rect_stroke(
                        body_rect,
                        0.0,
                        Stroke::new(pal.candle_border_width, border_col),
                        egui::StrokeKind::Inside,
                    );
                }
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
                let raw_x = bar_x(i);
                let x = if body_w <= 5.0 {
                    raw_x.floor() + 0.5
                } else {
                    raw_x
                };
                let color = if b.close >= b.open { pal.up_candle } else { pal.down_candle };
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
                plot_painter.line(pts, Stroke::new(1.7, pal.line_series));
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

/// Scales candlestick body width with `bar_spacing`, holding a clean odd 3px body
/// right above the 1px micro-candle threshold (`4.0 <= bar_spacing < 6.0`) so
/// zoomed-out candles never alternate between 2px and 3px.
pub(crate) fn candle_body_width_for_spacing(bar_spacing: f32) -> f32 {
    if bar_spacing < 6.0 {
        3.0
    } else {
        (bar_spacing * 0.72).clamp(3.0, 24.0)
    }
}

/// Deliberate tiered micro-candle rendering for zoomed-out views (see
/// `micro_line_width_for_spacing`): one filled vertical line per bar, from high to low,
/// colored by direction, at a fixed pixel width -- avoids the merged/gapped artifacts
/// `draw_price_series`'s normal candlestick body+wick rendering gets at sub-pixel widths.
pub(crate) fn micro_candle_color(
    body: Color32,
    border: Color32,
    wick: Color32,
    bg: Color32,
    border_w: f32,
) -> Color32 {
    let dist = |a: Color32, b: Color32| -> i32 {
        (a.r() as i32 - b.r() as i32).abs()
            + (a.g() as i32 - b.g() as i32).abs()
            + (a.b() as i32 - b.b() as i32).abs()
    };
    if dist(body, bg) >= 45 {
        return body;
    }
    if border_w > 0.0 && dist(border, bg) >= 45 {
        return border;
    }
    if dist(wick, bg) >= 45 {
        return wick;
    }
    body
}

pub(crate) fn draw_price_series_micro<FX: Fn(usize) -> f32, FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    bars: &[BarItem],
    start_idx: usize,
    end_idx: usize,
    bar_x: FX,
    price_to_y: FY,
    pal: &ThemePalette,
    line_width: f32,
) -> Vec<(Rect, f32)> {
    let up_col = micro_candle_color(
        pal.up_candle,
        pal.up_border,
        pal.up_wick,
        pal.chart_bg,
        pal.candle_border_width,
    );
    let down_col = micro_candle_color(
        pal.down_candle,
        pal.down_border,
        pal.down_wick,
        pal.chart_bg,
        pal.candle_border_width,
    );
    let mut candle_shapes: Vec<(Rect, f32)> = Vec::with_capacity(end_idx.saturating_sub(start_idx));
    let half_w = line_width * 0.5;
    let flush_col = |shapes: &mut Vec<(Rect, f32)>, px: f32, open: f64, high: f64, low: f64, close: f64| {
        let x = px + 0.5;
        let color = if close >= open { up_col } else { down_col };
        let y_high = price_to_y(high);
        let y_low = price_to_y(low);
        let rect = Rect::from_min_max(
            Pos2::new(x - half_w, y_high.min(y_low)),
            Pos2::new(x + half_w, y_high.max(y_low).max(y_high.min(y_low) + 1.0)),
        );
        plot_painter.rect_filled(rect, 0.0, color);
        shapes.push((rect, 1.0));
    };

    let mut cur_col: Option<(f32, f64, f64, f64, f64)> = None;
    for i in start_idx..end_idx {
        let b = &bars[i];
        let px = bar_x(i).floor();
        match cur_col {
            Some((cpx, open, high, low, _close)) if (cpx - px).abs() < 0.5 => {
                cur_col = Some((cpx, open, high.max(b.high), low.min(b.low), b.close));
            }
            Some((cpx, open, high, low, close)) => {
                flush_col(&mut candle_shapes, cpx, open, high, low, close);
                cur_col = Some((px, b.open, b.high, b.low, b.close));
            }
            None => {
                cur_col = Some((px, b.open, b.high, b.low, b.close));
            }
        }
    }
    if let Some((cpx, open, high, low, close)) = cur_col {
        flush_col(&mut candle_shapes, cpx, open, high, low, close);
    }
    candle_shapes
}

pub(crate) fn draw_ema_overlays<FX: Fn(usize) -> f32, FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    ema20: Option<&[Option<f64>]>,
    ema50: Option<&[Option<f64>]>,
    custom: &[(Vec<Option<f64>>, Color32, f32)],
    start_idx: usize,
    end_idx: usize,
    bar_x: FX,
    price_to_y: FY,
    pal: &ThemePalette,
) {
    let draw_line = |vals: &[Option<f64>], color: Color32, width: f32| {
        let slice = &vals[start_idx..end_idx];
        let mut pts: Vec<Pos2> = Vec::with_capacity(slice.len().min(1024));
        for (offset, val_opt) in slice.iter().enumerate() {
            if let Some(val) = val_opt {
                let x = bar_x(start_idx + offset);
                let y = price_to_y(*val);
                if let Some(last) = pts.last() {
                    if (x - last.x).abs() < 1.25
                        && (y - last.y).abs() < 1.25
                        && offset + 1 < slice.len()
                    {
                        continue;
                    }
                }
                pts.push(Pos2::new(x, y));
            } else if pts.len() >= 2 {
                plot_painter.line(std::mem::take(&mut pts), Stroke::new(width, color));
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            plot_painter.line(pts, Stroke::new(width, color));
        }
    };
    if let Some(e20) = ema20 {
        draw_line(e20, pal.ema20, 1.4);
    }
    if let Some(e50) = ema50 {
        draw_line(e50, pal.ema50, 1.4);
    }
    for (vals, color, width) in custom {
        draw_line(vals, *color, *width);
    }
}

pub(crate) fn draw_oscillator_panes<F: Fn(usize) -> f32>(
    outer_painter: &egui::Painter,
    osc_area_rect: Rect,
    oscillators: &[super::OscillatorSeries],
    start_idx: usize,
    end_idx: usize,
    bar_x: F,
    bar_w: f32,
    pal: &ThemePalette,
) {
    if oscillators.is_empty() || osc_area_rect.height() < 20.0 || start_idx >= end_idx {
        return;
    }
    let count = oscillators.len();
    let each_h = osc_area_rect.height() / count as f32;
    let draw_poly = |painter: &egui::Painter,
                     vals: &[Option<f64>],
                     color: Color32,
                     width: f32,
                     to_y: &dyn Fn(f64) -> f32| {
        let slice = &vals[start_idx..end_idx];
        let mut pts: Vec<Pos2> = Vec::with_capacity(slice.len().min(1024));
        for (offset, val_opt) in slice.iter().enumerate() {
            if let Some(val) = val_opt {
                let x = bar_x(start_idx + offset);
                let y = to_y(*val);
                if let Some(last) = pts.last() {
                    if (x - last.x).abs() < 1.25
                        && (y - last.y).abs() < 1.25
                        && offset + 1 < slice.len()
                    {
                        continue;
                    }
                }
                pts.push(Pos2::new(x, y));
            } else if pts.len() >= 2 {
                painter.line(std::mem::take(&mut pts), Stroke::new(width, color));
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            painter.line(pts, Stroke::new(width, color));
        }
    };

    for (idx, osc) in oscillators.iter().enumerate() {
        let top = osc_area_rect.min.y + idx as f32 * each_h;
        let sub_rect = Rect::from_min_max(
            Pos2::new(osc_area_rect.min.x, top),
            Pos2::new(osc_area_rect.max.x, top + each_h),
        );
        outer_painter.line_segment(
            [
                Pos2::new(sub_rect.min.x, sub_rect.min.y),
                Pos2::new(sub_rect.max.x, sub_rect.min.y),
            ],
            Stroke::new(1.0, pal.chart_border),
        );
        let sub_painter = outer_painter.with_clip_rect(sub_rect);
        let pad_v = 8.0_f32.min(sub_rect.height() * 0.15);
        let y_top = sub_rect.min.y + pad_v;
        let y_bot = (sub_rect.max.y - pad_v).max(y_top + 1.0);

        match osc.kind {
            crate::indicators::IndicatorKind::Rsi => {
                let to_y = |v: f64| -> f32 {
                    let frac = (v.clamp(0.0, 100.0) / 100.0) as f32;
                    y_bot - frac * (y_bot - y_top)
                };
                for level in [70.0, 30.0] {
                    let ly = to_y(level);
                    sub_painter.line_segment(
                        [Pos2::new(sub_rect.min.x, ly), Pos2::new(sub_rect.max.x, ly)],
                        Stroke::new(1.0, pal.chart_grid),
                    );
                }
                draw_poly(&sub_painter, &osc.primary, osc.color, osc.line_width, &to_y);
            }
            crate::indicators::IndicatorKind::Macd => {
                let mut max_abs = 1e-6_f64;
                for slice in [&osc.primary, &osc.secondary, &osc.hist] {
                    for v in slice[start_idx..end_idx].iter().flatten() {
                        max_abs = max_abs.max(v.abs());
                    }
                }
                let to_y = |v: f64| -> f32 {
                    let frac = ((v / max_abs).clamp(-1.0, 1.0) * 0.5 + 0.5) as f32;
                    y_bot - frac * (y_bot - y_top)
                };
                let zero_y = to_y(0.0);
                sub_painter.line_segment(
                    [Pos2::new(sub_rect.min.x, zero_y), Pos2::new(sub_rect.max.x, zero_y)],
                    Stroke::new(1.0, pal.chart_grid),
                );
                let bw = (bar_w * 0.65).max(1.2);
                for i in start_idx..end_idx {
                    if let Some(h) = osc.hist[i] {
                        let x = bar_x(i);
                        let hy = to_y(h);
                        let col = if h >= 0.0 {
                            pal.up_candle.gamma_multiply(0.55)
                        } else {
                            pal.down_candle.gamma_multiply(0.55)
                        };
                        let r = Rect::from_min_max(
                            Pos2::new(x - bw * 0.5, hy.min(zero_y)),
                            Pos2::new(x + bw * 0.5, hy.max(zero_y)),
                        );
                        sub_painter.rect_filled(r, 0.0, col);
                    }
                }
                draw_poly(&sub_painter, &osc.primary, osc.color, osc.line_width, &to_y);
                draw_poly(
                    &sub_painter,
                    &osc.secondary,
                    pal.ema50,
                    (osc.line_width * 0.9).max(1.0),
                    &to_y,
                );
            }
            _ => {}
        }

        let last_val = osc.primary[start_idx..end_idx]
            .iter()
            .rev()
            .flatten()
            .next()
            .copied();
        let hdr = match last_val {
            Some(v) if osc.kind == crate::indicators::IndicatorKind::Rsi => {
                format!("{}  {:.1}", osc.title, v)
            }
            Some(v) => format!("{}  {:.5}", osc.title, v),
            None => osc.title.clone(),
        };
        sub_painter.text(
            Pos2::new(sub_rect.min.x + 6.0, sub_rect.min.y + 3.0),
            Align2::LEFT_TOP,
            hdr,
            FontId::proportional(11.0),
            pal.axis_text,
        );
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
    hovered_alarm_id: Option<u64>,
    min_p: f64,
    max_p: f64,
    digits: usize,
    price_to_y: FY,
    pal: &ThemePalette,
    display: AlarmDisplay,
) {
    let line_col = display.line_color.map_or(pal.alarm_line, rgba_to_c32);
    let line_style = display.line_style.unwrap_or(pal.alarm_line_style);
    let width = display.line_width.clamp(0.5, 5.0);
    for a in alerts {
        if !a.visible_on_chart(symbol, display.hide_triggered) {
            continue;
        }
        let active_drag = alarm_drag.filter(|ad| ad.alert_id == a.id);
        let hovered = hovered_alarm.is_some_and(|ad| ad.alert_id == a.id)
            || hovered_alarm_id == Some(a.id);
        let display_price = active_drag.map(|ad| ad.preview_price).unwrap_or(a.value);
        if display_price < min_p || display_price > max_p {
            if hovered_alarm_id == Some(a.id) {
                let above = display_price > max_p;
                let arrow = if above { "▲" } else { "▼" };
                let label = format!("{arrow} {}", fmt_price(display_price, digits));
                let galley = plot_painter.layout_no_wrap(
                    label,
                    FontId::monospace(11.5),
                    contrast_text(line_col),
                );
                let sz = galley.size() + egui::Vec2::new(10.0, 4.0);
                let y = if above {
                    plot_rect.min.y + 4.0
                } else {
                    plot_rect.max.y - sz.y - 4.0
                };
                let pill = Rect::from_min_size(
                    Pos2::new((plot_rect.max.x - sz.x - 8.0).max(plot_rect.min.x + 4.0), y),
                    sz,
                );
                plot_painter.rect_filled(pill, CornerRadius::same(4), line_col);
                plot_painter.galley(pill.min + egui::Vec2::new(5.0, 2.0), galley, contrast_text(line_col));
            }
            continue;
        }
        let y = price_to_y(display_price);
        let col = if a.enabled || active_drag.is_some() {
            line_col
        } else {
            line_col.gamma_multiply(0.5)
        };
        let thick = if active_drag.is_some() || hovered { width + 1.4 } else { width };
        if display.show_line || active_drag.is_some() || hovered {
            if hovered {
                plot_painter.line_segment(
                    [Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)],
                    Stroke::new(thick + 4.0, col.gamma_multiply(0.30)),
                );
            }
            draw_styled_hline(
                plot_painter,
                plot_rect.min.x,
                plot_rect.max.x,
                y,
                Stroke::new(thick, col),
                if hovered { LineStyle::Solid } else { line_style },
            );
        }

        // Right-edge triangle pointing at the alarm price on the right axis.
        let tri_len = if active_drag.is_some() || hovered { 13.0 } else { 10.0 };
        let tri_half_h = if active_drag.is_some() || hovered { 7.0 } else { 5.5 };
        let tri_pts = vec![
            Pos2::new(plot_rect.max.x - 1.0, y),
            Pos2::new(plot_rect.max.x - 1.0 - tri_len, y - tri_half_h),
            Pos2::new(plot_rect.max.x - 1.0 - tri_len, y + tri_half_h),
        ];
        plot_painter.add(egui::Shape::convex_polygon(
            tri_pts,
            col,
            Stroke::new(if hovered { 1.5 } else { 1.0 }, pal.chart_bg),
        ));

        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 2.0, y - 11.0),
            Pos2::new(full_rect.max.x - 2.0, y + 11.0),
        );
        let text_col = if a.enabled || active_drag.is_some() {
            contrast_text(line_col)
        } else {
            contrast_text(line_col).gamma_multiply(0.5)
        };
        painter.rect_filled(badge_rect, CornerRadius::same(3), col);
        if hovered {
            painter.rect_stroke(
                badge_rect.expand(1.0),
                CornerRadius::same(3),
                Stroke::new(1.5, contrast_text(line_col)),
                egui::StrokeKind::Outside,
            );
        }
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            fmt_price(display_price, digits),
            FontId::monospace(12.0),
            text_col,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_live_bid_ask_lines<FY: Fn(f64) -> f32>(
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
    let Some(tk) = tick else { return };
    let bid_visible = tk.bid > 0.0 && tk.bid >= min_p && tk.bid <= max_p;
    let ask_visible = tk.ask > 0.0 && tk.ask >= min_p && tk.ask <= max_p;
    let y_bid = price_to_y(tk.bid);

    if ask_visible {
        let y_ask = price_to_y(tk.ask);
        let ask_col = Color32::from_rgba_unmultiplied(239, 68, 68, 175);
        draw_dashed_hline(plot_painter, plot_rect.min.x, plot_rect.max.x, y_ask, Stroke::new(1.0, ask_col));
        let badge_y = if bid_visible && (y_bid - y_ask).abs() < 20.0 {
            y_bid - 20.0
        } else {
            y_ask
        };
        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 1.0, badge_y - 9.0),
            Pos2::new(full_rect.max.x, badge_y + 9.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(3), Color32::from_rgb(220, 38, 38));
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            fmt_price(tk.ask, digits),
            FontId::monospace(11.5),
            Color32::WHITE,
        );
    }

    if bid_visible {
        draw_dashed_hline(plot_painter, plot_rect.min.x, plot_rect.max.x, y_bid, Stroke::new(1.0, pal.bid_line));
        let show_countdown = y_bid + 26.0 <= plot_rect.max.y;
        let box_bottom = if show_countdown { y_bid + 26.0 } else { y_bid + 10.0 };
        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 1.0, y_bid - 10.0),
            Pos2::new(full_rect.max.x, box_bottom),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(3), pal.bid_badge_bg);
        painter.text(
            Pos2::new(badge_rect.center().x, y_bid),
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
                Pos2::new(badge_rect.center().x, y_bid + 16.0),
                Align2::CENTER_CENTER,
                cd_text,
                FontId::monospace(cd_font),
                pal.bid_badge_fg,
            );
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

pub(crate) struct MagnifierLayer<'a> {
    pub anchor: Pos2,
    pub full_rect: Rect,
    pub diameter: f32,
    pub ltf_bars: &'a [BarItem],
    pub parent_ts: i64,
    pub parent_tf: Timeframe,
    pub lower_tf: Timeframe,
    pub loading: bool,
    pub digits: usize,
    pub render_spacing: f32,
    pub main_xf: &'a ChartTransform<'a>,
    pub hover_price: f64,
    pub up_color: Color32,
    pub down_color: Color32,
    pub pal: &'a ThemePalette,
    pub lang: Language,
    pub theme: AppTheme,
    pub symbol: &'a str,
    pub drawings: &'a DrawingManager,
    pub show_trade_lines: bool,
    pub show_bid_ask_lines: bool,
    pub positions: &'a [PositionItem],
    pub orders: &'a [OrderItem],
    pub history_deals: &'a [HistoryDealItem],
    pub alerts: &'a [PriceAlert],
    pub alarm_display: AlarmDisplay,
    pub latest_tick: Option<&'a TickItem>,
    pub trade_drag: Option<TradeDragState>,
    pub alarm_drag: Option<AlarmDragState>,
}

/// Circular Magnifier lens acting as a viewport into a continuous lower-timeframe
/// chart layer (candles, drawings, orders, positions, alarms, history, live bid).
pub(crate) fn draw_magnifier(painter: &egui::Painter, layer: &MagnifierLayer<'_>) {
    let radius = (layer.diameter * 0.5).clamp(70.0, 260.0);
    const TOP_RESERVE: f32 = 18.0;
    const BOT_RESERVE: f32 = 16.0;

    let anchor = layer.anchor;
    let full_rect = layer.full_rect;
    let pal = layer.pal;

    let min_cx = full_rect.min.x + radius + 2.0;
    let max_cx = (full_rect.max.x - radius - 2.0).max(min_cx);
    let min_cy = full_rect.min.y + radius + 2.0;
    let max_cy = (full_rect.max.y - radius - 2.0).max(min_cy);
    let center = Pos2::new(
        anchor.x.clamp(min_cx, max_cx),
        anchor.y.clamp(min_cy, max_cy),
    );

    // Subtle drop ring + crisp circular lens background (no handle).
    painter.circle_filled(
        center + egui::Vec2::new(0.0, 2.0),
        radius + 2.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 55),
    );
    painter.circle_filled(center, radius, pal.chart_bg);

    let inner_r = radius - 3.0;
    let plot_top = center.y - inner_r + TOP_RESERVE;
    let plot_bot = center.y + inner_r - BOT_RESERVE;
    let plot_h = (plot_bot - plot_top).max(12.0);
    let lens_rect = Rect::from_center_size(center, egui::Vec2::splat(radius * 2.0));

    // Subtle horizontal grid inside the circular lens (always drawn, even when empty)
    for step in 1..4 {
        let y = plot_top + plot_h * (step as f32 / 4.0);
        let dy = (y - center.y).abs();
        if dy < inner_r {
            let chord_w = (inner_r * inner_r - dy * dy).max(0.0).sqrt();
            painter.line_segment(
                [Pos2::new(center.x - chord_w, y), Pos2::new(center.x + chord_w, y)],
                Stroke::new(0.7, pal.chart_grid),
            );
        }
    }

    // Crosshair hairlines centered inside the lens (always drawn)
    let hair_stroke = Stroke::new(
        0.8,
        Color32::from_rgba_unmultiplied(
            pal.crosshair_stroke.r(),
            pal.crosshair_stroke.g(),
            pal.crosshair_stroke.b(),
            100,
        ),
    );
    painter.line_segment(
        [Pos2::new(center.x - inner_r, center.y), Pos2::new(center.x + inner_r, center.y)],
        hair_stroke,
    );
    painter.line_segment(
        [Pos2::new(center.x, plot_top), Pos2::new(center.x, plot_bot)],
        hair_stroke,
    );

    // Build continuous LTF ChartTransform centered at (anchor_time, anchor_price) -> center.
    let parent_sec = layer.parent_tf.seconds().max(1);
    let ltf_sec = layer.lower_tf.seconds().max(1);
    let ratio = (parent_sec as f32 / ltf_sec as f32).max(1.5);
    let zoom_x = (6.5 * ratio / layer.render_spacing.max(0.5)).clamp(2.0, 20.0);
    let ltf_spacing_px = (layer.render_spacing * zoom_x / ratio).clamp(3.0, 12.0);
    let body_w = (ltf_spacing_px * 0.68).clamp(2.5, 9.0);
    let zoom_y = 2.2_f32;

    let anchor_time = layer.main_xf.x_to_time(anchor.x);
    let anchor_price = layer.main_xf.y_to_price(anchor.y);
    let span_main = (layer.main_xf.max_p - layer.main_xf.min_p).max(1e-9);
    let main_px_per_price = layer.main_xf.plot_rect.height().max(1.0) as f64 / span_main;
    let lens_px_per_price = main_px_per_price * zoom_y as f64;
    let lens_min_p = anchor_price - (lens_rect.max.y - center.y) as f64 / lens_px_per_price;
    let lens_max_p = anchor_price + (center.y - lens_rect.min.y) as f64 / lens_px_per_price;

    let synthetic_bar = [BarItem {
        time: anchor_time,
        open: anchor_price,
        high: anchor_price,
        low: anchor_price,
        close: anchor_price,
        volume: 0,
    }];
    let xf_bars = if layer.ltf_bars.is_empty() {
        &synthetic_bar[..]
    } else {
        layer.ltf_bars
    };
    let anchor_idx_f = {
        let n = xf_bars.len();
        let tf_sec_f = ltf_sec as f64;
        if anchor_time <= xf_bars[0].time {
            ((anchor_time - xf_bars[0].time) as f64 / tf_sec_f) as f32
        } else if anchor_time >= xf_bars[n - 1].time {
            (n - 1) as f32 + ((anchor_time - xf_bars[n - 1].time) as f64 / tf_sec_f) as f32
        } else {
            let hi = xf_bars.partition_point(|b| b.time < anchor_time).clamp(1, n - 1);
            let lo = hi - 1;
            let dt = (xf_bars[hi].time - xf_bars[lo].time).max(1) as f64;
            lo as f32 + ((anchor_time - xf_bars[lo].time) as f64 / dt) as f32
        }
    };
    let ltf_right_idx_f = anchor_idx_f + (lens_rect.max.x - center.x) / ltf_spacing_px - 0.5;
    let ltf_xf = ChartTransform {
        plot_rect: lens_rect,
        bars: xf_bars,
        timeframe: layer.lower_tf,
        right_idx_f: ltf_right_idx_f,
        bar_spacing: ltf_spacing_px,
        min_p: lens_min_p,
        max_p: lens_max_p,
    };

    // 1. LTF candlesticks (or loading/no-data notice if LTF bars are unavailable)
    let bars = layer.ltf_bars;
    let out_of_range = bars.is_empty()
        || layer.parent_ts + parent_sec < bars[0].time
        || layer.parent_ts > bars[bars.len() - 1].time + parent_sec;

    if !out_of_range {
        let bars_across = ((radius * 2.0) / ltf_spacing_px).ceil() as i64 + 4;
        let half_win_secs = (bars_across / 2 + 2) * ltf_sec + parent_sec;
        let t_min = anchor_time - half_win_secs;
        let t_max = anchor_time + half_win_secs;
        let start = bars.partition_point(|b| b.time < t_min);
        let end = bars.partition_point(|b| b.time <= t_max);

        let parent_end = layer.parent_ts + parent_sec;
        let highlight_fill = Color32::from_rgba_unmultiplied(
            pal.accent.r(),
            pal.accent.g(),
            pal.accent.b(),
            16,
        );

        for b in &bars[start..end] {
            let x = ltf_xf.time_to_x(b.time);
            let dx = (x - center.x).abs();
            if dx >= inner_r - body_w * 0.5 - 2.0 {
                continue;
            }
            let chord_half = (inner_r * inner_r - dx * dx).max(0.0).sqrt();
            let col_min_y = (center.y - chord_half).max(plot_top);
            let col_max_y = (center.y + chord_half).min(plot_bot);
            if col_max_y <= col_min_y {
                continue;
            }

            if b.time >= layer.parent_ts && b.time < parent_end {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(x - ltf_spacing_px * 0.5, col_min_y),
                        Pos2::new(x + ltf_spacing_px * 0.5, col_max_y),
                    ),
                    0.0,
                    highlight_fill,
                );
            }

            let y_high = ltf_xf.price_to_y(b.high);
            let y_low = ltf_xf.price_to_y(b.low);
            let y_open = ltf_xf.price_to_y(b.open);
            let y_close = ltf_xf.price_to_y(b.close);
            if y_low.max(y_high) < col_min_y || y_low.min(y_high) > col_max_y {
                continue;
            }

            let is_up = b.close >= b.open;
            let body_col = if is_up { layer.up_color } else { layer.down_color };
            let wick_col = if is_up { pal.up_wick } else { pal.down_wick };
            let border_col = if is_up { pal.up_border } else { pal.down_border };

            let wy_top = y_high.min(y_low).clamp(col_min_y, col_max_y);
            let wy_bot = y_high.max(y_low).clamp(col_min_y, col_max_y);
            painter.line_segment([Pos2::new(x, wy_top), Pos2::new(x, wy_bot)], Stroke::new(1.0, wick_col));

            let raw_top = y_open.min(y_close);
            let raw_bot = y_open.max(y_close).max(raw_top + 1.0);
            if raw_bot >= col_min_y && raw_top <= col_max_y {
                let top = raw_top.clamp(col_min_y, col_max_y);
                let bot = raw_bot.clamp(col_min_y, col_max_y).max(top + 1.0).min(col_max_y);
                let rect = Rect::from_min_max(
                    Pos2::new(x - body_w * 0.5, top),
                    Pos2::new(x + body_w * 0.5, bot),
                );
                painter.rect_filled(rect, 0.0, body_col);
                if pal.candle_border_width > 0.0 {
                    painter.rect_stroke(
                        rect,
                        0.0,
                        Stroke::new(pal.candle_border_width, border_col),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }

    // 2. User drawings + active pending drawing + measure overlay on the LTF layer
    render_all_drawings_in_circle(
        painter,
        center,
        inner_r,
        lens_rect,
        layer.drawings,
        layer.symbol,
        layer.digits,
        &ltf_xf,
        layer.theme,
    );

    // Helper for circle-clipped horizontal price lines with compact inline tag
    let draw_lens_hline = |price: f64, color: Color32, style: LineStyle, thick: f32, tag: Option<String>| {
        if price <= 0.0 {
            return;
        }
        let y = ltf_xf.price_to_y(price);
        if y < plot_top || y > plot_bot {
            return;
        }
        let dy = (y - center.y).abs();
        if dy >= inner_r {
            return;
        }
        let chord_w = (inner_r * inner_r - dy * dy).max(0.0).sqrt();
        if chord_w < 6.0 {
            return;
        }
        draw_styled_hline(
            painter,
            center.x - chord_w,
            center.x + chord_w,
            y,
            Stroke::new(thick, color),
            style,
        );
        if let Some(lbl) = tag {
            if chord_w >= 26.0 {
                let text_x = center.x + chord_w - 4.0;
                painter.text(
                    Pos2::new(text_x, y - 2.0),
                    Align2::RIGHT_BOTTOM,
                    lbl,
                    FontId::monospace(8.5),
                    color,
                );
            }
        }
    };

    // 3. Trade history markers + Open positions & pending orders on the LTF layer
    if layer.show_trade_lines {
        draw_trade_history_markers_in_circle(
            painter,
            center,
            inner_r,
            layer.symbol,
            layer.history_deals,
            layer.positions,
            &ltf_xf,
            pal,
        );

        let draw_stops = |sl: f64, tp: f64, active_drag: Option<TradeDragState>| {
            match active_drag {
                Some(td) if td.kind == TradeDragKind::Sl => {
                    draw_lens_hline(td.preview_price, pal.sl_line, pal.sl_line_style, 1.6, Some("SL*".into()));
                    if tp > 0.0 {
                        draw_lens_hline(tp, pal.tp_line, pal.tp_line_style, 1.0, Some("TP".into()));
                    }
                }
                Some(td) if td.kind == TradeDragKind::Tp => {
                    if sl > 0.0 {
                        draw_lens_hline(sl, pal.sl_line, pal.sl_line_style, 1.0, Some("SL".into()));
                    }
                    draw_lens_hline(td.preview_price, pal.tp_line, pal.tp_line_style, 1.6, Some("TP*".into()));
                }
                Some(td) if td.kind == TradeDragKind::FromEntry => {
                    if sl > 0.0 {
                        draw_lens_hline(sl, pal.sl_line, pal.sl_line_style, 1.0, Some("SL".into()));
                    }
                    if tp > 0.0 {
                        draw_lens_hline(tp, pal.tp_line, pal.tp_line_style, 1.0, Some("TP".into()));
                    }
                    let is_tp = if td.is_buy {
                        td.preview_price > td.open_price
                    } else {
                        td.preview_price < td.open_price
                    };
                    let (c, st, lbl) = if is_tp {
                        (pal.tp_line, pal.tp_line_style, "TP*")
                    } else {
                        (pal.sl_line, pal.sl_line_style, "SL*")
                    };
                    draw_lens_hline(td.preview_price, c, st, 1.6, Some(lbl.into()));
                }
                _ => {
                    if sl > 0.0 {
                        draw_lens_hline(sl, pal.sl_line, pal.sl_line_style, 1.0, Some("SL".into()));
                    }
                    if tp > 0.0 {
                        draw_lens_hline(tp, pal.tp_line, pal.tp_line_style, 1.0, Some("TP".into()));
                    }
                }
            }
        };

        for pos in layer.positions {
            if pos.symbol != layer.symbol {
                continue;
            }
            let c = if pos.side.eq_ignore_ascii_case("BUY") {
                pal.entry_buy_line
            } else {
                pal.entry_sell_line
            };
            let lbl = format!("{} {:.2}", pos.side, pos.volume);
            draw_lens_hline(pos.open_price, c, pal.entry_line_style, 1.1, Some(lbl));
            let active_drag = layer.trade_drag.filter(|td| !td.is_order && td.ticket == pos.ticket);
            draw_stops(pos.sl, pos.tp, active_drag);
        }

        for ord in layer.orders {
            if ord.symbol != layer.symbol {
                continue;
            }
            let lbl = format!("{} {:.2}", ord.order_type, ord.volume);
            draw_lens_hline(ord.price, pal.pending_order, pal.pending_line_style, 1.1, Some(lbl));
            let active_drag = layer.trade_drag.filter(|td| td.is_order && td.ticket == ord.ticket);
            draw_stops(ord.sl, ord.tp, active_drag);
        }
    }

    // 4. Price alarms on the LTF layer (optional line, triangle + price on the right edge)
    for a in layer.alerts {
        let display = layer.alarm_display;
        if !a.visible_on_chart(layer.symbol, display.hide_triggered) {
            continue;
        }
        let active_drag = layer.alarm_drag.filter(|ad| ad.alert_id == a.id);
        let p = active_drag.map(|ad| ad.preview_price).unwrap_or(a.value);
        let y = ltf_xf.price_to_y(p);
        if y < plot_top || y > plot_bot {
            continue;
        }
        let dy = (y - center.y).abs();
        if dy >= inner_r {
            continue;
        }
        let chord_w = (inner_r * inner_r - dy * dy).max(0.0).sqrt();
        if chord_w < 12.0 {
            continue;
        }
        let col = if a.enabled || active_drag.is_some() {
            display.line_color.map_or(pal.alarm_line, rgba_to_c32)
        } else {
            pal.muted_fg
        };
        let rx = center.x + chord_w - 2.0;
        if display.show_line {
            draw_styled_hline(
                painter,
                center.x - chord_w,
                rx,
                y,
                Stroke::new(display.line_width.clamp(0.5, 5.0), col),
                display.line_style.unwrap_or(pal.alarm_line_style),
            );
        }
        let tri_pts = vec![
            Pos2::new(rx, y),
            Pos2::new(rx - 8.0, y - 4.5),
            Pos2::new(rx - 8.0, y + 4.5),
        ];
        painter.add(egui::Shape::convex_polygon(
            tri_pts,
            col,
            Stroke::new(0.8, pal.chart_bg),
        ));
        if chord_w >= 40.0 {
            painter.text(
                Pos2::new(rx - 10.0, y),
                Align2::RIGHT_CENTER,
                fmt_price(p, layer.digits),
                FontId::monospace(8.5),
                col,
            );
        }
    }

    // 5. Live Bid & Ask lines on the LTF layer
    if layer.show_bid_ask_lines {
        if let Some(tk) = layer.latest_tick {
            if tk.ask > 0.0 {
                draw_lens_hline(
                    tk.ask,
                    Color32::from_rgba_unmultiplied(239, 68, 68, 175),
                    LineStyle::Dashed,
                    1.0,
                    None,
                );
            }
            if tk.bid > 0.0 {
                draw_lens_hline(tk.bid, pal.bid_line, LineStyle::Dashed, 1.0, None);
            }
        }
    }

    if out_of_range && (bars.is_empty() || layer.loading) {
        let msg = if layer.loading {
            chart_magnifier_loading(layer.lang, &layer.lower_tf.short_label())
        } else {
            chart_magnifier_no_data(layer.lang, &layer.lower_tf.short_label())
        };
        painter.text(
            Pos2::new(center.x, center.y - 14.0),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(10.5),
            pal.empty_text,
        );
    }

    // Price & LTF badges + double lens ring
    painter.text(
        Pos2::new(center.x, center.y + inner_r - 7.0),
        Align2::CENTER_BOTTOM,
        fmt_price(layer.hover_price, layer.digits),
        FontId::monospace(9.5),
        pal.axis_text,
    );
    painter.text(
        Pos2::new(center.x, center.y - inner_r + 5.0),
        Align2::CENTER_TOP,
        layer.lower_tf.short_label(),
        FontId::monospace(10.0),
        pal.accent,
    );
    painter.circle_stroke(center, radius - 1.5, Stroke::new(1.0, pal.chart_border));
    painter.circle_stroke(center, radius, Stroke::new(1.8, pal.accent));
}

#[allow(clippy::too_many_arguments)]
fn draw_trade_history_markers_in_circle(
    painter: &egui::Painter,
    center: Pos2,
    inner_r: f32,
    symbol: &str,
    history_deals: &[HistoryDealItem],
    positions: &[PositionItem],
    xf: &ChartTransform,
    pal: &ThemePalette,
) {
    let draw_triangle = |pos: Pos2, is_buy: bool, fill: Color32| {
        if pos.distance(center) > inner_r - 4.0 {
            return;
        }
        let r = 5.0_f32;
        let h = r * 1.6;
        let pts = if is_buy {
            vec![
                Pos2::new(pos.x, pos.y),
                Pos2::new(pos.x - r * 0.85, pos.y + h),
                Pos2::new(pos.x + r * 0.85, pos.y + h),
            ]
        } else {
            vec![
                Pos2::new(pos.x, pos.y),
                Pos2::new(pos.x - r * 0.85, pos.y - h),
                Pos2::new(pos.x + r * 0.85, pos.y - h),
            ]
        };
        painter.add(egui::Shape::convex_polygon(
            pts,
            fill,
            Stroke::new(1.0, contrast_text(fill)),
        ));
    };

    let sym_deals: Vec<&HistoryDealItem> = history_deals
        .iter()
        .filter(|d| {
            d.symbol == symbol
                && d.price > 0.0
                && d.time > 0
                && (d.deal_type == "BUY" || d.deal_type == "SELL")
        })
        .collect();

    let mut in_by_pos: HashMap<u64, &HistoryDealItem> = HashMap::new();
    for &d in &sym_deals {
        if d.position_id > 0 && (d.entry == "IN" || d.entry == "INOUT") {
            in_by_pos.entry(d.position_id).or_insert(d);
        }
    }

    for &d in &sym_deals {
        if d.position_id > 0 && (d.entry == "OUT" || d.entry == "OUT_BY" || d.entry == "INOUT") {
            if let Some(&in_d) = in_by_pos.get(&d.position_id) {
                if in_d.ticket != d.ticket {
                    let p0 = Pos2::new(xf.candle_center_x(in_d.time), xf.price_to_y(in_d.price));
                    let p1 = Pos2::new(xf.candle_center_x(d.time), xf.price_to_y(d.price));
                    if let Some([c0, c1]) = clip_segment_to_circle(p0, p1, center, inner_r) {
                        let line_col = if in_d.deal_type == "BUY" {
                            pal.entry_buy_line
                        } else {
                            pal.entry_sell_line
                        };
                        draw_dashed_segment(painter, c0, c1, Stroke::new(1.1, line_col));
                    }
                }
            }
        }
    }

    for &d in &sym_deals {
        let pos = Pos2::new(xf.candle_center_x(d.time), xf.price_to_y(d.price));
        let is_buy = d.deal_type == "BUY";
        let fill = if is_buy { pal.entry_buy_line } else { pal.entry_sell_line };
        draw_triangle(pos, is_buy, fill);
    }

    for pos_item in positions {
        if pos_item.symbol != symbol || pos_item.open_time <= 0 || pos_item.open_price <= 0.0 {
            continue;
        }
        let already_marked = sym_deals.iter().any(|d| {
            (d.position_id == pos_item.ticket || d.ticket == pos_item.ticket)
                || (d.time == pos_item.open_time && (d.price - pos_item.open_price).abs() < 1e-9)
        });
        if already_marked {
            continue;
        }
        let p = Pos2::new(
            xf.candle_center_x(pos_item.open_time),
            xf.price_to_y(pos_item.open_price),
        );
        let is_buy = pos_item.side.eq_ignore_ascii_case("BUY");
        let fill = if is_buy { pal.entry_buy_line } else { pal.entry_sell_line };
        draw_triangle(p, is_buy, fill);
    }
}

/// Computes which radial sector (`0..count`) contains `pointer` around `center`,
/// or `None` if `pointer` is inside the center deadzone (`< inner_r`).
pub(crate) fn radial_sector_for_pos(
    center: Pos2,
    pointer: Option<Pos2>,
    count: usize,
    inner_r: f32,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let p = pointer?;
    let d = p - center;
    if d.length() < inner_r {
        return None;
    }
    // Start sector 0 at top (-PI/2) and go clockwise.
    let mut angle = d.y.atan2(d.x) + std::f32::consts::FRAC_PI_2;
    let tau = std::f32::consts::TAU;
    if angle < 0.0 {
        angle += tau;
    }
    let step = tau / count as f32;
    let idx = (((angle + step * 0.5) / step).floor() as usize) % count;
    Some(idx)
}

/// Draws a modern, separated-petal radial pie wheel on `ui` (must be called
/// inside an `Order::Foreground` `Area` so icons and shapes share the same layer).
pub(crate) fn draw_radial_favorites_wheel(
    ui: &egui::Ui,
    center: Pos2,
    pointer: Option<Pos2>,
    favorites: &[crate::drawings::DrawingTool],
    active_tool: crate::drawings::DrawingTool,
    open_t: f32,
    pal: &ThemePalette,
    lang: Language,
) -> Option<usize> {
    let scale = 0.72 + 0.28 * open_t.clamp(0.0, 1.0);
    let r_out = 114.0 * scale;
    let r_in = 40.0 * scale;
    let r_mid = (r_out + r_in) * 0.5;
    let painter = ui.painter();

    let n = favorites.len();
    let hovered_idx = radial_sector_for_pos(center, pointer, n, r_in);

    // Soft ambient backdrop & outer halo
    painter.circle_filled(
        center + egui::Vec2::new(0.0, 3.0),
        r_out + 8.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 75),
    );
    let backdrop = Color32::from_rgba_unmultiplied(
        pal.extreme_bg.r(),
        pal.extreme_bg.g(),
        pal.extreme_bg.b(),
        225,
    );
    painter.circle_filled(center, r_out + 3.0, backdrop);
    painter.circle_stroke(center, r_out + 3.0, Stroke::new(1.0, pal.chart_border));

    let draw_annular_petal =
        |a0: f32, a1: f32, inner_r: f32, outer_r: f32, fill: Color32, accent_arc: Option<Color32>| {
            const ARC_STEPS: usize = 14;
            let mut pts = Vec::with_capacity((ARC_STEPS + 1) * 2);
            for s in 0..=ARC_STEPS {
                let a = a0 + (a1 - a0) * (s as f32 / ARC_STEPS as f32);
                pts.push(Pos2::new(center.x + outer_r * a.cos(), center.y + outer_r * a.sin()));
            }
            for s in (0..=ARC_STEPS).rev() {
                let a = a0 + (a1 - a0) * (s as f32 / ARC_STEPS as f32);
                pts.push(Pos2::new(center.x + inner_r * a.cos(), center.y + inner_r * a.sin()));
            }
            let mut mesh = egui::Mesh::default();
            for p in &pts {
                mesh.colored_vertex(*p, fill);
            }
            let ring_len = ARC_STEPS + 1;
            for s in 0..ARC_STEPS {
                let o0 = s as u32;
                let o1 = (s + 1) as u32;
                let i1 = (2 * ring_len - 2 - s) as u32;
                let i0 = (2 * ring_len - 1 - s) as u32;
                mesh.add_triangle(o0, o1, i1);
                mesh.add_triangle(o0, i1, i0);
            }
            painter.add(egui::Shape::mesh(mesh));

            if let Some(arc_col) = accent_arc {
                let arc_pts: Vec<Pos2> = (0..=ARC_STEPS)
                    .map(|s| {
                        let a = a0 + (a1 - a0) * (s as f32 / ARC_STEPS as f32);
                        Pos2::new(
                            center.x + (outer_r - 1.5) * a.cos(),
                            center.y + (outer_r - 1.5) * a.sin(),
                        )
                    })
                    .collect();
                painter.line(arc_pts, Stroke::new(2.6, arc_col));
            }
        };

    if n > 0 {
        let tau = std::f32::consts::TAU;
        let step = tau / n as f32;
        let half_gap = if n > 1 { 0.032_f32.min(step * 0.12) } else { 0.0 };

        for (i, &tool) in favorites.iter().enumerate() {
            let a_mid = -std::f32::consts::FRAC_PI_2 + (i as f32) * step;
            let a0 = a_mid - step * 0.5 + half_gap;
            let a1 = a_mid + step * 0.5 - half_gap;
            let is_hov = hovered_idx == Some(i);
            let is_act = tool == active_tool;

            let petal_r_in = r_in + 3.0;
            let petal_r_out = if is_hov { r_out + 5.0 } else { r_out - 2.0 };
            let fill = if is_hov {
                pal.rail_btn_active_bg
            } else if is_act {
                Color32::from_rgba_unmultiplied(
                    pal.accent.r(),
                    pal.accent.g(),
                    pal.accent.b(),
                    42,
                )
            } else {
                pal.window_fill
            };

            if n == 1 {
                painter.circle_filled(center, petal_r_out, fill);
                if is_hov {
                    painter.circle_stroke(center, petal_r_out - 1.0, Stroke::new(2.5, pal.accent));
                }
            } else {
                draw_annular_petal(
                    a0,
                    a1,
                    petal_r_in,
                    petal_r_out,
                    fill,
                    is_hov.then_some(pal.accent),
                );
            }

            let icon_r = if is_hov { r_mid + 3.0 } else { r_mid };
            let icon_sz = if is_hov { 26.0 } else { 22.0 } * scale;
            let icon_center = Pos2::new(center.x + icon_r * a_mid.cos(), center.y + icon_r * a_mid.sin());
            let icon_rect = Rect::from_center_size(icon_center, egui::Vec2::splat(icon_sz));
            let fg = if is_hov || is_act {
                pal.rail_btn_active_fg
            } else {
                pal.rail_btn_idle_fg
            };
            egui::Image::new(tool.icon()).tint(fg).paint_at(ui, icon_rect);
        }
    }

    // Center hub + directional pointer indicator
    painter.circle_filled(center, r_in, pal.window_fill);
    painter.circle_stroke(
        center,
        r_in,
        Stroke::new(
            1.6,
            if hovered_idx.is_some() {
                pal.accent
            } else {
                pal.chart_border
            },
        ),
    );
    if let (Some(p), Some(_)) = (pointer, hovered_idx) {
        let dir = (p - center).normalized();
        let dot = center + dir * (r_in - 4.0);
        painter.circle_filled(dot, 3.0, pal.accent);
    }

    if let Some(idx) = hovered_idx {
        let tool = favorites[idx];
        let preview_rect = Rect::from_center_size(
            center + egui::Vec2::new(0.0, -9.0 * scale),
            egui::Vec2::splat(18.0 * scale),
        );
        egui::Image::new(tool.icon())
            .tint(pal.accent)
            .paint_at(ui, preview_rect);
        let lbl = crate::i18n::drawing_tool_label(lang, tool);
        painter.text(
            center + egui::Vec2::new(0.0, 13.0 * scale),
            Align2::CENTER_CENTER,
            lbl,
            FontId::proportional(9.5),
            pal.accent,
        );
    } else {
        let center_txt = if n == 0 {
            lang.pick([
                "No Favorites",
                "Favori Yok",
                "Keine Favoriten",
                "Aucun favori",
                "Sin favoritos",
                "Nessun preferito",
                "Sem favoritos",
                "कोई पसंदीदा नहीं",
                "Нет избранного",
                "کوئی پسندیدہ نہیں",
            ])
        } else {
            lang.pick([
                "Favorites",
                "Favoriler",
                "Favoriten",
                "Favoris",
                "Favoritos",
                "Preferiti",
                "Favoritos",
                "पसंदीदा",
                "Избранное",
                "پسندیدہ",
            ])
        };
        painter.text(
            center,
            Align2::CENTER_CENTER,
            center_txt,
            FontId::proportional(11.0),
            pal.muted_fg,
        );
    }

    hovered_idx
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_trade_history_markers<FY: Fn(f64) -> f32>(
    plot_painter: &egui::Painter,
    plot_rect: Rect,
    symbol: &str,
    history_deals: &[HistoryDealItem],
    positions: &[PositionItem],
    xf: &ChartTransform,
    price_to_y: FY,
    pal: &ThemePalette,
) {
    let draw_triangle = |pos: Pos2, is_buy: bool, fill: Color32| {
        let r = 5.5_f32;
        let h = r * 1.65;
        let pts = if is_buy {
            vec![
                Pos2::new(pos.x, pos.y),
                Pos2::new(pos.x - r * 0.85, pos.y + h),
                Pos2::new(pos.x + r * 0.85, pos.y + h),
            ]
        } else {
            vec![
                Pos2::new(pos.x, pos.y),
                Pos2::new(pos.x - r * 0.85, pos.y - h),
                Pos2::new(pos.x + r * 0.85, pos.y - h),
            ]
        };
        plot_painter.add(egui::Shape::convex_polygon(
            pts,
            fill,
            Stroke::new(1.0, contrast_text(fill)),
        ));
    };

    let sym_deals: Vec<&HistoryDealItem> = history_deals
        .iter()
        .filter(|d| {
            d.symbol == symbol
                && d.price > 0.0
                && d.time > 0
                && (d.deal_type == "BUY" || d.deal_type == "SELL")
        })
        .collect();

    let mut in_by_pos: HashMap<u64, &HistoryDealItem> = HashMap::new();
    for &d in &sym_deals {
        if d.position_id > 0 && (d.entry == "IN" || d.entry == "INOUT") {
            in_by_pos.entry(d.position_id).or_insert(d);
        }
    }

    let min_x = plot_rect.min.x - 12.0;
    let max_x = plot_rect.max.x + 12.0;

    for &d in &sym_deals {
        if d.position_id > 0 && (d.entry == "OUT" || d.entry == "OUT_BY" || d.entry == "INOUT") {
            if let Some(&in_d) = in_by_pos.get(&d.position_id) {
                if in_d.ticket != d.ticket {
                    let x0 = xf.candle_center_x(in_d.time);
                    let x1 = xf.candle_center_x(d.time);
                    if x0.max(x1) >= min_x && x0.min(x1) <= max_x {
                        let p0 = Pos2::new(x0, price_to_y(in_d.price));
                        let p1 = Pos2::new(x1, price_to_y(d.price));
                        let line_col = if in_d.deal_type == "BUY" {
                            pal.entry_buy_line
                        } else {
                            pal.entry_sell_line
                        };
                        draw_dashed_segment(plot_painter, p0, p1, Stroke::new(1.1, line_col));
                    }
                }
            }
        }
    }

    for &d in &sym_deals {
        let x = xf.candle_center_x(d.time);
        if x < min_x || x > max_x {
            continue;
        }
        let is_buy = d.deal_type == "BUY";
        let fill = if is_buy { pal.entry_buy_line } else { pal.entry_sell_line };
        draw_triangle(Pos2::new(x, price_to_y(d.price)), is_buy, fill);
    }

    for pos in positions {
        if pos.symbol != symbol || pos.open_time <= 0 || pos.open_price <= 0.0 {
            continue;
        }
        let already_marked = sym_deals.iter().any(|d| {
            (d.position_id == pos.ticket || d.ticket == pos.ticket)
                || (d.time == pos.open_time && (d.price - pos.open_price).abs() < 1e-9)
        });
        if already_marked {
            continue;
        }
        let x = xf.candle_center_x(pos.open_time);
        if x < min_x || x > max_x {
            continue;
        }
        let is_buy = pos.side.eq_ignore_ascii_case("BUY");
        let fill = if is_buy { pal.entry_buy_line } else { pal.entry_sell_line };
        draw_triangle(Pos2::new(x, price_to_y(pos.open_price)), is_buy, fill);
    }
}
