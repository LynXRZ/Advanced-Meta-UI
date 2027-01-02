use eframe::egui::{text::LayoutJob, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, TextFormat, Vec2};

use crate::protocol::{estimate_price_pnl, format_pnl_badge, OrderItem, PositionItem};

use super::geometry::fmt_price;

#[derive(Clone, Copy)]
pub(crate) struct TradeLineSpec {
    pub(crate) open_price: f64,
    pub(crate) sl_price: f64,
    pub(crate) ref_risk_dist: Option<f64>,
    pub(crate) is_buy: bool,
    pub(crate) volume: f64,
    pub(crate) tick_value: f64,
    pub(crate) tick_size: f64,
    pub(crate) live_price: Option<f64>,
    pub(crate) live_profit: Option<f64>,
}

pub(crate) fn compute_r_multiple_with_ref(
    open_price: f64,
    sl_price: f64,
    ref_risk_dist: Option<f64>,
    is_buy: bool,
    target_price: f64,
) -> Option<f64> {
    if !open_price.is_finite() || !target_price.is_finite() {
        return None;
    }
    let risk_dist = match ref_risk_dist.filter(|&r| r > 1e-12 && r.is_finite()) {
        Some(r) => r,
        None => {
            if sl_price <= 0.0 || !sl_price.is_finite() {
                return None;
            }
            (open_price - sl_price).abs()
        }
    };
    if risk_dist <= 1e-12 {
        return None;
    }
    let signed_move = if is_buy {
        target_price - open_price
    } else {
        open_price - target_price
    };
    let r = signed_move / risk_dist;
    r.is_finite().then_some(r)
}

pub(crate) fn compute_r_multiple(
    open_price: f64,
    sl_price: f64,
    is_buy: bool,
    target_price: f64,
) -> Option<f64> {
    compute_r_multiple_with_ref(open_price, sl_price, None, is_buy, target_price)
}

pub(crate) fn format_stop_line_label(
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
    let r_prefix = compute_r_multiple_with_ref(
        spec.open_price,
        spec.sl_price,
        spec.ref_risk_dist,
        spec.is_buy,
        target_price,
    )
    .map(|r| format!("{r:+.2}R "))
    .unwrap_or_default();
    if preview {
        format!("{r_prefix}{kind} -> {}{badge}", fmt_price(target_price, digits))
    } else {
        format!("{r_prefix}{kind}{badge}")
    }
}

pub(crate) fn format_position_line_segments(
    pos: &PositionItem,
    ref_risk_dist: Option<f64>,
    hide_sensitive: bool,
    side_col: Color32,
    profit_col: Color32,
    loss_col: Color32,
) -> Vec<(String, Color32)> {
    let is_buy = pos.side.eq_ignore_ascii_case("BUY");
    let r_suffix = compute_r_multiple_with_ref(
        pos.open_price,
        pos.sl,
        ref_risk_dist,
        is_buy,
        pos.current_price,
    )
    .map(|r| format!(" | {r:+.2}R"))
    .unwrap_or_default();
    if hide_sensitive {
        vec![
            (format!("{} •••• ", pos.side), side_col),
            ("(••••)".to_string(), side_col),
        ]
    } else {
        let pnl_col = if pos.profit >= 0.0 { profit_col } else { loss_col };
        vec![
            (format!("{} {} ", pos.side, pos.volume), side_col),
            (format!("({:+.2}{r_suffix})", pos.profit), pnl_col),
        ]
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn format_position_line_label(pos: &PositionItem, hide_sensitive: bool) -> String {
    let is_buy = pos.side.eq_ignore_ascii_case("BUY");
    let r_suffix = compute_r_multiple(pos.open_price, pos.sl, is_buy, pos.current_price)
        .map(|r| format!(" | {r:+.2}R"))
        .unwrap_or_default();
    if hide_sensitive {
        format!("{} •••• (••••)", pos.side)
    } else {
        format!("{} {} ({:+.2}{r_suffix})", pos.side, pos.volume, pos.profit)
    }
}

pub(crate) fn format_order_line_label(ord: &OrderItem, hide_sensitive: bool) -> String {
    if hide_sensitive {
        format!("{} •••• #{}", ord.order_type, ord.ticket)
    } else {
        format!("{} {} #{}", ord.order_type, ord.volume, ord.ticket)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LabelSide {
    Left,
    Right,
}

pub(crate) fn candles_reach_right(plot_rect: Rect, candle_shapes: &[(Rect, f32)]) -> bool {
    let zone_w = (plot_rect.width() * 0.22).clamp(60.0, 120.0);
    let threshold_x = plot_rect.max.x - zone_w;
    candle_shapes
        .iter()
        .any(|&(shape, _)| shape.max.x >= threshold_x && shape.min.x <= plot_rect.max.x)
}

pub(crate) fn candle_overlap_opacity(pill_rect: Rect, candle_shapes: &[(Rect, f32)]) -> f32 {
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
    (0.38 - 0.30 * t).clamp(0.08, 0.38)
}

pub(crate) fn resolve_side_label_rect(
    plot_rect: Rect,
    y: f32,
    text_size: Vec2,
    side: LabelSide,
    placed: &mut Vec<Rect>,
) -> Rect {
    let pill_w = (text_size.x + 12.0).min((plot_rect.width() - 12.0).max(24.0));
    let pill_h = (text_size.y + 4.0).max(16.0);
    let min_x = plot_rect.min.x + 6.0;
    let max_x = (plot_rect.max.x - 6.0).max(min_x + pill_w);
    let base_max_y = (y - 3.0).clamp(
        plot_rect.min.y + pill_h + 2.0,
        (plot_rect.max.y - 2.0).max(plot_rect.min.y + pill_h + 2.0),
    );

    let anchor_rect = |top_y: f32, bot_y: f32| -> Rect {
        match side {
            LabelSide::Right => {
                let bx = (plot_rect.max.x - 8.0).max(min_x + pill_w);
                Rect::from_min_max(Pos2::new((bx - pill_w).max(min_x), top_y), Pos2::new(bx, bot_y))
            }
            LabelSide::Left => {
                let bx = plot_rect.min.x + 8.0;
                Rect::from_min_max(Pos2::new(bx, top_y), Pos2::new((bx + pill_w).min(max_x), bot_y))
            }
        }
    };

    let mut candidate = anchor_rect(base_max_y - pill_h, base_max_y);

    for _ in 0..32 {
        let Some(hit) = placed
            .iter()
            .copied()
            .find(|r| r.expand2(Vec2::new(4.0, 2.0)).intersects(candidate))
        else {
            break;
        };
        let shifted = match side {
            LabelSide::Right => {
                let shifted_max_x = hit.min.x - 6.0;
                (shifted_max_x - pill_w >= min_x).then(|| {
                    Rect::from_min_max(
                        Pos2::new(shifted_max_x - pill_w, candidate.min.y),
                        Pos2::new(shifted_max_x, candidate.max.y),
                    )
                })
            }
            LabelSide::Left => {
                let shifted_min_x = hit.max.x + 6.0;
                (shifted_min_x + pill_w <= max_x).then(|| {
                    Rect::from_min_max(
                        Pos2::new(shifted_min_x, candidate.min.y),
                        Pos2::new(shifted_min_x + pill_w, candidate.max.y),
                    )
                })
            }
        };
        if let Some(next_rect) = shifted {
            candidate = next_rect;
        } else {
            let next_max_y = candidate.min.y - 3.0;
            if next_max_y - pill_h >= plot_rect.min.y + 2.0 {
                candidate = anchor_rect(next_max_y - pill_h, next_max_y);
            } else {
                let alt_min_y = candidate.max.y + 3.0;
                if alt_min_y + pill_h <= plot_rect.max.y - 2.0 {
                    candidate = anchor_rect(alt_min_y, alt_min_y + pill_h);
                } else {
                    break;
                }
            }
        }
    }

    placed.push(candidate);
    candidate
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn resolve_right_label_rect(
    plot_rect: Rect,
    y: f32,
    text_size: Vec2,
    placed: &mut Vec<Rect>,
) -> Rect {
    resolve_side_label_rect(plot_rect, y, text_size, LabelSide::Right, placed)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_side_pill_segments(
    plot_painter: &eframe::egui::Painter,
    plot_rect: Rect,
    y: f32,
    segments: &[(String, Color32)],
    border_color: Color32,
    font_size: f32,
    hud_bg: Color32,
    side_t: f32,
    candle_shapes: &[(Rect, f32)],
    placed_right: &mut Vec<Rect>,
    placed_left: &mut Vec<Rect>,
) -> Rect {
    let font = FontId::proportional(font_size);
    let build_job = |opacity: f32| {
        let mut job = LayoutJob::default();
        for (text, col) in segments {
            let c = if opacity < 0.999 {
                col.linear_multiply(opacity)
            } else {
                *col
            };
            job.append(
                text,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: c,
                    ..Default::default()
                },
            );
        }
        job
    };
    let size_galley = plot_painter.layout_job(build_job(1.0));
    let pill_rect = if side_t <= 0.001 {
        resolve_side_label_rect(plot_rect, y, size_galley.size(), LabelSide::Right, placed_right)
    } else if side_t >= 0.999 {
        resolve_side_label_rect(plot_rect, y, size_galley.size(), LabelSide::Left, placed_left)
    } else {
        let r_right =
            resolve_side_label_rect(plot_rect, y, size_galley.size(), LabelSide::Right, placed_right);
        let r_left =
            resolve_side_label_rect(plot_rect, y, size_galley.size(), LabelSide::Left, placed_left);
        Rect::from_min_size(r_right.min.lerp(r_left.min, side_t), r_right.size())
    };
    let base_opacity = candle_overlap_opacity(pill_rect, candle_shapes);
    let opacity = (base_opacity + (1.0 - base_opacity) * side_t).clamp(0.0, 1.0);
    let galley = if opacity < 0.999 {
        plot_painter.layout_job(build_job(opacity))
    } else {
        size_galley
    };
    plot_painter.rect_filled(pill_rect, CornerRadius::same(4), hud_bg.linear_multiply(opacity));
    plot_painter.rect_stroke(
        pill_rect,
        CornerRadius::same(4),
        Stroke::new(1.0, border_color.linear_multiply(0.75 * opacity)),
        eframe::egui::StrokeKind::Inside,
    );
    let text_pos = Pos2::new(
        pill_rect.min.x + 6.0,
        pill_rect.center().y - galley.size().y * 0.5,
    );
    plot_painter.galley(text_pos, galley, border_color);
    pill_rect
}
