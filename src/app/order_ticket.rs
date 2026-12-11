use eframe::egui::{self, Color32, RichText, Vec2};

use crate::config::OrderKind;
use crate::i18n::{
    account_row, account_row_masked, account_row_offline, order_title, send_to_all_enabled_label,
};
use crate::multi_account::{BroadcastLotMode, MultiCommand};
use crate::protocol::DriverCommand;

use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn submit_order(&mut self, side: &str) {
        if let Some(reason) = self.guardian_block_reason() {
            let tag = self.s().tags.guardian;
            self.push_log(tag, reason, false, true);
            return;
        }
        let vol = self.order_volume.trim().parse::<f64>().unwrap_or(0.01).max(0.01);
        let price = if self.order_kind == OrderKind::Market {
            0.0
        } else {
            self.order_price.trim().parse::<f64>().unwrap_or(0.0)
        };
        let sl = self.order_sl.trim().parse::<f64>().unwrap_or(0.0);
        let tp = self.order_tp.trim().parse::<f64>().unwrap_or(0.0);

        let primary_exe = self.active_terminal_exe();
        let target_exes: Vec<String> = if self.broadcast_all_accounts {
            self.multi_slots
                .iter()
                .filter(|s| {
                    s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true)
                })
                .map(|s| s.exe_path.clone())
                .collect()
        } else if !primary_exe.is_empty()
            && self
                .multi_slots
                .iter()
                .any(|s| s.connected && s.exe_path.eq_ignore_ascii_case(&primary_exe))
        {
            vec![primary_exe]
        } else {
            Vec::new()
        };

        if !target_exes.is_empty() {
            let batch_id = self.next_id;
            self.next_id += 1;
            let ref_eq = self.account.as_ref().map(|a| a.equity).unwrap_or(0.0);
            self.multi_bridge.send(MultiCommand::BroadcastOrder {
                batch_id,
                targets: target_exes,
                symbol: self.active_symbol().to_string(),
                side: side.to_string(),
                order_kind: self.order_kind.as_str().to_string(),
                base_volume: vol,
                reference_equity: ref_eq,
                lot_mode: self.broadcast_lot_mode,
                price,
                sl,
                tp,
            });
            self.worker.send(&DriverCommand::SyncState);
            return;
        }

        let req_id = self.next_req_id("ord");
        let order_sym = self.active_symbol().to_string();
        self.worker.send(&DriverCommand::PlaceOrder {
            request_id: req_id,
            symbol: order_sym,
            side: side.to_string(),
            order_kind: self.order_kind.as_str().to_string(),
            volume: vol,
            price,
            sl,
            tp,
            comment: "AdvancedMetaUI".into(),
        });
    }

    pub(super) fn render_order_modal(&mut self, ctx: &egui::Context) {
        if !self.show_order_window {
            return;
        }
        let mut open = true;
        let lang = self.language;
        let s = self.s();
        let title = order_title(lang, self.active_symbol());
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(305.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for kind in [OrderKind::Market, OrderKind::Limit, OrderKind::Stop] {
                        if ui
                            .selectable_label(self.order_kind == kind, kind.as_str())
                            .clicked()
                        {
                            self.order_kind = kind;
                        }
                    }
                });
                ui.add_space(6.0);

                ui.label(s.order_ticket.volume_lots);
                ui.add(egui::TextEdit::singleline(&mut self.order_volume).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    for lot in ["0.01", "0.05", "0.10", "0.50", "1.00"] {
                        if ui.small_button(lot).clicked() {
                            self.order_volume = lot.into();
                        }
                    }
                });

                if self.order_kind != OrderKind::Market {
                    ui.add_space(4.0);
                    ui.label(s.order_ticket.limit_stop_price);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.order_price)
                            .hint_text(s.order_ticket.entry_price_hint)
                            .desired_width(f32::INFINITY),
                    );
                }

                ui.add_space(4.0);
                ui.columns(2, |cols| {
                    cols[0].label(s.order_ticket.stop_loss);
                    cols[0].add(
                        egui::TextEdit::singleline(&mut self.order_sl)
                            .hint_text(s.order_ticket.optional_hint)
                            .desired_width(f32::INFINITY),
                    );
                    cols[1].label(s.order_ticket.take_profit);
                    cols[1].add(
                        egui::TextEdit::singleline(&mut self.order_tp)
                            .hint_text(s.order_ticket.optional_hint)
                            .desired_width(f32::INFINITY),
                    );
                });

                if !self.multi_slots.is_empty() || !self.terminals.is_empty() {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(s.order_ticket.primary_account_label);
                        self.render_primary_account_combo(
                            ui,
                            "order_primary_acct",
                            ui.available_width().max(150.0),
                            true,
                        );
                    })
                    .response
                    .on_hover_text(s.order_ticket.primary_account_hover);
                }

                if !self.multi_slots.is_empty() {
                    let connected_n = self.multi_slots.iter().filter(|s| s.connected).count();
                    let enabled_n = self
                        .multi_slots
                        .iter()
                        .filter(|s| s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true))
                        .count();
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.broadcast_all_accounts,
                            send_to_all_enabled_label(lang, enabled_n, connected_n),
                        );
                    });
                    if self.broadcast_all_accounts {
                        ui.horizontal(|ui| {
                            ui.label(s.order_ticket.lot_label);
                            for mode in [BroadcastLotMode::SameLot, BroadcastLotMode::ProportionalEquity] {
                                if ui
                                    .selectable_label(self.broadcast_lot_mode == mode, mode.label())
                                    .clicked()
                                {
                                    self.broadcast_lot_mode = mode;
                                }
                            }
                        });
                        ui.checkbox(&mut self.sync_linked_sltp_close, s.order_ticket.sync_sltp_close);
                        let primary_exe = self.active_terminal_exe();
                        let mut order_switch_primary: Option<String> = None;
                        egui::ScrollArea::vertical()
                            .id_salt("order_targets_scroll")
                            .max_height(88.0)
                            .show(ui, |ui| {
                                for slot in &self.multi_slots {
                                    let is_primary = !primary_exe.is_empty()
                                        && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                                    let entry = self
                                        .multi_enabled
                                        .entry(slot.exe_path.clone())
                                        .or_insert(true);
                                    let info = match &slot.account {
                                        Some(_) if self.hide_sensitive_info => {
                                            account_row_masked(lang, &slot.label)
                                        }
                                        Some(a) => account_row(lang, &slot.label, a.login, a.equity, &a.currency),
                                        None => account_row_offline(lang, &slot.label),
                                    };
                                    ui.horizontal(|ui| {
                                        ui.add_enabled_ui(slot.connected, |ui| {
                                            ui.checkbox(entry, info);
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let btn_lbl = if is_primary { s.order_ticket.primary_btn } else { s.order_ticket.set_primary_btn };
                                                if ui
                                                    .selectable_label(is_primary, btn_lbl)
                                                    .clicked()
                                                    && !is_primary
                                                {
                                                    order_switch_primary = Some(slot.exe_path.clone());
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                        if let Some(exe) = order_switch_primary {
                            self.select_terminal(exe);
                        }
                    }
                }

                ui.add_space(10.0);
                let ord_sym = self.active_symbol().to_string();
                let d = self.active_pane().digits;
                let tk = self.ticks.get(&ord_sym);
                let bid_str = tk.map(|t| format!("{:.d$}", t.bid)).unwrap_or_else(|| "---".into());
                let ask_str = tk.map(|t| format!("{:.d$}", t.ask)).unwrap_or_else(|| "---".into());
                let has_pipe = self.multi_slots.iter().any(|s| s.connected);
                let can_trade = self.mt5_connected || has_pipe;

                ui.columns(2, |cols| {
                    let sell_btn = egui::Button::new(
                        RichText::new(format!("{}\n{bid_str}", s.order_ticket.sell_label))
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(Color32::from_rgb(220, 38, 38))
                    .min_size(Vec2::new(cols[0].available_width(), 44.0));
                    if cols[0].add_enabled(can_trade, sell_btn).clicked() {
                        self.submit_order("SELL");
                    }

                    let buy_btn = egui::Button::new(
                        RichText::new(format!("{}\n{ask_str}", s.order_ticket.buy_label))
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(Color32::from_rgb(22, 163, 74))
                    .min_size(Vec2::new(cols[1].available_width(), 44.0));
                    if cols[1].add_enabled(can_trade, buy_btn).clicked() {
                        self.submit_order("BUY");
                    }
                });

                if !can_trade {
                    ui.add_space(8.0);
                    ui.small(s.order_ticket.need_login_hint);
                }
            });
        if !open {
            self.show_order_window = false;
        }
    }
}
