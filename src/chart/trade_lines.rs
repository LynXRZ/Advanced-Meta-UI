use eframe::egui::{Pos2, Rect, Vec2};

use crate::protocol::{estimate_price_pnl, format_pnl_badge, OrderItem, PositionItem};

use super::geometry::fmt_price;

#[derive(Clone, Copy)]
pub(crate) struct TradeLineSpec {
    pub(crate) open_price: f64,
    pub(crate) is_buy: bool,
    pub(crate) volume: f64,
    pub(crate) tick_value: f64,
    pub(crate) tick_size: f64,
    pub(crate) live_price: Option<f64>,
    pub(crate) live_profit: Option<f64>,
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
    if preview {
        format!("{kind} -> {}{badge}", fmt_price(target_price, digits))
    } else {
        format!("{kind}{badge}")
    }
}

pub(crate) fn format_position_line_label(pos: &PositionItem, hide_sensitive: bool) -> String {
    if hide_sensitive {
        format!("{} •••• (••••)", pos.side)
    } else {
        format!("{} {} ({:+.2})", pos.side, pos.volume, pos.profit)
    }
}

pub(crate) fn format_order_line_label(ord: &OrderItem, hide_sensitive: bool) -> String {
    if hide_sensitive {
        format!("{} •••• #{}", ord.order_type, ord.ticket)
    } else {
        format!("{} {} #{}", ord.order_type, ord.volume, ord.ticket)
    }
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
    (1.0 - 0.97 * t).clamp(0.03, 1.0)
}

pub(crate) fn resolve_right_label_rect(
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
