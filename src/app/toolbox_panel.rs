use eframe::egui::{self, Stroke};

use crate::multi_account::MultiCommand;
use crate::protocol::DriverCommand;
use crate::theme::ThemePalette;
use crate::toolbox::{
    render_toolbox, AlertCondition, PriceAlert, ToolboxAction, ToolboxData, ToolboxPanelAction,
    ToolboxTab,
};

use super::side_panels::save_alerts;
use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn handle_toolbox_action(&mut self, action: ToolboxAction) {
        if matches!(
            action,
            ToolboxAction::ClosePosition(_)
                | ToolboxAction::PartialClosePosition { .. }
                | ToolboxAction::ModifyPosition { .. }
                | ToolboxAction::ModifyOrder { .. }
                | ToolboxAction::CancelOrder(_)
        ) && !self.require_unrestricted()
        {
            return;
        }
        if !self.guardian_allows_modify(&action) {
            return;
        }
        self.apply_toolbox_action(action);
    }

    /// Refuses an SL/price change that adds risk beyond the remaining daily budget.
    // shortcut: checks the primary account only; linked copies are left to slot enforcement.
    pub(super) fn guardian_allows_modify(&mut self, action: &ToolboxAction) -> bool {
        let is_position = matches!(action, ToolboxAction::ModifyPosition { .. });
        // (index, symbol, side, old entry, old sl, new entry, new sl, volume, tick value, tick size)
        let (idx, symbol, side, old_entry, old_sl, entry, sl, volume, tv, ts) = match *action {
            ToolboxAction::ModifyPosition { ticket, sl, .. } => {
                let Some(i) = self.positions.iter().position(|p| p.ticket == ticket) else {
                    return true;
                };
                let p = &self.positions[i];
                let now = if p.current_price > 0.0 { p.current_price } else { p.open_price };
                (i, p.symbol.clone(), p.side.clone(), now, p.sl, now, sl, p.volume, p.tick_value, p.tick_size)
            }
            ToolboxAction::ModifyOrder { ticket, price, sl, .. } => {
                let Some(i) = self.orders.iter().position(|o| o.ticket == ticket) else {
                    return true;
                };
                let o = &self.orders[i];
                let new = if price > 0.0 { price } else { o.price };
                (i, o.symbol.clone(), o.order_type.clone(), o.price, o.sl, new, sl, o.volume, o.tick_value, o.tick_size)
            }
            _ => return true,
        };
        let side = if side.to_ascii_uppercase().contains("BUY") { "BUY" } else { "SELL" };
        // Never block a change that keeps or reduces existing risk, even while over budget.
        let dist = |entry: f64, sl: f64| if side == "BUY" { entry - sl } else { sl - entry };
        if old_sl > 0.0 && sl > 0.0 && dist(entry, sl) <= dist(old_entry, old_sl) + 1e-9 {
            return true;
        }
        let (tv, ts) = if tv > 0.0 && ts > 0.0 {
            (tv, ts)
        } else {
            self.symbol_spec_or_fetch(&symbol)
                .map_or((0.0, 0.0), |s| (s.tick_value, s.tick_size))
        };
        // The check adds all open/pending SL risk, so zero this item's current SL while it runs
        // (the item itself stays: its floating P&L is part of the budget).
        let slot = if is_position {
            &mut self.positions[idx].sl
        } else {
            &mut self.orders[idx].sl
        };
        let saved = std::mem::replace(slot, 0.0);
        let reason =
            self.guardian_trade_risk_block_reason(&symbol, side, entry, sl, volume, tv, ts, &[]);
        if is_position {
            self.positions[idx].sl = saved;
        } else {
            self.orders[idx].sl = saved;
        }
        let Some(reason) = reason else {
            return true;
        };
        let title = self.language.pick([
            "Modify Blocked — Max Risk Exceeded",
            "Değişiklik Engellendi — Maks. Risk Aşıldı",
            "Änderung blockiert — Max. Risiko überschritten",
            "Modification bloquée — risque max. dépassé",
            "Modificación bloqueada — riesgo máx. superado",
            "Modifica bloccata — rischio massimo superato",
            "Modificação bloqueada — risco máx. excedido",
            "बदलाव अवरुद्ध — अधिकतम जोखिम पार",
            "Изменение заблокировано — превышен макс. риск",
            "تبدیلی بلاک — زیادہ سے زیادہ رسک سے تجاوز",
        ]);
        self.guardian_reject(symbol, title, reason);
        false
    }

    /// Ungated: Guardian calls this directly, so Restricted Mode can't drop its closes/SL reverts.
    pub(super) fn apply_toolbox_action(&mut self, action: ToolboxAction) {
        match action {
            ToolboxAction::SelectSymbol(sym) => {
                self.add_watchlist_symbol(sym.clone());
                let tf = self.active_timeframe();
                self.switch_symbol_or_tf(sym, tf);
            }
            ToolboxAction::ClosePosition(ticket) => {
                let req_id = self.next_req_id("cls");
                self.worker.send(&DriverCommand::ClosePosition {
                    request_id: req_id,
                    ticket,
                    volume: 0.0,
                });
                if self.multi_copy_enabled && self.sync_linked_sltp_close {
                    self.multi_bridge.send(MultiCommand::ClosePositionAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::PartialClosePosition { ticket, volume } => {
                let close_fraction = self
                    .positions
                    .iter()
                    .find(|p| p.ticket == ticket)
                    .map(|p| {
                        if p.volume > 0.0 {
                            (volume / p.volume).clamp(0.0, 1.0)
                        } else {
                            1.0
                        }
                    })
                    .unwrap_or(1.0);
                let req_id = self.next_req_id("pcls");
                self.worker.send(&DriverCommand::ClosePosition {
                    request_id: req_id,
                    ticket,
                    volume,
                });
                if self.multi_copy_enabled && self.sync_linked_sltp_close {
                    if close_fraction >= 1.0 - 1e-6 {
                        self.multi_bridge.send(MultiCommand::ClosePositionAll {
                            primary_exe: self.active_terminal_exe(),
                            primary_ticket: ticket,
                            sync_linked: true,
                        });
                    } else {
                        self.multi_bridge.send(MultiCommand::PartialClosePositionAll {
                            primary_exe: self.active_terminal_exe(),
                            primary_ticket: ticket,
                            close_fraction,
                            sync_linked: true,
                        });
                    }
                }
            }
            ToolboxAction::ModifyPosition { ticket, sl, tp } => {
                let req_id = self.next_req_id("mod");
                self.worker.send(&DriverCommand::ModifyPosition {
                    request_id: req_id,
                    ticket,
                    sl,
                    tp,
                });
                if self.multi_copy_enabled && self.sync_linked_sltp_close {
                    let sym = self
                        .positions
                        .iter()
                        .find(|p| p.ticket == ticket)
                        .map(|p| p.symbol.clone())
                        .unwrap_or_else(|| self.active_symbol().to_string());
                    self.multi_bridge.send(MultiCommand::ModifyPositionAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        symbol: sym,
                        sl,
                        tp,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::ModifyOrder {
                ticket,
                price,
                sl,
                tp,
            } => {
                let req_id = self.next_req_id("modo");
                self.worker.send(&DriverCommand::ModifyOrder {
                    request_id: req_id,
                    ticket,
                    price,
                    sl,
                    tp,
                });
                if self.multi_copy_enabled && self.sync_linked_sltp_close {
                    let sym = self
                        .orders
                        .iter()
                        .find(|o| o.ticket == ticket)
                        .map(|o| o.symbol.clone())
                        .unwrap_or_else(|| self.active_symbol().to_string());
                    self.multi_bridge.send(MultiCommand::ModifyOrderAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        symbol: sym,
                        price,
                        sl,
                        tp,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::CancelOrder(ticket) => {
                let req_id = self.next_req_id("cnl");
                self.worker.send(&DriverCommand::CancelOrder {
                    request_id: req_id,
                    ticket,
                });
                if self.multi_copy_enabled && self.sync_linked_sltp_close {
                    self.multi_bridge.send(MultiCommand::CancelOrderAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        sync_linked: true,
                    });
                }
            }
            ToolboxAction::ChangeHistoryDays(days) => {
                self.history_days = days;
                if self.mt5_connected {
                    self.history_loading = true;
                    let req_id = self.next_req_id("hist");
                    self.worker.send(&DriverCommand::GetHistory {
                        request_id: req_id,
                        days,
                    });
                }
            }
            ToolboxAction::RefreshNews => {
                self.news_loading = true;
                self.news_error.clear();
                let req_id = self.next_req_id("news");
                self.worker.send(&DriverCommand::GetNews { request_id: req_id });
            }
            ToolboxAction::RefreshCodebase => {
                if self.mt5_connected {
                    let req_id = self.next_req_id("cb");
                    self.worker.send(&DriverCommand::GetCodebase { request_id: req_id });
                }
            }
            ToolboxAction::RefreshLogs => {
                if self.mt5_connected {
                    let req_id = self.next_req_id("logs");
                    self.worker.send(&DriverCommand::GetTerminalLogs {
                        request_id: req_id,
                        limit: 120,
                    });
                }
            }
            ToolboxAction::AddAlert {
                symbol,
                value,
                note,
            } => {
                let id = self.next_id;
                self.next_id += 1;
                let mut alert = PriceAlert {
                    id,
                    symbol: symbol.clone(),
                    condition: AlertCondition::Pending,
                    value,
                    note,
                    enabled: true,
                    hits: 0,
                    last_triggered: String::new(),
                    priority: self.toolbox_state.alert_priority,
                    sound: self.toolbox_state.alert_sound,
                    repeat_mode: match self.toolbox_state.alert_repeat_mode {
                        crate::toolbox::AlarmRepeatMode::EveryMinutes(_) => {
                            crate::toolbox::AlarmRepeatMode::EveryMinutes(
                                self.toolbox_state.alert_repeat_minutes.max(1),
                            )
                        }
                        other => other,
                    },
                    repeat_times: self.toolbox_state.alert_repeat_times,
                    focus_chart: self.toolbox_state.alert_focus_chart,
                };
                alert.arm(self.ticks.get(&symbol).map(|t| t.bid));
                self.alerts.insert(0, alert);
                save_alerts(&self.alerts);
                self.worker.sync_alarms(&self.alerts, self.alarm_sound);
                self.add_watchlist_symbol(symbol);
            }
            ToolboxAction::ToggleAlert(id) => {
                if let Some(a) = self.alerts.iter_mut().find(|a| a.id == id) {
                    if a.enabled {
                        a.enabled = false;
                    } else {
                        a.arm(self.ticks.get(&a.symbol).map(|t| t.bid));
                    }
                }
                save_alerts(&self.alerts);
                self.worker.sync_alarms(&self.alerts, self.alarm_sound);
            }
            ToolboxAction::MoveAlert { id, value } => {
                if let Some(a) = self.alerts.iter_mut().find(|a| a.id == id) {
                    a.value = value;
                    a.arm(self.ticks.get(&a.symbol).map(|t| t.bid));
                }
                save_alerts(&self.alerts);
                self.worker.sync_alarms(&self.alerts, self.alarm_sound);
            }
            ToolboxAction::DeleteAlert(id) => {
                self.alerts.retain(|a| a.id != id);
                save_alerts(&self.alerts);
                self.worker.stop_ringing_alarm(id);
                self.worker.sync_alarms(&self.alerts, self.alarm_sound);
            }
            ToolboxAction::MarkMailRead(id) => {
                if let Some(m) = self.mailbox.iter_mut().find(|m| m.id == id) {
                    m.unread = false;
                }
            }
            ToolboxAction::ClearMailbox => self.mailbox.clear(),
            ToolboxAction::MarkAllNotificationsRead => self.notifications.mark_all_read(),
            ToolboxAction::ClearNotifications => self.notifications.clear(),
            ToolboxAction::OpenSymbolChart(sym) => self.focus_or_open_chart_for_symbol(&sym),
        }
    }

    pub(super) fn render_toolbox_panel(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, all_symbols: &[String]) {
        let mut tab_changed: Option<ToolboxTab> = None;
        let mut actions = Vec::new();
        let mut toolbox_panel_act = ToolboxPanelAction::None;

        let avail_rect = ui.available_rect_before_wrap();
        let bottom_edge_y = avail_rect.max.y;
        let max_toolbox_h = (avail_rect.height() - 100.0).max(140.0);
        let splitter_id = ui.scope_id().with("toolbox_splitter");

        let dragging_splitter = self.show_toolbox
            && !self.toolbox_minimized
            && ui.ctx().is_being_dragged(splitter_id)
            && ui.input(|i| i.pointer.primary_down());
        if self.show_toolbox && !self.toolbox_minimized {
            if dragging_splitter {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    self.toolbox_height = (bottom_edge_y - pos.y).clamp(90.0, max_toolbox_h);
                }
                ui.ctx().request_repaint();
            } else {
                self.toolbox_height = self.toolbox_height.clamp(90.0, max_toolbox_h);
            }
        }

        let target_h = if !self.show_toolbox {
            0.0
        } else if self.toolbox_minimized {
            28.0
        } else {
            self.toolbox_height.clamp(90.0, max_toolbox_h)
        };
        let anim_id = egui::Id::unique("toolbox_height_anim");
        let anim_h = ui.ctx().animate_value_with_time(
            anim_id,
            target_h,
            if dragging_splitter { 0.0 } else { 0.18 },
        );
        let animating = !dragging_splitter && (anim_h - target_h).abs() > 0.5;
        if animating {
            ui.ctx().request_repaint();
        }

        if anim_h > 0.5 {
            let toolbox_data = ToolboxData {
                account: self.account.as_ref(),
                positions: &self.positions,
                orders: &self.orders,
                exposure: &self.exposure,
                history_deals: &self.history_deals,
                history_orders: &self.history_orders,
                history_days: self.history_days,
                history_loading: self.history_loading,
                news: &self.news,
                news_error: &self.news_error,
                news_loading: self.news_loading,
                mailbox: &self.mailbox,
                alerts: &self.alerts,
                symbols: all_symbols,
                codebase: &self.codebase,
                experts_logs: &self.experts_logs,
                journal_logs: &self.journal_logs,
                app_logs: &self.app_logs,
                notifications: &self.notifications.items,
                hide_sensitive_info: self.hide_sensitive_info,
                server_offset: self.news_state.server_offset,
                lang: self.language,
            };

            if !animating && self.show_toolbox && self.toolbox_minimized {
                egui::Panel::bottom("toolbox")
                    .resizable(false)
                    .min_size(0.0)
                    .exact_size(28.0)
                    .show_separator_line(true)
                    .show(ui, |ui| {
                        let (acts, pact) = render_toolbox(
                            ui,
                            &mut self.toolbox_state,
                            toolbox_data,
                            &mut tab_changed,
                            true,
                        );
                        actions = acts;
                        toolbox_panel_act = pact;
                    });
            } else if !animating && self.show_toolbox && !self.toolbox_minimized {
                let panel_resp = egui::Panel::bottom("toolbox")
                    .resizable(false)
                    .min_size(0.0)
                    .exact_size(target_h)
                    .show_separator_line(true)
                    .show(ui, |ui| {
                        let (acts, pact) = render_toolbox(
                            ui,
                            &mut self.toolbox_state,
                            toolbox_data,
                            &mut tab_changed,
                            false,
                        );
                        actions = acts;
                        toolbox_panel_act = pact;
                    });

                let panel_rect = panel_resp.response.rect;
                let split_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(panel_rect.min.x, panel_rect.min.y - 5.0),
                    egui::Pos2::new(panel_rect.max.x, panel_rect.min.y + 5.0),
                );
                let split_resp = ui.interact(split_rect, splitter_id, egui::Sense::click_and_drag());
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    let col = if split_resp.dragged() {
                        pal.splitter_drag
                    } else {
                        pal.splitter_hover
                    };
                    ui.ctx()
                        .layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            ui.scope_id().with("toolbox_splitter_line"),
                        ))
                        .line_segment(
                            [
                                egui::Pos2::new(panel_rect.min.x, panel_rect.min.y),
                                egui::Pos2::new(panel_rect.max.x, panel_rect.min.y),
                            ],
                            Stroke::new(2.0, col),
                        );
                }
                if split_resp.dragged() {
                    if let Some(pos) = ui.ctx().pointer_latest_pos() {
                        let new_h = (bottom_edge_y - pos.y).clamp(90.0, max_toolbox_h);
                        self.toolbox_height = new_h;
                        ui.ctx().animate_value_with_time(anim_id, new_h, 0.0);
                    }
                    ui.ctx().request_repaint();
                } else if split_resp.double_clicked() {
                    self.toolbox_height = 240.0;
                    ui.ctx().animate_value_with_time(anim_id, 240.0, 0.0);
                }
            } else {
                let layout_h = self.toolbox_height.clamp(90.0, max_toolbox_h);
                let spacer_resp = egui::Panel::bottom("toolbox")
                    .resizable(false)
                    .min_size(0.0)
                    .exact_size(anim_h)
                    .frame(egui::Frame::NONE.fill(pal.panel_fill))
                    .show_separator_line(true)
                    .show(ui, |_| {});
                let slide_rect = spacer_resp.response.rect;
                egui::Area::new(egui::Id::unique("toolbox_slide_anim"))
                    .order(egui::Order::Middle)
                    .fixed_pos(slide_rect.min)
                    .show(ui.ctx(), |ui| {
                        ui.set_clip_rect(slide_rect);
                        ui.painter().rect_filled(slide_rect, 0.0, pal.panel_fill);
                        egui::Frame::side_top_panel(ui.style())
                            .fill(pal.panel_fill)
                            .show(ui, |ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(
                                        (slide_rect.width() - ui.style().spacing.window_margin.sum().x)
                                            .max(120.0),
                                        (layout_h - ui.style().spacing.window_margin.sum().y)
                                            .max(20.0),
                                    ),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        let (acts, pact) = render_toolbox(
                                            ui,
                                            &mut self.toolbox_state,
                                            toolbox_data,
                                            &mut tab_changed,
                                            false,
                                        );
                                        actions = acts;
                                        toolbox_panel_act = pact;
                                    },
                                );
                            });
                    });
            }
        }

        if tab_changed.is_some() && self.toolbox_minimized {
            self.toolbox_minimized = false;
            ui.ctx().request_repaint();
        }
        if tab_changed == Some(ToolboxTab::Notifications) {
            self.notifications.mark_all_read();
        }
        match toolbox_panel_act {
            ToolboxPanelAction::None => {}
            ToolboxPanelAction::ToggleMinimize => {
                self.toolbox_minimized = !self.toolbox_minimized;
                ui.ctx().request_repaint();
            }
            ToolboxPanelAction::Hide => {
                self.show_toolbox = false;
                self.toolbox_minimized = false;
                ui.ctx().request_repaint();
            }
        }

        if let Some(tab) = tab_changed {
            match tab {
                ToolboxTab::History if self.history_deals.is_empty() && self.history_orders.is_empty() => {
                    actions.push(ToolboxAction::ChangeHistoryDays(self.history_days));
                }
                ToolboxTab::Codebase if self.codebase.is_empty() => {
                    actions.push(ToolboxAction::RefreshCodebase);
                }
                ToolboxTab::Experts | ToolboxTab::Journal => {
                    actions.push(ToolboxAction::RefreshLogs);
                }
                _ => {}
            }
        }
        for act in actions {
            self.handle_toolbox_action(act);
        }
    }
}
