use eframe::egui::{self, RichText};

use crate::drawings::{
    build_setup_orders, is_on_last_candle, trade_setup_summary, DrawingGeometry, DrawingTool,
    PlannedOrder, RiskMode, SetupOrderType, TfRange, TimeframeVisibility, ToolDrawingDefaults,
};
use crate::i18n::{
    add_alarm_at_label, arm_alarm_label, delete_alarm_label, drawing_tool_label, pause_alarm_label,
    Language,
};
use crate::theme::{LineStyle, ThemePalette};

use super::geometry::fmt_price;
use super::{AlarmDragState, ChartOutput, ChartParams, ChartState, DrawingSettingsTab};

pub(crate) fn show_chart_context_menu(
    response: &egui::Response,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    hovered_alarm: Option<AlarmDragState>,
    hovered_trade: Option<super::TradeDragState>,
    hover_price: Option<f64>,
    hovered_setup: Option<u64>,
    out: &mut ChartOutput,
) {
    let lang = params.lang;
    let m = &lang.strings().setup_menu;
    let is_note = hovered_setup.is_some_and(|id| {
        state.drawings.drawings_for(params.symbol).iter().any(|d| {
            d.id == id
                && matches!(
                    d.geometry,
                    DrawingGeometry::TextNote { .. } | DrawingGeometry::Callout { .. }
                )
        })
    });
    let close_behavior = if is_note {
        egui::PopupCloseBehavior::CloseOnClickOutside
    } else {
        egui::PopupCloseBehavior::CloseOnClick
    };
    egui::Popup::context_menu(response).close_behavior(close_behavior).show(|ui| {
        if let Some(draw_id) = hovered_setup {
            let geom_kind = state
                .drawings
                .drawings_for(params.symbol)
                .iter()
                .find(|d| d.id == draw_id)
                .map(|d| drawing_geometry_tool(&d.geometry));
            if let Some(tool) = geom_kind {
                let settings_lbl = lang.strings().setup_menu.settings_ellipsis;
                let del_lbl = lang.pick([
                    "Delete",
                    "Sil",
                    "Löschen",
                    "Supprimer",
                    "Eliminar",
                    "Elimina",
                    "Excluir",
                    "हटाएँ",
                    "Удалить",
                    "حذف کریں",
                ]);
                if is_note {
                    let note = state
                        .drawings
                        .drawings_by_symbol
                        .get_mut(params.symbol)
                        .and_then(|list| list.iter_mut().find(|d| d.id == draw_id));
                    if let Some(
                        DrawingGeometry::TextNote { text, .. } | DrawingGeometry::Callout { text, .. },
                    ) = note.map(|d| &mut d.geometry)
                    {
                        let edit = ui.add(egui::TextEdit::singleline(text).desired_width(200.0));
                        if edit.lost_focus() {
                            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                ui.close();
                            }
                        } else {
                            edit.request_focus();
                        }
                    }
                    ui.separator();
                    if ui.button(settings_lbl).clicked() {
                        state.drawing_settings_id = Some(draw_id);
                        ui.close();
                    }
                    if ui.button(del_lbl).clicked() {
                        delete_drawing(state, params.symbol, draw_id);
                        ui.close();
                    }
                    return;
                }
                if matches!(tool, DrawingTool::LongSetup | DrawingTool::ShortSetup) {
                    if ui.button(settings_lbl).clicked() {
                        state.drawing_settings_id = Some(draw_id);
                        ui.close();
                    }
                    ui.separator();
                    let _ = render_setup_editor(ui, state, params, draw_id, out, true);
                    return;
                }
                ui.label(RichText::new(drawing_tool_label(lang, tool)).strong());
                ui.separator();
                if ui.button(settings_lbl).clicked() {
                    state.drawing_settings_id = Some(draw_id);
                    ui.close();
                }
                if ui.button(del_lbl).clicked() {
                    delete_drawing(state, params.symbol, draw_id);
                    ui.close();
                }
                return;
            }
        }
        if let Some(td) = hovered_trade {
            let lbl = if td.is_order {
                let verb = lang.pick([
                    "Close Order",
                    "Emri Kapat",
                    "Order schließen",
                    "Fermer l'ordre",
                    "Cerrar orden",
                    "Chiudi ordine",
                    "Fechar ordem",
                    "ऑर्डर बंद करें",
                    "Закрыть ордер",
                    "آرڈر بند کریں",
                ]);
                format!("{verb} #{}", td.ticket)
            } else {
                let verb = lang.pick([
                    "Close Trade",
                    "İşlemi Kapat",
                    "Trade schließen",
                    "Fermer la position",
                    "Cerrar operación",
                    "Chiudi operazione",
                    "Fechar operação",
                    "ट्रेड बंद करें",
                    "Закрыть сделку",
                    "ٹریڈ بند کریں",
                ]);
                format!("{verb} #{}", td.ticket)
            };
            if ui.button(lbl).clicked() {
                if td.is_order {
                    out.cancel_order = Some(td.ticket);
                } else {
                    out.close_position = Some(td.ticket);
                }
                ui.close();
            }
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
            let ref_price = params
                .latest_tick
                .map(|t| 0.5 * (t.bid + t.ask))
                .filter(|&x| x.is_finite() && x > 0.0)
                .or_else(|| params.bars.last().map(|b| b.close))
                .unwrap_or(p);
            let is_buy = p <= ref_price;
            let side = if is_buy { "BUY" } else { "SELL" };
            let lots = state.quick_order.lots.max(0.01);
            let price_txt = fmt_price(p, params.digits);
            let kind = if is_buy { "Buy Limit" } else { "Sell Limit" };
            let limit_lbl = lang
                .pick([
                    "Enter {} ",
                    "{} Gir ",
                    "{} setzen ",
                    "Placer {} ",
                    "Colocar {} ",
                    "Inserisci {} ",
                    "Inserir {} ",
                    "{} लगाएँ ",
                    "Выставить {} ",
                    "{} لگائیں",
                ])
                .replace("{}", kind)
                + &format!("{lots:.2} @ {price_txt}");
            if ui.button(limit_lbl).clicked() {
                out.place_setup_orders.push(PlannedOrder {
                    symbol: params.symbol.to_string(),
                    side,
                    order_kind: "LIMIT",
                    volume: lots,
                    price: p,
                    sl: 0.0,
                    tp: 0.0,
                });
                ui.close();
            }
            if ui
                .button(add_alarm_at_label(lang, &price_txt))
                .clicked()
            {
                out.add_alert = Some(p);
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
    let frame = egui::Frame::window(&ui.ctx().global_style())
        .fill(params.palette.window_fill)
        .stroke(egui::Stroke::new(1.0, params.palette.chart_border));
    egui::Window::new(title)
        .frame(frame)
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
    let m = &params.lang.strings().setup_menu;
    let pal = params.palette;
    let step = 10f64.powi(-(digits as i32));
    let min_lot = params.setup_volume_min.max(0.01);
    let summarize = |g: &DrawingGeometry| {
        trade_setup_summary(
            g,
            params.account_equity,
            params.setup_tick_value,
            params.setup_tick_size,
            params.setup_volume_min,
            params.setup_volume_max,
            params.setup_volume_step,
        )
    };
    let mut place = false;
    let mut delete = false;
    let mut risk_changed_to: Option<RiskMode> = None;
    let mut order_type_changed_to: Option<SetupOrderType> = None;

    {
        let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) else {
            return false;
        };
        let Some(d) = list.iter_mut().find(|d| d.id == setup_id) else {
            return false;
        };
        // Pre-edit values, for the inline SL/TP dollars and unit conversion.
        let before = summarize(&d.geometry);
        let DrawingGeometry::TradeSetup {
            is_long,
            entry_time,
            entry_price,
            sl_price,
            tp_price,
            risk_mode,
            order_type,
            ..
        } = &mut d.geometry
        else {
            return false;
        };
        let on_last_candle = is_on_last_candle(
            *entry_time,
            params.bars.last().map(|b| b.time),
            params.timeframe.seconds(),
        );

        ui.horizontal(|ui| {
            let (side, fill) = if *is_long {
                ("LONG", pal.ok_fg)
            } else {
                ("SHORT", pal.err_fg)
            };
            egui::Frame::NONE
                .fill(fill)
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(side).strong().color(pal.window_fill));
                });
            egui::Frame::NONE
                .fill(pal.extreme_bg)
                .stroke(egui::Stroke::new(1.0, pal.chart_border))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(params.symbol).strong());
                });
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label(m.type_label);
            egui::Frame::NONE
                .fill(pal.extreme_bg)
                .corner_radius(4)
                .inner_margin(2)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (kind, lbl) in [
                        (SetupOrderType::Auto, "Auto"),
                        (SetupOrderType::Market, "Market"),
                        (SetupOrderType::Limit, "Limit"),
                        (SetupOrderType::Stop, "Stop"),
                    ] {
                        if ui.selectable_label(*order_type == kind, lbl).clicked() {
                            if *order_type != kind {
                                *order_type = kind;
                                order_type_changed_to = Some(kind);
                            }
                            if kind == SetupOrderType::Market
                                || (kind == SetupOrderType::Auto && on_last_candle)
                            {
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
        });
        ui.add_space(4.0);

        egui::Grid::new(("setup_grid", setup_id))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(m.risk_label);
                let prev_risk = *risk_mode;
                let risk_usd = before
                    .as_ref()
                    .map(|s| s.risk_amount)
                    .or_else(|| risk_mode.resolve_dollar(params.account_equity));
                let mut pct_val = if let RiskMode::Percent(p) = *risk_mode {
                    p
                } else if params.account_equity > 0.0 {
                    risk_usd.map_or(1.0, |u| u / params.account_equity * 100.0)
                } else {
                    1.0
                };
                let mut usd_val = if let RiskMode::Dollar(u) = *risk_mode {
                    u
                } else {
                    risk_usd.unwrap_or(10.0)
                };
                let mut lot_val = if let RiskMode::Lots(l) = *risk_mode {
                    l
                } else {
                    before.as_ref().map_or(min_lot, |s| s.total_volume)
                };

                let wheel_delta = |ui: &egui::Ui, resp: &egui::Response| -> f64 {
                    if !resp.hovered() {
                        return 0.0;
                    }
                    let wy: f32 = ui.input(|i| {
                        i.events
                            .iter()
                            .filter_map(|e| match e {
                                egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                                _ => None,
                            })
                            .sum()
                    });
                    if wy.abs() > 0.0 { wy.signum() as f64 } else { 0.0 }
                };

                ui.vertical(|ui| {
                    egui::Grid::new(("risk_subgrid", setup_id))
                        .num_columns(3)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            let is_pct = risk_mode.is_percent();
                            if ui.selectable_label(is_pct, "%").clicked() && !is_pct {
                                *risk_mode = RiskMode::Percent(pct_val);
                            }
                            let is_usd = matches!(risk_mode, RiskMode::Dollar(_));
                            if ui.selectable_label(is_usd, "$").clicked() && !is_usd {
                                *risk_mode = RiskMode::Dollar(usd_val);
                            }
                            let is_lots = matches!(risk_mode, RiskMode::Lots(_));
                            if ui.selectable_label(is_lots, m.lot).clicked() && !is_lots {
                                *risk_mode = RiskMode::Lots(lot_val);
                            }
                            ui.end_row();

                            // Column 1: %
                            let fast_drag = ui.input(|i| i.pointer.velocity().x.abs() > 250.0);
                            let resp_pct = crate::ui_icons::drag_with_thumbwheel(
                                ui,
                                "setup_pct",
                                &pal,
                                &mut pct_val,
                                |v| {
                                    egui::DragValue::new(v)
                                        .speed(if fast_drag { 0.1 } else { 0.01 })
                                        .range(0.0..=100.0)
                                        .fixed_decimals(2)
                                        .suffix("%")
                                },
                                0.01,
                                0.0,
                                100.0,
                            );
                            if resp_pct.hovered() {
                                let (wy, fast_unit) = ui.input(|i| {
                                    let mut sum = 0.0_f32;
                                    let mut fast = false;
                                    for e in &i.events {
                                        if let egui::Event::MouseWheel { unit, delta, .. } = e {
                                            sum += delta.y;
                                            match unit {
                                                egui::MouseWheelUnit::Line
                                                    if delta.y.abs() >= 2.0 =>
                                                {
                                                    fast = true;
                                                }
                                                egui::MouseWheelUnit::Point
                                                    if delta.y.abs() >= 80.0 =>
                                                {
                                                    fast = true;
                                                }
                                                egui::MouseWheelUnit::Page => fast = true,
                                                _ => {}
                                            }
                                        }
                                    }
                                    (sum, fast)
                                });
                                if wy.abs() > 0.0 {
                                    let now = ui.input(|i| i.time);
                                    let prev_t_id = resp_pct.id.with("wheel_t");
                                    let last_t: f64 =
                                        ui.data(|d| d.get_temp(prev_t_id).unwrap_or(-1.0));
                                    ui.data_mut(|d| d.insert_temp(prev_t_id, now));
                                    let fast =
                                        fast_unit || (last_t >= 0.0 && (now - last_t) < 0.12);
                                    let step = if fast { 0.1 } else { 0.01 };
                                    let dir = wy.signum() as f64;
                                    pct_val = (((pct_val + step * dir) * 100.0).round() / 100.0)
                                        .clamp(0.0, 100.0);
                                    *risk_mode = RiskMode::Percent(pct_val);
                                } else if resp_pct.changed() {
                                    *risk_mode = RiskMode::Percent(pct_val);
                                }
                            } else if resp_pct.changed() {
                                *risk_mode = RiskMode::Percent(pct_val);
                            }

                            // Column 2: $
                            if params.hide_sensitive_info {
                                ui.label(RichText::new("$•••").color(pal.muted_fg));
                            } else {
                                let resp_usd = crate::ui_icons::drag_with_thumbwheel(
                                    ui,
                                    "setup_usd",
                                    &pal,
                                    &mut usd_val,
                                    |v| {
                                        egui::DragValue::new(v)
                                            .speed(0.5)
                                            .range(0.0..=1_000_000.0)
                                            .max_decimals(2)
                                            .prefix("$")
                                    },
                                    1.0,
                                    0.0,
                                    1_000_000.0,
                                );
                                let dir_usd = wheel_delta(ui, &resp_usd);
                                if dir_usd != 0.0 {
                                    usd_val = (((usd_val + 1.0 * dir_usd) * 100.0).round() / 100.0)
                                        .clamp(0.0, 1_000_000.0);
                                    *risk_mode = RiskMode::Dollar(usd_val);
                                } else if resp_usd.changed() {
                                    *risk_mode = RiskMode::Dollar(usd_val);
                                }
                            }

                            // Column 3: Lot
                            if params.hide_sensitive_info {
                                ui.label(RichText::new("•••").color(pal.muted_fg));
                            } else {
                                let resp_lot = crate::ui_icons::drag_with_thumbwheel(
                                    ui,
                                    "setup_lot",
                                    &pal,
                                    &mut lot_val,
                                    |v| {
                                        egui::DragValue::new(v)
                                            .speed(0.002)
                                            .range(min_lot..=1_000_000.0)
                                            .fixed_decimals(2)
                                    },
                                    0.01,
                                    min_lot,
                                    1_000_000.0,
                                );
                                let dir_lot = wheel_delta(ui, &resp_lot);
                                if dir_lot != 0.0 {
                                    lot_val = (((lot_val + 0.01 * dir_lot) * 100.0).round() / 100.0)
                                        .clamp(min_lot, 1_000_000.0);
                                    *risk_mode = RiskMode::Lots(lot_val);
                                } else if resp_lot.changed() {
                                    *risk_mode = RiskMode::Lots(lot_val);
                                }
                            }
                            ui.end_row();
                        });
                    ui.add_space(2.0);
                });
                if *risk_mode != prev_risk {
                    risk_changed_to = Some(*risk_mode);
                }
                ui.end_row();

                ui.label(m.entry_label);
                let is_market_entry = *order_type == SetupOrderType::Market
                    || (*order_type == SetupOrderType::Auto && on_last_candle);
                ui.add_enabled_ui(!is_market_entry, |ui| {
                    crate::ui_icons::drag_with_thumbwheel(
                        ui,
                        "setup_entry",
                        &pal,
                        entry_price,
                        |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                        step,
                        1e-8,
                        f64::MAX,
                    );
                });
                ui.end_row();

                ui.label(m.sl_label);
                ui.horizontal(|ui| {
                    crate::ui_icons::drag_with_thumbwheel(
                        ui,
                        "setup_sl",
                        &pal,
                        sl_price,
                        |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                        step,
                        1e-8,
                        f64::MAX,
                    );
                    if let Some(s) = &before {
                        ui.colored_label(pal.err_fg, format!("-${:.2}", s.risk_amount));
                    }
                });
                ui.end_row();

                ui.label(m.tp_label);
                ui.horizontal(|ui| {
                    crate::ui_icons::drag_with_thumbwheel(
                        ui,
                        "setup_tp",
                        &pal,
                        tp_price,
                        |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                        step,
                        1e-8,
                        f64::MAX,
                    );
                    if let Some(s) = &before {
                        ui.colored_label(pal.ok_fg, format!("+${:.2}", s.reward_amount));
                    }
                });
                ui.end_row();
            });
        ui.add_space(6.0);

        let summary = summarize(&d.geometry);
        egui::Frame::NONE
            .fill(pal.extreme_bg)
            .stroke(egui::Stroke::new(1.0, pal.chart_border))
            .corner_radius(8)
            .inner_margin(8)
            .show(ui, |ui| {
                let Some(s) = &summary else {
                    ui.label(m.fetching_symbol_info);
                    return;
                };
                ui.horizontal(|ui| {
                    ui.label(m.lot_size_label);
                    ui.label(
                        RichText::new(format!("{:.2}", s.total_volume))
                            .size(20.0)
                            .strong()
                            .color(pal.accent),
                    );
                });
                ui.horizontal(|ui| {
                    ui.colored_label(pal.err_fg, format!("SL -${:.2}", s.risk_amount));
                    ui.separator();
                    ui.colored_label(pal.ok_fg, format!("TP +${:.2}", s.reward_amount));
                    if s.risk_amount > 0.0 {
                        ui.separator();
                        ui.strong(format!("R:R 1:{:.2}", s.reward_amount / s.risk_amount));
                    }
                });
            });
        ui.add_space(6.0);

        let DrawingGeometry::TradeSetup {
            is_long,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            extra_mode,
            extra_entries,
            ..
        } = &mut d.geometry
        else {
            return false;
        };
        let total_vol = summary.as_ref().map(|s| s.total_volume).unwrap_or(0.0);
        let mut extra_on = *extra_mode != crate::drawings::SetupExtraMode::None;
        if ui.checkbox(&mut extra_on, "Extra Options").changed() {
            *extra_mode = if extra_on {
                if !extra_tps.is_empty() && extra_entries.is_empty() {
                    crate::drawings::SetupExtraMode::MultipleTps
                } else {
                    crate::drawings::SetupExtraMode::ClusterEntry
                }
            } else {
                crate::drawings::SetupExtraMode::None
            };
        }
        if extra_on {
            egui::Frame::NONE
                .fill(pal.extreme_bg)
                .stroke(egui::Stroke::new(1.0, pal.chart_border))
                .corner_radius(6)
                .inner_margin(2)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let tab_w = ((ui.available_width() - 2.0) * 0.5).max(70.0);
                        for (mode, label) in [
                            (crate::drawings::SetupExtraMode::ClusterEntry, "Cluster Entry"),
                            (crate::drawings::SetupExtraMode::MultipleTps, "Multiple TPs"),
                        ] {
                            let active = *extra_mode == mode;
                            let mut btn = egui::Button::new(
                                RichText::new(label)
                                    .small()
                                    .strong()
                                    .color(if active {
                                        pal.rail_btn_active_fg
                                    } else {
                                        pal.muted_fg
                                    }),
                            )
                            .min_size(egui::vec2(tab_w, 22.0))
                            .corner_radius(4);
                            if active {
                                btn = btn
                                    .fill(pal.rail_btn_active_bg)
                                    .stroke(egui::Stroke::new(1.0, pal.rail_btn_active_border));
                            } else {
                                btn = btn.fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE);
                            }
                            if ui.add(btn).clicked() {
                                *extra_mode = mode;
                            }
                        }
                    });
                });
            ui.add_space(4.0);
            match *extra_mode {
                crate::drawings::SetupExtraMode::ClusterEntry => {
                    let lo = entry_price.min(*sl_price);
                    let hi = entry_price.max(*sl_price);
                    let base = extra_entries.last().map(|(p, _)| *p).unwrap_or(*entry_price);
                    let step_to_sl = (*sl_price - *entry_price) * 0.25;
                    let next_entry_px = (base + step_to_sl)
                        .clamp(lo + step, (hi - step).max(lo))
                        .max(1e-8);
                    render_split_legs_editor(
                        ui,
                        &pal,
                        "E",
                        "+ Add Entry",
                        entry_price,
                        extra_entries,
                        Some((lo, hi)),
                        next_entry_px,
                        step,
                        digits,
                        total_vol,
                        min_lot,
                    );
                }
                crate::drawings::SetupExtraMode::MultipleTps => {
                    let base = extra_tps.last().map(|(p, _)| *p).unwrap_or(*tp_price);
                    let offset = ((*tp_price - *entry_price).abs() * 0.25).max(step * 50.0);
                    let next_tp_px = if *is_long {
                        base + offset
                    } else {
                        (base - offset).max(1e-8)
                    };
                    render_split_legs_editor(
                        ui,
                        &pal,
                        "TP",
                        m.add_tp_btn,
                        tp_price,
                        extra_tps,
                        None,
                        next_tp_px,
                        step,
                        digits,
                        total_vol,
                        min_lot,
                    );
                }
                crate::drawings::SetupExtraMode::None => {}
            }
        }

        ui.separator();
        let action_fill = if *is_long { pal.ok_fg } else { pal.err_fg };
        ui.horizontal(|ui| {
            let place_btn = egui::Button::new(
                RichText::new(m.place_orders_btn).strong().color(pal.window_fill),
            )
            .fill(action_fill);
            if ui.add_enabled(summary.is_some(), place_btn).clicked() {
                place = true;
            }
            let delete_btn = egui::Button::new(RichText::new(m.delete_setup_btn).color(pal.err_fg));
            if ui.add(delete_btn).clicked() {
                delete = true;
            }
        });
    }
    if let Some(mode) = risk_changed_to {
        state.drawings.save_setup_risk_mode(mode);
    }
    if let Some(ot) = order_type_changed_to {
        state.drawings.save_setup_order_type(ot);
    }

    if place {
        let mut placed_any = false;
        if let Some(d) = state.drawings.drawings_for(params.symbol).iter().find(|d| d.id == setup_id) {
            if let DrawingGeometry::TradeSetup { is_long, entry_time, .. } = &d.geometry {
                let current_price = params
                    .latest_tick
                    .map(|t| if *is_long { t.ask } else { t.bid })
                    .filter(|p| *p > 0.0)
                    .or_else(|| params.bars.last().map(|b| b.close))
                    .unwrap_or(0.0);
                let on_last_candle = is_on_last_candle(
                    *entry_time,
                    params.bars.last().map(|b| b.time),
                    params.timeframe.seconds(),
                );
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
                    on_last_candle,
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

/// Shared editor for Cluster Entry (`E1`, `E2`, ...) and Multiple TPs (`TP1`, `TP2`, ...).
#[allow(clippy::too_many_arguments)]
fn render_split_legs_editor(
    ui: &mut egui::Ui,
    pal: &crate::theme::ThemePalette,
    prefix: &str,
    add_label: &str,
    primary_price: &mut f64,
    extras: &mut Vec<(f64, f64)>,
    price_clamp: Option<(f64, f64)>,
    next_price: f64,
    step: f64,
    digits: usize,
    total_vol: f64,
    min_lot: f64,
) {
    let leg_count = 1 + extras.len();
    let max_legs = if total_vol > 0.0 && min_lot > 0.0 {
        ((total_vol / min_lot) + 1e-9).floor().max(1.0) as usize
    } else {
        usize::MAX
    };
    let min_leg_pct = if total_vol > 0.0 && min_lot > 0.0 && leg_count <= max_legs {
        (min_lot / total_vol) * 100.0
    } else {
        0.0
    };
    let box_with_thumbwheel = |ui: &mut egui::Ui,
                               id_salt: (&str, &str, usize),
                               val: &mut f64,
                               drag_speed: f64,
                               wheel_step: f64,
                               min_v: f64,
                               max_v: f64,
                               decimals: usize,
                               suffix: &str|
     -> bool {
        let mut changed = false;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut dv = egui::DragValue::new(val)
                .speed(drag_speed)
                .range(min_v..=max_v)
                .fixed_decimals(decimals);
            if !suffix.is_empty() {
                dv = dv.suffix(suffix);
            }
            let resp = ui.add(dv);
            if resp.changed() {
                changed = true;
            }
            if resp.hovered() && wheel_step > 0.0 {
                let wy: f32 = ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|e| match e {
                            egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                            _ => None,
                        })
                        .sum()
                });
                let dir = if wy > 0.1 { 1.0 } else if wy < -0.1 { -1.0 } else { 0.0 };
                if dir != 0.0 {
                    *val = (*val + dir * wheel_step).clamp(min_v, max_v);
                    changed = true;
                }
            }
            if crate::ui_icons::draw_thumbwheel(
                ui,
                resp.id.with(id_salt),
                pal,
                resp.rect.width(),
                val,
                wheel_step,
                min_v,
                max_v,
            ) {
                changed = true;
            }
        });
        changed
    };
    if !extras.is_empty() {
        let extra_sum: f64 = extras.iter().map(|(_, p)| p.max(0.0)).sum();
        let leg1_pct = (100.0 - extra_sum).max(0.0);
        let min_l1 = if leg_count <= max_legs { min_lot } else { 0.0 };
        let max_l1 = if leg_count <= max_legs {
            (total_vol - extras.len() as f64 * min_lot).max(min_l1)
        } else {
            total_vol
        };
        let mut lots1 = (total_vol * leg1_pct / 100.0 * 100.0).round() / 100.0;
        let mut changed1 = false;
        ui.horizontal(|ui| {
            ui.add_sized([28.0, 18.0], egui::Label::new(format!("{prefix}1:")));
            box_with_thumbwheel(
                ui,
                (prefix, "px", 0),
                primary_price,
                step,
                step,
                1e-8,
                f64::MAX,
                digits,
                "",
            );
            if total_vol > 0.0
                && box_with_thumbwheel(
                    ui,
                    (prefix, "lot", 0),
                    &mut lots1,
                    0.002,
                    0.01,
                    min_l1,
                    max_l1,
                    2,
                    " lot",
                )
            {
                lots1 = (lots1 * 100.0).round() / 100.0;
                changed1 = true;
            }
            let updated_pct = (100.0 - extras.iter().map(|(_, p)| p.max(0.0)).sum::<f64>()).max(0.0);
            ui.colored_label(pal.muted_fg, format!("{updated_pct:.0}%"));
        });
        if changed1 && total_vol > 0.0 {
            let new_l1_pct = ((lots1 / total_vol) * 100.0).clamp(min_leg_pct, 100.0);
            let new_extra_sum = 100.0 - new_l1_pct;
            if extra_sum > 1e-6 {
                let scale = new_extra_sum / extra_sum;
                for (_, p) in extras.iter_mut() {
                    *p = (*p * scale).clamp(min_leg_pct, 100.0);
                }
            } else {
                let each = new_extra_sum / extras.len() as f64;
                for (_, p) in extras.iter_mut() {
                    *p = each;
                }
            }
        }
    }
    let mut remove_idx = None;
    let total_extra_pct: f64 = extras.iter().map(|(_, p)| p.max(0.0)).sum();
    for (i, (px, pct)) in extras.iter_mut().enumerate() {
        let other_pct = (total_extra_pct - pct.max(0.0)).max(0.0);
        let max_pct = (100.0 - other_pct - min_leg_pct).max(min_leg_pct);
        let min_i = if leg_count <= max_legs { min_lot } else { 0.0 };
        let max_i = (total_vol * max_pct / 100.0).max(min_i);
        let mut lots_i = (total_vol * (*pct) / 100.0 * 100.0).round() / 100.0;
        let mut changed_i = false;
        let (p_min, p_max) = price_clamp.unwrap_or((1e-8, f64::MAX));
        ui.horizontal(|ui| {
            ui.add_sized([28.0, 18.0], egui::Label::new(format!("{prefix}{}:", i + 2)));
            box_with_thumbwheel(
                ui,
                (prefix, "px", i + 1),
                px,
                step,
                step,
                p_min.max(1e-8),
                p_max,
                digits,
                "",
            );
            if total_vol > 0.0
                && box_with_thumbwheel(
                    ui,
                    (prefix, "lot", i + 1),
                    &mut lots_i,
                    0.002,
                    0.01,
                    min_i,
                    max_i,
                    2,
                    " lot",
                )
            {
                lots_i = (lots_i * 100.0).round() / 100.0;
                changed_i = true;
            }
            ui.colored_label(pal.muted_fg, format!("{pct:.0}%"));
            if crate::ui_icons::small_icon_button(
                ui,
                crate::ui_icons::UiIcon::Close,
                10.0,
                pal.muted_fg,
            )
            .clicked()
            {
                remove_idx = Some(i);
            }
        });
        if changed_i && total_vol > 0.0 {
            *pct = ((lots_i / total_vol) * 100.0).clamp(min_leg_pct, max_pct);
        }
    }
    if let Some(i) = remove_idx {
        extras.remove(i);
    }
    let can_add = (1 + extras.len()) < max_legs;
    let add_resp = ui.add_enabled(can_add, egui::Button::new(add_label));
    if !can_add {
        add_resp.on_disabled_hover_text(format!(
            "Max {max_legs} legs for {total_vol:.2} lots (min {min_lot:.2}/order)"
        ));
    } else if add_resp.clicked() {
        let px = next_price;
        let extra_sum: f64 = extras.iter().map(|(_, p)| p.max(0.0)).sum();
        let l1_avail = (100.0 - extra_sum).max(0.0);
        if l1_avail >= 2.0 * min_leg_pct {
            let new_pct = 25.0_f64
                .max(min_leg_pct)
                .min((l1_avail - min_leg_pct).max(min_leg_pct));
            extras.push((px, new_pct));
        } else {
            let new_count = (2 + extras.len()) as f64;
            let each = 100.0 / new_count;
            for (_, p) in extras.iter_mut() {
                *p = each;
            }
            extras.push((px, each));
        }
    }
}

fn delete_drawing(state: &mut ChartState, symbol: &str, draw_id: u64) {
    if let Some(list) = state.drawings.drawings_by_symbol.get_mut(symbol) {
        list.retain(|d| d.id != draw_id);
    }
    if state.drawings.selected_id == Some(draw_id) {
        state.drawings.selected_id = None;
    }
    if state.drawing_settings_id == Some(draw_id) {
        state.drawing_settings_id = None;
    }
}

fn drawing_geometry_tool(geom: &DrawingGeometry) -> DrawingTool {
    match geom {
        DrawingGeometry::TrendLine { .. } => DrawingTool::TrendLine,
        DrawingGeometry::Ray { .. } => DrawingTool::Ray,
        DrawingGeometry::ExtendedLine { .. } => DrawingTool::ExtendedLine,
        DrawingGeometry::HorizontalLine { .. } => DrawingTool::HorizontalLine,
        DrawingGeometry::HorizontalRay { .. } => DrawingTool::HorizontalRay,
        DrawingGeometry::VerticalLine { .. } => DrawingTool::VerticalLine,
        DrawingGeometry::CrossLine { .. } => DrawingTool::CrossLine,
        DrawingGeometry::Channel { .. } => DrawingTool::Channel,
        DrawingGeometry::FibRetracement { .. } => DrawingTool::FibRetracement,
        DrawingGeometry::FibExtension { .. } => DrawingTool::FibExtension,
        DrawingGeometry::PriceRange { .. } => DrawingTool::PriceRange,
        DrawingGeometry::Rectangle { .. } => DrawingTool::Rectangle,
        DrawingGeometry::Ellipse { .. } => DrawingTool::Ellipse,
        DrawingGeometry::Triangle { .. } => DrawingTool::Triangle,
        DrawingGeometry::ArrowLine { .. } => DrawingTool::ArrowLine,
        DrawingGeometry::Brush { .. } => DrawingTool::Brush,
        DrawingGeometry::Highlighter { .. } => DrawingTool::Highlighter,
        DrawingGeometry::TextNote { .. } => DrawingTool::TextNote,
        DrawingGeometry::Callout { .. } => DrawingTool::Callout,
        DrawingGeometry::TradeSetup { is_long: true, .. } => DrawingTool::LongSetup,
        DrawingGeometry::TradeSetup { is_long: false, .. } => DrawingTool::ShortSetup,
    }
}

pub(super) fn show_drawing_settings_modal(
    ui: &egui::Ui,
    state: &mut ChartState,
    params: &ChartParams<'_>,
    out: &mut ChartOutput,
) {
    if !params.is_active {
        return;
    }
    let Some(draw_id) = state.drawing_settings_id else {
        return;
    };
    let Some(tool) = state
        .drawings
        .drawings_for(params.symbol)
        .iter()
        .find(|d| d.id == draw_id)
        .map(|d| drawing_geometry_tool(&d.geometry))
    else {
        state.drawing_settings_id = None;
        return;
    };

    let pal = params.palette;
    let lang = params.lang;
    let ctx = ui.ctx().clone();
    let frame = egui::Frame::window(&ctx.global_style())
        .fill(pal.window_fill)
        .stroke(egui::Stroke::new(1.0, pal.chart_border))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(16.0);

    let title = lang
        .pick([
            "{} Settings",
            "{} Ayarları",
            "{} – Einstellungen",
            "Paramètres : {}",
            "Ajustes: {}",
            "Impostazioni: {}",
            "Configurações: {}",
            "{} सेटिंग्स",
            "Настройки: {}",
            "{} سیٹنگز",
        ])
        .replace("{}", drawing_tool_label(lang, tool));
    let mut is_open = true;
    let mut close_modal = false;
    egui::Window::new(title)
        .id(egui::Id::unique(("drawing_settings_modal", params.pane_id)))
        .frame(frame)
        .collapsible(false)
        .resizable(false)
        .movable(true)
        .open(&mut is_open)
        .default_pos(ctx.content_rect().center() - egui::vec2(210.0, 180.0))
        .show(&ctx, |ui| {
            ui.set_width(410.0);

            // Category Tabs: Style | Inputs | Visibility
            let tab_labels = [
                (
                    DrawingSettingsTab::Style,
                    lang.pick([
                        "Style",
                        "Stil",
                        "Stil",
                        "Style",
                        "Estilo",
                        "Stile",
                        "Estilo",
                        "शैली",
                        "Стиль",
                        "اسٹائل",
                    ]),
                ),
                (
                    DrawingSettingsTab::Inputs,
                    lang.pick([
                        "Inputs",
                        "Girdiler",
                        "Eingaben",
                        "Entrées",
                        "Entradas",
                        "Input",
                        "Entradas",
                        "इनपुट",
                        "Параметры",
                        "ان پٹس",
                    ]),
                ),
                (
                    DrawingSettingsTab::Visibility,
                    lang.pick([
                        "Visibility",
                        "Görünürlük",
                        "Sichtbarkeit",
                        "Visibilité",
                        "Visibilidad",
                        "Visibilità",
                        "Visibilidade",
                        "दृश्यता",
                        "Видимость",
                        "مرئیت",
                    ]),
                ),
            ];
            ui.horizontal(|ui| {
                for (tab, lbl) in tab_labels {
                    let selected = state.drawing_settings_tab == tab;
                    let btn = egui::Button::new(
                        RichText::new(lbl)
                            .strong()
                            .color(if selected { pal.accent } else { pal.muted_fg }),
                    )
                    .fill(if selected {
                        pal.rail_btn_active_bg
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(if selected {
                        egui::Stroke::new(1.0, pal.accent)
                    } else {
                        egui::Stroke::NONE
                    })
                    .corner_radius(egui::CornerRadius::same(6));
                    if ui.add_sized([120.0, 28.0], btn).clicked() {
                        state.drawing_settings_tab = tab;
                    }
                }
            });
            ui.separator();
            ui.add_space(6.0);

            let look = |state: &ChartState| {
                state
                    .drawings
                    .drawings_for(params.symbol)
                    .iter()
                    .find(|d| d.id == draw_id)
                    .map(ToolDrawingDefaults::of)
            };
            let look_before = look(state);
            match state.drawing_settings_tab {
                DrawingSettingsTab::Style => {
                    if let Some(d) = state
                        .drawings
                        .drawings_by_symbol
                        .get_mut(params.symbol)
                        .and_then(|list| list.iter_mut().find(|d| d.id == draw_id))
                    {
                        render_drawing_style_tab(ui, d, tool, &pal, lang);
                    }
                }
                DrawingSettingsTab::Inputs => {
                    if matches!(tool, DrawingTool::LongSetup | DrawingTool::ShortSetup) {
                        let _ = render_setup_editor(ui, state, params, draw_id, out, false);
                    } else if let Some(d) = state
                        .drawings
                        .drawings_by_symbol
                        .get_mut(params.symbol)
                        .and_then(|list| list.iter_mut().find(|d| d.id == draw_id))
                    {
                        render_drawing_inputs_tab(ui, &mut d.geometry, params.digits, lang);
                    }
                }
                DrawingSettingsTab::Visibility => {
                    if let Some(d) = state
                        .drawings
                        .drawings_by_symbol
                        .get_mut(params.symbol)
                        .and_then(|list| list.iter_mut().find(|d| d.id == draw_id))
                    {
                        render_drawing_visibility_tab(ui, &mut d.visibility, &pal, lang);
                    }
                }
            }

            if let Some(after) = look(state).filter(|a| Some(*a) != look_before) {
                state.drawings.tool_defaults.insert(tool, after);
            }

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                let del_lbl = lang.pick([
                    "Delete Drawing",
                    "Çizimi Sil",
                    "Zeichnung löschen",
                    "Supprimer le dessin",
                    "Eliminar dibujo",
                    "Elimina disegno",
                    "Excluir desenho",
                    "ड्रॉइंग हटाएँ",
                    "Удалить рисунок",
                    "ڈرائنگ حذف کریں",
                ]);
                if ui
                    .add(
                        egui::Button::new(RichText::new(del_lbl).color(pal.err_fg))
                            .corner_radius(egui::CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    delete_drawing(state, params.symbol, draw_id);
                    close_modal = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok_lbl = lang.pick([
                        "Done",
                        "Tamam",
                        "Fertig",
                        "Terminé",
                        "Listo",
                        "Fatto",
                        "Concluído",
                        "हो गया",
                        "Готово",
                        "ہو گیا",
                    ]);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(ok_lbl).strong())
                                .corner_radius(egui::CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        close_modal = true;
                    }
                });
            });
        });

    if close_modal || !is_open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.drawing_settings_id = None;
    }
}

fn render_drawing_style_tab(
    ui: &mut egui::Ui,
    d: &mut crate::drawings::ChartDrawing,
    tool: DrawingTool,
    pal: &ThemePalette,
    lang: Language,
) {
    let presets: [egui::Color32; 8] = [
        egui::Color32::from_rgb(56, 189, 248),
        egui::Color32::from_rgb(34, 197, 94),
        egui::Color32::from_rgb(239, 68, 68),
        egui::Color32::from_rgb(250, 204, 21),
        egui::Color32::from_rgb(168, 85, 247),
        egui::Color32::from_rgb(244, 114, 182),
        egui::Color32::from_rgb(245, 158, 11),
        egui::Color32::WHITE,
    ];
    let is_box = matches!(d.geometry, DrawingGeometry::Rectangle { .. });
    let (c_lbl, w_lbl, t_lbl, f_lbl) = lang.pick([
        ("Color", "Line Width", "Line Type", "Fill Opacity"),
        ("Renk", "Çizgi Kalınlığı", "Çizgi Tipi", "Dolgu Opaklığı"),
        ("Farbe", "Linienstärke", "Linienart", "Fülldeckkraft"),
        ("Couleur", "Épaisseur", "Type de ligne", "Opacité du fond"),
        ("Color", "Grosor de línea", "Tipo de línea", "Opacidad de relleno"),
        ("Colore", "Spessore linea", "Tipo di linea", "Opacità riempimento"),
        ("Cor", "Espessura", "Tipo de linha", "Opacidade do preenchimento"),
        ("रंग", "लाइन मोटाई", "लाइन प्रकार", "भराव अपारदर्शिता"),
        ("Цвет", "Толщина линии", "Тип линии", "Непрозрачность заливки"),
        ("رنگ", "لائن کی موٹائی", "لائن کی قسم", "بھرائی کی غیر شفافیت"),
    ]);
    let (line_lbl, inside_lbl) = lang.pick([
        ("Outside Line Color", "Inside Fill Color"),
        ("Dış Çizgi Rengi", "İç Dolgu Rengi"),
        ("Randfarbe", "Füllfarbe"),
        ("Couleur du contour", "Couleur de fond"),
        ("Color del borde", "Color de relleno"),
        ("Colore del bordo", "Colore di riempimento"),
        ("Cor da borda", "Cor do preenchimento"),
        ("बाहरी लाइन का रंग", "अंदर के भराव का रंग"),
        ("Цвет внешней линии", "Цвет внутренней заливки"),
        ("بیرونی لائن کا رنگ", "اندرونی بھرائی کا رنگ"),
    ]);
    let color_row = |ui: &mut egui::Ui, color: &mut egui::Color32| {
        ui.horizontal(|ui| {
            egui::color_picker::color_edit_button_srgba(
                ui,
                color,
                egui::color_picker::Alpha::Opaque,
            );
            for pc in presets {
                let (sw, resp) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                ui.painter().rect_filled(sw, egui::CornerRadius::same(3), pc);
                if *color == pc {
                    ui.painter().rect_stroke(
                        sw,
                        egui::CornerRadius::same(3),
                        egui::Stroke::new(1.5, pal.accent),
                        egui::StrokeKind::Outside,
                    );
                }
                if resp.clicked() {
                    *color = pc;
                }
            }
        });
    };

    egui::Grid::new("drawing_style_grid")
        .num_columns(2)
        .spacing([12.0, 10.0])
        .show(ui, |ui| {
            ui.label(if is_box { line_lbl } else { c_lbl });
            color_row(ui, &mut d.color);
            ui.end_row();

            if is_box {
                ui.label(inside_lbl);
                let shown = d.style.fill_color.map_or(d.color, |[r, g, b, _]| {
                    egui::Color32::from_rgb(r, g, b)
                });
                let mut fill = shown;
                color_row(ui, &mut fill);
                if fill != shown {
                    d.style.fill_color = Some(fill.to_array());
                }
                ui.end_row();
            }

            ui.label(w_lbl);
            let max_w = if tool == DrawingTool::Highlighter { 24.0 } else { 8.0 };
            ui.add(
                egui::Slider::new(&mut d.style.line_width, 1.0..=max_w)
                    .step_by(0.5)
                    .suffix(" px"),
            );
            ui.end_row();

            ui.label(t_lbl);
            ui.horizontal(|ui| {
                let styles = [
                    (
                        LineStyle::Solid,
                        lang.pick([
                            "Solid",
                            "Düz",
                            "Durchgezogen",
                            "Continue",
                            "Continua",
                            "Continua",
                            "Contínua",
                            "ठोस",
                            "Сплошная",
                            "ٹھوس",
                        ]),
                    ),
                    (
                        LineStyle::Dashed,
                        lang.pick([
                            "Dashed",
                            "Kesikli",
                            "Gestrichelt",
                            "Tirets",
                            "Discontinua",
                            "Tratteggiata",
                            "Tracejada",
                            "डैश",
                            "Штриховая",
                            "ڈیش دار",
                        ]),
                    ),
                    (
                        LineStyle::Dotted,
                        lang.pick([
                            "Dotted",
                            "Noktalı",
                            "Gepunktet",
                            "Pointillés",
                            "Punteada",
                            "Punteggiata",
                            "Pontilhada",
                            "बिंदीदार",
                            "Пунктирная",
                            "نقطے دار",
                        ]),
                    ),
                ];
                for (st, lbl) in styles {
                    let active = d.style.line_style == st;
                    if ui.selectable_label(active, lbl).clicked() {
                        d.style.line_style = st;
                    }
                }
            });
            ui.end_row();

            if matches!(
                d.geometry,
                DrawingGeometry::Rectangle { .. }
                    | DrawingGeometry::Ellipse { .. }
                    | DrawingGeometry::Triangle { .. }
                    | DrawingGeometry::Channel { .. }
                    | DrawingGeometry::PriceRange { .. }
                    | DrawingGeometry::Callout { .. }
                    | DrawingGeometry::Highlighter { .. }
            ) {
                ui.label(f_lbl);
                let mut alpha = d.style.fill_alpha as i32;
                if ui.add(egui::Slider::new(&mut alpha, 0..=if is_box { 255 } else { 160 })).changed() {
                    d.style.fill_alpha = alpha.clamp(0, 255) as u8;
                }
                ui.end_row();
            }
        });
}

fn render_drawing_inputs_tab(
    ui: &mut egui::Ui,
    geom: &mut DrawingGeometry,
    digits: usize,
    lang: Language,
) {
    let step = 10f64.powi(-(digits as i32));
    let (p_lbl, p1_lbl, p2_lbl, p3_lbl, off_lbl, txt_lbl) = lang.pick([
        ("Price", "Point 1", "Point 2", "Point 3", "Offset", "Text"),
        ("Fiyat", "Nokta 1", "Nokta 2", "Nokta 3", "Fark", "Metin"),
        ("Preis", "Punkt 1", "Punkt 2", "Punkt 3", "Versatz", "Text"),
        ("Prix", "Point 1", "Point 2", "Point 3", "Décalage", "Texte"),
        ("Precio", "Punto 1", "Punto 2", "Punto 3", "Desfase", "Texto"),
        ("Prezzo", "Punto 1", "Punto 2", "Punto 3", "Scostamento", "Testo"),
        ("Preço", "Ponto 1", "Ponto 2", "Ponto 3", "Deslocamento", "Texto"),
        ("मूल्य", "बिंदु 1", "बिंदु 2", "बिंदु 3", "ऑफ़सेट", "टेक्स्ट"),
        ("Цена", "Точка 1", "Точка 2", "Точка 3", "Смещение", "Текст"),
        ("قیمت", "پوائنٹ 1", "پوائنٹ 2", "پوائنٹ 3", "آفسیٹ", "متن"),
    ]);
    let pal = &ThemePalette::for_theme(if ui.visuals().dark_mode {
        crate::theme::AppTheme::Dark
    } else {
        crate::theme::AppTheme::Light
    });
    egui::Grid::new("drawing_inputs_grid")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| match geom {
            DrawingGeometry::HorizontalLine { price } => {
                ui.label(p_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "hline_px",
                    pal,
                    price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
            }
            DrawingGeometry::HorizontalRay { p } | DrawingGeometry::CrossLine { p } => {
                ui.label(p_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "hray_px",
                    pal,
                    &mut p.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
            }
            DrawingGeometry::VerticalLine { time } => {
                let dt = chrono::DateTime::from_timestamp(*time, 0)
                    .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|| time.to_string());
                ui.label(lang.pick([
                    "Time",
                    "Zaman",
                    "Zeit",
                    "Heure",
                    "Hora",
                    "Ora",
                    "Hora",
                    "समय",
                    "Время",
                    "وقت",
                ]));
                ui.monospace(dt);
                ui.end_row();
            }
            DrawingGeometry::TextNote { p, text } => {
                ui.label(p_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "note_px",
                    pal,
                    &mut p.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(txt_lbl);
                ui.add(egui::TextEdit::singleline(text).desired_width(220.0));
                ui.end_row();
            }
            DrawingGeometry::Callout { p1, p2, text } => {
                ui.label(p1_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "call_p1",
                    pal,
                    &mut p1.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(p2_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "call_p2",
                    pal,
                    &mut p2.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(txt_lbl);
                ui.add(egui::TextEdit::singleline(text).desired_width(220.0));
                ui.end_row();
            }
            DrawingGeometry::TrendLine { p1, p2 }
            | DrawingGeometry::Ray { p1, p2 }
            | DrawingGeometry::ExtendedLine { p1, p2 }
            | DrawingGeometry::FibRetracement { p1, p2 }
            | DrawingGeometry::PriceRange { p1, p2 }
            | DrawingGeometry::Rectangle { p1, p2 }
            | DrawingGeometry::Ellipse { p1, p2 }
            | DrawingGeometry::ArrowLine { p1, p2 } => {
                ui.label(p1_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "2pt_p1",
                    pal,
                    &mut p1.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(p2_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "2pt_p2",
                    pal,
                    &mut p2.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
            }
            DrawingGeometry::Channel {
                p1,
                p2,
                price_offset,
            } => {
                ui.label(p1_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "ch_p1",
                    pal,
                    &mut p1.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(p2_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "ch_p2",
                    pal,
                    &mut p2.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(off_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "ch_off",
                    pal,
                    price_offset,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    -f64::MAX,
                    f64::MAX,
                );
                ui.end_row();
            }
            DrawingGeometry::FibExtension { p1, p2, p3 }
            | DrawingGeometry::Triangle { p1, p2, p3 } => {
                ui.label(p1_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "3pt_p1",
                    pal,
                    &mut p1.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(p2_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "3pt_p2",
                    pal,
                    &mut p2.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
                ui.label(p3_lbl);
                crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "3pt_p3",
                    pal,
                    &mut p3.price,
                    |v| egui::DragValue::new(v).speed(step).fixed_decimals(digits),
                    step,
                    1e-8,
                    f64::MAX,
                );
                ui.end_row();
            }
            DrawingGeometry::Brush { points } | DrawingGeometry::Highlighter { points } => {
                ui.label(lang.pick([
                    "Points",
                    "Noktalar",
                    "Punkte",
                    "Points",
                    "Puntos",
                    "Punti",
                    "Pontos",
                    "बिंदु",
                    "Точки",
                    "پوائنٹس",
                ]));
                ui.monospace(format!("{}", points.len()));
                ui.end_row();
            }
            DrawingGeometry::TradeSetup { .. } => {}
        });
}

fn render_drawing_visibility_tab(
    ui: &mut egui::Ui,
    vis: &mut TimeframeVisibility,
    pal: &ThemePalette,
    lang: Language,
) {
    let (m_lbl, h_lbl, d_lbl, w_lbl, mo_lbl, reset_lbl) = lang.pick([
        ("Minutes", "Hours", "Days", "Weeks", "Months", "Show on All Timeframes"),
        ("Dakika", "Saat", "Gün", "Hafta", "Ay", "Tüm Zaman Dilimlerinde Göster"),
        ("Minuten", "Stunden", "Tage", "Wochen", "Monate", "In allen Zeitrahmen anzeigen"),
        ("Minutes", "Heures", "Jours", "Semaines", "Mois", "Afficher sur toutes les unités de temps"),
        ("Minutos", "Horas", "Días", "Semanas", "Meses", "Mostrar en todos los marcos temporales"),
        ("Minuti", "Ore", "Giorni", "Settimane", "Mesi", "Mostra su tutti i timeframe"),
        ("Minutos", "Horas", "Dias", "Semanas", "Meses", "Mostrar em todos os períodos"),
        ("मिनट", "घंटे", "दिन", "सप्ताह", "महीने", "सभी टाइमफ़्रेम पर दिखाएँ"),
        ("Минуты", "Часы", "Дни", "Недели", "Месяцы", "Показывать на всех таймфреймах"),
        ("منٹ", "گھنٹے", "دن", "ہفتے", "مہینے", "تمام ٹائم فریمز پر دکھائیں"),
    ]);

    draw_tf_range_row(ui, "vis_min", m_lbl, &mut vis.minutes, 59, "m", pal);
    ui.add_space(4.0);
    draw_tf_range_row(ui, "vis_hr", h_lbl, &mut vis.hours, 24, "h", pal);
    ui.add_space(4.0);
    draw_tf_range_row(ui, "vis_day", d_lbl, &mut vis.days, 6, "d", pal);
    ui.add_space(4.0);
    draw_tf_range_row(ui, "vis_wk", w_lbl, &mut vis.weeks, 52, "w", pal);
    ui.add_space(4.0);
    draw_tf_range_row(ui, "vis_mo", mo_lbl, &mut vis.months, 12, "M", pal);

    ui.add_space(8.0);
    if ui.button(reset_lbl).clicked() {
        *vis = TimeframeVisibility::default();
    }
}

fn draw_tf_range_row(
    ui: &mut egui::Ui,
    salt: &str,
    label: &str,
    range: &mut TfRange,
    max_bound: u16,
    unit_suffix: &str,
    pal: &ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.add_sized([82.0, 22.0], egui::Checkbox::new(&mut range.enabled, label));
        let slider_w = (ui.available_width() - 78.0).max(90.0);
        ui.add_enabled_ui(range.enabled, |ui| {
            draw_dual_range_slider(ui, salt, range, 1, max_bound, slider_w, pal);
        });
        let text = if range.enabled {
            if range.min == range.max {
                format!("{} {unit_suffix}", range.min)
            } else {
                format!("{}–{} {unit_suffix}", range.min, range.max)
            }
        } else {
            "—".to_string()
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.monospace(RichText::new(text).size(11.5).color(if range.enabled {
                ui.visuals().text_color()
            } else {
                pal.muted_fg
            }));
        });
    });
}

fn draw_dual_range_slider(
    ui: &mut egui::Ui,
    salt: &str,
    range: &mut TfRange,
    min_bound: u16,
    max_bound: u16,
    width: f32,
    pal: &ThemePalette,
) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::click_and_drag());
    let pad = 7.0_f32;
    let track_min = rect.left() + pad;
    let track_max = (rect.right() - pad).max(track_min + 1.0);
    let track_w = track_max - track_min;
    let span = (max_bound - min_bound).max(1) as f32;

    let val_to_x = |v: u16| -> f32 {
        track_min + ((v.clamp(min_bound, max_bound) - min_bound) as f32 / span) * track_w
    };
    let x_to_val = |x: f32| -> u16 {
        let t = ((x - track_min) / track_w).clamp(0.0, 1.0);
        (min_bound as f32 + t * span).round() as u16
    };

    let drag_id = ui.scope_id().with(salt).with("active_thumb");
    if resp.drag_started() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let x_min = val_to_x(range.min);
            let x_max = val_to_x(range.max);
            let thumb = if (pos.x - x_min).abs() <= (pos.x - x_max).abs() {
                0_u8
            } else {
                1_u8
            };
            ui.data_mut(|d| d.insert_temp(drag_id, thumb));
        }
    }
    if (resp.dragged() || resp.clicked()) && ui.is_enabled() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let v = x_to_val(pos.x);
            let thumb = ui.data(|d| d.get_temp::<u8>(drag_id)).unwrap_or(1);
            if thumb == 0 {
                range.min = v.min(range.max);
            } else {
                range.max = v.max(range.min);
            }
        }
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<u8>(drag_id));
    }

    let cy = rect.center().y;
    let track_rect = egui::Rect::from_min_max(
        egui::pos2(track_min, cy - 2.0),
        egui::pos2(track_max, cy + 2.0),
    );
    ui.painter()
        .rect_filled(track_rect, egui::CornerRadius::same(2), pal.extreme_bg);

    let x_min = val_to_x(range.min);
    let x_max = val_to_x(range.max);
    let active_col = if range.enabled { pal.accent } else { pal.muted_fg };
    let active_rect = egui::Rect::from_min_max(
        egui::pos2(x_min, cy - 2.5),
        egui::pos2(x_max, cy + 2.5),
    );
    ui.painter()
        .rect_filled(active_rect, egui::CornerRadius::same(2), active_col);

    for tx in [x_min, x_max] {
        ui.painter()
            .circle_filled(egui::pos2(tx, cy), 5.5, pal.window_fill);
        ui.painter()
            .circle_stroke(egui::pos2(tx, cy), 5.5, egui::Stroke::new(1.8, active_col));
    }
}
