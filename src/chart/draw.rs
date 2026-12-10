use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke};

use crate::protocol::{candle_countdown_seconds, format_candle_countdown, BarItem, TickItem, Timeframe};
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

/// Returns the fixed pixel width micro-candles should use at this zoom level, or
/// `None` when there's enough room (`bar_spacing`) for normal candlestick body+wick
/// rendering to look clean. Below the threshold, sub-pixel body-width rounding during
/// rasterization causes candles to look inconsistently merged or gapped, so instead we
/// switch to single vertical lines at a small set of fixed widths that scale up as the
/// view zooms in.
pub(crate) fn micro_line_width_for_spacing(bar_spacing: f32) -> Option<f32> {
    if bar_spacing < 4.0 {
        Some(1.0)
    } else if bar_spacing < 7.0 {
        Some(3.0)
    } else if bar_spacing < 11.0 {
        Some(5.0)
    } else {
        None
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
            format!("Alarm -> {}", fmt_price(ad.preview_price, digits))
        } else if a.enabled {
            format!("Alarm {} {}", a.condition.label(), fmt_price(display_price, digits))
        } else {
            format!("Alarm (Paused) {}", fmt_price(display_price, digits))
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
                let rem_sec = candle_countdown_seconds(timeframe, bars.last().map(|b| b.time), server_now_sec);
                let cd_text = format_candle_countdown(timeframe, rem_sec);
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

/// Height of the dedicated HUD strip reserved above the plot area (see
/// `render_chart`'s geometry block, which shrinks `plot_rect`'s top edge by this much
/// so the HUD never overlaps candles).
pub const HUD_STRIP_HEIGHT: f32 = 34.0;

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_hud(
    painter: &egui::Painter,
    hud_strip_rect: Rect,
    symbol: &str,
    timeframe: Timeframe,
    latest_tick: Option<&TickItem>,
    loading_history: bool,
    hud_bar: Option<BarItem>,
    digits: usize,
    pal: &ThemePalette,
) {
    painter.rect_filled(hud_strip_rect, 0.0, pal.hud_bg);
    painter.line_segment(
        [
            Pos2::new(hud_strip_rect.min.x, hud_strip_rect.max.y),
            Pos2::new(hud_strip_rect.max.x, hud_strip_rect.max.y),
        ],
        Stroke::new(1.0, pal.hud_border),
    );

    let spread_txt = latest_tick
        .filter(|t| t.ask > 0.0 && t.bid > 0.0)
        .map(|t| {
            let pts = ((t.ask - t.bid) * 10.0_f64.powi(digits as i32)).round() as i64;
            format!(
                "  Bid {}  Ask {}  Spread {} pts",
                fmt_price(t.bid, digits),
                fmt_price(t.ask, digits),
                pts
            )
        })
        .unwrap_or_default();
    let loading_txt = if loading_history { "  [Loading history...]" } else { "" };
    painter.text(
        Pos2::new(hud_strip_rect.min.x + 8.0, hud_strip_rect.min.y + 10.0),
        Align2::LEFT_CENTER,
        format!("{}  {}{}{}", symbol, timeframe.as_str(), spread_txt, loading_txt),
        FontId::proportional(12.0),
        pal.hud_title,
    );

    if let Some(b) = hud_bar {
        painter.text(
            Pos2::new(hud_strip_rect.min.x + 8.0, hud_strip_rect.min.y + 24.0),
            Align2::LEFT_CENTER,
            format!(
                "O {}   H {}   L {}   C {}   V {}",
                fmt_price(b.open, digits),
                fmt_price(b.high, digits),
                fmt_price(b.low, digits),
                fmt_price(b.close, digits),
                b.volume
            ),
            FontId::monospace(11.0),
            pal.hud_subtitle,
        );
    }
}

pub(crate) fn draw_auto_pill(painter: &egui::Painter, corner_rect: Rect, auto_price_scale: bool, pal: &ThemePalette) {
    let auto_bg = if auto_price_scale { pal.auto_pill_bg_on } else { pal.auto_pill_bg_off };
    let auto_fg = if auto_price_scale { pal.auto_pill_fg_on } else { pal.auto_pill_fg_off };
    let pill_rect = corner_rect.shrink(3.0);
    painter.rect_filled(pill_rect, CornerRadius::same(3), auto_bg);
    painter.text(pill_rect.center(), Align2::CENTER_CENTER, "AUTO", FontId::monospace(9.5), auto_fg);
}
