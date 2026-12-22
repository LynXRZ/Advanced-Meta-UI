use eframe::egui::{self, RichText};

use crate::i18n::{
    account_bal_eq, account_bal_eq_masked, account_identity, account_identity_masked,
    account_row_offline, active_terminal_label, auto_label, auto_terminal_with_label,
    bridge_mode_switched_msg, launch_metaeditor_failed_msg,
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
        self.sync_manual_links();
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

    pub(super) fn promote_terminal_to_top(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        self.multi_account_order
            .retain(|p| !p.eq_ignore_ascii_case(path));
        self.multi_account_order.insert(0, path.to_string());
    }

    pub(super) fn sync_account_order(&mut self) {
        let primary_exe = self.active_terminal_exe();
        self.multi_account_order.retain(|p| {
            self.multi_slots
                .iter()
                .any(|s| s.exe_path.eq_ignore_ascii_case(p))
        });
        for slot in &self.multi_slots {
            if !self
                .multi_account_order
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&slot.exe_path))
            {
                self.multi_account_order.push(slot.exe_path.clone());
            }
        }
        if !primary_exe.is_empty()
            && self
                .multi_slots
                .iter()
                .any(|s| s.exe_path.eq_ignore_ascii_case(&primary_exe))
            && self
                .multi_account_order
                .first()
                .is_none_or(|f| !f.eq_ignore_ascii_case(&primary_exe))
        {
            self.promote_terminal_to_top(&primary_exe);
        }
    }

    pub(super) fn ordered_multi_slot_indices(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.multi_slots.len());
        for exe in &self.multi_account_order {
            if let Some(idx) = self
                .multi_slots
                .iter()
                .position(|s| s.exe_path.eq_ignore_ascii_case(exe))
            {
                if !out.contains(&idx) {
                    out.push(idx);
                }
            }
        }
        for idx in 0..self.multi_slots.len() {
            if !out.contains(&idx) {
                out.push(idx);
            }
        }
        out
    }

    pub(super) fn reorder_multi_account(&mut self, src_exe: &str, dst_exe: &str, after: bool) {
        self.sync_account_order();
        let Some(from_idx) = self
            .multi_account_order
            .iter()
            .position(|p| p.eq_ignore_ascii_case(src_exe))
        else {
            return;
        };
        let moved = self.multi_account_order.remove(from_idx);
        let Some(dst_idx) = self
            .multi_account_order
            .iter()
            .position(|p| p.eq_ignore_ascii_case(dst_exe))
        else {
            self.multi_account_order.insert(from_idx, moved);
            return;
        };
        let insert_idx = if after { dst_idx + 1 } else { dst_idx };
        self.multi_account_order.insert(insert_idx, moved);

        if let Some(top_exe) = self.multi_account_order.first().cloned() {
            let cur_primary = self.active_terminal_exe();
            if !cur_primary.eq_ignore_ascii_case(&top_exe) {
                self.select_terminal(top_exe);
            }
        }
    }

    pub(super) fn select_terminal(&mut self, path: String) {
        self.promote_terminal_to_top(&path);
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

    pub(super) fn multi_copier_running(&self) -> bool {
        self.multi_copy_enabled
            && (self.broadcast_all_accounts
                || self.sync_linked_sltp_close
                || self.auto_copy_enabled
                || self.copy_trader_panel.is_running())
    }

    pub(super) fn accounts_with_algo_trading_disabled(&self) -> Vec<String> {
        if !self.multi_copier_running() {
            return Vec::new();
        }
        let primary_exe = self.active_terminal_exe();
        let lang = self.language;
        let hidden = self.hide_sensitive_info;
        let mut disabled = Vec::new();
        for (idx, slot) in self.multi_slots.iter().enumerate() {
            let is_primary =
                !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
            let enabled = self.multi_enabled.get(&slot.exe_path).copied().unwrap_or(true);
            if !slot.connected || (!is_primary && !enabled) {
                continue;
            }
            if let Some(acct) = &slot.account {
                if !(slot.terminal_trade_allowed && acct.trade_allowed) {
                    disabled.push(terminal_display_label(lang, &slot.label, idx, hidden));
                }
            }
        }
        disabled
    }

    pub(super) fn sync_auto_copier(&mut self, ctx: &egui::Context) {
        let primary_exe = self.active_terminal_exe();
        self.sync_account_order();
        let ordered_indices = self.ordered_multi_slot_indices();
        let slaves: Vec<String> = ordered_indices
            .iter()
            .filter_map(|&idx| {
                let exe = &self.multi_slots[idx].exe_path;
                let enabled = self.multi_enabled.get(exe).copied().unwrap_or(true);
                if !exe.eq_ignore_ascii_case(&primary_exe) && enabled {
                    Some(exe.clone())
                } else {
                    None
                }
            })
            .collect();

        self.copy_trader_panel.sync_terminals(
            &self.terminals,
            &primary_exe,
            slaves.first().map(String::as_str),
            &self.multi_enabled,
        );
        self.copy_trader_panel.restricted = self
            .restricted_mode
            .then(|| self.s().settings.restricted_warning.to_string());

        let should_run = self.multi_copy_enabled
            && self.auto_copy_enabled
            && !self.restricted_mode
            && self.copy_trader_panel.has_valid_pair();
        self.copy_trader_panel.set_enabled(should_run);

        if should_run {
            if !self.copy_trader_panel.is_running() {
                self.copy_trader_panel.start(ctx);
            }
            let extra_keys: Vec<String> = slaves.iter().skip(1).cloned().collect();
            self.extra_copiers.retain(|k, panel| {
                if extra_keys.iter().any(|e| e.eq_ignore_ascii_case(k)) {
                    true
                } else {
                    panel.stop();
                    false
                }
            });
            for slave_exe in extra_keys {
                let panel = self
                    .extra_copiers
                    .entry(slave_exe.clone())
                    .or_insert_with(|| crate::copy_trader::gui::CopyTraderPanel::new(false));
                panel.sync_as_slave(&primary_exe, &slave_exe, &self.copy_trader_panel);
                if !panel.is_running() {
                    panel.start(ctx);
                }
            }
        } else {
            if self.copy_trader_panel.is_running() {
                self.copy_trader_panel.stop();
            }
            for panel in self.extra_copiers.values_mut() {
                if panel.is_running() {
                    panel.stop();
                }
            }
        }

        let disabled = self.accounts_with_algo_trading_disabled();
        if disabled.is_empty() {
            self.algo_warning_shown_for_run = false;
        } else if !self.algo_warning_shown_for_run {
            self.algo_warning_shown_for_run = true;
            self.show_algo_trading_warning = true;
            let tag = self.s().tags.mt5_ipc.to_string();
            self.push_log(
                &tag,
                format!(
                    "Algo Trading is disabled on: {}. Enable Algo Trading (Ctrl+E) in MT5.",
                    disabled.join(", ")
                ),
                false,
                true,
            );
        }
    }

    pub(super) fn render_right_accounts(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let s = self.s();
        let (col, txt) = if self.multi_copy_enabled {
            (pal.ok_fg, s.accounts.copy_active)
        } else {
            (pal.muted_fg, s.accounts.copy_inactive)
        };
        super::main_toggle_switch(
            ui,
            &mut self.multi_copy_enabled,
            s.accounts.copy_switch_label,
            Some((txt, col)),
            &pal,
        );
        ui.separator();
        self.render_trade_match_panel(ui, "tm_accounts", false);
        let algo_disabled = self.accounts_with_algo_trading_disabled();
        if !algo_disabled.is_empty() {
            ui.colored_label(
                pal.err_fg,
                format!("⚠ Algo Trading OFF: {}", algo_disabled.join(", ")),
            );
        }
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
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_account_name)
                    .desired_width((ui.available_width() - 128.0).max(80.0))
                    .hint_text(s.accounts.create_account_hint),
            );
            if ui.button(s.accounts.create_account_btn).clicked() {
                let name = self.new_account_name.clone();
                let src = crate::worker::default_mt5_source_dir(
                    &self.terminals,
                    &self.selected_terminal,
                );
                let tag = self.s().tags.mt5_ipc.to_string();
                match src {
                    Some(source_dir) => {
                        match crate::worker::create_mt5_account_copy(&source_dir, &name) {
                            Ok(info) => {
                                self.new_account_name.clear();
                                self.multi_enabled.insert(info.exe_path.clone(), true);
                                self.terminals = crate::worker::discover_mt5_terminals();
                                let primary_exe = self.active_terminal_exe();
                                self.copy_trader_panel.sync_terminals(
                                    &self.terminals,
                                    &primary_exe,
                                    None,
                                    &self.multi_enabled,
                                );
                                self.multi_bridge.send(MultiCommand::RefreshNow);
                                self.push_log(
                                    &tag,
                                    format!("Created MT5 account copy: {}", info.exe_path),
                                    true,
                                    false,
                                );
                            }
                            Err(err) => self.push_log(&tag, err, false, true),
                        }
                    }
                    None => self.push_log(
                        &tag,
                        "Default MetaTrader 5 installation (terminal64.exe) not found.",
                        false,
                        true,
                    ),
                }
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
        let auto_copy_resp = ui.checkbox(&mut self.auto_copy_enabled, s.accounts.auto_copy_checkbox);
        if auto_copy_resp.changed() && self.auto_copy_enabled {
            let _ = self.require_unrestricted();
        }
        if self.auto_copy_enabled {
            ui.indent("ma_auto_copy_rules_indent", |ui| {
                self.copy_trader_panel.render_auto_copy_rules(ui, lang);
                if let Some(err) = self.copy_trader_panel.last_error() {
                    ui.colored_label(pal.err_fg, err);
                }
            });
        }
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

        if self.multi_slots.is_empty() {
            ui.weak(s.accounts.no_terminals_hint);
            return;
        }

        self.sync_account_order();
        let primary_exe = self.active_terminal_exe();
        let ordered_indices = self.ordered_multi_slot_indices();
        ui.checkbox(&mut self.lock_account_order, s.accounts.lock_account_order);
        let locked = self.lock_account_order;
        let mut switch_to_exe: Option<String> = None;
        let mut reorder_req: Option<(String, String, bool)> = None;
        let mut drag_preview_idx: Option<(usize, String, bool, egui::Vec2)> = None;
        let dragging_exe = if locked {
            None
        } else {
            egui::DragAndDrop::payload::<String>(ui.ctx()).map(|p| (*p).clone())
        };
        let released = ui.input(|i| i.pointer.any_released());
        let pointer_y = ui.ctx().pointer_latest_pos().map(|p| p.y);
        let drag_size_id = ui.scope_id().with("acct_drag_size");
        let saved_drag_size: egui::Vec2 = ui
            .ctx()
            .data(|d| d.get_temp::<egui::Vec2>(drag_size_id))
            .unwrap_or(egui::vec2(ui.available_width().max(180.0), 64.0));
        let last_rects_id = ui.scope_id().with("acct_card_rects");
        let prev_rects: Vec<(String, egui::Rect)> = ui
            .ctx()
            .data(|d| d.get_temp::<Vec<(String, egui::Rect)>>(last_rects_id))
            .unwrap_or_default();

        // Compute which non-dragged card (dst_exe, after) the cursor is targeting so other cards slip up/down smoothly.
        let active_target: Option<(String, bool)> = dragging_exe.as_ref().and_then(|src| {
            let py = pointer_y?;
            let others: Vec<&(String, egui::Rect)> = prev_rects
                .iter()
                .filter(|(exe, _)| !exe.eq_ignore_ascii_case(src))
                .collect();
            if others.is_empty() {
                return None;
            }
            for (exe, r) in &others {
                if py <= r.center().y {
                    return Some((exe.clone(), false));
                }
            }
            others.last().map(|(exe, _)| (exe.clone(), true))
        });

        let mut next_rects: Vec<(String, egui::Rect)> = Vec::with_capacity(ordered_indices.len());
        egui::ScrollArea::vertical()
            .id_salt("right_accounts_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for idx in ordered_indices {
                    let slot = &self.multi_slots[idx];
                    let is_primary =
                        !primary_exe.is_empty() && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                    let display_label = terminal_display_label(lang, &slot.label, idx, self.hide_sensitive_info);
                    let is_being_dragged = dragging_exe
                        .as_ref()
                        .is_some_and(|d| d.eq_ignore_ascii_case(&slot.exe_path));

                    if is_being_dragged {
                        let slot_size = prev_rects
                            .iter()
                            .find(|(exe, _)| exe.eq_ignore_ascii_case(&slot.exe_path))
                            .map(|(_, r)| r.size())
                            .unwrap_or(saved_drag_size);
                        ui.ctx().data_mut(|d| d.insert_temp(drag_size_id, slot_size));
                        drag_preview_idx = Some((idx, display_label, is_primary, slot_size));
                        continue;
                    }

                    let show_gap_before = active_target
                        .as_ref()
                        .is_some_and(|(dst, after)| !after && dst.eq_ignore_ascii_case(&slot.exe_path));
                    let gap_before_frac = ui.ctx().animate_bool_with_time(
                        ui.scope_id().with(("acct_gap_before", idx)),
                        show_gap_before,
                        0.12,
                    );
                    if gap_before_frac > 0.01 {
                        let (gap_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), saved_drag_size.y * gap_before_frac),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_stroke(
                            gap_rect.shrink(1.0),
                            egui::CornerRadius::same(6),
                            egui::Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                        ui.add_space(4.0 * gap_before_frac);
                    }

                    let is_enabled = self
                        .multi_enabled
                        .get(&slot.exe_path)
                        .copied()
                        .unwrap_or(true);
                    let is_card_active = slot.connected && (is_primary || is_enabled);
                    let mut card_frame = egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(6, 3));
                    if is_card_active {
                        card_frame = card_frame
                            .fill(if pal.is_dark {
                                egui::Color32::from_rgb(20, 46, 36)
                            } else {
                                egui::Color32::from_rgb(220, 248, 228)
                            })
                            .stroke(egui::Stroke::new(
                                1.0,
                                if pal.is_dark {
                                    egui::Color32::from_rgba_unmultiplied(34, 197, 94, 95)
                                } else {
                                    egui::Color32::from_rgb(134, 215, 160)
                                },
                            ));
                    }
                    let card_resp = card_frame
                        .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 1.5;
                        ui.horizontal(|ui| {
                            let entry = self
                                .multi_enabled
                                .entry(slot.exe_path.clone())
                                .or_insert(true);
                            ui.checkbox(entry, RichText::new(&display_label).strong());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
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
                                },
                            );
                        });

                        if let Some(acct) = &slot.account {
                            if self.hide_sensitive_info {
                                ui.small(account_identity_masked(lang));
                                ui.monospace(account_bal_eq_masked(lang));
                            } else {
                                ui.small(account_identity(
                                    lang,
                                    acct.login,
                                    &acct.company,
                                    acct.leverage,
                                ));
                                ui.monospace(account_bal_eq(
                                    lang,
                                    acct.balance,
                                    acct.equity,
                                    &acct.currency,
                                ));
                            }
                            let trade_ok = slot.terminal_trade_allowed && acct.trade_allowed;
                            let trade_line = account_pos_pending_trade(
                                lang,
                                slot.positions.len(),
                                slot.orders.len(),
                                if trade_ok {
                                    s.accounts.trade_enabled
                                } else {
                                    s.accounts.trade_disabled
                                },
                            );
                            ui.horizontal(|ui| {
                                let radio_lbl = if is_primary {
                                    RichText::new(s.accounts.primary_account_heading)
                                        .color(pal.accent)
                                        .strong()
                                } else {
                                    RichText::new(s.accounts.set_as_primary_radio)
                                };
                                if ui.radio(is_primary, radio_lbl).clicked() && !is_primary {
                                    switch_to_exe = Some(slot.exe_path.clone());
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.small(trade_line);
                                });
                            });
                        } else {
                            ui.small(&slot.status);
                            ui.horizontal(|ui| {
                                let radio_lbl = if is_primary {
                                    RichText::new(s.accounts.primary_account_heading)
                                        .color(pal.accent)
                                        .strong()
                                } else {
                                    RichText::new(s.accounts.set_as_primary_radio)
                                };
                                if ui.radio(is_primary, radio_lbl).clicked() && !is_primary {
                                    switch_to_exe = Some(slot.exe_path.clone());
                                }
                            });
                        }
                    })
                    .response;

                    if !locked {
                        // Dragging area is the middle band of the card (between top checkbox and bottom radio).
                        let mid_top = (card_resp.rect.top() + 22.0).min(card_resp.rect.center().y);
                        let mid_bot = (card_resp.rect.bottom() - 20.0).max(card_resp.rect.center().y);
                        let mid_rect = egui::Rect::from_min_max(
                            egui::pos2(card_resp.rect.left(), mid_top),
                            egui::pos2(card_resp.rect.right(), mid_bot),
                        );
                        let mid_drag = ui.interact(
                            mid_rect,
                            ui.scope_id().with(("acct_mid_drag", idx)),
                            egui::Sense::drag(),
                        );
                        if mid_drag.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            ui.painter().rect_stroke(
                                card_resp.rect,
                                egui::CornerRadius::same(4),
                                egui::Stroke::new(1.0, pal.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if mid_drag.drag_started_by(egui::PointerButton::Primary) {
                            ui.ctx().data_mut(|d| d.insert_temp(drag_size_id, card_resp.rect.size()));
                            egui::DragAndDrop::set_payload(ui.ctx(), slot.exe_path.clone());
                        }
                    }

                    next_rects.push((slot.exe_path.clone(), card_resp.rect));
                    if is_being_dragged {
                        ui.ctx().data_mut(|d| d.insert_temp(drag_size_id, card_resp.rect.size()));
                    }

                    let show_gap_after = active_target
                        .as_ref()
                        .is_some_and(|(dst, after)| *after && dst.eq_ignore_ascii_case(&slot.exe_path));
                    let gap_after_frac = ui.ctx().animate_bool_with_time(
                        ui.scope_id().with(("acct_gap_after", idx)),
                        show_gap_after,
                        0.12,
                    );
                    if gap_after_frac > 0.01 {
                        ui.add_space(4.0 * gap_after_frac);
                        let (gap_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), saved_drag_size.y * gap_after_frac),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_stroke(
                            gap_rect.shrink(1.0),
                            egui::CornerRadius::same(6),
                            egui::Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.add_space(4.0);
                }
            });

        ui.ctx().data_mut(|d| d.insert_temp(last_rects_id, next_rects));

        if released {
            if let (Some(payload), Some((dst, after))) =
                (egui::DragAndDrop::take_payload::<String>(ui.ctx()), active_target)
            {
                reorder_req = Some(((*payload).clone(), dst, after));
            }
        }

        if let Some((idx, label, is_primary, preview_size)) = drag_preview_idx {
            if let Some(pos) = ui.ctx().pointer_latest_pos() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                let slot = &self.multi_slots[idx];
                let anchor_x = prev_rects
                    .first()
                    .map(|(_, r)| r.min.x)
                    .unwrap_or(ui.min_rect().min.x);
                let float_pos = egui::pos2(anchor_x, pos.y - preview_size.y * 0.5);
                egui::Area::new(ui.scope_id().with("acct_drag_preview"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(float_pos)
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        let preview_rect = egui::Rect::from_min_size(float_pos, preview_size);
                        let shadow = egui::Shadow {
                            offset: [0, 8],
                            blur: 16,
                            spread: 2,
                            color: egui::Color32::from_black_alpha(135),
                        };
                        ui.painter()
                            .add(shadow.as_shape(preview_rect, egui::CornerRadius::same(6)));
                        egui::Frame::NONE
                            .fill(pal.window_fill)
                            .stroke(egui::Stroke::new(1.5, pal.accent))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_min_size(preview_size - egui::vec2(12.0, 12.0));
                                ui.set_max_size(preview_size - egui::vec2(12.0, 12.0));
                                ui.horizontal(|ui| {
                                    let mut enabled = self
                                        .multi_enabled
                                        .get(&slot.exe_path)
                                        .copied()
                                        .unwrap_or(true);
                                    ui.checkbox(&mut enabled, RichText::new(&label).strong());
                                });
                                if let Some(acct) = &slot.account {
                                    if self.hide_sensitive_info {
                                        ui.small(account_identity_masked(lang));
                                        ui.monospace(account_bal_eq_masked(lang));
                                    } else {
                                        ui.small(account_identity(lang, acct.login, &acct.company, acct.leverage));
                                        ui.monospace(account_bal_eq(lang, acct.balance, acct.equity, &acct.currency));
                                    }
                                    let trade_ok = slot.terminal_trade_allowed && acct.trade_allowed;
                                    ui.small(account_pos_pending_trade(
                                        lang,
                                        slot.positions.len(),
                                        slot.orders.len(),
                                        if trade_ok { s.accounts.trade_enabled } else { s.accounts.trade_disabled },
                                    ));
                                } else {
                                    ui.small(&slot.status);
                                }
                                let radio_lbl = if is_primary {
                                    RichText::new(s.accounts.primary_account_heading).color(pal.accent).strong()
                                } else {
                                    RichText::new(s.accounts.set_as_primary_radio)
                                };
                                let _ = ui.radio(is_primary, radio_lbl);
                            });
                    });
            }
        }

        if let Some((src, dst, after)) = reorder_req {
            if !self.lock_account_order {
                self.reorder_multi_account(&src, &dst, after);
            }
        }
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
    fn only_enabled_terminals_are_launched_once() {
        use crate::protocol::BridgeMode;
        let mut m = HashMap::new();
        m.insert("C:/a/terminal64.exe".to_string(), true);
        m.insert("C:/b/terminal64.exe".to_string(), false);
        let (on, _) = effective_sync_config(true, false, &m);
        let got = crate::worker::startup_launch_exes(BridgeMode::Auto, "c:/A/terminal64.exe", &on);
        assert_eq!(got, vec!["c:/A/terminal64.exe"]); // enabled dup of main collapsed, disabled skipped
        let (off, _) = effective_sync_config(false, false, &m);
        assert!(crate::worker::startup_launch_exes(BridgeMode::Auto, "", &off).is_empty());
    }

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
