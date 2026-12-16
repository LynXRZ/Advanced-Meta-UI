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
                if self.sync_linked_sltp_close {
                    self.multi_bridge.send(MultiCommand::ClosePositionAll {
                        primary_exe: self.active_terminal_exe(),
                        primary_ticket: ticket,
                        sync_linked: true,
                    });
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
                if self.sync_linked_sltp_close {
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
                if self.sync_linked_sltp_close {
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
                if self.sync_linked_sltp_close {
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
            ToolboxAction::RefreshCalendar => {
                self.calendar_loading = true;
                self.calendar_error.clear();
                let req_id = self.next_req_id("cal");
                self.worker.send(&DriverCommand::GetCalendar { request_id: req_id });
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
                condition,
                value,
                note,
            } => {
                let id = self.next_id;
                self.next_id += 1;
                self.alerts.insert(
                    0,
                    PriceAlert {
                        id,
                        symbol: symbol.clone(),
                        condition,
                        value,
                        note,
                        enabled: true,
                        hits: 0,
                        last_triggered: String::new(),
                    },
                );
                save_alerts(&self.alerts);
                self.add_watchlist_symbol(symbol);
            }
            ToolboxAction::ToggleAlert(id) => {
                if let Some(a) = self.alerts.iter_mut().find(|a| a.id == id) {
                    a.enabled = !a.enabled;
                }
                save_alerts(&self.alerts);
            }
            ToolboxAction::MoveAlert { id, value } => {
                if let Some(a) = self.alerts.iter_mut().find(|a| a.id == id) {
                    a.value = value;
                    if let Some(tk) = self.ticks.get(&a.symbol) {
                        a.condition = match a.condition {
                            AlertCondition::BidGte | AlertCondition::BidLte => {
                                if value < tk.bid {
                                    AlertCondition::BidLte
                                } else {
                                    AlertCondition::BidGte
                                }
                            }
                            AlertCondition::AskGte | AlertCondition::AskLte => {
                                if value < tk.ask {
                                    AlertCondition::AskLte
                                } else {
                                    AlertCondition::AskGte
                                }
                            }
                            AlertCondition::SpreadGte => AlertCondition::SpreadGte,
                        };
                        a.enabled = true;
                    }
                }
                save_alerts(&self.alerts);
            }
            ToolboxAction::DeleteAlert(id) => {
                self.alerts.retain(|a| a.id != id);
                save_alerts(&self.alerts);
            }
            ToolboxAction::MarkMailRead(id) => {
                if let Some(m) = self.mailbox.iter_mut().find(|m| m.id == id) {
                    m.unread = false;
                }
            }
            ToolboxAction::ClearMailbox => self.mailbox.clear(),
        }
    }

    pub(super) fn render_toolbox_panel(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, all_symbols: &[String]) {
        let mut tab_changed: Option<ToolboxTab> = None;
        let mut actions = Vec::new();
        let mut toolbox_panel_act = ToolboxPanelAction::None;

        if self.show_toolbox {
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
                calendar: &self.calendar,
                calendar_error: &self.calendar_error,
                calendar_loading: self.calendar_loading,
                alerts: &self.alerts,
                symbols: all_symbols,
                codebase: &self.codebase,
                experts_logs: &self.experts_logs,
                journal_logs: &self.journal_logs,
                app_logs: &self.app_logs,
                hide_sensitive_info: self.hide_sensitive_info,
                lang: self.language,
            };

            if self.toolbox_minimized {
                egui::Panel::bottom("toolbox")
                    .resizable(false)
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
            } else {
                let avail_rect = ui.available_rect_before_wrap();
                let bottom_edge_y = avail_rect.max.y;
                let max_toolbox_h = (avail_rect.height() - 100.0).max(140.0);
                let splitter_id = ui.scope_id().with("toolbox_splitter");

                if ui.ctx().is_being_dragged(splitter_id)
                    && ui.input(|i| i.pointer.primary_down())
                {
                    if let Some(pos) = ui.ctx().pointer_latest_pos() {
                        self.toolbox_height = (bottom_edge_y - pos.y).clamp(90.0, max_toolbox_h);
                    }
                    ui.ctx().request_repaint();
                } else {
                    self.toolbox_height = self.toolbox_height.clamp(90.0, max_toolbox_h);
                }

                let panel_resp = egui::Panel::bottom("toolbox")
                    .resizable(false)
                    .exact_size(self.toolbox_height)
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
                        self.toolbox_height = (bottom_edge_y - pos.y).clamp(90.0, max_toolbox_h);
                    }
                    ui.ctx().request_repaint();
                } else if split_resp.double_clicked() {
                    self.toolbox_height = 240.0;
                }
            }
        }

        if tab_changed.is_some() && self.toolbox_minimized {
            self.toolbox_minimized = false;
        }
        match toolbox_panel_act {
            ToolboxPanelAction::None => {}
            ToolboxPanelAction::ToggleMinimize => {
                self.toolbox_minimized = !self.toolbox_minimized;
            }
            ToolboxPanelAction::Hide => {
                self.show_toolbox = false;
                self.toolbox_minimized = false;
            }
        }

        if let Some(tab) = tab_changed {
            match tab {
                ToolboxTab::History if self.history_deals.is_empty() && self.history_orders.is_empty() => {
                    actions.push(ToolboxAction::ChangeHistoryDays(self.history_days));
                }
                ToolboxTab::News if self.news.is_empty() && !self.news_loading => {
                    actions.push(ToolboxAction::RefreshNews);
                }
                ToolboxTab::Calendar if self.calendar.is_empty() && !self.calendar_loading => {
                    actions.push(ToolboxAction::RefreshCalendar);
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
