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
use crate::protocol::{BridgeMode, DriverCommand};
use crate::theme::ThemePalette;

use super::AdvancedMetaApp;

mod pair_match_ui;
pub(super) use pair_match_ui::PairMatchUiState;

impl AdvancedMetaApp {
    #[allow(dead_code)]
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
        let primary_exe = self.primary_terminal_exe();
        let (enabled_exes, sync_linked) = effective_sync_config(
            self.multi_copy_enabled,
            self.sync_linked_sltp_close,
            &self.multi_enabled,
        );
        let sync_linked = sync_linked && !self.restricted_mode;
        let auto_copy_active = self.multi_copy_enabled
            && self.auto_copy_enabled
            && !self.restricted_mode;
        let sig = format!(
            "{}|{}|{}|{}",
            sync_linked,
            auto_copy_active,
            primary_exe.to_lowercase(),
            enabled_exes.join(",")
        );
        if sig != self.last_sent_sync_sig {
            self.last_sent_sync_sig = sig;
            self.multi_bridge.send(MultiCommand::SetSyncConfig {
                primary_exe,
                enabled_exes,
                sync_linked,
                auto_copy_active,
            });
        }
    }

    pub(super) fn primary_terminal_exe(&self) -> String {
        if !self.primary_terminal.is_empty() {
            return self.primary_terminal.clone();
        }
        self.active_terminal_exe()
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

    fn render_account_combo_inner(
        &self,
        ui: &mut egui::Ui,
        id_salt: &str,
        width: f32,
        detailed: bool,
        current_path: &str,
        fallback_exe: &str,
    ) -> Option<String> {
        let lang = self.language;
        let auto_mt5_terminal = self.s().accounts.auto_mt5_terminal;
        let entries = self.collect_terminal_entries(detailed);

        let selected_text = if current_path.is_empty() {
            if let Some((_, lbl)) = entries
                .iter()
                .find(|(exe, _)| !fallback_exe.is_empty() && exe.eq_ignore_ascii_case(fallback_exe))
            {
                auto_terminal_with_label(lang, lbl)
            } else {
                auto_mt5_terminal.to_string()
            }
        } else {
            entries
                .iter()
                .find(|(exe, _)| exe.eq_ignore_ascii_case(current_path))
                .map(|(_, lbl)| lbl.clone())
                .unwrap_or_else(|| {
                    if self.hide_sensitive_info {
                        "Terminal".to_string()
                    } else {
                        current_path.to_string()
                    }
                })
        };

        let mut chosen: Option<String> = None;
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(selected_text)
            .width(width)
            .show_ui(ui, |ui| {
                let auto_item = if !fallback_exe.is_empty() {
                    if let Some((_, lbl)) = entries
                        .iter()
                        .find(|(exe, _)| exe.eq_ignore_ascii_case(fallback_exe))
                    {
                        auto_terminal_with_label(lang, lbl)
                    } else {
                        auto_mt5_terminal.to_string()
                    }
                } else {
                    auto_mt5_terminal.to_string()
                };
                if ui
                    .selectable_label(current_path.is_empty(), auto_item)
                    .clicked()
                {
                    chosen = Some(String::new());
                }
                for (exe, lbl) in &entries {
                    let is_active =
                        !fallback_exe.is_empty() && fallback_exe.eq_ignore_ascii_case(exe);
                    let row_lbl = if is_active && current_path.is_empty() {
                        active_terminal_label(lang, lbl)
                    } else {
                        lbl.clone()
                    };
                    if ui
                        .selectable_label(
                            !current_path.is_empty() && current_path.eq_ignore_ascii_case(exe),
                            row_lbl,
                        )
                        .clicked()
                    {
                        chosen = Some(exe.clone());
                    }
                }
            });
        chosen
    }

    pub(super) fn render_viewed_account_combo(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &str,
        width: f32,
        detailed: bool,
    ) {
        let current = self.selected_terminal.clone();
        let fallback = self.active_terminal_exe();
        if let Some(path) =
            self.render_account_combo_inner(ui, id_salt, width, detailed, &current, &fallback)
        {
            self.view_terminal(path);
        }
    }

    pub(super) fn render_primary_account_combo(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &str,
        width: f32,
        detailed: bool,
    ) {
        let current = self.primary_terminal.clone();
        let fallback = self.primary_terminal_exe();
        if let Some(path) =
            self.render_account_combo_inner(ui, id_salt, width, detailed, &current, &fallback)
        {
            self.set_primary_terminal(path);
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
        let primary_exe = self.primary_terminal_exe();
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
            let cur_primary = self.primary_terminal_exe();
            if !cur_primary.eq_ignore_ascii_case(&top_exe) {
                self.set_primary_terminal(top_exe);
            }
        }
    }

    /// Switch only the viewed chart/account feed without altering `primary_terminal`
    /// or `multi_account_order`. If `primary_terminal` was still Auto (`""`), freeze
    /// the previously active terminal as Primary so viewing another account doesn't
    /// silently reassign Primary.
    pub(super) fn view_terminal(&mut self, path: String) {
        if self.primary_terminal.is_empty() {
            let cur = self.active_terminal_exe();
            if !cur.is_empty() {
                self.primary_terminal = cur;
            }
        }
        self.switch_viewed_terminal(path);
    }

    pub(super) fn set_primary_terminal(&mut self, path: String) {
        self.promote_terminal_to_top(&path);
        self.primary_terminal = path.clone();
        self.switch_viewed_terminal(path);
    }

    fn switch_viewed_terminal(&mut self, path: String) {
        if let Some(h) = &self.hello {
            let cur_exe = self.active_terminal_exe();
            if !cur_exe.is_empty() && !cur_exe.eq_ignore_ascii_case(&path) {
                self.prev_terminal_for_remap = Some((cur_exe, h.account));
            }
        }
        self.selected_terminal = path.clone();
        self.mt5_connected = false;
        self.terminal_switching = true;
        self.mt5_wait_dismissed = false;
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
        let primary_exe = self.primary_terminal_exe();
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
                // Skip accounts still logging into the trade server (login == 0),
                // where `acct.trade_allowed` is temporarily false during MT5 boot.
                if acct.login <= 0 {
                    continue;
                }
                if !slot.terminal_trade_allowed {
                    disabled.push(terminal_display_label(lang, &slot.label, idx, hidden));
                }
            }
        }
        disabled
    }

    fn slot_login_for(&self, exe: &str) -> i64 {
        self.multi_slots
            .iter()
            .find(|s| s.connected && s.exe_path.eq_ignore_ascii_case(exe))
            .and_then(|s| s.account.as_ref().map(|a| a.login))
            .unwrap_or(0)
    }

    fn build_symbol_map_for_pair(
        saved: &[crate::multi_account::SavedPairMatch],
        master_exe: &str,
        master_login: i64,
        slave_exe: &str,
        slave_login: i64,
    ) -> std::collections::HashMap<String, String> {
        let mut map = std::collections::HashMap::new();
        for m in saved {
            if !m.verification_hash.is_empty()
                && master_login > 0
                && slave_login > 0
                && !crate::multi_account::is_pair_match_verified(m, master_login, slave_login)
            {
                continue;
            }
            if m.exe_a.eq_ignore_ascii_case(master_exe) && m.exe_b.eq_ignore_ascii_case(slave_exe) {
                map.insert(m.sym_a.clone(), m.sym_b.clone());
            } else if m.exe_b.eq_ignore_ascii_case(master_exe)
                && m.exe_a.eq_ignore_ascii_case(slave_exe)
            {
                map.insert(m.sym_b.clone(), m.sym_a.clone());
            }
        }
        map
    }

    fn replace_missing_symbol(&mut self, old_sym: &str, new_sym: &str) {
        self.unavailable_symbols.remove(old_sym);
        self.unavailable_symbols.remove(new_sym);
        self.symbol_spec_pending.remove(old_sym);
        for w in &mut self.watchlist {
            if w == old_sym {
                *w = new_sym.to_string();
            }
        }
        let mut to_reload = Vec::new();
        for (idx, pane) in self.panes.iter_mut().enumerate() {
            if pane.symbol == old_sym {
                pane.symbol = new_sym.to_string();
                pane.bars.clear();
                pane.bars_error = None;
                pane.pending_bars_req = None;
                pane.has_more_history = true;
                to_reload.push(idx);
            }
        }
        for tab in &mut self.chart_tabs {
            for pane in &mut tab.panes {
                if pane.symbol == old_sym {
                    pane.symbol = new_sym.to_string();
                    pane.bars.clear();
                    pane.bars_error = None;
                }
            }
        }
        self.sync_subscriptions();
        for idx in to_reload {
            self.request_pane_bars(idx, 0);
        }
    }

    pub(super) fn render_faster_meta_copy_warning(&mut self, ctx: &egui::Context) {
        if !self.show_faster_meta_copy_warning {
            return;
        }
        let (title, body, accept_lbl, cancel_lbl) = self.language.pick([
            (
                "Faster Meta-to-Meta Execution — CPU Warning",
                "Faster Meta-to-Meta Execution polls your MetaTrader terminals every 15 ms instead of 100 ms.\n\nOrders placed inside MetaTrader will copy faster, but this can cause higher CPU consumption. Do you want to enable it?",
                "Accept & Enable",
                "Cancel",
            ),
            (
                "Hızlı Meta-to-Meta İşlem — CPU Uyarısı",
                "Meta'dan Meta'ya Hızlı İşlem özelliği, MetaTrader terminallerini 100 ms yerine her 15 ms'de bir tarar.\n\nMetaTrader içinden verilen emirler daha hızlı kopyalanır ancak daha yüksek CPU tüketimine neden olabilir. Etkinleştirmek istiyor musunuz?",
                "Kabul Et ve Etkinleştir",
                "İptal",
            ),
            (
                "Schnelle Meta-zu-Meta-Ausführung — CPU-Warnung",
                "Die schnelle Meta-zu-Meta-Ausführung fragt Ihre MetaTrader-Terminals alle 15 ms statt alle 100 ms ab.\n\nIn MetaTrader platzierte Orders werden schneller kopiert, was aber die CPU-Last erhöhen kann. Aktivieren?",
                "Akzeptieren & aktivieren",
                "Abbrechen",
            ),
            (
                "Exécution Meta-à-Meta rapide — Alerte CPU",
                "L'exécution Meta-à-Meta rapide interroge vos terminaux MetaTrader toutes les 15 ms au lieu de 100 ms.\n\nLes ordres passés dans MetaTrader seront copiés plus vite, mais la charge CPU peut augmenter. Voulez-vous l'activer ?",
                "Accepter et activer",
                "Annuler",
            ),
            (
                "Ejecución Meta-a-Meta rápida — Aviso de CPU",
                "La ejecución Meta-a-Meta rápida consulta sus terminales MetaTrader cada 15 ms en lugar de 100 ms.\n\nLas órdenes colocadas en MetaTrader se copiarán más rápido, pero puede aumentar el consumo de CPU. ¿Desea activarla?",
                "Aceptar y activar",
                "Cancelar",
            ),
            (
                "Esecuzione Meta-to-Meta rapida — Avviso CPU",
                "L'esecuzione Meta-to-Meta rapida interroga i terminali MetaTrader ogni 15 ms invece di 100 ms.\n\nGli ordini inseriti in MetaTrader verranno copiati più velocemente, ma il consumo di CPU può aumentare. Attivarla?",
                "Accetta e attiva",
                "Annulla",
            ),
            (
                "Execução Meta-a-Meta rápida — Aviso de CPU",
                "A execução Meta-a-Meta rápida consulta seus terminais MetaTrader a cada 15 ms em vez de 100 ms.\n\nOrdens enviadas no MetaTrader serão copiadas mais rápido, mas isso pode aumentar o uso de CPU. Deseja ativar?",
                "Aceitar e ativar",
                "Cancelar",
            ),
            (
                "तेज़ Meta-to-Meta निष्पादन — CPU चेतावनी",
                "तेज़ Meta-to-Meta निष्पादन आपके MetaTrader टर्मिनलों को 100 ms के बजाय हर 15 ms में जाँचता है।\n\nMetaTrader के अंदर लगाए गए ऑर्डर तेज़ी से कॉपी होंगे, लेकिन इससे CPU की खपत बढ़ सकती है। क्या आप इसे सक्षम करना चाहते हैं?",
                "स्वीकार करें और सक्षम करें",
                "रद्द करें",
            ),
            (
                "Быстрое копирование Meta-to-Meta — нагрузка на ЦП",
                "Быстрое копирование Meta-to-Meta опрашивает терминалы MetaTrader каждые 15 мс вместо 100 мс.\n\nОрдера, размещённые в MetaTrader, будут копироваться быстрее, но нагрузка на ЦП может возрасти. Включить?",
                "Принять и включить",
                "Отмена",
            ),
            (
                "تیز Meta-to-Meta عمل درآمد — CPU انتباہ",
                "تیز Meta-to-Meta عمل درآمد آپ کے MetaTrader ٹرمینلز کو 100 ms کے بجائے ہر 15 ms میں چیک کرتا ہے۔\n\nMetaTrader کے اندر لگائے گئے آرڈرز تیزی سے کاپی ہوں گے، لیکن اس سے CPU کا استعمال بڑھ سکتا ہے۔ کیا آپ اسے فعال کرنا چاہتے ہیں؟",
                "قبول کریں اور فعال کریں",
                "منسوخ کریں",
            ),
        ]);
        let mut open = true;
        let mut accepted = false;
        let mut cancelled = false;
        egui::Window::new(title)
            .id(egui::Id::unique("faster_meta_copy_warning"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                super::modal_title_bar(ui, title, &mut open);
                ui.label(body);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(accept_lbl).clicked() {
                        accepted = true;
                    }
                    if ui.button(cancel_lbl).clicked() {
                        cancelled = true;
                    }
                });
            });
        if accepted {
            self.faster_meta_copy = true;
            self.show_faster_meta_copy_warning = false;
        } else if cancelled || !open {
            self.faster_meta_copy = false;
            self.show_faster_meta_copy_warning = false;
        }
    }

    /// `(blocked, remaining daily budget)` the copier must respect on this slave.
    fn slave_guardian_limits(&self, exe: &str) -> (bool, Option<f64>) {
        let blocked = self
            .guardian_block_reason_for_targets(&[exe.to_string()])
            .is_some();
        if !self.guardian_config.monitor_multi_accounts || !self.is_account_guarded(exe) {
            return (blocked, None);
        }
        let slot = self
            .multi_slots
            .iter()
            .find(|s| s.connected && s.exe_path.eq_ignore_ascii_case(exe));
        let state = self.guardian_state.slot_states.get(&exe.to_lowercase());
        let (Some(slot), Some(state)) = (slot, state) else {
            return (blocked, None);
        };
        let ref_bal = state.day_start_balance.unwrap_or(0.0);
        let realized = slot
            .account
            .as_ref()
            .filter(|a| a.balance > 0.0 && ref_bal > 0.0)
            .map_or(0.0, |a| a.balance - ref_bal);
        let budget = super::guardian::remaining_daily_budget(
            &self.guardian_config,
            slot.account.as_ref().map(|a| a.equity),
            ref_bal,
            realized,
            slot.positions.iter().map(|p| p.profit + p.swap).sum(),
        );
        (blocked, budget)
    }

    /// Copier symbol -> (tick_value, tick_size).
    // shortcut: slots report no specs, so mapped symbols reuse the primary's values.
    fn copier_tick_specs(
        &self,
        symbol_map: &std::collections::HashMap<String, String>,
    ) -> std::collections::HashMap<String, (f64, f64)> {
        let mut specs: std::collections::HashMap<String, (f64, f64)> = self
            .positions
            .iter()
            .map(|p| (p.symbol.clone(), (p.tick_value, p.tick_size)))
            .chain(
                self.symbol_specs
                    .iter()
                    .map(|(sym, s)| (sym.clone(), (s.tick_value, s.tick_size))),
            )
            .filter(|(_, (tv, ts))| *tv > 0.0 && *ts > 0.0)
            .collect();
        for (master, copy) in symbol_map {
            if let Some(&spec) = specs.get(master) {
                specs.entry(copy.clone()).or_insert(spec);
            }
        }
        specs
    }

    pub(super) fn sync_auto_copier(&mut self, ctx: &egui::Context) {
        let primary_exe = self.primary_terminal_exe();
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
        self.copy_trader_panel
            .set_poll_interval_ms(if self.faster_meta_copy { 15 } else { 100 });
        let master_login = self.slot_login_for(&primary_exe);
        // Failed auto-scans become eligible again after a pause, so a broken terminal isn't rescanned every frame.
        let pair_ui = &mut self.pair_match_ui;
        pair_ui.auto_scan_failed.retain(|(at, hash)| {
            let waiting = at.elapsed() < std::time::Duration::from_secs(30);
            if !waiting {
                pair_ui.auto_scanned_hashes.remove(hash);
            }
            waiting
        });
        if self.multi_copy_enabled && master_login > 0 {
            for slave_exe in &slaves {
                let slave_login = self.slot_login_for(slave_exe);
                if slave_login <= 0 {
                    continue;
                }
                let pair_hash =
                    crate::multi_account::compute_account_pair_hash(master_login, slave_login);
                if !self.pair_match_ui.auto_scanned_hashes.contains(&pair_hash)
                    && !crate::multi_account::has_verified_matches_for_accounts(
                        &self.saved_pair_matches,
                        &primary_exe,
                        master_login,
                        slave_exe,
                        slave_login,
                    )
                {
                    self.pair_match_ui.auto_scanned_hashes.insert(pair_hash);
                    self.pair_match_ui.auto_scan_queue.push_back((
                        primary_exe.clone(),
                        slave_exe.clone(),
                        master_login,
                        slave_login,
                    ));
                }
            }
        }
        if !self.pair_match_ui.scanning && self.pair_match_ui.auto_scan_active.is_none() {
            if let Some((ea, eb, la, lb)) = self.pair_match_ui.auto_scan_queue.pop_front() {
                self.pair_match_ui.scanning = true;
                self.pair_match_ui.auto_scan_active = Some((ea.clone(), eb.clone(), la, lb));
                self.multi_bridge.send(MultiCommand::ScanPairMatches {
                    exe_a: ea,
                    exe_b: eb,
                });
            }
        }

        if let Some(first_slave) = slaves.first() {
            let slave_login = self.slot_login_for(first_slave);
            let smap = Self::build_symbol_map_for_pair(
                &self.saved_pair_matches,
                &primary_exe,
                master_login,
                first_slave,
                slave_login,
            );
            let (blocked, budget) = self.slave_guardian_limits(first_slave);
            let specs = self.copier_tick_specs(&smap);
            self.copy_trader_panel.set_guardian_limits(blocked, budget);
            self.copy_trader_panel.set_tick_specs(specs);
            self.copy_trader_panel.set_symbol_map(smap);
        }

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
                let slave_login = self.slot_login_for(&slave_exe);
                let smap = Self::build_symbol_map_for_pair(
                    &self.saved_pair_matches,
                    &primary_exe,
                    master_login,
                    &slave_exe,
                    slave_login,
                );
                let (blocked, budget) = self.slave_guardian_limits(&slave_exe);
                let specs = self.copier_tick_specs(&smap);
                let panel = self
                    .extra_copiers
                    .entry(slave_exe.clone())
                    .or_insert_with(|| crate::multi_account::copier::gui::CopyTraderPanel::new(false));
                panel.sync_as_slave(&primary_exe, &slave_exe, &self.copy_trader_panel);
                panel.set_symbol_map(smap);
                panel.set_guardian_limits(blocked, budget);
                panel.set_tick_specs(specs);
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

        let mut copier_notifs = self.copy_trader_panel.drain_notifications();
        for panel in self.extra_copiers.values() {
            copier_notifs.extend(panel.drain_notifications());
        }
        for (title, body) in copier_notifs {
            let lower = title.to_ascii_lowercase();
            let sev = if lower.contains("error") || lower.contains("closed") || lower.contains("fail") {
                super::notifications::NotificationSeverity::Error
            } else if lower.contains("warn") || lower.contains("skip") || lower.contains("pause") {
                super::notifications::NotificationSeverity::Warning
            } else {
                super::notifications::NotificationSeverity::Success
            };
            self.notify(
                super::notifications::NotificationKind::Trade,
                sev,
                title,
                body,
                "",
                None,
                8,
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
            ui.horizontal(|ui| {
                crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::Warning, 14.0, pal.err_fg);
                ui.colored_label(
                    pal.err_fg,
                    format!("Algo Trading OFF: {}", algo_disabled.join(", ")),
                );
            });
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
                                let primary_exe = self.primary_terminal_exe();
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
                let faster_lbl = lang.pick([
                    "Faster Meta-to-Meta Execution (15 ms)",
                    "Meta'dan Meta'ya Hızlı İşlem (15 ms)",
                    "Schnelle Meta-zu-Meta-Ausführung (15 ms)",
                    "Exécution Meta-à-Meta rapide (15 ms)",
                    "Ejecución Meta-a-Meta rápida (15 ms)",
                    "Esecuzione Meta-to-Meta rapida (15 ms)",
                    "Execução Meta-a-Meta rápida (15 ms)",
                    "तेज़ Meta-to-Meta निष्पादन (15 ms)",
                    "Быстрое копирование Meta-to-Meta (15 мс)",
                    "تیز Meta-to-Meta عمل درآمد (15 ms)",
                ]);
                let faster_tip = lang.pick([
                    "Polls MetaTrader every 15 ms instead of 100 ms for faster copy execution when placing orders inside MetaTrader (higher CPU usage).",
                    "MetaTrader üzerinden açılan emirleri daha hızlı kopyalamak için tarama süresini 100 ms yerine 15 ms yapar (daha yüksek CPU tüketimi).",
                    "Fragt MetaTrader alle 15 ms statt 100 ms ab, damit in MetaTrader platzierte Orders schneller kopiert werden (höhere CPU-Last).",
                    "Interroge MetaTrader toutes les 15 ms au lieu de 100 ms pour copier plus vite les ordres passés dans MetaTrader (charge CPU plus élevée).",
                    "Consulta MetaTrader cada 15 ms en lugar de 100 ms para copiar más rápido las órdenes colocadas en MetaTrader (mayor uso de CPU).",
                    "Interroga MetaTrader ogni 15 ms invece di 100 ms per copiare più velocemente gli ordini inseriti in MetaTrader (maggior uso di CPU).",
                    "Consulta o MetaTrader a cada 15 ms em vez de 100 ms para copiar mais rápido as ordens enviadas no MetaTrader (maior uso de CPU).",
                    "MetaTrader के अंदर ऑर्डर लगाने पर तेज़ कॉपी के लिए MetaTrader को 100 ms के बजाय हर 15 ms में जाँचता है (अधिक CPU उपयोग)।",
                    "Опрашивает MetaTrader каждые 15 мс вместо 100 мс, чтобы быстрее копировать ордера, размещённые в MetaTrader (выше нагрузка на ЦП).",
                    "MetaTrader کے اندر آرڈر لگانے پر تیز کاپی کے لیے MetaTrader کو 100 ms کے بجائے ہر 15 ms میں چیک کرتا ہے (CPU کا زیادہ استعمال)۔",
                ]);
                let mut faster_checked = self.faster_meta_copy;
                if ui
                    .checkbox(&mut faster_checked, faster_lbl)
                    .on_hover_text(faster_tip)
                    .changed()
                {
                    if faster_checked {
                        self.show_faster_meta_copy_warning = true;
                    } else {
                        self.faster_meta_copy = false;
                    }
                }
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
        let pm_lbl = lang.pick([
            "Symbol Matching System",
            "Sembol Eşleştirme Sistemi",
            "Symbolzuordnung",
            "Correspondance des symboles",
            "Emparejamiento de símbolos",
            "Abbinamento simboli",
            "Correspondência de símbolos",
            "सिंबल मिलान प्रणाली",
            "Система сопоставления символов",
            "سمبل میچنگ سسٹم",
        ]);
        ui.horizontal(|ui| {
            if ui.button(pm_lbl).clicked() {
                self.pair_match_ui.open = true;
                self.pair_match_ui.saved_notice = None;
            }
            if self.pair_match_ui.auto_scan_active.is_some() {
                let msg = self
                    .pair_match_ui
                    .auto_scan_progress
                    .as_deref()
                    .unwrap_or(lang.pick([
                        "Auto-scanning...",
                        "Otomatik taranıyor...",
                        "Automatische Suche...",
                        "Analyse automatique...",
                        "Escaneo automático...",
                        "Scansione automatica...",
                        "Análise automática...",
                        "स्वतः स्कैन हो रहा है...",
                        "Автосканирование...",
                        "خودکار اسکین جاری ہے...",
                    ]));
                ui.small(RichText::new(msg).color(pal.warn_fg));
            } else {
                let p_exe = self.primary_terminal_exe();
                let m_login = self.slot_login_for(&p_exe);
                if m_login > 0 {
                    let mut total_slaves = 0usize;
                    let mut verified_slaves = 0usize;
                    for slot in &self.multi_slots {
                        if slot.connected
                            && !slot.exe_path.eq_ignore_ascii_case(&p_exe)
                            && self.multi_enabled.get(&slot.exe_path).copied().unwrap_or(true)
                        {
                            let s_login = slot.account.as_ref().map(|a| a.login).unwrap_or(0);
                            if s_login > 0 {
                                total_slaves += 1;
                                if crate::multi_account::has_verified_matches_for_accounts(
                                    &self.saved_pair_matches,
                                    &p_exe,
                                    m_login,
                                    &slot.exe_path,
                                    s_login,
                                ) {
                                    verified_slaves += 1;
                                }
                            }
                        }
                    }
                    if total_slaves > 0 {
                        let total_accts = total_slaves + 1;
                        let verified_accts = if verified_slaves > 0 {
                            verified_slaves + 1
                        } else {
                            0
                        };
                        let all_ok = verified_slaves == total_slaves;
                        let col = if all_ok { pal.ok_fg } else { pal.warn_fg };
                        let txt = format!(
                            "{verified_accts}/{total_accts} {}",
                            lang.pick([
                                "accounts verified",
                                "hesap doğrulandı",
                                "Konten verifiziert",
                                "comptes vérifiés",
                                "cuentas verificadas",
                                "conti verificati",
                                "contas verificadas",
                                "खाते सत्यापित",
                                "счетов проверено",
                                "اکاؤنٹس تصدیق شدہ",
                            ])
                        );
                        ui.small(RichText::new(txt).color(col));
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.small(s.accounts.bridge_label);
            let (col, txt) = if self.mt5_connected {
                (pal.ok_fg, lang.pick([
                    "Online",
                    "Çevrimiçi",
                    "Online",
                    "En ligne",
                    "En línea",
                    "Online",
                    "Online",
                    "ऑनलाइन",
                    "В сети",
                    "آن لائن",
                ]))
            } else {
                (pal.err_fg, lang.pick([
                    "Offline",
                    "Çevrimdışı",
                    "Offline",
                    "Hors ligne",
                    "Sin conexión",
                    "Offline",
                    "Offline",
                    "ऑफ़लाइन",
                    "Не в сети",
                    "آف لائن",
                ]))
            };
            ui.colored_label(col, RichText::new(txt).strong());
        });
        ui.separator();

        if self.multi_slots.is_empty() {
            ui.weak(s.accounts.no_terminals_hint);
            return;
        }

        self.sync_account_order();
        let primary_exe = self.primary_terminal_exe();
        let ordered_indices = self.ordered_multi_slot_indices();
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.lock_account_order, s.accounts.lock_account_order);
            if ui.checkbox(&mut self.hide_mt5_windows, s.settings.hide_mt5_windows).changed() {
                self.last_mt5_hide_sweep = None;
                self.sync_mt5_window_visibility();
            }
        });
        let locked = self.lock_account_order;
        let mut switch_to_exe: Option<String> = None;
        let mut toggle_mt5_vis: Option<(String, bool)> = None;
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
                                        (pal.ok_fg, slot.active_bridge.label())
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
                                if self.hide_mt5_windows {
                                    let key = slot.exe_path.to_ascii_lowercase();
                                    let shown = self.shown_mt5_overrides.contains(&key);
                                    let btn_lbl = if shown {
                                        lang.pick([
                                            "Hide MT5",
                                            "MT5 Gizle",
                                            "MT5 ausblenden",
                                            "Masquer MT5",
                                            "Ocultar MT5",
                                            "Nascondi MT5",
                                            "Ocultar MT5",
                                            "MT5 छिपाएँ",
                                            "Скрыть MT5",
                                            "MT5 چھپائیں",
                                        ])
                                    } else {
                                        lang.pick([
                                            "Show MT5",
                                            "MT5 Göster",
                                            "MT5 anzeigen",
                                            "Afficher MT5",
                                            "Mostrar MT5",
                                            "Mostra MT5",
                                            "Mostrar MT5",
                                            "MT5 दिखाएँ",
                                            "Показать MT5",
                                            "MT5 دکھائیں",
                                        ])
                                    };
                                    if ui.small_button(btn_lbl).clicked() {
                                        toggle_mt5_vis = Some((key, !shown));
                                    }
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
        if let Some((key, show)) = toggle_mt5_vis {
            if show {
                self.shown_mt5_overrides.insert(key);
            } else {
                self.shown_mt5_overrides.remove(&key);
            }
            self.last_mt5_hide_sweep = None;
            self.sync_mt5_window_visibility();
        }
        if let Some(exe) = switch_to_exe {
            self.set_primary_terminal(exe);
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
        let got = crate::worker::startup_launch_exes(BridgeMode::NativeBridge, "c:/A/terminal64.exe", &on);
        assert_eq!(got, vec!["c:/A/terminal64.exe"]); // enabled dup of main collapsed, disabled skipped
        let (off, _) = effective_sync_config(false, false, &m);
        assert!(crate::worker::startup_launch_exes(BridgeMode::NativeBridge, "", &off).is_empty());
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
