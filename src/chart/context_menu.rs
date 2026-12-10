use eframe::egui;

use super::geometry::{alert_condition_for_price, fmt_price};
use super::{AlarmDragState, ChartOutput, ChartParams, ChartState};

pub(crate) fn show_chart_context_menu(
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
