//! In-process Copy Trader engine and UI integration.
//! Runs the `copy_trader` engine inside Advanced Meta UI's own process and embeds
//! its UI in an in-app `egui::Window` — no separate OS process or tray icon is spawned.

use std::time::{Duration, Instant};

use eframe::egui;

use super::AdvancedMetaApp;

#[derive(Debug, Clone)]
pub(super) struct CopyTraderStatusView {
    pub running: bool,
    pub status_text: String,
    pub bridge_type: String,
    pub master_login: i64,
    pub master_balance: f64,
    pub master_equity: f64,
    pub master_currency: String,
    pub copier_login: i64,
    pub copier_balance: f64,
    pub copier_equity: f64,
    pub copier_currency: String,
    pub master_positions_count: usize,
    pub master_orders_count: usize,
    pub active_copied_count: usize,
}

impl AdvancedMetaApp {
    /// Marks Copy Trader active and schedules starting its in-process engine on the next frame.
    pub(super) fn activate_copy_trader(&mut self) {
        self.copy_trader_activated = true;
        self.pending_copy_trader_start = true;
        self.push_log(
            "CopyTrader",
            crate::i18n::copy_trader_activated_msg(self.language),
            true,
            false,
        );
    }

    pub(super) fn deactivate_copy_trader(&mut self) {
        self.copy_trader_activated = false;
        self.pending_copy_trader_start = false;
        self.copy_trader_panel.stop();
        self.copy_trader_status = None;
        self.push_log(
            "CopyTrader",
            crate::i18n::copy_trader_deactivated_msg(self.language),
            true,
            false,
        );
    }

    pub(super) fn show_copy_trader_window(&mut self) {
        self.show_copy_trader_window = true;
    }

    /// Reads the live Copy Trader snapshot directly from in-process memory.
    pub(super) fn poll_copy_trader_status(&mut self) {
        if !self.copy_trader_activated && !self.copy_trader_panel.is_running() {
            return;
        }
        if self.last_copy_trader_poll_at.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_copy_trader_poll_at = Instant::now();
        let snap = self.copy_trader_panel.snapshot_view();
        let lang = self.copy_trader_panel.language();
        self.copy_trader_status = Some(CopyTraderStatusView {
            running: snap.running,
            status_text: snap.status_text,
            bridge_type: snap.bridge_type.label_lang(lang).to_string(),
            master_login: snap.master_account.login,
            master_balance: snap.master_account.balance,
            master_equity: snap.master_account.equity,
            master_currency: snap.master_account.currency,
            copier_login: snap.copier_account.login,
            copier_balance: snap.copier_account.balance,
            copier_equity: snap.copier_account.equity,
            copier_currency: snap.copier_account.currency,
            master_positions_count: snap.master_positions_count,
            master_orders_count: snap.master_orders_count,
            active_copied_count: snap.active_copied_count,
        });
    }

    pub(super) fn render_copy_trader_window(&mut self, ctx: &egui::Context) {
        if self.pending_copy_trader_start {
            self.pending_copy_trader_start = false;
            self.copy_trader_panel.start(ctx);
        }
        if !self.show_copy_trader_window {
            return;
        }
        let mut open = self.show_copy_trader_window;
        egui::Window::new("Copy Trader")
            .id(egui::Id::NULL.with("copy_trader_modal"))
            .open(&mut open)
            .default_size([860.0, 620.0])
            .resizable(true)
            .show(ctx, |ui| {
                self.copy_trader_panel.render_ui(ui, ctx, None);
            });
        self.show_copy_trader_window = open;
    }
}
