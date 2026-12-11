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
            show_setup_menu(ui, state, params, setup_id, out);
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

/// Risk/entry config menu for a `DrawingGeometry::TradeSetup`, opened by
/// right-clicking directly on one of its entry/SL/TP lines. Edits the setup's fields
/// live, shows the computed lot size / risk / reward, and offers "Place Order(s)"
/// (builds concrete orders and hands them to `out.place_setup_orders` -- the app
/// submits each as its own `DriverCommand::PlaceOrder`, then removes the setup drawing
/// so it can't be clicked again and resubmit the same trade) and "Delete Setup".
fn show_setup_menu(
    ui: &mut egui::Ui,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    setup_id: u64,
    out: &mut ChartOutput,
) {
    let digits = params.digits;
    let lang = params.lang;
    let m = &lang.strings().setup_menu;
    let step = 10f64.powi(-(digits as i32));
    let mut place = false;
    let mut delete = false;

    {
        let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) else {
            return;
        };
        let Some(d) = list.iter_mut().find(|d| d.id == setup_id) else {
            return;
        };
        let DrawingGeometry::TradeSetup {
            is_long,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            risk_mode,
            split_entries,
            ..
        } = &mut d.geometry
        else {
            return;
        };

        ui.label(RichText::new(if *is_long { m.long_setup_label } else { m.short_setup_label }).strong());
        ui.separator();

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
            ui.add(egui::DragValue::new(entry_price).speed(step).fixed_decimals(digits));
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
            extra_tps.push((*tp_price, 0.0));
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

        if ui.button(m.place_orders_btn).clicked() {
            place = true;
        }
        if ui.button(m.delete_setup_btn).clicked() {
            delete = true;
        }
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
        // Remove the setup once its orders are actually submitted so it can't be
        // clicked again by accident and re-submit the same trade a second time; the
        // real position/pending order is now visible via the app's normal
        // positions/orders rendering instead.
        if placed_any {
            if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
                list.retain(|d| d.id != setup_id);
            }
            if state.drawings.selected_id == Some(setup_id) {
                state.drawings.selected_id = None;
            }
        }
        ui.close();
    }
    if delete {
        if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
            list.retain(|d| d.id != setup_id);
        }
        state.drawings.selected_id = None;
        ui.close();
    }
}
