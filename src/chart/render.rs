use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke};

use crate::drawings::{
    apply_drawing_drag, build_geometry, freehand_geometry,hit_test_drawings, render_all_drawings, ChartDrawing,
    ChartTransform, DrawingDragState, DrawingGeometry, DrawingTool, MeasureOverlay, PendingDrawing,
};
use crate::indicators::{
    compute_bollinger_bands, compute_ema, compute_macd, compute_rsi, compute_sma, IndicatorKind,
};
use crate::protocol::{estimate_price_pnl, format_pnl_badge};
use crate::theme::{contrast_text, LineStyle};

use super::context_menu::show_chart_context_menu;
use super::draw;
use super::geometry::{
    bar_time_signed,bar_x_signed, draw_dotted_segment,
    draw_styled_hline, fmt_price, fmt_time_local, plus_button_rect, round_price,
    should_show_synced_horizontal, sync_chart_dataset_state,
};
use super::hit_test::{commit_trade_drag, find_hovered_alarm_line};
use super::trade_lines::{
    candles_reach_right, compute_r_multiple_with_ref, draw_side_pill_segments,
    format_order_line_label,
    format_position_line_segments, format_stop_line_label, LabelSide, TradeLineSpec,
};
use super::{
    ChartOutput, ChartParams, ChartState, ChartStyle, DragMode, SharedCrosshair, TradeDragKind,
    TradeDragState, MAX_BAR_SPACING, MIN_BAR_SPACING,
};

/// Small inward inset applied only to the crosshair/hover-activation check so it
/// doesn't snap on right at a pane's border when moving the mouse across a multi-chart
/// grid. Trade-line/alarm-line/drawing hit-testing stay precise and are unaffected.
const HOVER_DEAD_ZONE_PX: f32 = 4.0;

/// Renders the interactive candlestick chart and returns pagination & SL/TP modification events.
pub fn render_chart(
    ui: &mut egui::Ui,
    state: &mut ChartState,
    params: ChartParams<'_>,
) -> ChartOutput {
    let mut out = ChartOutput::default();
    sync_chart_dataset_state(state, params.symbol, params.timeframe, params.bars.len());

    let avail = ui.available_size();
    let (full_rect, _) = ui.allocate_exact_size(avail, Sense::hover());
    // Leave panel resize borders (left/right/bottom) unoccluded so adjacent Panel handles always win hit-testing.
    let grab_pad = ui.style().interaction.resize_grab_radius_side;
    let interact_rect = Rect::from_min_max(
        Pos2::new(full_rect.min.x + grab_pad, full_rect.min.y),
        Pos2::new(
            (full_rect.max.x - grab_pad).max(full_rect.min.x + grab_pad + 1.0),
            (full_rect.max.y - grab_pad).max(full_rect.min.y + 1.0),
        ),
    );
    let response = ui.interact(
        interact_rect,
        ui.scope_id().with("chart_interact"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(full_rect);
    let pal = params.palette;

    painter.rect_filled(full_rect, 0.0, pal.chart_bg);

    let sample_price = params
        .latest_tick
        .map(|t| t.bid)
        .filter(|&p| p > 0.0)
        .or_else(|| params.bars.last().map(|b| b.close))
        .unwrap_or(1.0);
    let sample_price_str: String = fmt_price(sample_price, params.digits)
        .chars()
        .map(|c| if c.is_ascii_digit() { '8' } else { c })
        .collect();
    let price_text_w = painter
        .layout_no_wrap(
            sample_price_str,
            FontId::monospace(12.0),
            Color32::TRANSPARENT,
        )
        .size()
        .x;
    let cd_sample = if params.timeframe.seconds() >= 2_592_000 {
        ("30d 23:59:59", 10.5)
    } else if params.timeframe.seconds() >= 604800 {
        ("6d 23:59:59", 10.5)
    } else if params.timeframe.seconds() >= 3600 {
        ("23:59:59", 11.5)
    } else {
        ("59:59", 11.5)
    };
    let cd_text_w = painter
        .layout_no_wrap(
            cd_sample.0.to_string(),
            FontId::monospace(cd_sample.1),
            Color32::TRANSPARENT,
        )
        .size()
        .x;
    let axis_right_w = (price_text_w.max(cd_text_w) + 10.0).clamp(58.0, 86.0);
    let axis_bottom_h: f32 = 26.0;
    // OHLCV/spread now lives in the pane header (next to the ticker/timeframe
    // selectors, in app/chart_grid.rs), not as a strip or badge inside the plot --
    // no top space reserved here.
    let fixed_axis_right_w = axis_right_w.min((full_rect.width() - 20.0).max(0.0));
    let fixed_axis_bottom_h = axis_bottom_h.min((full_rect.height() - 20.0).max(0.0));
    let osc_count = params
        .indicators
        .iter()
        .filter(|i| i.enabled && i.kind.is_oscillator())
        .count();
    let usable_h = (full_rect.height() - fixed_axis_bottom_h).max(1.0);
    let osc_total_h = if osc_count == 0 {
        0.0
    } else {
        state.osc_height.clamp(48.0, (usable_h * 0.65).max(48.0))
    };
    let time_top_y = (full_rect.max.y - fixed_axis_bottom_h).max(full_rect.min.y + 1.0);
    let plot_rect = Rect::from_min_max(
        full_rect.min,
        Pos2::new(
            (full_rect.max.x - fixed_axis_right_w).max(full_rect.min.x + 1.0),
            (time_top_y - osc_total_h).max(full_rect.min.y + 1.0),
        ),
    );
    let osc_area_rect = Rect::from_min_max(
        Pos2::new(plot_rect.min.x, plot_rect.max.y),
        Pos2::new(plot_rect.max.x, time_top_y),
    );
    let price_axis_rect = Rect::from_min_max(
        Pos2::new(plot_rect.max.x, plot_rect.min.y),
        Pos2::new(full_rect.max.x, plot_rect.max.y),
    );
    let time_axis_rect = Rect::from_min_max(
        Pos2::new(plot_rect.min.x, time_top_y),
        Pos2::new(plot_rect.max.x, full_rect.max.y),
    );
    let corner_rect = Rect::from_min_max(
        Pos2::new(plot_rect.max.x, time_top_y),
        full_rect.max,
    );

    draw::draw_axis_borders(&painter, full_rect, plot_rect, &pal);

    if params.bars.is_empty() {
        let msg = params.empty_status.map(str::to_string).unwrap_or_else(|| {
            crate::i18n::chart_waiting_for_candles(params.lang, params.symbol, &params.timeframe.short_label())
        });
        let text_pos = if params.can_retry {
            plot_rect.center() - egui::Vec2::new(0.0, 14.0)
        } else {
            plot_rect.center()
        };
        painter.text(
            text_pos,
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(13.0),
            pal.empty_text,
        );
        if params.can_retry {
            let btn_rect = Rect::from_center_size(
                plot_rect.center() + egui::Vec2::new(0.0, 22.0),
                egui::Vec2::new(112.0, 24.0),
            );
            let mut btn_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(btn_rect)
                    .id_salt(("chart_retry_btn", params.pane_id)),
            );
            if btn_ui.button(crate::i18n::chart_retry_load_btn(params.lang)).clicked() {
                out.refresh_chart = true;
            }
        }
        show_chart_context_menu(&response, state, &params, None, None, None, None, &mut out);
        return out;
    }

    let renko_storage = if params.chart_style == ChartStyle::Renko {
        let built = crate::indicators::build_renko_bars(
            params.bars,
            params.digits,
            params.renko_brick_size,
        );
        if built.is_empty() { None } else { Some(built) }
    } else {
        None
    };
    let series_bars = renko_storage.as_deref().unwrap_or(params.bars);
    let n = series_bars.len();
    let quick_rect = state.quick_order.rect;
    let over_quick = |p: &Pos2| quick_rect.is_some_and(|r| r.contains(*p));
    let hover_pos = response.hover_pos().filter(|p| !over_quick(p));
    let (shift_held, ctrl_held, sec_down, sec_pressed, sec_released, ptr_latest) = ui.input(|i| {
        (
            i.modifiers.shift,
            i.modifiers.ctrl,
            i.pointer.secondary_down(),
            i.pointer.secondary_pressed(),
            i.pointer.secondary_released(),
            i.pointer.latest_pos(),
        )
    });
    let over_plot = response.contains_pointer()
        && ptr_latest.is_some_and(|p| plot_rect.contains(p) && !over_quick(&p));
    let magnifier_was_on = state.magnifier_enabled;
    let chord = ui.input(|i| state.apply_magnifier_chord(&i.pointer, over_plot));
    out.magnifier_turned_on = state.magnifier_enabled && !magnifier_was_on;
    if chord {
        // The right button belongs to the chord: no favorites wheel.
        state.radial_press_pos = None;
        state.radial_press_at = None;
        state.radial_wheel_active = false;
        // Abandon whatever the held left button had started (pan, line drag, drag-to-draw).
        if matches!(
            state.drawings.pending,
            Some(
                PendingDrawing::Brush { .. }
                    | PendingDrawing::TwoPoint { drag_gesture: true, .. }
                    | PendingDrawing::ThreePoint { drag_gesture: true, .. }
            )
        ) {
            state.drawings.pending = None;
        }
        if state.drag_mode == DragMode::Drawing {
            state.drawings.measure = None;
        }
        state.drag_mode = DragMode::None;
        state.trade_drag = None;
        state.alarm_drag = None;
        state.drawings.active_drag = None;
    } else {
        if sec_pressed {
            if let Some(p) = ptr_latest.filter(|p| plot_rect.contains(*p) && !over_quick(p)) {
                state.radial_press_pos = Some(p);
                state.radial_press_at = Some(std::time::Instant::now());
                state.radial_wheel_active = false;
            }
        }
        if sec_down {
            if let Some(origin) = state.radial_press_pos {
                if !state.radial_wheel_active {
                    let elapsed = state
                        .radial_press_at
                        .map(|t| t.elapsed().as_secs_f32())
                        .unwrap_or(0.0);
                    let moved = ptr_latest.is_some_and(|p| p.distance(origin) >= 8.0);
                    if elapsed >= 0.16 || moved {
                        state.radial_wheel_active = true;
                    } else {
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
    }
    let suppress_context_menu = chord || state.radial_wheel_active;
    let magnet_mode = state.drawings.magnet_mode ^ ctrl_held;

    // Cancel pending drawing / exit active drawing tool on Escape or right-click; Delete selected on Del/Backspace
    let wants_kbd = ui.ctx().egui_wants_keyboard_input();
    let (esc_pressed, del_pressed) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            !wants_kbd && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)),
        )
    });
    let prev_xf = (state.last_max_price > state.last_min_price).then(|| ChartTransform {
        plot_rect,
        bars: series_bars,
        timeframe: params.timeframe,
        right_idx_f: state.last_right_idx_f,
        bar_spacing: state.bar_spacing,
        min_p: state.last_min_price,
        max_p: state.last_max_price,
    });

    // Right-clicking directly on ANY visible drawing selects it and opens its
    // drawing context menu (settings, quick text/setup edit, delete) rather than
    // falling into the generic chart menu or deselect branch.
    let right_clicked_setup = (!chord && response.secondary_clicked()).then(|| {
        hover_pos.zip(prev_xf.as_ref()).and_then(|(p, xf)| {
            if !plot_rect.contains(p) || !state.drawings.show_drawings {
                return None;
            }
            let vis = state.drawings.visible_drawings_for_tf(params.symbol, params.timeframe);
            hit_test_drawings(p, &vis, state.drawings.selected_id, xf).map(|(id, _)| id)
        })
    });
    let right_clicked_setup = right_clicked_setup.flatten();

    if right_clicked_setup.is_some() && !suppress_context_menu {
        state.drawings.selected_id = right_clicked_setup;
    } else if esc_pressed || (response.secondary_clicked() && !suppress_context_menu) {
        if state.drawings.pending.is_some()
            || state.drawings.measure.is_some()
            || state.drawings.active_tool != DrawingTool::Cursor
        {
            state.drawings.select_tool(DrawingTool::Cursor);
        } else {
            state.drawings.clear_selection();
        }
        state.drawings.active_drag = None;
        state.drawings.active_multi_drag.clear();
        state.drawings.selection_box = None;
        state.trade_drag = None;
        state.alarm_drag = None;
        if matches!(state.drag_mode, DragMode::Drawing | DragMode::SelectionBox) {
            state.drag_mode = DragMode::None;
        }
    } else if del_pressed
        && (state.drawings.selected_id.is_some() || !state.drawings.selected_ids.is_empty())
    {
        state.drawings.delete_selected_or_clear(params.symbol);
    }

    let hovered_plus_rect = if state.drag_mode == DragMode::None {
        hover_pos.and_then(|pos| {
            if plot_rect.contains(pos) || price_axis_rect.contains(pos) {
                let r = plus_button_rect(plot_rect, pos.y);
                r.contains(pos).then_some(r)
            } else {
                None
            }
        })
    } else {
        None
    };

    let setup_active = matches!(
        state.drawings.active_tool,
        DrawingTool::LongSetup | DrawingTool::ShortSetup
    ) || state
        .drawings
        .visible_drawings_for_tf(params.symbol, params.timeframe)
        .iter()
        .any(|d| matches!(d.geometry, DrawingGeometry::TradeSetup { .. }));

    let hovered_trade_line = if state.drawings.active_tool == DrawingTool::Cursor
        && !setup_active
        && hovered_plus_rect.is_none()
        && params.show_trade_lines
        && state.last_max_price > state.last_min_price
    {
        hover_pos.and_then(|p| {
            state
                .trade_pill_hits
                .iter()
                .rev()
                .find(|(r, _)| r.contains(p))
                .map(|(_, td)| *td)
        })
    } else {
        None
    };

    let hovered_alarm_line = if state.drawings.active_tool == DrawingTool::Cursor
        && hovered_plus_rect.is_none()
        && hovered_trade_line.is_none()
        && state.last_max_price > state.last_min_price
    {
        hover_pos.and_then(|p| {
            find_hovered_alarm_line(
                p,
                price_axis_rect,
                state.last_min_price,
                state.last_max_price,
                params.alerts,
                params.symbol,
                params.alarm_display.hide_triggered,
            )
        })
    } else {
        None
    };

    if !chord && response.secondary_clicked() {
        state.context_menu_price = hover_pos
            .zip(prev_xf.as_ref())
            .filter(|(p, _)| plot_rect.contains(*p))
            .map(|(p, xf)| round_price(xf.y_to_price(p.y), params.digits));
        state.context_menu_alarm = hovered_alarm_line;
        state.context_menu_trade = hovered_trade_line;
        state.context_menu_setup = right_clicked_setup;
    }

    if del_pressed && state.drawings.selected_id.is_none() {
        if let Some(al) = hovered_alarm_line {
            out.delete_alert = Some(al.alert_id);
        }
    }

    let hovered_drawing = if state.drawings.active_tool == DrawingTool::Cursor
        && hovered_plus_rect.is_none()
        && state.drawings.show_drawings
        && hovered_trade_line.is_none()
        && hovered_alarm_line.is_none()
    {
        hover_pos.zip(prev_xf.as_ref()).and_then(|(p, xf)| {
            if plot_rect.contains(p) {
                let vis = state.drawings.visible_drawings_for_tf(params.symbol, params.timeframe);
                hit_test_drawings(
                    p,
                    &vis,
                    state.drawings.selected_id,
                    xf,
                )
            } else {
                None
            }
        })
    } else {
        None
    };

    // Middle-click closes/cancels a hovered trade/order, or deletes a hovered drawing.
    if !chord && response.clicked_by(egui::PointerButton::Middle) {
        if let Some(td) = hovered_trade_line {
            if td.is_order {
                out.cancel_order = Some(td.ticket);
            } else {
                out.close_position = Some(td.ticket);
            }
        } else if state.drawings.show_drawings {
            if let (Some(p), Some(xf)) = (hover_pos, prev_xf.as_ref()) {
                if plot_rect.contains(p) {
                    let vis = state.drawings.visible_drawings_for_tf(params.symbol, params.timeframe);
                    if let Some((id, _)) = hit_test_drawings(p, &vis, state.drawings.selected_id, xf) {
                        if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
                            list.retain(|d| d.id != id);
                        }
                        if state.drawings.selected_id == Some(id) {
                            state.drawings.selected_id = None;
                        }
                        if state.drawings.active_drag.as_ref().is_some_and(|d| d.id == id) {
                            state.drawings.active_drag = None;
                        }
                    }
                }
            }
        }
    }

    // Single-click placement / step completion for drawing tools & selection for Cursor
    if !chord && response.clicked() {
        if let (Some(pos), Some(xf)) = (hover_pos, prev_xf.as_ref()) {
            if hovered_plus_rect.is_some() {
                let price = round_price(xf.y_to_price(pos.y), params.digits);
                out.add_alert = Some(price);
            } else if plot_rect.contains(pos) {
                let pt = xf.pos_to_chart_point_snapped(pos, params.digits, magnet_mode);
                let tool = state.drawings.active_tool;
                match tool {
                    DrawingTool::Cursor => {
                        if ctrl_held {
                            if let Some((id, _)) = hovered_drawing {
                                state.drawings.toggle_selection(id);
                            }
                        } else {
                            state.drawings.set_single_selection(hovered_drawing.map(|(id, _)| id));
                        }
                        if state.drawings.measure.as_ref().is_some_and(|m| !m.active) {
                            state.drawings.measure = None;
                        }
                    }
                    t if t.anchor_count() == 1 => {
                        if let Some(geometry) = build_geometry(t, pt, pt, pt) {
                            let geometry = localize_note(geometry, params.lang);
                            let id = state.drawings.alloc_id();
                            state.drawings.add_drawing(
                                params.symbol,
                                state.drawings.new_drawing(id, tool, geometry),
                            );
                        }
                    }
                    t if t.anchor_count() == 2 => {
                        let completed = match state.drawings.pending.take() {
                            Some(PendingDrawing::TwoPoint {
                                tool: p_tool,
                                p1,
                                drag_gesture: false,
                                ..
                            }) if p_tool == tool => {
                                let end_pt = if shift_held {
                                    xf.snap_angle_point(p1, pos, params.digits)
                                } else {
                                    pt
                                };
                                build_geometry(tool, p1, end_pt, end_pt)
                                    .map(|g| localize_note(g, params.lang))
                            }
                            _ => {
                                state.drawings.pending = Some(PendingDrawing::TwoPoint {
                                    tool,
                                    p1: pt,
                                    p2: pt,
                                    drag_gesture: false,
                                });
                                None
                            }
                        };
                        if let Some(geometry) = completed {
                            let id = state.drawings.alloc_id();
                            state.drawings.add_drawing(
                                params.symbol,
                                state.drawings.new_drawing(id, tool, geometry),
                            );
                        }
                    }
                    t if t.anchor_count() == 3 => {
                        let completed = match state.drawings.pending.take() {
                            Some(PendingDrawing::ThreePoint {
                                tool: p_tool,
                                p1,
                                stage: 1,
                                drag_gesture: false,
                                ..
                            }) if p_tool == tool => {
                                let end_pt = if shift_held {
                                    xf.snap_angle_point(p1, pos, params.digits)
                                } else {
                                    pt
                                };
                                state.drawings.pending = Some(PendingDrawing::ThreePoint {
                                    tool,
                                    p1,
                                    p2: end_pt,
                                    p3: end_pt,
                                    stage: 2,
                                    drag_gesture: false,
                                });
                                None
                            }
                            Some(PendingDrawing::ThreePoint {
                                tool: p_tool,
                                p1,
                                p2,
                                stage: 2,
                                ..
                            }) if p_tool == tool => {
                                // A channel's third click is an offset, not a line end.
                                let p3 = if shift_held && tool != DrawingTool::Channel {
                                    xf.snap_angle_point(p2, pos, params.digits)
                                } else {
                                    pt
                                };
                                build_geometry(tool, p1, p2, p3)
                            }
                            _ => {
                                state.drawings.pending = Some(PendingDrawing::ThreePoint {
                                    tool,
                                    p1: pt,
                                    p2: pt,
                                    p3: pt,
                                    stage: 1,
                                    drag_gesture: false,
                                });
                                None
                            }
                        };
                        if let Some(geometry) = completed {
                            let id = state.drawings.alloc_id();
                            state.drawings.add_drawing(
                                params.symbol,
                                state.drawings.new_drawing(id, tool, geometry),
                            );
                        }
                    }
                    DrawingTool::Measure => {
                        if let Some(m) = state.drawings.measure.as_mut().filter(|m| m.active) {
                            m.p2 = pt;
                            m.active = false;
                        } else {
                            state.drawings.measure = Some(MeasureOverlay {
                                p1: pt,
                                p2: pt,
                                active: true,
                            });
                        }
                    }
                    DrawingTool::Brush | DrawingTool::Highlighter => {}
                    DrawingTool::LongSetup | DrawingTool::ShortSetup => {
                        let is_long = tool == DrawingTool::LongSetup;
                        let price_span = (xf.max_p - xf.min_p).abs().max(1e-6);
                        let order_type = state.drawings.saved_setup_order_type();
                        let ladder_from_price = params
                            .latest_tick
                            .map(|t| if is_long { t.ask } else { t.bid })
                            .filter(|p| *p > 0.0)
                            .or_else(|| params.bars.last().map(|b| b.close))
                            .unwrap_or(pt.price);
                        let on_last_candle = crate::drawings::is_on_last_candle(
                            pt.time,
                            params.bars.last().map(|b| b.time),
                            params.timeframe.seconds(),
                        );
                        let entry_price = if order_type == crate::drawings::SetupOrderType::Market
                            || (order_type == crate::drawings::SetupOrderType::Auto
                                && on_last_candle)
                        {
                            ladder_from_price
                        } else {
                            pt.price
                        };
                        let default_dist = price_span * 0.08;
                        let (sl_price, tp_price) = if is_long {
                            (entry_price - default_dist, entry_price + default_dist * 2.0)
                        } else {
                            (entry_price + default_dist, entry_price - default_dist * 2.0)
                        };
                        let id = state.drawings.alloc_id();
                        state.drawings.add_drawing(
                            params.symbol,
                            state.drawings.new_drawing(
                                id,
                                tool,
                                DrawingGeometry::TradeSetup {
                                    is_long,
                                    entry_time: pt.time,
                                    end_time: pt.time + 20 * params.timeframe.seconds().max(1),
                                    entry_price,
                                    sl_price: sl_price.max(1e-8),
                                    tp_price: tp_price.max(1e-8),
                                    extra_tps: Vec::new(),
                                    risk_mode: state.drawings.saved_setup_risk_mode(),
                                    split_entries: 1,
                                    ladder_from_price,
                                    order_type,
                                    extra_mode: crate::drawings::SetupExtraMode::None,
                                    extra_entries: Vec::new(),
                                },
                            ),
                        );
                        state.drawings.selected_id = Some(id);
                    }
                    // Every anchored tool is covered by the guards above.
                    _ => {}
                }
            }
        }
    }

    let mut osc_split_active = false;
    if osc_total_h > 4.0 {
        let split_rect = Rect::from_min_max(
            Pos2::new(plot_rect.min.x, plot_rect.max.y - 4.0),
            Pos2::new(plot_rect.max.x, plot_rect.max.y + 4.0),
        );
        let split_resp = ui.interact(
            split_rect,
            ui.scope_id().with(("osc_split", params.pane_id)),
            egui::Sense::drag(),
        );
        if split_resp.hovered() || split_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            painter.line_segment(
                [
                    Pos2::new(plot_rect.min.x, plot_rect.max.y),
                    Pos2::new(plot_rect.max.x, plot_rect.max.y),
                ],
                Stroke::new(2.0, pal.accent),
            );
        }
        if split_resp.dragged() {
            osc_split_active = true;
            if let Some(pos) = ui.ctx().pointer_latest_pos() {
                state.osc_height = (time_top_y - pos.y).clamp(48.0, (usable_h * 0.65).max(48.0));
            }
        }
    }

    // Determine active drag zone (lock on left-button drag_started so right-hold radial wheel never pans)
    if !chord && !osc_split_active && response.drag_started_by(egui::PointerButton::Primary) {
        let origin = ui.input(|i| i.pointer.press_origin()).or(hover_pos);
        if let Some(p) = origin {
            if price_axis_rect.contains(p) {
                if let Some(al) = (state.last_max_price > state.last_min_price)
                    .then(|| {
                        find_hovered_alarm_line(
                            p,
                            price_axis_rect,
                            state.last_min_price,
                            state.last_max_price,
                            params.alerts,
                            params.symbol,
                            params.alarm_display.hide_triggered,
                        )
                    })
                    .flatten()
                {
                    state.drag_mode = DragMode::AlarmLine;
                    state.alarm_drag = Some(al);
                    state.trade_drag = None;
                    state.drawings.active_drag = None;
                } else {
                    state.drag_mode = DragMode::PriceAxis;
                    state.trade_drag = None;
                    state.alarm_drag = None;
                    state.drawings.active_drag = None;
                }
            } else if time_axis_rect.contains(p) {
                state.drag_mode = DragMode::TimeAxis;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            } else if hovered_plus_rect.is_some() || plus_button_rect(plot_rect, p.y).contains(p) {
                state.drag_mode = DragMode::None;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            } else if plot_rect.contains(p) {
                let tool = state.drawings.active_tool;
                if tool != DrawingTool::Cursor {
                    if let Some(xf) = prev_xf.as_ref() {
                        let pt = xf.pos_to_chart_point_snapped(p, params.digits, magnet_mode);
                        match tool {
                            DrawingTool::Brush | DrawingTool::Highlighter => {
                                state.drag_mode = DragMode::Drawing;
                                state.drawings.pending = Some(PendingDrawing::Brush {
                                    tool,
                                    points: vec![pt],
                                });
                            }
                            t if t.anchor_count() == 2 => {
                                state.drag_mode = DragMode::Drawing;
                                if state.drawings.pending.is_none() {
                                    state.drawings.pending = Some(PendingDrawing::TwoPoint {
                                        tool,
                                        p1: pt,
                                        p2: pt,
                                        drag_gesture: true,
                                    });
                                }
                            }
                            t if t.anchor_count() == 3 => {
                                state.drag_mode = DragMode::Drawing;
                                if state.drawings.pending.is_none() {
                                    state.drawings.pending = Some(PendingDrawing::ThreePoint {
                                        tool,
                                        p1: pt,
                                        p2: pt,
                                        p3: pt,
                                        stage: 1,
                                        drag_gesture: true,
                                    });
                                }
                            }
                            DrawingTool::Measure => {
                                state.drag_mode = DragMode::Drawing;
                                state.drawings.measure = Some(MeasureOverlay {
                                    p1: pt,
                                    p2: pt,
                                    active: true,
                                });
                            }
                            _ => {
                                state.drag_mode = DragMode::Plot;
                            }
                        }
                    } else {
                        state.drag_mode = DragMode::Plot;
                    }
                    state.trade_drag = None;
                    state.alarm_drag = None;
                } else if let Some(td) = (!setup_active
                    && params.show_trade_lines
                    && state.last_max_price > state.last_min_price)
                    .then(|| {
                        state
                            .trade_pill_hits
                            .iter()
                            .rev()
                            .find(|(r, _)| r.contains(p))
                            .map(|(_, td)| *td)
                    })
                    .flatten()
                {
                    state.drag_mode = DragMode::TradeLine;
                    state.trade_drag = Some(td);
                    state.alarm_drag = None;
                    state.drawings.active_drag = None;
                } else if let Some(al) = (state.last_max_price > state.last_min_price)
                    .then(|| {
                        find_hovered_alarm_line(
                            p,
                            price_axis_rect,
                            state.last_min_price,
                            state.last_max_price,
                            params.alerts,
                            params.symbol,
                            params.alarm_display.hide_triggered,
                        )
                    })
                    .flatten()
                {
                    state.drag_mode = DragMode::AlarmLine;
                    state.alarm_drag = Some(al);
                    state.trade_drag = None;
                    state.drawings.active_drag = None;
                } else if let (Some((id, handle)), Some(xf)) = (
                    if state.drawings.show_drawings {
                        prev_xf.as_ref().and_then(|xf| {
                            let vis = state.drawings.visible_drawings_for_tf(params.symbol, params.timeframe);
                            hit_test_drawings(p, &vis, state.drawings.selected_id, xf)
                        })
                    } else {
                        None
                    },
                    prev_xf.as_ref(),
                ) {
                    if let Some(orig) = state
                        .drawings
                        .drawings_for(params.symbol)
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.geometry.clone())
                    {
                        state.drag_mode = DragMode::Drawing;
                        if !state.drawings.is_selected(id) {
                            if ctrl_held {
                                state.drawings.toggle_selection(id);
                            } else {
                                state.drawings.set_single_selection(Some(id));
                            }
                        }
                        state.drawings.active_multi_drag.clear();
                        if handle == crate::drawings::DrawingHandle::Body
                            && state.drawings.selected_ids.len() > 1
                        {
                            let multi: Vec<(u64, DrawingGeometry)> = state
                                .drawings
                                .drawings_for(params.symbol)
                                .iter()
                                .filter(|d| state.drawings.is_selected(d.id))
                                .map(|d| (d.id, d.geometry.clone()))
                                .collect();
                            state.drawings.active_multi_drag = multi;
                        }
                        state.drawings.active_drag = Some(DrawingDragState {
                            id,
                            handle,
                            start_pointer: xf.pos_to_chart_point_snapped(p, params.digits, magnet_mode),
                            original: orig,
                        });
                    } else {
                        state.drag_mode = DragMode::Plot;
                    }
                    state.trade_drag = None;
                    state.alarm_drag = None;
                } else if ctrl_held && state.drawings.active_tool == DrawingTool::Cursor {
                    state.drag_mode = DragMode::SelectionBox;
                    state.drawings.selection_box = Some((p, p));
                    state.trade_drag = None;
                    state.alarm_drag = None;
                    state.drawings.active_drag = None;
                    state.drawings.active_multi_drag.clear();
                } else {
                    state.drag_mode = DragMode::Plot;
                    state.trade_drag = None;
                    state.alarm_drag = None;
                    state.drawings.active_drag = None;
                    state.drawings.active_multi_drag.clear();
                }
            } else {
                state.drag_mode = DragMode::None;
                state.trade_drag = None;
                state.alarm_drag = None;
                state.drawings.active_drag = None;
            }
        } else {
            state.drag_mode = DragMode::None;
            state.trade_drag = None;
            state.alarm_drag = None;
            state.drawings.active_drag = None;
        }
    } else if !response.dragged() {
        if let Some(td) = state.trade_drag.take() {
            if let Some((ticket, sl, tp)) = commit_trade_drag(&td, params.digits) {
                if td.is_order {
                    out.modify_order = Some((ticket, td.open_price, sl, tp));
                } else {
                    out.modify_position = Some((ticket, sl, tp));
                }
            }
        }
        if let Some(ad) = state.alarm_drag.take() {
            let eps = 10.0_f64.powi(-(params.digits as i32)) * 0.5;
            let p = round_price(ad.preview_price, params.digits);
            if (p - ad.orig_price).abs() >= eps {
                out.move_alert = Some((ad.alert_id, p));
            }
        }
        if state.drag_mode == DragMode::SelectionBox {
            if let (Some((a, b)), Some(xf)) = (state.drawings.selection_box.take(), prev_xf.as_ref()) {
                let box_rect = Rect::from_two_pos(a, b);
                if box_rect.width() >= 4.0 || box_rect.height() >= 4.0 {
                    let vis = state
                        .drawings
                        .visible_drawings_for_tf(params.symbol, params.timeframe);
                    let mut hit_ids = Vec::new();
                    for d in vis {
                        if crate::drawings::drawing_intersects_rect(&d.geometry, xf, box_rect) {
                            hit_ids.push(d.id);
                        }
                    }
                    state.drawings.clear_selection();
                    for id in hit_ids {
                        state.drawings.selected_ids.insert(id);
                        if state.drawings.selected_id.is_none() {
                            state.drawings.selected_id = Some(id);
                        }
                    }
                }
            }
            state.drag_mode = DragMode::None;
        }
        state.drawings.active_multi_drag.clear();
        if state.drag_mode == DragMode::Drawing {
            if let Some(xf) = prev_xf.as_ref() {
                let mut completed_drawing: Option<ChartDrawing> = None;
                let mut next_pending: Option<PendingDrawing> = None;
                match state.drawings.pending.take() {
                    Some(PendingDrawing::Brush { tool, points }) => {
                        if points.len() >= 2 {
                            let id = state.drawings.alloc_id();
                            completed_drawing = Some(state.drawings.new_drawing(
                                id,
                                tool,
                                freehand_geometry(tool, points),
                            ));
                        }
                    }
                    Some(PendingDrawing::TwoPoint {
                        tool,
                        p1,
                        p2,
                        drag_gesture: true,
                    }) => {
                        let dist = xf.chart_point_to_pos(p1).distance(xf.chart_point_to_pos(p2));
                        if dist > 8.0 {
                            if let Some(geometry) = build_geometry(tool, p1, p2, p2)
                                .map(|g| localize_note(g, params.lang))
                            {
                                let id = state.drawings.alloc_id();
                                completed_drawing =
                                    Some(state.drawings.new_drawing(id, tool, geometry));
                            }
                        } else {
                            next_pending = Some(PendingDrawing::TwoPoint {
                                tool,
                                p1,
                                p2,
                                drag_gesture: false,
                            });
                        }
                    }
                    Some(PendingDrawing::ThreePoint {
                        tool,
                        p1,
                        p2,
                        p3,
                        stage: 1,
                        drag_gesture: true,
                    }) => {
                        let dist = xf.chart_point_to_pos(p1).distance(xf.chart_point_to_pos(p2));
                        next_pending = Some(PendingDrawing::ThreePoint {
                            tool,
                            p1,
                            p2,
                            p3,
                            stage: if dist > 8.0 { 2 } else { 1 },
                            drag_gesture: false,
                        });
                    }
                    other => next_pending = other,
                }
                if let Some(d) = completed_drawing {
                    state.drawings.add_drawing(params.symbol, d);
                } else {
                    state.drawings.pending = next_pending;
                }
            }
            if let (Some(m), Some(xf)) = (state.drawings.measure.as_mut(), prev_xf.as_ref()) {
                if m.active
                    && xf
                        .chart_point_to_pos(m.p1)
                        .distance(xf.chart_point_to_pos(m.p2))
                        > 8.0
                {
                    m.active = false;
                }
            }
            state.drawings.active_drag = None;
        }
        state.drag_mode = DragMode::None;
    }

    // Cursor hints for axes, '+' alert button, SL/TP trade lines, alarms, drawings, plot hover crosshair, and panning
    if state.drag_mode == DragMode::None && hovered_plus_rect.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    } else if state.drag_mode == DragMode::PriceAxis
        || (state.drag_mode == DragMode::None && hover_pos.is_some_and(|p| price_axis_rect.contains(p)))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    } else if state.drag_mode == DragMode::TimeAxis
        || (state.drag_mode == DragMode::None && hover_pos.is_some_and(|p| time_axis_rect.contains(p)))
    {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    } else if state.drag_mode == DragMode::TradeLine
        || state.drag_mode == DragMode::AlarmLine
        || (state.drag_mode == DragMode::None && (hovered_trade_line.is_some() || hovered_alarm_line.is_some()))
    {
        ui.ctx().set_cursor_icon(CursorIcon::AllScroll);
    } else if state.drag_mode == DragMode::Drawing {
        if state.drawings.active_drag.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    } else if state.drag_mode == DragMode::None && hovered_drawing.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    } else if state.drag_mode == DragMode::Plot {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if state.drag_mode == DragMode::None && hover_pos.is_some_and(|p| plot_rect.contains(p)) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }

    let visible_bars_f = plot_rect.width() / state.bar_spacing.max(MIN_BAR_SPACING);
    // Allow shifting the chart all the way across the viewport in either direction while keeping >= 2 bars visible.
    let min_scroll = -(visible_bars_f - 2.0).max(25.0);
    let max_scroll = (n as f32 - 2.0).max(0.0);

    // Bottom time-axis drag (horizontal zoom) & Plot horizontal pan
    if response.dragged_by(egui::PointerButton::Primary) && !state.radial_wheel_active {
        let delta = response.drag_delta();
        match state.drag_mode {
            DragMode::Plot => {
                state.right_offset_bars += delta.x / state.bar_spacing.max(MIN_BAR_SPACING);
                state.right_offset_bars = state.right_offset_bars.clamp(min_scroll, max_scroll);
            }
            DragMode::TimeAxis => {
                let factor = (1.0 + delta.x * 0.008).clamp(0.6, 1.6);
                state.bar_spacing =
                    (state.bar_spacing * factor).clamp(MIN_BAR_SPACING, MAX_BAR_SPACING);
            }
            DragMode::PriceAxis
            | DragMode::TradeLine
            | DragMode::AlarmLine
            | DragMode::Drawing
            | DragMode::SelectionBox
            | DragMode::None => {}
        }
    }

    if !chord && response.double_clicked() {
        if hover_pos.is_some_and(|p| price_axis_rect.contains(p)) {
            state.auto_price_scale = true;
        } else if hover_pos.is_some_and(|p| time_axis_rect.contains(p)) {
            state.bar_spacing = 9.0;
            state.right_offset_bars = -4.0;
        } else {
            state.right_offset_bars = -4.0;
            state.auto_price_scale = true;
        }
    }

    if !chord && response.clicked() && hover_pos.is_some_and(|p| corner_rect.contains(p)) {
        state.auto_price_scale = !state.auto_price_scale;
        if !state.auto_price_scale
            && state.last_max_price > state.last_min_price
            && state.last_min_price.is_finite()
            && state.last_max_price.is_finite()
        {
            state.manual_min_price = state.last_min_price;
            state.manual_max_price = state.last_max_price;
        }
    }

    if let Some(pos) = hover_pos {
        let on_plot = plot_rect.contains(pos);
        let on_time_axis = time_axis_rect.contains(pos);
        if on_plot || on_time_axis {
            let (scroll_y, ctrl_held) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.ctrl));
            if scroll_y.abs() > 0.1 {
                if on_plot && state.magnifier_enabled && ctrl_held {
                    state.magnifier_diameter = (state.magnifier_diameter + scroll_y * 0.4)
                        .clamp(super::MIN_MAGNIFIER_DIAMETER, super::MAX_MAGNIFIER_DIAMETER);
                } else {
                    let old_spacing = state.bar_spacing;
                    let factor = (1.0 + scroll_y * 0.0025).clamp(0.75, 1.35);
                    let new_spacing = (old_spacing * factor).clamp(MIN_BAR_SPACING, MAX_BAR_SPACING);
                    if (new_spacing - old_spacing).abs() > 0.001 {
                        let dist_from_right_px = (plot_rect.max.x - pos.x).clamp(0.0, plot_rect.width());
                        let bars_from_right_old = dist_from_right_px / old_spacing;
                        let bars_from_right_new = dist_from_right_px / new_spacing;
                        state.right_offset_bars += bars_from_right_old - bars_from_right_new;
                        state.bar_spacing = new_spacing;
                    }
                }
            }
        }
    }

    let render_spacing = state.bar_spacing.max(MIN_BAR_SPACING);
    let visible_bars_f = plot_rect.width() / render_spacing;
    let min_scroll = -(visible_bars_f - 2.0).max(25.0);
    state.right_offset_bars = state.right_offset_bars.clamp(min_scroll, max_scroll);
    let right_idx_f = (n as f32 - 1.0) - state.right_offset_bars;
    let left_idx_f = right_idx_f - visible_bars_f;

    let start_idx = (left_idx_f.floor() as isize).max(0) as usize;
    let end_idx = ((right_idx_f.ceil() as isize) + 1).clamp(0, n as isize) as usize;
    // Preload well off-screen to the left so scrolling never hits an empty edge.
    let preload_margin = (visible_bars_f.ceil() as usize).max(200) + 200;
    out.need_more = start_idx < preload_margin;

    if start_idx >= end_idx {
        return out;
    }

    let bar_x = |idx: usize| -> f32 {
        bar_x_signed(plot_rect, right_idx_f, render_spacing, idx as isize)
    };

    // Visible price range (auto-scale baseline)
    let mut auto_min_p = f64::MAX;
    let mut auto_max_p = f64::MIN;
    let mut max_vol = 1_u64;
    for b in &series_bars[start_idx..end_idx] {
        auto_min_p = auto_min_p.min(b.low);
        auto_max_p = auto_max_p.max(b.high);
        max_vol = max_vol.max(b.volume);
    }

    let enabled_inds: Vec<crate::indicators::ChartIndicator> = params
        .indicators
        .iter()
        .filter(|ind| ind.enabled)
        .cloned()
        .collect();
    if enabled_inds.is_empty() {
        state.indicator_cache = None;
    } else {
        let ind_key = super::IndicatorCacheKey {
            bar_count: n,
            first_time: series_bars.first().map(|b| b.time),
            last_time: series_bars.last().map(|b| b.time),
            chart_style: params.chart_style,
            renko_brick_bits: params.renko_brick_size.to_bits(),
            indicators: enabled_inds.clone(),
        };
        let last_close_bits = series_bars.last().map_or(0, |b| b.close.to_bits());
        let cache_hit = state
            .indicator_cache
            .as_ref()
            .is_some_and(|c| c.key == ind_key);
        if cache_hit {
            let cache = state.indicator_cache.as_mut().unwrap();
            if cache.last_close_bits != last_close_bits && n > 0 {
                cache.last_close_bits = last_close_bits;
                let mut si = 0usize;
                for ind in &enabled_inds {
                    match ind.kind {
                        IndicatorKind::Ema => {
                            if let Some((vals, _, _)) = cache.series.get_mut(si) {
                                let p = ind.period;
                                if p > 0 && n >= p {
                                    if n == p {
                                        let sum: f64 =
                                            series_bars[..p].iter().map(|b| b.close).sum();
                                        vals[n - 1] = Some(sum / p as f64);
                                    } else if let Some(prev_ema) = vals[n - 2] {
                                        let k = 2.0 / (p as f64 + 1.0);
                                        vals[n - 1] = Some(
                                            series_bars[n - 1].close * k + prev_ema * (1.0 - k),
                                        );
                                    }
                                }
                            }
                            si += 1;
                        }
                        IndicatorKind::Sma => {
                            if let Some((vals, _, _)) = cache.series.get_mut(si) {
                                let p = ind.period;
                                if p > 0 && n >= p {
                                    let sum: f64 =
                                        series_bars[n - p..n].iter().map(|b| b.close).sum();
                                    vals[n - 1] = Some(sum / p as f64);
                                }
                            }
                            si += 1;
                        }
                        IndicatorKind::BollingerBands => {
                            let p = ind.period.max(2);
                            if n >= p && si + 2 < cache.series.len() {
                                let ma = series_bars[n - p..n]
                                    .iter()
                                    .map(|b| b.close)
                                    .sum::<f64>()
                                    / p as f64;
                                cache.series[si].0[n - 1] = Some(ma);
                                if ind.deviations.is_finite() && ind.deviations > 0.0 {
                                    let var_sum: f64 = series_bars[n - p..n]
                                        .iter()
                                        .map(|b| {
                                            let d = b.close - ma;
                                            d * d
                                        })
                                        .sum();
                                    let sd = (var_sum / p as f64).sqrt();
                                    cache.series[si + 1].0[n - 1] =
                                        Some(ma + ind.deviations * sd);
                                    cache.series[si + 2].0[n - 1] =
                                        Some(ma - ind.deviations * sd);
                                }
                            }
                            si += 3;
                        }
                        IndicatorKind::Rsi | IndicatorKind::Macd => {}
                    }
                }
                let mut oi = 0usize;
                for ind in &enabled_inds {
                    match ind.kind {
                        IndicatorKind::Rsi => {
                            if let Some(osc) = cache.oscillators.get_mut(oi) {
                                osc.primary = compute_rsi(series_bars, ind.period);
                            }
                            oi += 1;
                        }
                        IndicatorKind::Macd => {
                            if let Some(osc) = cache.oscillators.get_mut(oi) {
                                let (m, sg, h) = compute_macd(
                                    series_bars,
                                    ind.period,
                                    ind.slow_period,
                                    ind.signal_period,
                                );
                                osc.primary = m;
                                osc.secondary = sg;
                                osc.hist = h;
                            }
                            oi += 1;
                        }
                        _ => {}
                    }
                }
            }
        } else {
            let mut series: Vec<(Vec<Option<f64>>, Color32, f32)> = Vec::new();
            let mut oscillators: Vec<super::OscillatorSeries> = Vec::new();
            for ind in &enabled_inds {
                let [r, g, b, a] = ind.color;
                let col = Color32::from_rgba_unmultiplied(r, g, b, a);
                match ind.kind {
                    IndicatorKind::Ema => {
                        series.push((compute_ema(series_bars, ind.period), col, ind.line_width));
                    }
                    IndicatorKind::Sma => {
                        series.push((compute_sma(series_bars, ind.period), col, ind.line_width));
                    }
                    IndicatorKind::BollingerBands => {
                        let (mid, upper, lower) =
                            compute_bollinger_bands(series_bars, ind.period.max(2), ind.deviations);
                        let mid_col = Color32::from_rgba_unmultiplied(r, g, b, (a / 2).max(90));
                        series.push((mid, mid_col, ind.line_width));
                        series.push((upper, col, ind.line_width));
                        series.push((lower, col, ind.line_width));
                    }
                    IndicatorKind::Rsi => {
                        oscillators.push(super::OscillatorSeries {
                            kind: IndicatorKind::Rsi,
                            title: format!("RSI({})", ind.period),
                            color: col,
                            line_width: ind.line_width,
                            primary: compute_rsi(series_bars, ind.period),
                            secondary: Vec::new(),
                            hist: Vec::new(),
                        });
                    }
                    IndicatorKind::Macd => {
                        let (m, sg, h) = compute_macd(
                            series_bars,
                            ind.period,
                            ind.slow_period,
                            ind.signal_period,
                        );
                        oscillators.push(super::OscillatorSeries {
                            kind: IndicatorKind::Macd,
                            title: format!(
                                "MACD({},{},{})",
                                ind.period, ind.slow_period, ind.signal_period
                            ),
                            color: col,
                            line_width: ind.line_width,
                            primary: m,
                            secondary: sg,
                            hist: h,
                        });
                    }
                }
            }
            state.indicator_cache = Some(super::IndicatorCache {
                key: ind_key,
                last_close_bits,
                series,
                oscillators,
            });
        }
    }
    if let Some(cache) = state.indicator_cache.as_ref() {
        for (vals, _, _) in &cache.series {
            for v in vals[start_idx..end_idx].iter().flatten() {
                auto_min_p = auto_min_p.min(*v);
                auto_max_p = auto_max_p.max(*v);
            }
        }
    }

    let raw_span = (auto_max_p - auto_min_p).max(10.0_f64.powi(-(params.digits as i32)) * 10.0);
    auto_min_p -= raw_span * 0.12;
    auto_max_p += raw_span * 0.08;

    let scale_price_axis = |state: &mut ChartState, scale: f64| {
        if state.auto_price_scale {
            state.auto_price_scale = false;
            state.manual_min_price = auto_min_p;
            state.manual_max_price = auto_max_p;
        }
        let mid = (state.manual_min_price + state.manual_max_price) * 0.5;
        let half = ((state.manual_max_price - state.manual_min_price) * 0.5).max(1e-9);
        let min_half = 10.0_f64.powi(-(params.digits as i32)) * 4.0;
        let new_half = (half * scale).max(min_half);
        state.manual_min_price = mid - new_half;
        state.manual_max_price = mid + new_half;
    };

    // Apply right price-axis vertical drag scaling, scroll-wheel scaling, and unlocked vertical panning
    if response.dragged_by(egui::PointerButton::Primary) && !state.radial_wheel_active {
        let dy = response.drag_delta().y;
        if state.drag_mode == DragMode::PriceAxis && dy.abs() > 0.01 {
            let scale = (1.0 + dy as f64 * 0.008).clamp(0.5, 2.0);
            scale_price_axis(state, scale);
        } else if state.drag_mode == DragMode::Plot && !state.auto_price_scale && dy.abs() > 0.01 {
            let cur_span = state.manual_max_price - state.manual_min_price;
            let shift = (dy as f64 / plot_rect.height().max(1.0) as f64) * cur_span;
            state.manual_min_price += shift;
            state.manual_max_price += shift;
        }
    } else if hover_pos.is_some_and(|p| price_axis_rect.contains(p)) {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            let scale = (1.0 - scroll_y as f64 * 0.0025).clamp(0.75, 1.35);
            scale_price_axis(state, scale);
        }
    }

    if !state.auto_price_scale
        && (!state.manual_min_price.is_finite()
            || !state.manual_max_price.is_finite()
            || state.manual_max_price <= state.manual_min_price)
    {
        if auto_max_p > auto_min_p && auto_min_p.is_finite() && auto_max_p.is_finite() {
            state.manual_min_price = auto_min_p;
            state.manual_max_price = auto_max_p;
        } else {
            state.auto_price_scale = true;
            state.manual_min_price = auto_min_p;
            state.manual_max_price = auto_max_p;
        }
    }

    let (min_p, max_p) = if state.auto_price_scale {
        (auto_min_p, auto_max_p)
    } else {
        (state.manual_min_price, state.manual_max_price)
    };
    state.last_min_price = min_p;
    state.last_max_price = max_p;
    state.last_right_idx_f = right_idx_f;
    let span = (max_p - min_p).max(1e-9);

    let price_to_y = |p: f64| -> f32 {
        let ratio = ((p - min_p) / span) as f32;
        plot_rect.max.y - ratio * plot_rect.height()
    };
    let y_to_price = |y: f32| -> f64 {
        let ratio = ((plot_rect.max.y - y) / plot_rect.height().max(1.0)) as f64;
        min_p + ratio * span
    };

    let cur_xf = ChartTransform {
        plot_rect,
        bars: series_bars,
        timeframe: params.timeframe,
        right_idx_f,
        bar_spacing: render_spacing,
        min_p,
        max_p,
    };

    // Update live TradeLine drag, AlarmLine drag, Drawing drag, Pending preview, and Measure preview
    if state.drag_mode == DragMode::TradeLine && response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos().or(hover_pos) {
            if let Some(td) = state.trade_drag.as_mut() {
                let clamped_y = pointer.y.clamp(plot_rect.min.y, plot_rect.max.y);
                let raw_price = y_to_price(clamped_y);
                let snapped = snap_trade_drag_to_box(pointer, td, raw_price, &state.trade_pill_hits)
                    .unwrap_or(raw_price);
                td.preview_price = round_price(snapped, params.digits);
            }
        }
    } else if state.drag_mode == DragMode::AlarmLine && response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos().or(hover_pos) {
            if let Some(ad) = state.alarm_drag.as_mut() {
                let clamped_y = pointer.y.clamp(plot_rect.min.y, plot_rect.max.y);
                ad.preview_price = round_price(y_to_price(clamped_y), params.digits);
            }
        }
    } else if let Some(pointer) = response.interact_pointer_pos().or(hover_pos) {
        let clamped = Pos2::new(
            pointer.x.clamp(plot_rect.min.x, plot_rect.max.x),
            pointer.y.clamp(plot_rect.min.y, plot_rect.max.y),
        );
        let pt = cur_xf.pos_to_chart_point_snapped(clamped, params.digits, magnet_mode);

        if state.drag_mode == DragMode::SelectionBox && response.dragged() {
            if let Some((start_pos, _)) = state.drawings.selection_box {
                state.drawings.selection_box = Some((start_pos, clamped));
            }
        }
        if state.drag_mode == DragMode::Drawing && response.dragged() {
            if let Some(drag) = state.drawings.active_drag.as_ref() {
                let drag_pt = if shift_held {
                    use crate::drawings::DrawingHandle::{Point1, Point2, Point3};
                    let anchors = match &drag.original {
                        DrawingGeometry::Channel { p1, p2, .. } => vec![*p1, *p2],
                        other => other.anchors(),
                    };
                    // Snap against the neighbouring anchor of the dragged one.
                    let opp_anchor = match drag.handle {
                        // Box corners snap against the opposite corner; edge dots don't angle-snap.
                        crate::drawings::DrawingHandle::Box(t @ 1.., p @ 1..) => {
                            match anchors.as_slice() {
                                [a, b] => Some(crate::drawings::ChartPoint {
                                    time: if t == 1 { b.time } else { a.time },
                                    price: if p == 1 { b.price } else { a.price },
                                }),
                                _ => None,
                            }
                        }
                        Point1 => anchors.get(1).copied(),
                        Point2 => anchors.first().copied(),
                        Point3 => anchors.get(1).copied(),
                        _ => None,
                    };
                    opp_anchor
                        .map(|a| cur_xf.snap_angle_point(a, clamped, params.digits))
                        .unwrap_or(pt)
                } else {
                    pt
                };
                // Side dots change only time, so magnet must not depend on pointer height.
                let drag_pt = match drag.handle {
                    crate::drawings::DrawingHandle::Box(_, 0) if magnet_mode => {
                        crate::drawings::ChartPoint {
                            time: cur_xf.x_to_candle_time(clamped.x),
                            ..drag_pt
                        }
                    }
                    _ => drag_pt,
                };
                if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
                    if !state.drawings.active_multi_drag.is_empty()
                        && drag.handle == crate::drawings::DrawingHandle::Body
                    {
                        for (did, orig) in &state.drawings.active_multi_drag {
                            if let Some(item) = list.iter_mut().find(|d| d.id == *did) {
                                apply_drawing_drag(
                                    &mut item.geometry,
                                    orig,
                                    crate::drawings::DrawingHandle::Body,
                                    drag.start_pointer,
                                    drag_pt,
                                );
                            }
                        }
                    } else if let Some(item) = list.iter_mut().find(|d| d.id == drag.id) {
                        apply_drawing_drag(
                            &mut item.geometry,
                            &drag.original,
                            drag.handle,
                            drag.start_pointer,
                            drag_pt,
                        );
                    }
                }
            }
        }

        match state.drawings.pending.as_mut() {
            Some(PendingDrawing::TwoPoint { p1, p2, .. }) => {
                *p2 = if shift_held {
                    cur_xf.snap_angle_point(*p1, clamped, params.digits)
                } else {
                    pt
                };
            }
            Some(PendingDrawing::ThreePoint {
                tool,
                p1,
                p2,
                p3,
                stage,
                ..
            }) => {
                if *stage == 1 {
                    *p2 = if shift_held {
                        cur_xf.snap_angle_point(*p1, clamped, params.digits)
                    } else {
                        pt
                    };
                    *p3 = *p2;
                } else {
                    *p3 = if shift_held && *tool != DrawingTool::Channel {
                        cur_xf.snap_angle_point(*p2, clamped, params.digits)
                    } else {
                        pt
                    };
                }
            }
            Some(PendingDrawing::Brush { points, .. }) if response.dragged() => {
                let add = points
                    .last()
                    .map(|last| cur_xf.chart_point_to_pos(*last).distance(clamped) >= 3.0)
                    .unwrap_or(true);
                if add {
                    points.push(pt);
                }
            }
            _ => {}
        }

        if let Some(m) = state.drawings.measure.as_mut().filter(|m| m.active) {
            m.p2 = if shift_held {
                cur_xf.snap_angle_point(m.p1, clamped, params.digits)
            } else {
                pt
            };
        }
    }

    let plot_painter = painter.with_clip_rect(plot_rect);

    draw::draw_price_grid(&plot_painter, &painter, plot_rect, min_p, max_p, params.digits, params.show_grid, &pal);
    draw::draw_time_grid(
        &plot_painter,
        &painter,
        plot_rect,
        time_axis_rect.center().y,
        right_idx_f,
        render_spacing,
        left_idx_f,
        series_bars,
        params.timeframe,
        params.server_offset,
        params.show_grid,
        &pal,
        params.lang,
    );

    let up_color = pal.up_candle;
    let down_color = pal.down_candle;
    // Candlesticks get fixed 1px/3px/5px body-width tiers while zoomed out (still with
    // a real wick -- only below 4px of bar spacing does body vs. wick stop being
    // visually distinguishable at all, see micro_line_width_for_spacing below).
    // Bars/Line keep the plain continuously-scaled width; they don't have this
    // merged/gapped artifact.
    let body_w = if matches!(params.chart_style, ChartStyle::Candlesticks | ChartStyle::Renko) {
        draw::candle_body_width_for_spacing(render_spacing)
    } else {
        (render_spacing * 0.72).clamp(1.5, 24.0)
    };

    let micro_line_w = if matches!(params.chart_style, ChartStyle::Candlesticks | ChartStyle::Renko) {
        draw::micro_line_width_for_spacing(render_spacing)
    } else {
        None
    };

    if params.show_volume {
        draw::draw_volume_histogram(
            &plot_painter,
            plot_rect,
            series_bars,
            start_idx,
            end_idx,
            max_vol,
            micro_line_w.unwrap_or(body_w),
            bar_x,
            up_color,
            down_color,
        );
    }
    let candle_shapes = if let Some(line_w) = micro_line_w {
        draw::draw_price_series_micro(
            &plot_painter,
            series_bars,
            start_idx,
            end_idx,
            bar_x,
            price_to_y,
            &pal,
            line_w,
        )
    } else {
        draw::draw_price_series(
            &plot_painter,
            series_bars,
            start_idx,
            end_idx,
            bar_x,
            price_to_y,
            params.chart_style,
            &pal,
            body_w,
        )
    };

    draw::draw_ema_overlays(
        &plot_painter,
        state
            .indicator_cache
            .as_ref()
            .map_or(&[], |c| c.series.as_slice()),
        start_idx,
        end_idx,
        bar_x,
        price_to_y,
    );
    if osc_total_h > 4.0 {
        painter.line_segment(
            [
                Pos2::new(full_rect.min.x, time_top_y),
                Pos2::new(full_rect.max.x, time_top_y),
            ],
            Stroke::new(1.0, pal.chart_border),
        );
        if let Some(cache) = state.indicator_cache.as_ref() {
            draw::draw_oscillator_panes(
                &painter,
                osc_area_rect,
                &cache.oscillators,
                start_idx,
                end_idx,
                bar_x,
                body_w,
                &pal,
            );
        }
    }

    // Keep any Market-mode (or Auto-on-last-candle) TradeSetup's entry locked to the live market price.
    let last_bar_time = params.bars.last().map(|b| b.time);
    let tf_secs = params.timeframe.seconds();
    if let Some(list) = state.drawings.drawings_by_symbol.get_mut(params.symbol) {
        for d in list.iter_mut() {
            if let DrawingGeometry::TradeSetup {
                is_long,
                entry_time,
                entry_price,
                order_type,
                ..
            } = &mut d.geometry
            {
                let is_market = *order_type == crate::drawings::SetupOrderType::Market
                    || (*order_type == crate::drawings::SetupOrderType::Auto
                        && crate::drawings::is_on_last_candle(*entry_time, last_bar_time, tf_secs));
                if !is_market {
                    continue;
                }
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

    // User drawings (Trend lines, Rays, H/V lines, Channels, Fibs, Rectangles, Brush, Measure)
    render_all_drawings(
        &plot_painter,
        &painter,
        full_rect,
        &state.drawings,
        params.symbol,
        params.digits,
        &cur_xf,
        params.theme,
        Some(crate::drawings::TradeSetupDisplaySpec {
            account_equity: params.account_equity,
            tick_value: params.setup_tick_value,
            tick_size: params.setup_tick_size,
            volume_min: params.setup_volume_min,
            volume_max: params.setup_volume_max,
            volume_step: params.setup_volume_step,
            hide_sensitive: params.hide_sensitive_info,
            server_offset: params.server_offset,
        }),
    );

    if let Some((a, b)) = state.drawings.selection_box {
        let sel_rect = Rect::from_two_pos(a, b);
        plot_painter.rect_filled(
            sel_rect,
            2.0,
            pal.accent.gamma_multiply(0.14),
        );
        plot_painter.rect_stroke(
            sel_rect,
            2.0,
            Stroke::new(1.0, pal.accent),
            egui::StrokeKind::Inside,
        );
    }

    if magnet_mode
        && (state.drawings.active_tool != DrawingTool::Cursor || state.drag_mode == DragMode::Drawing)
    {
        if let Some(pos) = hover_pos.or_else(|| response.interact_pointer_pos()) {
            if plot_rect.contains(pos) {
                let snap_pt = cur_xf.pos_to_chart_point_snapped(pos, params.digits, true);
                let snap_pos = cur_xf.chart_point_to_pos(snap_pt);
                if snap_pos.distance(pos) <= 42.0 {
                    plot_painter.circle_filled(snap_pos, 4.0, pal.accent);
                    plot_painter.circle_stroke(snap_pos, 6.0, Stroke::new(1.2, pal.chart_bg));
                }
            }
        }
    }

    // Price lines for positions, SL/TP, and pending orders
    let vis_drawings = state.drawings.visible_drawings_for_tf(params.symbol, params.timeframe);
    let label_side = if candles_reach_right(plot_rect, &candle_shapes)
        || crate::drawings::trade_setup_overlaps_right(plot_rect, &vis_drawings, &cur_xf)
    {
        LabelSide::Left
    } else {
        LabelSide::Right
    };
    let side_t = ui.ctx().animate_bool_with_time(
        ui.scope_id().with("trade_pill_side_t"),
        label_side == LabelSide::Left,
        0.16,
    );
    let placed_right_rects = std::cell::RefCell::new(Vec::<Rect>::new());
    let placed_left_rects = std::cell::RefCell::new(Vec::<Rect>::new());
    let draw_tagged_line_segments_glow = |price: f64,
                                          border_color: Color32,
                                          line_style: LineStyle,
                                          thickness: f32,
                                          glow: bool,
                                          offscreen_tag: Option<&str>,
                                          segments: &[(String, Color32)]|
     -> Option<Rect> {
        if price <= 0.0 {
            return None;
        }
        if price < min_p || price > max_p {
            if glow {
                if let Some(tag) = offscreen_tag {
                    let above = price > max_p;
                    let arrow = if above { "▲" } else { "▼" };
                    let label = format!("{arrow} {tag} {}", fmt_price(price, params.digits));
                    let galley = plot_painter.layout_no_wrap(
                        label,
                        FontId::monospace(11.5),
                        contrast_text(border_color),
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
                    plot_painter.rect_filled(pill, CornerRadius::same(4), border_color);
                    plot_painter.galley(
                        pill.min + egui::Vec2::new(5.0, 2.0),
                        galley,
                        contrast_text(border_color),
                    );
                }
            }
            return None;
        }
        let y = price_to_y(price);
        if glow {
            plot_painter.line_segment(
                [Pos2::new(plot_rect.min.x, y), Pos2::new(plot_rect.max.x, y)],
                Stroke::new(thickness + 4.0, border_color.gamma_multiply(0.30)),
            );
        }
        let stroke = Stroke::new(thickness, border_color);
        draw_styled_hline(
            &plot_painter,
            plot_rect.min.x,
            plot_rect.max.x,
            y,
            stroke,
            if glow { LineStyle::Solid } else { line_style },
        );
        let badge_rect = Rect::from_min_max(
            Pos2::new(plot_rect.max.x + 1.0, y - 10.0),
            Pos2::new(full_rect.max.x, y + 10.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(3), border_color);
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            fmt_price(price, params.digits),
            FontId::monospace(12.0),
            contrast_text(border_color),
        );
        let pill_rect = draw_side_pill_segments(
            &plot_painter,
            plot_rect,
            y,
            segments,
            border_color,
            13.0,
            pal.chart_bg,
            side_t,
            &candle_shapes,
            &mut placed_right_rects.borrow_mut(),
            &mut placed_left_rects.borrow_mut(),
        );
        Some(pill_rect)
    };
    let draw_tagged_line = |price: f64, color: Color32, line_style: LineStyle, thickness: f32, label: String| -> Option<Rect> {
        draw_tagged_line_segments_glow(price, color, line_style, thickness, false, None, &[(label, color)])
    };

    let mut next_pill_hits: Vec<(Rect, TradeDragState)> = Vec::new();
    if params.show_trade_lines {
        draw::draw_trade_history_markers(
            &plot_painter,
            plot_rect,
            params.symbol,
            params.history_deals,
            params.positions,
            &cur_xf,
            price_to_y,
            &pal,
        );

        let sl_color = pal.sl_line;
        let tp_color = pal.tp_line;
        let drag_eps = 10.0_f64.powi(-(params.digits as i32)) * 0.5;

        let draw_stops_and_preview =
            |ticket: u64,
             is_order: bool,
             sl: f64,
             tp: f64,
             spec: TradeLineSpec,
             active_drag: Option<TradeDragState>,
             hovered: Option<TradeDragState>,
             hits: &mut Vec<(Rect, TradeDragState)>| {
                let sl_label = |price: f64, preview: bool| {
                    format_stop_line_label(
                        "SL",
                        price,
                        preview,
                        params.digits,
                        spec,
                        params.hide_sensitive_info,
                    )
                };
                let tp_label = |price: f64, preview: bool| {
                    format_stop_line_label(
                        "TP",
                        price,
                        preview,
                        params.digits,
                        spec,
                        params.hide_sensitive_info,
                    )
                };
                match active_drag {
                    Some(td) if td.kind == TradeDragKind::Sl => {
                        draw_tagged_line(
                            td.preview_price,
                            sl_color,
                            pal.sl_line_style,
                            1.8,
                            sl_label(td.preview_price, true),
                        );
                        if tp > 0.0 {
                            let tp_spec = TradeLineSpec {
                                sl_price: td.preview_price,
                                ..spec
                            };
                            draw_tagged_line(
                                tp,
                                tp_color,
                                pal.tp_line_style,
                                1.0,
                                format_stop_line_label(
                                    "TP",
                                    tp,
                                    false,
                                    params.digits,
                                    tp_spec,
                                    params.hide_sensitive_info,
                                ),
                            );
                        }
                    }
                    Some(td) if td.kind == TradeDragKind::Tp => {
                        if sl > 0.0 {
                            draw_tagged_line(sl, sl_color, pal.sl_line_style, 1.0, sl_label(sl, false));
                        }
                        draw_tagged_line(
                            td.preview_price,
                            tp_color,
                            pal.tp_line_style,
                            1.8,
                            tp_label(td.preview_price, true),
                        );
                    }
                    Some(td) if td.kind == TradeDragKind::FromEntry => {
                        if sl > 0.0 {
                            draw_tagged_line(sl, sl_color, pal.sl_line_style, 1.0, sl_label(sl, false));
                        }
                        if tp > 0.0 {
                            let tp_spec = TradeLineSpec {
                                sl_price: td.preview_price,
                                ..spec
                            };
                            draw_tagged_line(
                                tp,
                                tp_color,
                                pal.tp_line_style,
                                1.0,
                                format_stop_line_label(
                                    "TP",
                                    tp,
                                    false,
                                    params.digits,
                                    tp_spec,
                                    params.hide_sensitive_info,
                                ),
                            );
                        }
                        if (td.preview_price - td.open_price).abs() >= drag_eps {
                            let is_tp = if td.is_buy {
                                td.preview_price > td.open_price
                            } else {
                                td.preview_price < td.open_price
                            };
                            let (preview_color, preview_style, kind_tag) = if is_tp {
                                (tp_color, pal.tp_line_style, crate::i18n::chart_set_stop_tag(params.lang, true))
                            } else {
                                (sl_color, pal.sl_line_style, crate::i18n::chart_set_stop_tag(params.lang, false))
                            };
                            let pnl = estimate_price_pnl(
                                spec.open_price,
                                td.preview_price,
                                spec.is_buy,
                                spec.volume,
                                spec.tick_value,
                                spec.tick_size,
                                spec.live_price,
                                spec.live_profit,
                            );
                            let pnl_badge = format_pnl_badge(pnl, params.hide_sensitive_info);
                            let r_prefix = compute_r_multiple_with_ref(
                                spec.open_price,
                                spec.sl_price,
                                spec.ref_risk_dist,
                                spec.is_buy,
                                td.preview_price,
                            )
                            .map(|r| format!("{r:+.2}R "))
                            .unwrap_or_default();
                            draw_tagged_line(
                                td.preview_price,
                                preview_color,
                                preview_style,
                                1.8,
                                format!(
                                    "{r_prefix}{kind_tag} ({}){}",
                                    fmt_price(td.preview_price, params.digits),
                                    pnl_badge
                                ),
                            );
                        }
                    }
                    _ => {
                        let trade_hovered = hovered.is_some();
                        if sl > 0.0 {
                            let sl_thick = if trade_hovered { 2.0 } else { 1.0 };
                            if let Some(r) = draw_tagged_line_segments_glow(
                                sl,
                                sl_color,
                                pal.sl_line_style,
                                sl_thick,
                                trade_hovered,
                                Some("SL"),
                                &[(sl_label(sl, false), sl_color)],
                            ) {
                                hits.push((
                                    r,
                                    TradeDragState {
                                        ticket,
                                        is_order,
                                        is_buy: spec.is_buy,
                                        open_price: spec.open_price,
                                        orig_sl: sl,
                                        orig_tp: tp,
                                        kind: TradeDragKind::Sl,
                                        preview_price: sl,
                                    },
                                ));
                            }
                        }
                        if tp > 0.0 {
                            let tp_thick = if trade_hovered { 2.0 } else { 1.0 };
                            if let Some(r) = draw_tagged_line_segments_glow(
                                tp,
                                tp_color,
                                pal.tp_line_style,
                                tp_thick,
                                trade_hovered,
                                Some("TP"),
                                &[(tp_label(tp, false), tp_color)],
                            ) {
                                hits.push((
                                    r,
                                    TradeDragState {
                                        ticket,
                                        is_order,
                                        is_buy: spec.is_buy,
                                        open_price: spec.open_price,
                                        orig_sl: sl,
                                        orig_tp: tp,
                                        kind: TradeDragKind::Tp,
                                        preview_price: tp,
                                    },
                                ));
                            }
                        }
                    }
                }
            };

        let mut active_tickets = std::collections::HashSet::new();
        for pos in params.positions {
            if pos.symbol != params.symbol {
                continue;
            }
            active_tickets.insert(pos.ticket);
            if pos.sl > 0.0 {
                let d = (pos.open_price - pos.sl).abs();
                if d > 1e-12 {
                    state.initial_risk_by_ticket.entry(pos.ticket).or_insert(d);
                }
            }
            let ref_risk_dist = params
                .initial_risk_by_ticket
                .get(&pos.ticket)
                .copied()
                .or_else(|| state.initial_risk_by_ticket.get(&pos.ticket).copied());
            let active_drag = state.trade_drag.filter(|td| !td.is_order && td.ticket == pos.ticket);
            let hovered = hovered_trade_line.filter(|td| !td.is_order && td.ticket == pos.ticket);

            let c = if pos.side == "BUY" { pal.entry_buy_line } else { pal.entry_sell_line };
            let trade_hovered = hovered.is_some();
            let entry_thick = if trade_hovered { 2.0 } else { 1.0 };
            let pos_segments = format_position_line_segments(
                pos,
                ref_risk_dist,
                params.hide_sensitive_info,
                c,
                pal.ok_fg,
                pal.err_fg,
            );
            if let Some(r) = draw_tagged_line_segments_glow(
                pos.open_price,
                c,
                pal.entry_line_style,
                entry_thick,
                trade_hovered,
                None,
                &pos_segments,
            ) {
                next_pill_hits.push((
                    r,
                    TradeDragState {
                        ticket: pos.ticket,
                        is_order: false,
                        is_buy: pos.side.eq_ignore_ascii_case("BUY"),
                        open_price: pos.open_price,
                        orig_sl: pos.sl,
                        orig_tp: pos.tp,
                        kind: TradeDragKind::FromEntry,
                        preview_price: pos.open_price,
                    },
                ));
            }
            let spec = TradeLineSpec {
                open_price: pos.open_price,
                sl_price: pos.sl,
                ref_risk_dist,
                is_buy: pos.side.eq_ignore_ascii_case("BUY"),
                volume: pos.volume,
                tick_value: pos.tick_value,
                tick_size: pos.tick_size,
                live_price: Some(pos.current_price),
                live_profit: Some(pos.profit),
            };
            draw_stops_and_preview(pos.ticket, false, pos.sl, pos.tp, spec, active_drag, hovered, &mut next_pill_hits);
        }
        for ord in params.orders {
            if ord.symbol != params.symbol {
                continue;
            }
            active_tickets.insert(ord.ticket);
            if ord.sl > 0.0 {
                let d = (ord.price - ord.sl).abs();
                if d > 1e-12 {
                    state.initial_risk_by_ticket.entry(ord.ticket).or_insert(d);
                }
            }
            let ref_risk_dist = params
                .initial_risk_by_ticket
                .get(&ord.ticket)
                .copied()
                .or_else(|| state.initial_risk_by_ticket.get(&ord.ticket).copied());
            let active_drag = state.trade_drag.filter(|td| td.is_order && td.ticket == ord.ticket);
            let hovered = hovered_trade_line.filter(|td| td.is_order && td.ticket == ord.ticket);
            let trade_hovered = hovered.is_some();
            let entry_thick = if trade_hovered { 2.0 } else { 1.0 };
            let ord_lbl = format_order_line_label(ord, params.hide_sensitive_info);
            if let Some(r) = draw_tagged_line_segments_glow(
                ord.price,
                pal.pending_order,
                pal.pending_line_style,
                entry_thick,
                trade_hovered,
                None,
                &[(ord_lbl, pal.pending_order)],
            ) {
                next_pill_hits.push((
                    r,
                    TradeDragState {
                        ticket: ord.ticket,
                        is_order: true,
                        is_buy: ord.order_type.to_uppercase().contains("BUY"),
                        open_price: ord.price,
                        orig_sl: ord.sl,
                        orig_tp: ord.tp,
                        kind: TradeDragKind::FromEntry,
                        preview_price: ord.price,
                    },
                ));
            }
            let spec = TradeLineSpec {
                open_price: ord.price,
                sl_price: ord.sl,
                ref_risk_dist,
                is_buy: ord.order_type.to_uppercase().contains("BUY"),
                volume: ord.volume,
                tick_value: ord.tick_value,
                tick_size: ord.tick_size,
                live_price: None,
                live_profit: None,
            };
            draw_stops_and_preview(ord.ticket, true, ord.sl, ord.tp, spec, active_drag, hovered, &mut next_pill_hits);
        }
        state.initial_risk_by_ticket.retain(|t, _| active_tickets.contains(t));
    }
    state.trade_pill_hits = next_pill_hits;

    draw::draw_alarm_lines(
        &plot_painter,
        &painter,
        plot_rect,
        full_rect,
        params.alerts,
        params.symbol,
        state.alarm_drag,
        hovered_alarm_line,
        params.hovered_alarm_id,
        min_p,
        max_p,
        params.digits,
        price_to_y,
        &pal,
        params.alarm_display,
    );

    if params.show_bid_ask_lines {
        draw::draw_live_bid_ask_lines(
            &plot_painter,
            &painter,
            plot_rect,
            full_rect,
            params.latest_tick,
            min_p,
            max_p,
            params.digits,
            params.timeframe,
            series_bars,
            params.server_now_sec,
            price_to_y,
            &pal,
            params.lang,
        );
    }

    if let Some(news) = params.news {
        super::news::draw_news(&painter, plot_rect, time_axis_rect, &cur_xf, params.symbol, news, hover_pos, &pal);
    }

    // Crosshair + synced crosshair + hovered candle lookup + '+' alarm button left of price
    let active_draw_pos = hover_pos.or_else(|| {
        (state.drag_mode == DragMode::Drawing)
            .then(|| response.interact_pointer_pos())
            .flatten()
    });
    let mut own_plot_hover = false;
    if state.drag_mode != DragMode::TradeLine && state.drag_mode != DragMode::AlarmLine {
        if let Some(pos) = active_draw_pos {
            let in_plot = plot_rect.shrink(HOVER_DEAD_ZONE_PX).contains(pos);
            let in_price_axis = state.drag_mode == DragMode::None && price_axis_rect.contains(pos);
            if in_plot || in_price_axis {
                let ch_stroke = Stroke::new(1.0, pal.crosshair_stroke);
                if in_plot {
                    own_plot_hover = true;
                    let rel_idx = ((pos.x - plot_rect.max.x) / render_spacing + right_idx_f + 0.5).round() as isize;
                    let cross_x = pos.x.clamp(plot_rect.min.x, plot_rect.max.x);
                    draw_dotted_segment(
                        &plot_painter,
                        Pos2::new(cross_x, plot_rect.min.y),
                        Pos2::new(cross_x, plot_rect.max.y),
                        ch_stroke,
                    );
                    if let Some(ts) = bar_time_signed(series_bars, params.timeframe, rel_idx) {
                        draw_crosshair_time_badge(
                            &painter,
                            plot_rect,
                            time_axis_rect,
                            cross_x,
                            fmt_time_local(ts, params.timeframe, params.lang, params.server_offset),
                            pal.crosshair_badge_bg,
                            pal.crosshair_badge_fg,
                        );
                        let p_hover_exact = round_price(y_to_price(pos.y), params.digits);
                        out.hovered_crosshair = Some(SharedCrosshair {
                            source_pane_id: params.pane_id,
                            symbol: params.symbol.to_string(),
                            time: ts,
                            price: p_hover_exact,
                        });
                    }
                }

                let plus_rect = plus_button_rect(plot_rect, pos.y);
                let hline_end_x = (plus_rect.min.x - 2.0).max(plot_rect.min.x);
                draw_dotted_segment(
                    &plot_painter,
                    Pos2::new(plot_rect.min.x, pos.y),
                    Pos2::new(hline_end_x, pos.y),
                    ch_stroke,
                );

                let p_hover = y_to_price(pos.y);
                let p_badge = Rect::from_min_max(
                    Pos2::new(plot_rect.max.x + 1.0, pos.y - 10.0),
                    Pos2::new(full_rect.max.x, pos.y + 10.0),
                );
                painter.rect_filled(p_badge, CornerRadius::same(3), pal.crosshair_badge_bg);
                painter.text(
                    p_badge.center(),
                    Align2::CENTER_CENTER,
                    fmt_price(p_hover, params.digits),
                    FontId::monospace(12.0),
                    pal.crosshair_badge_fg,
                );

                let plus_hovered = hovered_plus_rect.is_some();
                let plus_bg = if plus_hovered {
                    pal.warn_fg
                } else {
                    pal.crosshair_badge_bg
                };
                let plus_fg = if plus_hovered {
                    contrast_text(plus_bg)
                } else {
                    pal.crosshair_badge_fg
                };
                painter.rect_filled(plus_rect, CornerRadius::same(3), plus_bg);
                let pc = plus_rect.center();
                painter.line_segment(
                    [Pos2::new(pc.x - 4.0, pc.y), Pos2::new(pc.x + 4.0, pc.y)],
                    Stroke::new(1.5, plus_fg),
                );
                painter.line_segment(
                    [Pos2::new(pc.x, pc.y - 4.0), Pos2::new(pc.x, pc.y + 4.0)],
                    Stroke::new(1.5, plus_fg),
                );
                if plus_hovered {
                    let hint_rect = Rect::from_min_max(
                        Pos2::new((plus_rect.min.x - 66.0).max(plot_rect.min.x + 2.0), plus_rect.min.y),
                        Pos2::new(plus_rect.min.x - 3.0, plus_rect.max.y),
                    );
                    painter.rect_filled(hint_rect, CornerRadius::same(3), pal.crosshair_badge_bg);
                    painter.text(
                        hint_rect.center(),
                        Align2::CENTER_CENTER,
                        crate::i18n::chart_add_alarm_hint(params.lang),
                        FontId::proportional(9.5),
                        pal.crosshair_badge_fg,
                    );
                }
            }
        }
    }

    if state.magnifier_enabled {
        if let Some(lower_tf) = params.magnifier_timeframe {
            if let Some(pos) = hover_pos.or_else(|| response.interact_pointer_pos()) {
                if plot_rect.shrink(HOVER_DEAD_ZONE_PX).contains(pos) {
                    let rel_idx = ((pos.x - plot_rect.max.x) / render_spacing + right_idx_f + 0.5).round() as isize;
                    let ts = bar_time_signed(series_bars, params.timeframe, rel_idx)
                        .unwrap_or_else(|| cur_xf.x_to_time(pos.x));
                    let mbars = params.magnifier_bars;
                    if !mbars.is_empty() && ts < mbars[0].time && !params.magnifier_loading {
                        out.magnifier_need_older_ts = Some(ts);
                    }
                    let p_hover_exact = round_price(y_to_price(pos.y), params.digits);
                    draw::draw_magnifier(
                        &painter,
                        &draw::MagnifierLayer {
                            anchor: pos,
                            full_rect,
                            diameter: params.magnifier_diameter,
                            ltf_bars: mbars,
                            parent_ts: ts,
                            parent_tf: params.timeframe,
                            lower_tf,
                            loading: params.magnifier_loading,
                            digits: params.digits,
                            render_spacing,
                            main_xf: &cur_xf,
                            hover_price: p_hover_exact,
                            up_color,
                            down_color,
                            pal: &pal,
                            lang: params.lang,
                            theme: params.theme,
                            symbol: params.symbol,
                            drawings: &state.drawings,
                            show_trade_lines: params.show_trade_lines,
                            show_bid_ask_lines: params.show_bid_ask_lines,
                            positions: params.positions,
                            orders: params.orders,
                            history_deals: params.history_deals,
                            alerts: params.alerts,
                            alarm_display: params.alarm_display,
                            latest_tick: params.latest_tick,
                            trade_drag: state.trade_drag,
                            alarm_drag: state.alarm_drag,
                        },
                    );
                }
            }
        }
    }

    if !own_plot_hover {
        if let Some(synced) = params.synced_crosshair {
            if synced.source_pane_id != params.pane_id {
                let ch_stroke = Stroke::new(1.0, pal.crosshair_stroke);
                let sync_x = cur_xf.time_to_x(synced.time);
                if sync_x >= plot_rect.min.x && sync_x <= plot_rect.max.x {
                    draw_dotted_segment(
                        &plot_painter,
                        Pos2::new(sync_x, plot_rect.min.y),
                        Pos2::new(sync_x, plot_rect.max.y),
                        ch_stroke,
                    );
                    draw_crosshair_time_badge(
                        &painter,
                        plot_rect,
                        time_axis_rect,
                        sync_x,
                        fmt_time_local(synced.time, params.timeframe, params.lang, params.server_offset),
                        pal.crosshair_badge_bg,
                        pal.crosshair_badge_fg,
                    );
                }
                if should_show_synced_horizontal(synced, params.symbol) {
                    let sync_y = price_to_y(synced.price);
                    if sync_y >= plot_rect.min.y && sync_y <= plot_rect.max.y {
                        draw_dotted_segment(
                            &plot_painter,
                            Pos2::new(plot_rect.min.x, sync_y),
                            Pos2::new(plot_rect.max.x, sync_y),
                            ch_stroke,
                        );
                        let p_badge = Rect::from_min_max(
                            Pos2::new(plot_rect.max.x + 1.0, sync_y - 10.0),
                            Pos2::new(full_rect.max.x, sync_y + 10.0),
                        );
                        painter.rect_filled(p_badge, CornerRadius::same(3), pal.crosshair_badge_bg);
                        painter.text(
                            p_badge.center(),
                            Align2::CENTER_CENTER,
                            fmt_price(synced.price, params.digits),
                            FontId::monospace(12.0),
                            pal.crosshair_badge_fg,
                        );
                    }
                }
            }
        }
    }

    draw::draw_auto_pill(&painter, corner_rect, state.auto_price_scale, &pal, params.lang);

    out.quick_order = super::quick_order::show(
        ui,
        plot_rect,
        &mut state.quick_order,
        super::quick_order::QuickOrderView {
            symbol: params.symbol,
            bid: params.latest_tick.map(|t| t.bid),
            ask: params.latest_tick.map(|t| t.ask),
            digits: params.digits,
            spec: super::quick_order::LotSpec {
                min: params.setup_volume_min,
                max: params.setup_volume_max,
                step: params.setup_volume_step,
            },
            pal: &pal,
            lang: params.lang,
        },
    );

    let wheel_anim = ui.ctx().animate_bool_with_time(
        ui.scope_id().with("radial_wheel_open"),
        state.radial_wheel_active,
        0.10,
    );
    if state.radial_wheel_active {
        if let Some(origin) = state.radial_press_pos {
            let wheel_center = Pos2::new(
                origin.x.clamp(full_rect.min.x + 124.0, (full_rect.max.x - 124.0).max(full_rect.min.x + 124.0)),
                origin.y.clamp(full_rect.min.y + 124.0, (full_rect.max.y - 124.0).max(full_rect.min.y + 124.0)),
            );
            let area_rect = Rect::from_center_size(wheel_center, egui::Vec2::splat(260.0));
            let mut hovered_sector = None;
            egui::Area::new(egui::Id::unique(("radial_fav_wheel", params.pane_id)))
                .order(egui::Order::Foreground)
                .fixed_pos(area_rect.min)
                .interactable(false)
                .show(ui.ctx(), |area_ui| {
                    area_ui.set_min_size(area_rect.size());
                    hovered_sector = draw::draw_radial_favorites_wheel(
                        area_ui,
                        wheel_center,
                        ptr_latest,
                        params.favorite_tools,
                        state.drawings.active_tool,
                        wheel_anim,
                        &pal,
                        params.lang,
                    );
                });
            if sec_released {
                if let Some(idx) = hovered_sector {
                    if let Some(&tool) = params.favorite_tools.get(idx) {
                        state.drawings.select_tool(tool);
                        out.selected_favorite_tool = Some(tool);
                    }
                }
                state.radial_wheel_active = false;
                state.radial_press_pos = None;
                state.radial_press_at = None;
            }
        }
    } else if sec_released {
        state.radial_press_pos = None;
        state.radial_press_at = None;
    }

    if !suppress_context_menu {
        show_chart_context_menu(
            &response,
            state,
            &params,
            state.context_menu_alarm,
            state.context_menu_trade,
            state.context_menu_price,
            state.context_menu_setup,
            &mut out,
        );
    }
    super::context_menu::show_setup_quick_window(ui, state, &params, plot_rect, &mut out);
    super::context_menu::show_drawing_settings_modal(ui, state, &params, &mut out);
    out
}

fn draw_crosshair_time_badge(
    painter: &egui::Painter,
    plot_rect: Rect,
    time_axis_rect: Rect,
    x: f32,
    label: String,
    bg: Color32,
    fg: Color32,
) {
    let font = FontId::monospace(9.5);
    let galley = painter.layout_no_wrap(label, font, fg);
    let half_w = (galley.size().x * 0.5 + 6.0)
        .min((plot_rect.width() * 0.5).max(16.0))
        .max(46.0);
    let badge_cx = x.clamp(
        plot_rect.min.x + half_w,
        (plot_rect.max.x - half_w).max(plot_rect.min.x + half_w),
    );
    let time_badge = Rect::from_min_max(
        Pos2::new(badge_cx - half_w, time_axis_rect.min.y + 2.0),
        Pos2::new(badge_cx + half_w, time_axis_rect.max.y - 2.0),
    );
    painter.rect_filled(time_badge, CornerRadius::same(3), bg);
    let text_pos = Pos2::new(
        time_badge.center().x - galley.size().x * 0.5,
        time_badge.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, fg);
}

/// Swaps the placeholder text of a newly placed note or callout for the UI language's.
fn localize_note(mut geometry: DrawingGeometry, lang: crate::i18n::Language) -> DrawingGeometry {
    if let DrawingGeometry::TextNote { text, .. } | DrawingGeometry::Callout { text, .. } =
        &mut geometry
    {
        *text = crate::i18n::drawing_note_default(lang).to_string();
    }
    geometry
}

pub(super) fn snap_trade_drag_to_box(
    pointer: Pos2,
    td: &TradeDragState,
    raw_price: f64,
    hits: &[(Rect, TradeDragState)],
) -> Option<f64> {
    let target_kind = match td.kind {
        TradeDragKind::Sl => TradeDragKind::Sl,
        TradeDragKind::Tp => TradeDragKind::Tp,
        TradeDragKind::FromEntry => {
            let is_tp = if td.is_buy {
                raw_price > td.open_price
            } else {
                raw_price < td.open_price
            };
            if is_tp {
                TradeDragKind::Tp
            } else {
                TradeDragKind::Sl
            }
        }
    };
    hits.iter().rev().find_map(|(rect, other)| {
        if (other.ticket == td.ticket && other.is_order == td.is_order)
            || other.kind != target_kind
            || !rect.contains(pointer)
        {
            return None;
        }
        let p = match target_kind {
            TradeDragKind::Sl => other.orig_sl,
            TradeDragKind::Tp => other.orig_tp,
            TradeDragKind::FromEntry => return None,
        };
        (p > 0.0).then_some(p)
    })
}
