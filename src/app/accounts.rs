use eframe::egui::{self, RichText};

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
        self.push_log("Bridge", format!("Switched MT5 bridge mode -> {}", mode.label()), false, false);
        self.worker.send(&DriverCommand::SetBridgeMode { mode });
        self.multi_bridge.send(MultiCommand::SetBridgeMode(mode));
    }

    pub(super) fn sync_multi_config_if_changed(&mut self) {
        let primary_exe = self.active_terminal_exe();
        let mut enabled_exes: Vec<String> = self
            .multi_enabled
            .iter()
            .filter_map(|(exe, &on)| if on { Some(exe.clone()) } else { None })
            .collect();
        enabled_exes.sort();
        let sig = format!(
            "{}|{}|{}",
            self.sync_linked_sltp_close,
            primary_exe.to_lowercase(),
            enabled_exes.join(",")
        );
        if sig != self.last_sent_sync_sig {
            self.last_sent_sync_sig = sig;
            self.multi_bridge.send(MultiCommand::SetSyncConfig {
                primary_exe,
                enabled_exes,
                sync_linked: self.sync_linked_sltp_close,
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

    pub(super) fn terminal_short_label(&self, exe_path: &str, fallback_label: &str) -> String {
        if let Some(slot) = self
            .multi_slots
            .iter()
            .find(|s| s.exe_path.eq_ignore_ascii_case(exe_path))
        {
            if let Some(acct) = &slot.account {
                if self.hide_sensitive_info {
                    return format!("{} (#••••)", slot.label);
                }
                return format!("{} (#{})", slot.label, acct.login);
            }
            return slot.label.clone();
        }
        fallback_label.to_string()
    }

    pub(super) fn terminal_detail_label(&self, exe_path: &str, fallback_label: &str) -> String {
        if let Some(slot) = self
            .multi_slots
            .iter()
            .find(|s| s.exe_path.eq_ignore_ascii_case(exe_path))
        {
            if let Some(acct) = &slot.account {
                if self.hide_sensitive_info {
                    return format!("{} (#•••• • Eq ••••)", slot.label);
                }
                return format!(
                    "{} (#{} • Eq {:.0} {})",
                    slot.label, acct.login, acct.equity, acct.currency
                );
            }
            if slot.connected {
                return format!("{} ({})", slot.label, slot.active_bridge.label());
            }
            return format!("{} (Offline)", slot.label);
        }
        fallback_label.to_string()
    }

    pub(super) fn collect_terminal_entries(&self, detailed: bool) -> Vec<(String, String)> {
        let mut entries: Vec<(String, String)> = Vec::new();
        for t in &self.terminals {
            let lbl = if detailed {
                self.terminal_detail_label(&t.exe_path, &t.label)
            } else {
                self.terminal_short_label(&t.exe_path, &t.label)
            };
            entries.push((t.exe_path.clone(), lbl));
        }
        for slot in &self.multi_slots {
            if !entries
                .iter()
                .any(|(exe, _)| exe.eq_ignore_ascii_case(&slot.exe_path))
            {
                let lbl = if detailed {
                    self.terminal_detail_label(&slot.exe_path, &slot.label)
                } else {
                    self.terminal_short_label(&slot.exe_path, &slot.label)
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
        let primary_exe = self.active_terminal_exe();
        let entries = self.collect_terminal_entries(detailed);

        let selected_text = if self.selected_terminal.is_empty() {
            if let Some((_, lbl)) = entries
                .iter()
                .find(|(exe, _)| !primary_exe.is_empty() && exe.eq_ignore_ascii_case(&primary_exe))
            {
                format!("Auto ({lbl})")
            } else {
                "Auto MT5 Terminal".to_string()
            }
        } else {
            entries
                .iter()
                .find(|(exe, _)| exe.eq_ignore_ascii_case(&self.selected_terminal))
                .map(|(_, lbl)| lbl.clone())
                .unwrap_or_else(|| self.selected_terminal.clone())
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
                        format!("Auto ({lbl})")
                    } else {
                        "Auto MT5 Terminal".to_string()
                    }
                } else {
                    "Auto MT5 Terminal".to_string()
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
                        format!("{lbl} [Active]")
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
        for pane in &mut self.panes {
            pane.bars.clear();
        }
        self.positions.clear();
        self.orders.clear();
        self.exposure.clear();
        self.account = None;
        self.hello = None;
        self.worker.send(&DriverCommand::SelectTerminal { path: path.clone() });
        self.push_log(
            "MT5 IPC",
            format!(
                "Switching terminal to {}",
                if path.is_empty() { "Auto" } else { &path }
            ),
            false,
            false,
        );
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

        if let Err(err) = std::process::Command::new("explorer").arg(&target).spawn() {
            self.push_log("System", format!("Failed to open data folder: {err}"), false, true);
        } else {
            self.push_log("System", format!("Opened data folder: {}", target.display()), true, false);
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

        let Some(editor_path) = candidate else {
            self.push_log("Tools", "MetaEditor64.exe not found in MT5 installation directory.", false, true);
            return;
        };
        if let Err(err) = std::process::Command::new(&editor_path).spawn() {
            self.push_log("Tools", format!("Failed to launch MetaEditor: {err}"), false, true);
        } else {
            self.push_log("Tools", "Launched MetaQuotes Language Editor.", true, false);
        }
    }

    pub(super) fn render_right_accounts(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        ui.horizontal(|ui| {
            if ui.button("Scan Pipes").clicked() {
                self.multi_bridge.send(MultiCommand::RefreshNow);
            }
            if ui.button("New Order (F9)").clicked() {
                self.show_order_window = true;
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Primary Account").strong());
        self.render_primary_account_combo(
            ui,
            "right_accounts_primary",
            ui.available_width().max(160.0),
            true,
        );
        ui.weak("Chart feed, single orders & Proportional Equity reference.");
        ui.add_space(4.0);
        ui.separator();
        ui.checkbox(&mut self.broadcast_all_accounts, "Broadcast New Orders to All Checked");
        ui.checkbox(&mut self.sync_linked_sltp_close, "Sync SL/TP & Close across Linked");
        ui.horizontal(|ui| {
            ui.small("Lot Mode:");
            for mode in [BroadcastLotMode::SameLot, BroadcastLotMode::ProportionalEquity] {
                if ui
                    .selectable_label(self.broadcast_lot_mode == mode, mode.label())
                    .clicked()
                {
                    self.broadcast_lot_mode = mode;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.small("Bridge:");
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
            ui.label(RichText::new("Copy Trader").strong());
            if self.copy_trader_activated {
                match &self.copy_trader_status {
                    Some(status) => {
                        let status_color = if status.running {
                            pal.ok_fg
                        } else {
                            pal.err_fg
                        };
                        ui.colored_label(status_color, &status.status_text);
                        ui.small(format!("Bridge: {}", status.bridge_type));
                        ui.label(format!(
                            "Master #{} : {:.2} / {:.2} {}",
                            status.master_login,
                            status.master_balance,
                            status.master_equity,
                            status.master_currency
                        ));
                        ui.label(format!(
                            "Copier #{} : {:.2} / {:.2} {}",
                            status.copier_login,
                            status.copier_balance,
                            status.copier_equity,
                            status.copier_currency
                        ));
                        ui.small(format!(
                            "{} master pos / {} orders — {} actively copied",
                            status.master_positions_count,
                            status.master_orders_count,
                            status.active_copied_count
                        ));
                    }
                    None => {
                        ui.weak("Starting... (no status yet)");
                    }
                }
                let is_running = self.copy_trader_status.as_ref().is_some_and(|s| s.running);
                ui.horizontal(|ui| {
                    if is_running {
                        if ui.button("Show Window").clicked() {
                            self.show_copy_trader_window();
                        }
                    } else if ui.button("Start Copy Trader").clicked() {
                        self.activate_copy_trader();
                    }
                    if ui.button("Deactivate").clicked() {
                        self.deactivate_copy_trader();
                    }
                });
            } else {
                ui.weak("Runs as its own detached process (keeps copying even if this app closes).");
                if ui.button("Activate Copy Trader").clicked() {
                    self.activate_copy_trader();
                }
            }
        });
        ui.separator();

        if self.multi_slots.is_empty() {
            ui.weak("No MT5 terminals discovered yet.");
            return;
        }

        let primary_exe = self.active_terminal_exe();
        let mut switch_to_exe: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("right_accounts_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for slot in &self.multi_slots {
                    let is_primary =
                        !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            let entry = self
                                .multi_enabled
                                .entry(slot.exe_path.clone())
                                .or_insert(true);
                            ui.checkbox(entry, RichText::new(&slot.label).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (col, txt) = if slot.connected {
                                    let c = if slot.active_bridge == ActiveBridge::PythonFallback {
                                        pal.warn_fg
                                    } else {
                                        pal.ok_fg
                                    };
                                    (c, slot.active_bridge.label())
                                } else {
                                    (pal.muted_fg, "Offline")
                                };
                                ui.colored_label(col, txt).on_hover_text(&slot.status);
                            });
                        });

                        if let Some(acct) = &slot.account {
                            if self.hide_sensitive_info {
                                ui.small("#•••• • ••••• (1:••)");
                                ui.monospace("Bal •••• | Eq ••••");
                            } else {
                                ui.small(format!(
                                    "#{} • {} (1:{})",
                                    acct.login, acct.company, acct.leverage
                                ));
                                ui.monospace(format!(
                                    "Bal {:.2} | Eq {:.2} {}",
                                    acct.balance, acct.equity, acct.currency
                                ));
                            }
                            ui.small(format!(
                                "Pos: {} | Pending: {} | Trade: {}",
                                slot.positions.len(),
                                slot.orders.len(),
                                if acct.trade_allowed { "Enabled" } else { "Disabled" }
                            ));
                        } else {
                            ui.small(&slot.status);
                        }

                        ui.horizontal(|ui| {
                            let radio_lbl = if is_primary {
                                RichText::new("Primary Account").color(pal.accent).strong()
                            } else {
                                RichText::new("Set as Primary")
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
    }
}
