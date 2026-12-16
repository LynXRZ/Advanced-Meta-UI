use eframe::egui::{self, RichText};

use crate::drawings::{build_setup_orders, trade_setup_summary, DrawingGeometry};
use crate::i18n::{add_alarm_at_label, arm_alarm_label, delete_alarm_label, pause_alarm_label, setup_summary_line};

use super::geometry::{alert_condition_for_price, fmt_price};
use super::{AlarmDragState, ChartOutput, ChartParams, ChartState};

pub(crate) fn show_chart_context_menu(
    response: &egui::Response,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    hovered_alarm: Option<AlarmDragState>,
    hover_price: Option<f64>,
    hovered_setup: Option<u64>,
    out: &mut ChartOutput,
) {
    let lang = params.lang;
    let m = &lang.strings().setup_menu;
    response.context_menu(|ui| {
        if let Some(setup_id) = hovered_setup {
            let _ = render_setup_editor(ui, state, params, setup_id, out, true);
            return;
        }
        if let Some(al) = hovered_alarm {
            let is_enabled = params
                .alerts
                .iter()
                .find(|a| a.id == al.alert_id)
                .is_some_and(|a| a.enabled);
            let price_str = fmt_price(al.orig_price, params.digits);
            let lbl = if is_enabled {
                pause_alarm_label(lang, &price_str)
            } else {
                arm_alarm_label(lang, &price_str)
            };
            if ui.button(lbl).clicked() {
                out.toggle_alert = Some(al.alert_id);
                ui.close();
            }
            if ui.button(delete_alarm_label(lang, &price_str)).clicked() {
                out.delete_alert = Some(al.alert_id);
                ui.close();
            }
            ui.separator();
        }
        if let Some(p) = hover_price {
            if ui
                .button(add_alarm_at_label(lang, &fmt_price(p, params.digits)))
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
        if ui.button(m.new_order_f9).clicked() {
            out.open_order_ticket = true;
            ui.close();
        }
        if ui.button(m.reset_chart_view).clicked() {
            state.bar_spacing = 9.0;
            state.right_offset_bars = if state.chart_shift { -4.0 } else { 0.0 };
            state.auto_price_scale = true;
            ui.close();
        }
        if ui.button(m.refresh).clicked() {
            out.refresh_chart = true;
            ui.close();
        }
        let drawing_count = state.drawings.count_for(params.symbol);
        if ui
            .add_enabled(drawing_count > 0, egui::Button::new(m.clear_drawings))
            .clicked()
        {
            state.drawings.clear_symbol(params.symbol);
            ui.close();
        }
        ui.separator();
        if ui.button(m.settings_ellipsis).clicked() {
            out.open_settings = true;
            ui.close();
        }
    });
}

/// Floating quick-edit window shown automatically whenever a `TradeSetup` is on
/// the chart, letting the user adjust levels, risk, order type (Auto/Market/Limit/Stop),
/// split entries, extra TPs, and submit or delete the setup without right-clicking.
pub(super) fn show_setup_quick_window(
    ui: &egui::Ui,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    plot_rect: egui::Rect,
    out: &mut ChartOutput,
) {
    if !params.is_active {
        return;
    }
    let setup_info = {
        let list = state.drawings.drawings_for(params.symbol);
        let from_selected = state.drawings.selected_id.and_then(|sel| {
            list.iter().find(|d| {
                d.id == sel && matches!(d.geometry, DrawingGeometry::TradeSetup { .. })
            })
        });
        let target = from_selected.or_else(|| {
            list.iter()
                .rev()
                .find(|d| matches!(d.geometry, DrawingGeometry::TradeSetup { .. }))
        });
        target.and_then(|d| match d.geometry {
            DrawingGeometry::TradeSetup { is_long, .. } => Some((d.id, is_long)),
            _ => None,
        })
    };
    let Some((setup_id, is_long)) = setup_info else {
        return;
    };

    let m = &params.lang.strings().setup_menu;
    let title = if is_long {
        m.long_setup_label
    } else {
        m.short_setup_label
    };
    let default_x = (plot_rect.max.x - 295.0).max(plot_rect.min.x + 12.0);
    let default_y = plot_rect.min.y + 12.0;
    egui::Window::new(title)
        .id(egui::Id::NULL.with("setup_quick_window"))
        .default_pos(egui::pos2(default_x, default_y))
        .default_width(280.0)
        .resizable(false)
        .collapsible(true)
        .show(ui.ctx(), |ui| {
            let _ = render_setup_editor(ui, state, params, setup_id, out, false);
        });
}

/// Shared editor body for `DrawingGeometry::TradeSetup` used by both the right-click
/// context menu and the floating quick-edit window.
fn render_setup_editor(
    ui: &mut egui::Ui,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    setup_id: u64,
    out: &mut ChartOutput,
    close_popup_on_action: bool,
) -> bool {
    let digits = params.digits;
    let lang = params.lang;
    let m = &lang.strings().setup_menu;
    let step = 10f64.powi(-(digits as i32));
    let mut place = false;
    let mut delete = false;

    {
        let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) else {
            return false;
        };
        let Some(d) = list.iter_mut().find(|d| d.id == setup_id) else {
            return false;
        };
        let DrawingGeometry::TradeSetup {
            is_long,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            risk_mode,
            split_entries,
            order_type,
            ..
        } = &mut d.geometry
        else {
            return false;
        };

        if close_popup_on_action {
            ui.label(
                RichText::new(if *is_long {
                    m.long_setup_label
                } else {
                    m.short_setup_label
                })
                .strong(),
            );
            ui.separator();
        }

        ui.horizontal(|ui| {
            let order_lbl = match lang {
                crate::i18n::Language::English => "Type:",
                crate::i18n::Language::Turkish => "Tür:",
            };
            ui.label(order_lbl);
            for (kind, lbl) in [
                (crate::drawings::SetupOrderType::Auto, "Auto"),
                (crate::drawings::SetupOrderType::Market, "Market"),
                (crate::drawings::SetupOrderType::Limit, "Limit"),
                (crate::drawings::SetupOrderType::Stop, "Stop"),
            ] {
                if ui.selectable_label(*order_type == kind, lbl).clicked() {
                    *order_type = kind;
                    if kind == crate::drawings::SetupOrderType::Market {
                        if let Some(p) = params
                            .latest_tick
                            .map(|t| if *is_long { t.ask } else { t.bid })
                            .filter(|p| *p > 0.0)
                            .or_else(|| params.bars.last().map(|b| b.close))
                        {
                            *entry_price = p;
                        }
                    }
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label(m.risk_label);
            if ui.selectable_label(risk_mode.is_percent(), "%").clicked() {
                *risk_mode = crate::drawings::RiskMode::Percent(risk_mode.value());
            }
            if ui.selectable_label(!risk_mode.is_percent(), "$").clicked() {
                *risk_mode = crate::drawings::RiskMode::Dollar(risk_mode.value());
            }
            let mut val = risk_mode.value();
            if ui
                .add(egui::DragValue::new(&mut val).speed(0.1).range(0.0..=1_000_000.0))
                .changed()
            {
                *risk_mode = risk_mode.with_value(val.max(0.0));
            }
        });

        ui.horizontal(|ui| {
            ui.label(m.entry_label);
            ui.add_enabled(
                *order_type != crate::drawings::SetupOrderType::Market,
                egui::DragValue::new(entry_price).speed(step).fixed_decimals(digits),
            );
        });
        ui.horizontal(|ui| {
            ui.label(m.sl_label);
            ui.add(egui::DragValue::new(sl_price).speed(step).fixed_decimals(digits));
        });
        ui.horizontal(|ui| {
            ui.label(m.tp_label);
            ui.add(egui::DragValue::new(tp_price).speed(step).fixed_decimals(digits));
        });

        ui.horizontal(|ui| {
            ui.label(m.split_entries_label);
            let mut n = *split_entries as i32;
            if ui.add(egui::DragValue::new(&mut n).range(1..=10)).changed() {
                *split_entries = n.clamp(1, 10) as u32;
            }
        });

        ui.label(m.extra_tps_label);
        let mut remove_idx = None;
        for (i, (px, pct)) in extra_tps.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("TP{}:", i + 2));
                ui.add(egui::DragValue::new(px).speed(step).fixed_decimals(digits));
                ui.add(egui::DragValue::new(pct).speed(1.0).range(0.0..=100.0).suffix("%"));
                if ui.small_button("x").clicked() {
                    remove_idx = Some(i);
                }
            });
        }
        if let Some(i) = remove_idx {
            extra_tps.remove(i);
        }
        if ui.button(m.add_tp_btn).clicked() {
            let base = extra_tps.last().map(|(p, _)| *p).unwrap_or(*tp_price);
            let offset = ((*tp_price - *entry_price).abs() * 0.25).max(step * 50.0);
            let next_tp = if *is_long {
                base + offset
            } else {
                (base - offset).max(1e-8)
            };
            extra_tps.push((next_tp, 25.0));
        }

        ui.separator();
        match trade_setup_summary(
            &d.geometry,
            params.account_equity,
            params.setup_tick_value,
            params.setup_tick_size,
        ) {
            Some(summary) => {
                ui.label(setup_summary_line(
                    lang,
                    summary.total_volume,
                    summary.risk_amount,
                    summary.reward_amount,
                ));
            }
            None => {
                ui.label(m.fetching_symbol_info);
            }
        }

        ui.horizontal(|ui| {
            if ui.button(m.place_orders_btn).clicked() {
                place = true;
            }
            if ui.button(m.delete_setup_btn).clicked() {
                delete = true;
            }
        });
    }

    if place {
        let mut placed_any = false;
        if let Some(d) = state.drawings.drawings_for(params.symbol).iter().find(|d| d.id == setup_id) {
            if let DrawingGeometry::TradeSetup { is_long, .. } = &d.geometry {
                let current_price = params
                    .latest_tick
                    .map(|t| if *is_long { t.ask } else { t.bid })
                    .filter(|p| *p > 0.0)
                    .or_else(|| params.bars.last().map(|b| b.close))
                    .unwrap_or(0.0);
                if let Some(orders) = build_setup_orders(
                    &d.geometry,
                    params.symbol,
                    params.account_equity,
                    params.setup_tick_value,
                    params.setup_tick_size,
                    params.setup_volume_min,
                    params.setup_volume_max,
                    params.setup_volume_step,
                    current_price,
                ) {
                    out.place_setup_orders.extend(orders);
                    placed_any = true;
                }
            }
        }
        if placed_any {
            if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
                list.retain(|d| d.id != setup_id);
            }
            if state.drawings.selected_id == Some(setup_id) {
                state.drawings.selected_id = None;
            }
        }
        if close_popup_on_action {
            ui.close();
        }
        return true;
    }
    if delete {
        if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
            list.retain(|d| d.id != setup_id);
        }
        if state.drawings.selected_id == Some(setup_id) {
            state.drawings.selected_id = None;
        }
        if close_popup_on_action {
            ui.close();
        }
        return true;
    }
    false
}
