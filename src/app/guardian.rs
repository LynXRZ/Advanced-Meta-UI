use std::collections::HashSet;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate};
use eframe::egui::{self, RichText};

use crate::config::{GuardianLimitMode, GuardianMode};
use crate::protocol::{DriverCommand, HistoryDealItem};
use crate::theme::ThemePalette;

use super::AdvancedMetaApp;

/// Runtime-only Guardian state -- not persisted (unlike `GuardianConfig`, which
/// holds the user's settings). Rebuilt/derived every frame from the account
/// snapshot and the periodic Guardian history poll.
#[derive(Debug, Clone, Default)]
pub(super) struct GuardianRuntimeState {
    pub(super) day_start_balance: Option<f64>,
    pub(super) day_start_date: Option<NaiveDate>,
    pub(super) realized_pnl_today: f64,
    pub(super) seen_deal_tickets: HashSet<u64>,
    pub(super) cooldown_until: Option<Instant>,
    pub(super) last_guardian_poll_at: Option<Instant>,
    pub(super) breaches: Vec<GuardianBreach>,
}

/// A currently-active Guardian breach, used both for the right-drawer status
/// readout and to build the `guardian_block_reason()` message.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum GuardianBreach {
    DailyLoss { limit: f64, current: f64 },
    DailyDrawdown { limit: f64, current: f64 },
    Cooldown { remaining_secs: i64 },
}

impl GuardianBreach {
    fn describe(&self) -> String {
        match self {
            GuardianBreach::DailyLoss { limit, current } => {
                format!("daily loss limit reached (${current:.2} / ${limit:.2} limit)")
            }
            GuardianBreach::DailyDrawdown { limit, current } => {
                format!("daily drawdown limit reached (${current:.2} / ${limit:.2} limit)")
            }
            GuardianBreach::Cooldown { remaining_secs } => {
                let mins = ((*remaining_secs).max(0) + 59) / 60;
                format!("post-win cooldown active ({mins}m remaining)")
            }
        }
    }
}

/// Resolves a `GuardianLimitMode` against a reference balance into a dollar
/// amount. Pure/free function so it's trivially unit-testable.
fn resolve_limit_dollar(mode: GuardianLimitMode, reference_balance: f64) -> f64 {
    match mode {
        GuardianLimitMode::Percent(p) => reference_balance * p / 100.0,
        GuardianLimitMode::Dollar(d) => d,
    }
}

/// Sums the net realized P&L (`profit + commission + swap`) of every closing
/// deal in `deals`. Treats anything that isn't a pure opening ("IN") entry as
/// closing (covers MT5's "IN/OUT" partial-close entry too), since only
/// closing deals carry realized P&L -- opening deals have `profit == 0.0`
/// anyway, but this stays defensive about it.
fn sum_net_realized_pnl(deals: &[HistoryDealItem]) -> f64 {
    deals
        .iter()
        .filter(|d| d.entry != "IN")
        .map(|d| d.profit + d.commission + d.swap)
        .sum()
}

/// Whether `current` has crossed `limit`. A non-positive limit means the
/// limit is effectively off (e.g. a user-entered 0), so it never breaches.
fn check_breach(current: f64, limit: f64) -> bool {
    limit > 0.0 && current >= limit
}

impl AdvancedMetaApp {
    /// Once-per-frame, self-throttled Guardian tick: handles local-day rollover,
    /// sends the periodic background history poll (used to detect realized P&L
    /// and broker-side closes), and recomputes the current breach list.
    pub(super) fn poll_guardian(&mut self) {
        let today = Local::now().date_naive();
        if self.guardian_state.day_start_date != Some(today) {
            self.guardian_state.day_start_date = Some(today);
            self.guardian_state.realized_pnl_today = 0.0;
            self.guardian_state.seen_deal_tickets.clear();
            self.guardian_state.cooldown_until = None;
            // `day_start_balance` is deliberately NOT reset here -- it's
            // recomputed below from `current_balance - realized_pnl_today`
            // every poll, so the rollover plus a fresh history fetch (which
            // will come back with zero deals for the new day) naturally
            // settles on the correct value.
        }

        let should_send = self.guardian_config.enabled
            && self.mt5_connected
            && self
                .guardian_state
                .last_guardian_poll_at
                .map(|at| at.elapsed() >= Duration::from_secs(30))
                .unwrap_or(true);
        if should_send {
            self.guardian_state.last_guardian_poll_at = Some(Instant::now());
            let request_id = self.next_req_id("guardian");
            self.worker.send(&DriverCommand::GetHistory { request_id, days: 0 });
        }

        self.guardian_state.day_start_balance = self
            .account
            .as_ref()
            .map(|a| a.balance - self.guardian_state.realized_pnl_today);

        self.recompute_guardian_breaches();
    }

    /// Routes a Guardian-tagged `DriverEvent::History` response: recomputes
    /// today's realized P&L and detects newly-seen winning closes to
    /// start/extend the cooldown. Does NOT touch `history_deals`/`history_orders`
    /// -- those stay owned by the Toolbox's History tab poll.
    pub(super) fn handle_guardian_history(&mut self, deals: Vec<HistoryDealItem>) {
        self.guardian_state.realized_pnl_today = sum_net_realized_pnl(&deals);
        let cooldown_minutes = self.guardian_config.cooldown_minutes.max(1) as u64;
        for deal in &deals {
            let is_new = self.guardian_state.seen_deal_tickets.insert(deal.ticket);
            if !is_new {
                continue;
            }
            if deal.entry == "OUT" && self.guardian_config.cooldown_enabled {
                let net = deal.profit + deal.commission + deal.swap;
                if net > 0.0 {
                    self.guardian_state.cooldown_until =
                        Some(Instant::now() + Duration::from_secs(cooldown_minutes * 60));
                }
            }
        }
    }

    fn recompute_guardian_breaches(&mut self) {
        let mut breaches = Vec::new();
        if !self.guardian_config.enabled {
            self.guardian_state.breaches = breaches;
            return;
        }
        let cfg = self.guardian_config;
        if let Some(account) = &self.account {
            let reference_balance = self.guardian_state.day_start_balance.unwrap_or(account.balance);
            if cfg.daily_loss_enabled {
                let limit = resolve_limit_dollar(cfg.daily_loss_mode, reference_balance);
                let current = -self.guardian_state.realized_pnl_today;
                if check_breach(current, limit) {
                    breaches.push(GuardianBreach::DailyLoss { limit, current });
                }
            }
            if cfg.daily_drawdown_enabled {
                let limit = resolve_limit_dollar(cfg.daily_drawdown_mode, reference_balance);
                let current = reference_balance - account.equity;
                if check_breach(current, limit) {
                    breaches.push(GuardianBreach::DailyDrawdown { limit, current });
                }
            }
        }
        if cfg.cooldown_enabled {
            if let Some(until) = self.guardian_state.cooldown_until {
                let now = Instant::now();
                if until > now {
                    let remaining_secs = until.saturating_duration_since(now).as_secs() as i64;
                    breaches.push(GuardianBreach::Cooldown { remaining_secs });
                } else {
                    self.guardian_state.cooldown_until = None;
                }
            }
        }
        self.guardian_state.breaches = breaches;
    }

    /// `None` unless Guardian is enabled, in Block mode, and currently breached.
    /// Every order-placement path (Order Ticket, Setup Tool, broadcast) calls
    /// this once, at the top, before doing any work.
    pub(super) fn guardian_block_reason(&self) -> Option<String> {
        if !self.guardian_config.enabled || self.guardian_config.mode != GuardianMode::Block {
            return None;
        }
        if self.guardian_state.breaches.is_empty() {
            return None;
        }
        let parts: Vec<String> = self.guardian_state.breaches.iter().map(GuardianBreach::describe).collect();
        Some(format!("Guardian: {}", parts.join("; ")))
    }

    pub(super) fn render_right_guardian(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);

        ui.checkbox(&mut self.guardian_config.enabled, "Enable Guardian");
        ui.horizontal(|ui| {
            ui.label("Mode:");
            if ui
                .selectable_label(self.guardian_config.mode == GuardianMode::Warning, "Warning")
                .on_hover_text("Shows a breach but doesn't stop trading")
                .clicked()
            {
                self.guardian_config.mode = GuardianMode::Warning;
            }
            if ui
                .selectable_label(self.guardian_config.mode == GuardianMode::Block, "Block")
                .on_hover_text("Refuses to submit new orders while breached")
                .clicked()
            {
                self.guardian_config.mode = GuardianMode::Block;
            }
        });
        ui.add_space(4.0);
        ui.separator();

        if !self.guardian_config.enabled {
            ui.weak("Guardian is disabled.");
        } else if self.guardian_state.breaches.is_empty() {
            ui.colored_label(pal.ok_fg, "All clear");
        } else if self.guardian_config.mode == GuardianMode::Block {
            ui.colored_label(pal.err_fg, "Blocked:");
            for b in &self.guardian_state.breaches {
                ui.colored_label(pal.err_fg, format!("  - {}", b.describe()));
            }
        } else {
            ui.colored_label(pal.warn_fg, "Warning:");
            for b in &self.guardian_state.breaches {
                ui.colored_label(pal.warn_fg, format!("  - {}", b.describe()));
            }
        }
        ui.separator();

        let reference_balance = self
            .guardian_state
            .day_start_balance
            .or_else(|| self.account.as_ref().map(|a| a.balance));

        // --- Daily Loss Limit ---
        ui.label(RichText::new("Daily Loss Limit").strong());
        ui.checkbox(&mut self.guardian_config.daily_loss_enabled, "Enabled");
        ui.horizontal(|ui| {
            if ui.selectable_label(self.guardian_config.daily_loss_mode.is_percent(), "%").clicked() {
                self.guardian_config.daily_loss_mode =
                    GuardianLimitMode::Percent(self.guardian_config.daily_loss_mode.value());
            }
            if ui.selectable_label(!self.guardian_config.daily_loss_mode.is_percent(), "$").clicked() {
                self.guardian_config.daily_loss_mode =
                    GuardianLimitMode::Dollar(self.guardian_config.daily_loss_mode.value());
            }
            let mut val = self.guardian_config.daily_loss_mode.value();
            if ui
                .add(egui::DragValue::new(&mut val).speed(0.1).range(0.0..=1_000_000.0))
                .changed()
            {
                let val = val.max(0.0);
                self.guardian_config.daily_loss_mode = self.guardian_config.daily_loss_mode.with_value(val);
                self.guardian_config.daily_loss_value = val;
            }
        });
        if let Some(reference) = reference_balance {
            let limit = resolve_limit_dollar(self.guardian_config.daily_loss_mode, reference);
            let current = -self.guardian_state.realized_pnl_today;
            ui.weak(format!("Realized today: ${current:.2}  (limit ${limit:.2})"));
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Daily Floating Drawdown Limit ---
        ui.label(RichText::new("Daily Floating Drawdown").strong());
        ui.checkbox(&mut self.guardian_config.daily_drawdown_enabled, "Enabled");
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.guardian_config.daily_drawdown_mode.is_percent(), "%")
                .clicked()
            {
                self.guardian_config.daily_drawdown_mode =
                    GuardianLimitMode::Percent(self.guardian_config.daily_drawdown_mode.value());
            }
            if ui
                .selectable_label(!self.guardian_config.daily_drawdown_mode.is_percent(), "$")
                .clicked()
            {
                self.guardian_config.daily_drawdown_mode =
                    GuardianLimitMode::Dollar(self.guardian_config.daily_drawdown_mode.value());
            }
            let mut val = self.guardian_config.daily_drawdown_mode.value();
            if ui
                .add(egui::DragValue::new(&mut val).speed(0.1).range(0.0..=1_000_000.0))
                .changed()
            {
                let val = val.max(0.0);
                self.guardian_config.daily_drawdown_mode =
                    self.guardian_config.daily_drawdown_mode.with_value(val);
                self.guardian_config.daily_drawdown_value = val;
            }
        });
        if let (Some(reference), Some(account)) = (reference_balance, &self.account) {
            let limit = resolve_limit_dollar(self.guardian_config.daily_drawdown_mode, reference);
            let current = reference - account.equity;
            ui.weak(format!("Floating drawdown: ${current:.2}  (limit ${limit:.2})"));
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Post-Win Cooldown ---
        ui.label(RichText::new("Post-Win Cooldown").strong());
        ui.checkbox(&mut self.guardian_config.cooldown_enabled, "Enabled");
        ui.horizontal(|ui| {
            ui.label("Minutes:");
            ui.add(egui::DragValue::new(&mut self.guardian_config.cooldown_minutes).range(1..=1440));
        });
        if let Some(until) = self.guardian_state.cooldown_until {
            let now = Instant::now();
            if until > now {
                let remaining = until.saturating_duration_since(now).as_secs();
                ui.colored_label(
                    pal.warn_fg,
                    format!("Cooldown active, {}m {}s remaining", remaining / 60, remaining % 60),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deal(ticket: u64, entry: &str, profit: f64, commission: f64, swap: f64) -> HistoryDealItem {
        HistoryDealItem {
            ticket,
            order: ticket,
            time: 0,
            symbol: "EURUSD".into(),
            deal_type: "BUY".into(),
            entry: entry.into(),
            volume: 0.1,
            price: 1.1,
            commission,
            swap,
            profit,
            fee: 0.0,
            comment: String::new(),
        }
    }

    #[test]
    fn resolve_limit_dollar_percent_scales_with_reference_balance() {
        assert!((resolve_limit_dollar(GuardianLimitMode::Percent(5.0), 10_000.0) - 500.0).abs() < 1e-9);
        assert!((resolve_limit_dollar(GuardianLimitMode::Percent(10.0), 2_000.0) - 200.0).abs() < 1e-9);
        assert!((resolve_limit_dollar(GuardianLimitMode::Percent(0.0), 2_000.0) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn resolve_limit_dollar_dollar_ignores_reference_balance() {
        assert!((resolve_limit_dollar(GuardianLimitMode::Dollar(150.0), 10_000.0) - 150.0).abs() < 1e-9);
        assert!((resolve_limit_dollar(GuardianLimitMode::Dollar(150.0), 1.0) - 150.0).abs() < 1e-9);
    }

    #[test]
    fn sum_net_realized_pnl_all_wins() {
        let deals = vec![
            deal(1, "OUT", 50.0, -1.0, 0.0),
            deal(2, "OUT", 30.0, -1.0, -0.5),
        ];
        assert!((sum_net_realized_pnl(&deals) - 77.5).abs() < 1e-9);
    }

    #[test]
    fn sum_net_realized_pnl_all_losses() {
        let deals = vec![deal(1, "OUT", -80.0, -1.0, 0.0), deal(2, "OUT", -20.0, -1.0, 0.0)];
        assert!((sum_net_realized_pnl(&deals) - -102.0).abs() < 1e-9);
    }

    #[test]
    fn sum_net_realized_pnl_mixed_and_excludes_in_entries() {
        let deals = vec![
            deal(1, "IN", 0.0, -1.0, 0.0),  // opening deal: excluded even though it has a fee
            deal(2, "OUT", 100.0, -2.0, 0.0),
            deal(3, "OUT", -40.0, -2.0, -0.3),
        ];
        // IN deal excluded: only -1.0 commission would otherwise count.
        let expected = (100.0 - 2.0) + (-40.0 - 2.0 - 0.3);
        assert!((sum_net_realized_pnl(&deals) - expected).abs() < 1e-9);
    }

    #[test]
    fn sum_net_realized_pnl_partial_close_in_out_counts_as_closing() {
        let deals = vec![deal(1, "IN_OUT", 15.0, -0.5, 0.0)];
        assert!((sum_net_realized_pnl(&deals) - 14.5).abs() < 1e-9);
    }

    #[test]
    fn check_breach_threshold_crossing() {
        assert!(!check_breach(99.99, 100.0));
        assert!(check_breach(100.0, 100.0));
        assert!(check_breach(150.0, 100.0));
        // A non-positive limit means the check is effectively off.
        assert!(!check_breach(1_000_000.0, 0.0));
        assert!(!check_breach(1_000_000.0, -5.0));
    }
}
