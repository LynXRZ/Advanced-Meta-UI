use eframe::egui::{Pos2, Rect};

#[cfg(test)]
use crate::protocol::{OrderItem, PositionItem};
use crate::toolbox::PriceAlert;

use super::geometry::round_price;
use super::{AlarmDragState, TradeDragKind, TradeDragState};

pub(crate) fn find_hovered_alarm_line(
    pos: Pos2,
    plot_rect: Rect,
    min_p: f64,
    max_p: f64,
    alerts: &[PriceAlert],
    symbol: &str,
    hide_triggered: bool,
) -> Option<AlarmDragState> {
    if !plot_rect.contains(pos) || max_p <= min_p {
        return None;
    }
    // Only the right-edge triangle marker is grabbable, even when the alarm line is shown.
    if pos.x < plot_rect.max.x - 20.0 {
        return None;
    }
    let span = (max_p - min_p).max(1e-9);
    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot_rect.max.y - ratio * plot_rect.height()
    };

    const HIT_RADIUS_PX: f32 = 7.5;
    let mut best: Option<(f32, AlarmDragState)> = None;
    for a in alerts {
        if !a.visible_on_chart(symbol, hide_triggered) {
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

#[cfg(test)]
pub(crate) fn find_hovered_trade_line(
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
            check_levels(o.ticket, true, o.order_type.to_uppercase().contains("BUY"), o.price, o.sl, o.tp);
        }
    }

    best.map(|(_, _, td)| td)
}

pub(crate) fn commit_trade_drag(td: &TradeDragState, digits: usize) -> Option<(u64, f64, f64)> {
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
