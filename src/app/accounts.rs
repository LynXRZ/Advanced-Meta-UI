use eframe::egui::{self, RichText};

use crate::i18n::{
    account_bal_eq, account_bal_eq_masked, account_identity, account_identity_masked,
    account_row_offline, active_terminal_label, auto_label, auto_terminal_with_label,
    bridge_mode_switched_msg, copy_trader_bridge_line, copy_trader_copier_line,
    copy_trader_counts_line, copy_trader_master_line, launch_metaeditor_failed_msg,
    metaeditor_launched_msg, metaeditor_not_found_msg, open_data_folder_failed_msg,
    open_data_folder_opened_msg, open_data_folder_opened_msg_masked, account_pos_pending_trade,
    switching_terminal_msg,
    terminal_detail_masked, terminal_detail_with_equity, terminal_display_label,
    terminal_label_masked, terminal_label_with_login,
};
use crate::multi_account::{BroadcastLotMode, MultiCommand};
use crate::protocol::{ActiveBridge, BridgeMode, DriverCommand};
use crate::theme::ThemePalette;

use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn apply_bridge_mode(&mut self, mode: BridgeMode) {
        if self.bridge_mode == mode {
            return;
        }
        self.bridge_mode = mode;
        let lang = self.language;
        let tag = self.s().tags.bridge;
        self.push_log(tag, bridge_mode_switched_msg(lang, mode.label()), false, false);
        self.worker.send(&DriverCommand::SetBridgeMode { mode });
        self.multi_bridge.send(MultiCommand::SetBridgeMode(mode));
    }

    pub(super) fn sync_multi_config_if_changed(&mut self) {
        let primary_exe = self.active_terminal_exe();
        let (enabled_exes, sync_linked) = effective_sync_config(
            self.multi_copy_enabled,
            self.sync_linked_sltp_close,
            &self.multi_enabled,
        );
        let sig = format!(
            "{}|{}|{}",
            sync_linked,
            primary_exe.to_lowercase(),
            enabled_exes.join(",")
        );
        if sig != self.last_sent_sync_sig {
            self.last_sent_sync_sig = sig;
            self.multi_bridge.send(MultiCommand::SetSyncConfig {
                primary_exe,
                enabled_exes,
                sync_linked,
            });
        }
    }

    pub(super) fn active_terminal_exe(&self) -> String {
        if !self.selected_terminal.is_empty() {
            return self.selected_terminal.clone();
        }
        if let Some(h) = &self.hello {
            if let Some(slot) = self
                .multi_slots
                .iter()
                .find(|s| s.account.as_ref().is_some_and(|a| a.login == h.account))
            {
                return slot.exe_path.clone();
            }
            if !h.terminal_path.is_empty() {
                if let Some(t) = self.terminals.iter().find(|t| {
                    std::path::Path::new(&t.exe_path)
                        .parent()
                        .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&h.terminal_path))
                }) {
                    return t.exe_path.clone();
                }
            }
        }
        self.terminals
            .first()
            .map(|t| t.exe_path.clone())
            .unwrap_or_default()
    }

    /// `idx` is this terminal's stable 0-based position among the currently
    /// known terminals (see `collect_terminal_entries`), used to pick a
    /// `Terminal {n}` placeholder while hiding sensitive info -- the real
    /// label is derived from the MT5 install folder name, which can itself
    /// reveal the broker, so masking just the login/equity around it isn't
    /// enough.
    pub(super) fn terminal_short_label(&self, exe_path: &str, fallback_label: &str, idx: usize) -> String {
        let lang = self.language;
        let hidden = self.hide_sensitive_info;
        if let Some(slot) = self
            .multi_slots
            .iter()
            .find(|s| s.exe_path.eq_ignore_ascii_case(exe_path))
        {
            let label = terminal_display_label(lang, &slot.label, idx, hidden);
            if let Some(acct) = &slot.account {
                if hidden {
                    return terminal_label_masked(lang, &label);
                }
                return terminal_label_with_login(lang, &label, acct.login);
            }
            return label;
        }
        terminal_display_label(lang, fallback_label, idx, hidden)
    }

    pub(super) fn terminal_detail_label(&self, exe_path: &str, fallback_label: &str, idx: usize) -> String {
        let lang = self.language;
        let hidden = self.hide_sensitive_info;
        if let Some(slot) = self
            .multi_slots
            .iter()
            .find(|s| s.exe_path.eq_ignore_ascii_case(exe_path))
        {
            let label = terminal_display_label(lang, &slot.label, idx, hidden);
            if let Some(acct) = &slot.account {
                if hidden {
                    return terminal_detail_masked(lang, &label);
                }
                return terminal_detail_with_equity(lang, &label, acct.login, acct.equity, &acct.currency);
            }
            if slot.connected {
                return format!("{} ({})", label, slot.active_bridge.label());
            }
            return account_row_offline(lang, &label);
        }
        terminal_display_label(lang, fallback_label, idx, hidden)
    }

    pub(super) fn collect_terminal_entries(&self, detailed: bool) -> Vec<(String, String)> {
        let mut entries: Vec<(String, String)> = Vec::new();
        for (idx, t) in self.terminals.iter().enumerate() {
            let lbl = if detailed {
                self.terminal_detail_label(&t.exe_path, &t.label, idx)
            } else {
                self.terminal_short_label(&t.exe_path, &t.label, idx)
            };
            entries.push((t.exe_path.clone(), lbl));
        }
        for slot in &self.multi_slots {
            if !entries
                .iter()
                .any(|(exe, _)| exe.eq_ignore_ascii_case(&slot.exe_path))
            {
                let idx = entries.len();
                let lbl = if detailed {
                    self.terminal_detail_label(&slot.exe_path, &slot.label, idx)
                } else {
                    self.terminal_short_label(&slot.exe_path, &slot.label, idx)
                };
                entries.push((slot.exe_path.clone(), lbl));
            }
        }
        entries
    }

    pub(super) fn render_primary_account_combo(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &str,
        width: f32,
        detailed: bool,
    ) {
        let lang = self.language;
        let auto_mt5_terminal = self.s().accounts.auto_mt5_terminal;
        let primary_exe = self.active_terminal_exe();
        let entries = self.collect_terminal_entries(detailed);

        let selected_text = if self.selected_terminal.is_empty() {
            if let Some((_, lbl)) = entries
                .iter()
                .find(|(exe, _)| !primary_exe.is_empty() && exe.eq_ignore_ascii_case(&primary_exe))
            {
                auto_terminal_with_label(lang, lbl)
            } else {
                auto_mt5_terminal.to_string()
            }
        } else {
            entries
                .iter()
                .find(|(exe, _)| exe.eq_ignore_ascii_case(&self.selected_terminal))
                .map(|(_, lbl)| lbl.clone())
                .unwrap_or_else(|| {
                    if self.hide_sensitive_info {
                        "Terminal".to_string()
                    } else {
                        self.selected_terminal.clone()
                    }
                })
        };

        let mut chosen: Option<String> = None;
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(selected_text)
            .width(width)
            .show_ui(ui, |ui| {
                let auto_item = if !primary_exe.is_empty() {
                    if let Some((_, lbl)) = entries
                        .iter()
                        .find(|(exe, _)| exe.eq_ignore_ascii_case(&primary_exe))
                    {
                        auto_terminal_with_label(lang, lbl)
                    } else {
                        auto_mt5_terminal.to_string()
                    }
                } else {
                    auto_mt5_terminal.to_string()
                };
                if ui
                    .selectable_label(self.selected_terminal.is_empty(), auto_item)
                    .clicked()
                {
                    chosen = Some(String::new());
                }
                for (exe, lbl) in &entries {
                    let is_primary =
                        !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(exe);
                    let row_lbl = if is_primary && self.selected_terminal.is_empty() {
                        active_terminal_label(lang, lbl)
                    } else {
                        lbl.clone()
                    };
                    if ui
                        .selectable_label(
                            !self.selected_terminal.is_empty()
                                && self.selected_terminal.eq_ignore_ascii_case(exe),
                            row_lbl,
                        )
                        .clicked()
                    {
                        chosen = Some(exe.clone());
                    }
                }
            });
        if let Some(path) = chosen {
            self.select_terminal(path);
        }
    }

    pub(super) fn select_terminal(&mut self, path: String) {
        self.selected_terminal = path.clone();
        self.mt5_connected = false;
        self.terminal_switching = true;
        for pane in &mut self.panes {
            pane.bars.clear();
            pane.magnifier_bars.clear();
            pane.magnifier_loading = false;
            pane.loading_history = false;
            pane.pending_bars_req = None;
            pane.gap_retry = None;
            pane.gap_retry_count = 0;
        }
        self.positions.clear();
        self.orders.clear();
        self.exposure.clear();
        self.ticks.clear();
        self.daily_ref_prices.clear();
        self.symbol_specs.clear();
        self.symbol_spec_pending.clear();
        self.server_clock_ref = None;
        self.history_deals.clear();
        self.history_orders.clear();
        self.history_fetched_once = false;
        self.last_positions_count = 0;
        self.guardian_state = Default::default();
        self.agenda = Default::default();
        self.account = None;
        self.hello = None;
        self.worker.send(&DriverCommand::SelectTerminal { path: path.clone() });
        let lang = self.language;
        let tag = self.s().tags.mt5_ipc;
        let shown = if self.hide_sensitive_info {
            if path.is_empty() {
                auto_label(lang).to_string()
            } else {
                "••••".to_string()
            }
        } else if path.is_empty() {
            auto_label(lang).to_string()
        } else {
            path
        };
        self.push_log(tag, switching_terminal_msg(lang, &shown), false, false);
    }

    pub(super) fn open_data_folder(&mut self) {
        let Some(appdata) = std::env::var_os("APPDATA") else {
            return;
        };
        let root = std::path::PathBuf::from(appdata).join("MetaQuotes").join("Terminal");
        let active_exe = if !self.selected_terminal.is_empty() {
            Some(self.selected_terminal.as_str())
        } else {
            self.hello.as_ref().map(|h| h.terminal_path.as_str())
        };
        let matched = active_exe.and_then(|exe| {
            self.terminals
                .iter()
                .find(|t| t.exe_path.eq_ignore_ascii_case(exe))
                .map(|t| root.join(&t.terminal_id))
        });
        let target = matched
            .filter(|p| p.is_dir())
            .or_else(|| {
                self.terminals
                    .first()
                    .map(|t| root.join(&t.terminal_id))
                    .filter(|p| p.is_dir())
            })
            .unwrap_or(root);

        let lang = self.language;
        let tag = self.s().tags.system;
        if let Err(err) = std::process::Command::new("explorer").arg(&target).spawn() {
            self.push_log(tag, open_data_folder_failed_msg(lang, &err.to_string()), false, true);
        } else if self.hide_sensitive_info {
            self.push_log(tag, open_data_folder_opened_msg_masked(lang).to_string(), true, false);
        } else {
            self.push_log(tag, open_data_folder_opened_msg(lang, &target.display().to_string()), true, false);
        }
    }

    pub(super) fn launch_meta_editor(&mut self) {
        let active_exe = if !self.selected_terminal.is_empty() {
            Some(self.selected_terminal.as_str())
        } else {
            self.hello.as_ref().map(|h| h.terminal_path.as_str())
        };
        let candidate = active_exe
            .and_then(|p| std::path::PathBuf::from(p).parent().map(|d| d.join("MetaEditor64.exe")))
            .filter(|p| p.is_file())
            .or_else(|| {
                self.terminals
                    .iter()
                    .filter_map(|t| std::path::PathBuf::from(&t.exe_path).parent().map(|d| d.join("MetaEditor64.exe")))
                    .find(|p| p.is_file())
            })
            .or_else(|| {
                let fallback = std::path::PathBuf::from(r"C:\Program Files\MetaTrader 5\MetaEditor64.exe");
                fallback.is_file().then_some(fallback)
            });

        let lang = self.language;
        let tag = self.s().tags.tools;
        let Some(editor_path) = candidate else {
            self.push_log(tag, metaeditor_not_found_msg(lang), false, true);
            return;
        };
        if let Err(err) = std::process::Command::new(&editor_path).spawn() {
            self.push_log(tag, launch_metaeditor_failed_msg(lang, &err.to_string()), false, true);
        } else {
            self.push_log(tag, metaeditor_launched_msg(lang), true, false);
        }
    }

    pub(super) fn render_right_accounts(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let s = self.s();
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.multi_copy_enabled,
                RichText::new(s.accounts.copy_switch_label).strong(),
            );
            let (col, txt) = if self.multi_copy_enabled {
                (pal.ok_fg, s.accounts.copy_active)
            } else {
                (pal.muted_fg, s.accounts.copy_inactive)
            };
            ui.colored_label(col, RichText::new(txt).strong());
        });
        ui.separator();
        // Everything below is greyed out unless the main switch is on.
        ui.add_enabled_ui(self.multi_copy_enabled, |ui| {
        ui.horizontal(|ui| {
            if ui.button(s.accounts.scan_pipes_btn).clicked() {
                self.multi_bridge.send(MultiCommand::RefreshNow);
            }
            if ui.button(s.accounts.new_order_btn).clicked() {
                self.show_order_window = true;
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new(s.accounts.primary_account_heading).strong());
        self.render_primary_account_combo(
            ui,
            "right_accounts_primary",
            ui.available_width().max(160.0),
            true,
        );
        ui.weak(s.accounts.primary_account_hint);
        ui.add_space(4.0);
        ui.separator();
        ui.checkbox(&mut self.broadcast_all_accounts, s.accounts.broadcast_checkbox);
        ui.checkbox(&mut self.sync_linked_sltp_close, s.accounts.sync_sltp_checkbox);
        ui.horizontal(|ui| {
            ui.small(s.accounts.lot_mode_label);
            for mode in [BroadcastLotMode::SameLot, BroadcastLotMode::ProportionalEquity] {
                let mode_lbl = crate::i18n::broadcast_lot_mode_label(lang, mode == BroadcastLotMode::SameLot);
                if ui
                    .selectable_label(self.broadcast_lot_mode == mode, mode_lbl)
                    .clicked()
                {
                    self.broadcast_lot_mode = mode;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.small(s.accounts.bridge_label);
            let mut next_mode = None;
            for mode in BridgeMode::ALL {
                if ui
                    .selectable_label(self.bridge_mode == mode, mode.short_label())
                    .on_hover_text(mode.label())
                    .clicked()
                {
                    next_mode = Some(mode);
                }
            }
            if let Some(m) = next_mode {
                self.apply_bridge_mode(m);
            }
        });
        ui.separator();

        ui.group(|ui| {
            ui.label(RichText::new(s.accounts.copy_trader_heading).strong());
            if self.copy_trader_activated {
                match &self.copy_trader_status {
                    Some(status) => {
                        let status_color = if status.running {
                            pal.ok_fg
                        } else {
                            pal.err_fg
                        };
                        ui.colored_label(status_color, &status.status_text);
                        ui.small(copy_trader_bridge_line(lang, &status.bridge_type));
                        if self.hide_sensitive_info {
                            ui.label("Master: •••• (••••)");
                            ui.label("Copier: •••• (••••)");
                        } else {
                            ui.label(copy_trader_master_line(
                                lang,
                                status.master_login,
                                status.master_balance,
                                status.master_equity,
                                &status.master_currency,
                            ));
                            ui.label(copy_trader_copier_line(
                                lang,
                                status.copier_login,
                                status.copier_balance,
                                status.copier_equity,
                                &status.copier_currency,
                            ));
                        }
                        ui.small(copy_trader_counts_line(
                            lang,
                            status.master_positions_count,
                            status.master_orders_count,
                            status.active_copied_count,
                        ));
                    }
                    None => {
                        ui.weak(s.accounts.copy_trader_starting);
                    }
                }
                let is_running = self.copy_trader_status.as_ref().is_some_and(|s| s.running);
                ui.horizontal(|ui| {
                    if is_running {
                        if ui.button(s.accounts.show_window_btn).clicked() {
                            self.show_copy_trader_window();
                        }
                    } else if ui.button(s.accounts.start_copy_trader_btn).clicked() {
                        self.activate_copy_trader();
                    }
                    if ui.button(s.accounts.deactivate_btn).clicked() {
                        self.deactivate_copy_trader();
                    }
                });
            } else {
                ui.weak(s.accounts.copy_trader_detached_hint);
                if ui.button(s.accounts.activate_copy_trader_btn).clicked() {
                    self.activate_copy_trader();
                }
            }
        });
        ui.separator();

        if self.multi_slots.is_empty() {
            ui.weak(s.accounts.no_terminals_hint);
            return;
        }

        let primary_exe = self.active_terminal_exe();
        let mut switch_to_exe: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("right_accounts_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, slot) in self.multi_slots.iter().enumerate() {
                    let is_primary =
                        !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                    let display_label = terminal_display_label(lang, &slot.label, idx, self.hide_sensitive_info);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            let entry = self
                                .multi_enabled
                                .entry(slot.exe_path.clone())
                                .or_insert(true);
                            ui.checkbox(entry, RichText::new(&display_label).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (col, txt) = if slot.connected {
                                    let c = if slot.active_bridge == ActiveBridge::PythonFallback {
                                        pal.warn_fg
                                    } else {
                                        pal.ok_fg
                                    };
                                    (c, slot.active_bridge.label())
                                } else {
                                    (pal.muted_fg, s.accounts.offline_badge)
                                };
                                ui.colored_label(col, txt).on_hover_text(&slot.status);
                            });
                        });

                        if let Some(acct) = &slot.account {
                            if self.hide_sensitive_info {
                                ui.small(account_identity_masked(lang));
                                ui.monospace(account_bal_eq_masked(lang));
                            } else {
                                ui.small(account_identity(lang, acct.login, &acct.company, acct.leverage));
                                ui.monospace(account_bal_eq(lang, acct.balance, acct.equity, &acct.currency));
                            }
                            ui.small(account_pos_pending_trade(
                                lang,
                                slot.positions.len(),
                                slot.orders.len(),
                                if acct.trade_allowed { s.accounts.trade_enabled } else { s.accounts.trade_disabled },
                            ));
                        } else {
                            ui.small(&slot.status);
                        }

                        ui.horizontal(|ui| {
                            let radio_lbl = if is_primary {
                                RichText::new(s.accounts.primary_account_heading).color(pal.accent).strong()
                            } else {
                                RichText::new(s.accounts.set_as_primary_radio)
                            };
                            if ui.radio(is_primary, radio_lbl).clicked() && !is_primary {
                                switch_to_exe = Some(slot.exe_path.clone());
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });

        if let Some(exe) = switch_to_exe {
            self.select_terminal(exe);
        }
        });
    }
}

/// Exes to sync and the linked-sync flag actually sent to the multi-account worker.
/// Main switch off => nothing is synced.
pub(super) fn effective_sync_config(
    copy_enabled: bool,
    sync_linked: bool,
    multi_enabled: &std::collections::HashMap<String, bool>,
) -> (Vec<String>, bool) {
    if !copy_enabled {
        return (Vec::new(), false);
    }
    let mut exes: Vec<String> = multi_enabled
        .iter()
        .filter_map(|(exe, &on)| on.then(|| exe.clone()))
        .collect();
    exes.sort();
    (exes, sync_linked)
}

#[cfg(test)]
mod tests {
    use super::effective_sync_config;
    use std::collections::HashMap;

    #[test]
    fn main_switch_gates_sync_config() {
        let mut m = HashMap::new();
        m.insert("a.exe".to_string(), true);
        m.insert("b.exe".to_string(), false);
        assert_eq!(effective_sync_config(false, true, &m), (vec![], false));
        assert_eq!(
            effective_sync_config(true, true, &m),
            (vec!["a.exe".to_string()], true)
        );
    }
}
