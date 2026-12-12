use crate::i18n::{
    alert_triggered_mail_subject, alert_triggered_msg, connected_account_mail_body,
    connected_account_msg, multi_log_tag, order_executed_subject, order_rejected_subject,
    order_result_msg,
};
use crate::indicators::{
    find_suspicious_gap, infer_digits, merge_latest_bars, merge_tick_into_bars, prepend_historical_bars,
};
use crate::multi_account::MultiEvent;
use crate::protocol::{DriverEvent, TickItem};
use crate::sound;
use crate::toolbox::AlertCondition;

use super::side_panels::save_alerts;
use super::{clock_now, AdvancedMetaApp};

impl AdvancedMetaApp {
    pub(super) fn evaluate_alerts(&mut self, tick: &TickItem) {
        let lang = self.language;
        let mut triggered = Vec::new();
        let spread = tick.ask - tick.bid;
        for alert in &mut self.alerts {
            if !alert.enabled || alert.symbol != tick.symbol {
                continue;
            }
            let hit = match alert.condition {
                AlertCondition::BidGte => tick.bid >= alert.value,
                AlertCondition::BidLte => tick.bid <= alert.value,
                AlertCondition::AskGte => tick.ask >= alert.value,
                AlertCondition::AskLte => tick.ask <= alert.value,
                AlertCondition::SpreadGte => spread >= alert.value,
            };
            if hit {
                alert.enabled = false;
                alert.hits += 1;
                alert.last_triggered = clock_now();
                triggered.push((
                    alert.symbol.clone(),
                    alert.condition.label(),
                    alert.value,
                    alert.note.clone(),
                ));
            }
        }
        if !triggered.is_empty() {
            if self.alarm_sound {
                sound::play_alarm_sound();
            }
            save_alerts(&self.alerts);
            let tag = self.s().tags.alert;
            let from = self.s().events.price_alert_mail_from;
            for (sym, cond, val, note) in triggered {
                let msg = alert_triggered_msg(lang, &sym, cond, val, tick.bid, tick.ask);
                self.push_log(tag, msg.clone(), true, false);
                let body = if note.is_empty() {
                    msg
                } else {
                    let note_lbl = match lang {
                        crate::i18n::Language::English => "Note",
                        crate::i18n::Language::Turkish => "Not",
                    };
                    format!("{msg}\n{note_lbl}: {note}")
                };
                self.push_mail(from, alert_triggered_mail_subject(lang, &sym), body);
            }
        }
    }

    pub(super) fn drain_worker_events(&mut self) {
        let lang = self.language;
        while let Ok(ev) = self.worker.event_rx.try_recv() {
            match ev {
                DriverEvent::IpcStatus {
                    connected,
                    active_bridge,
                    ..
                } => {
                    self.mt5_connected = connected;
                    self.active_primary_bridge = active_bridge;
                    if !connected {
                        self.hello = None;
                        self.account = None;
                        self.positions.clear();
                        self.orders.clear();
                        self.exposure.clear();
                    }
                }
                DriverEvent::Hello(h) => {
                    self.mt5_connected = true;
                    let bridge_tag = self.active_primary_bridge.label();
                    let msg = connected_account_msg(lang, h.account, &h.broker, &h.trade_mode, bridge_tag);
                    let tag = self.s().tags.mt5_ipc;
                    self.push_log(tag, msg.clone(), true, false);
                    self.push_mail(
                        &h.broker,
                        msg,
                        connected_account_mail_body(lang, &h.server, &h.currency, h.leverage, &h.terminal_path),
                    );
                    self.hello = Some(h);
                    for pane in &mut self.panes {
                        pane.has_more_history = true;
                        pane.loading_history = false;
                        pane.pending_bars_req = None;
                        pane.bars_error = None;
                    }
                    self.sync_subscriptions();
                    self.request_all_pane_bars();
                }
                DriverEvent::Account(a) => {
                    self.account = Some(a);
                }
                DriverEvent::Tick(t) => {
                    if t.time_msc > 0 {
                        let tick_sec = t.time_msc / 1000;
                        let cur = self.current_server_now_sec();
                        if self.server_clock_ref.is_none() || tick_sec > cur || (cur - tick_sec).abs() > 5 {
                            self.server_clock_ref = Some((tick_sec, std::time::Instant::now()));
                        }
                    }
                    self.evaluate_alerts(&t);
                    for pane in &mut self.panes {
                        if pane.symbol == t.symbol && !pane.bars.is_empty() {
                            merge_tick_into_bars(
                                &mut pane.bars,
                                t.bid,
                                t.volume,
                                t.time_msc,
                                pane.timeframe,
                            );
                        }
                    }
                    self.ticks.insert(t.symbol.clone(), t);
                }
                DriverEvent::Bars {
                    symbol,
                    timeframe,
                    digits,
                    start_pos,
                    has_more,
                    bars,
                    ..
                } => {
                    const MAX_GAP_RETRIES: u32 = 2;
                    const GAP_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(2);
                    for pane in &mut self.panes {
                        if pane.symbol == symbol && pane.timeframe.as_str() == timeframe {
                            pane.digits = infer_digits(&symbol, Some(digits));
                            // Either an internal hole inside this chunk, or (for a
                            // historical start_pos>0 fetch) it coming back
                            // empty/claiming no more history -- both are most
                            // likely MT5 still finishing its background history
                            // sync rather than a real gap/end of history, so both
                            // get the same bounded self-healing retry below
                            // instead of being trusted outright.
                            let mut suspicious = find_suspicious_gap(&bars, pane.timeframe);
                            if start_pos > 0 {
                                let added = prepend_historical_bars(&mut pane.bars, bars.clone());
                                if added == 0 || !has_more {
                                    suspicious = true;
                                } else {
                                    pane.has_more_history = true;
                                }
                            } else {
                                merge_latest_bars(&mut pane.bars, bars.clone());
                                pane.has_more_history = has_more;
                            }
                            pane.loading_history = false;
                            pane.pending_bars_req = None;
                            pane.bars_error = None;

                            // Re-request once the deadline passes, so a transient
                            // sync-in-progress hiccup self-heals without needing
                            // the user to switch timeframe/symbol to force a
                            // refetch. Bounded so a real, lasting gap/closure/end
                            // of history doesn't get retried forever -- once the
                            // budget runs out, a historical fetch's "no more"
                            // claim is finally trusted.
                            if suspicious {
                                if pane.gap_retry_count < MAX_GAP_RETRIES && pane.gap_retry.is_none() {
                                    pane.gap_retry =
                                        Some((std::time::Instant::now() + GAP_RETRY_DELAY, start_pos > 0));
                                    pane.gap_retry_count += 1;
                                    pane.loading_history = true;
                                } else if start_pos > 0 {
                                    pane.has_more_history = false;
                                }
                            } else {
                                pane.gap_retry_count = 0;
                            }
                        }
                        // Magnifier fetch for this pane's lower timeframe (a separate
                        // GetBars request/response, matched the same way as the main
                        // bars above -- by symbol+timeframe, not request_id).
                        if pane.symbol == symbol
                            && pane.magnifier_timeframe.is_some_and(|t| t.as_str() == timeframe)
                        {
                            pane.magnifier_bars = bars.clone();
                            pane.magnifier_loading = false;
                        }
                    }
                }
                DriverEvent::Positions { items } => self.positions = items,
                DriverEvent::Orders { items } => self.orders = items,
                DriverEvent::Exposure { items } => self.exposure = items,
                DriverEvent::History { request_id, deals, orders } => {
                    if request_id.starts_with("guardian-") {
                        self.handle_guardian_history(deals);
                    } else {
                        self.history_deals = deals;
                        self.history_orders = orders;
                        self.history_loading = false;
                    }
                }
                DriverEvent::News { items, error, .. } => {
                    self.news = items;
                    self.news_error = error;
                    self.news_loading = false;
                }
                DriverEvent::Calendar { items, error, .. } => {
                    self.calendar = items;
                    self.calendar_error = error;
                    self.calendar_loading = false;
                }
                DriverEvent::Codebase { items, .. } => {
                    self.codebase = items;
                }
                DriverEvent::TerminalLogs {
                    experts, journal, ..
                } => {
                    self.experts_logs = experts;
                    self.journal_logs = journal;
                }
                DriverEvent::TradeResult {
                    ok,
                    retcode,
                    deal,
                    order,
                    price,
                    comment,
                    ..
                } => {
                    let ticket = if order > 0 { order } else { deal };
                    let summary = order_result_msg(lang, ticket, &comment, retcode, price);
                    let trade_tag = self.s().tags.trade;
                    self.push_log(trade_tag, summary.clone(), ok, !ok);
                    self.push_mail(
                        self.s().events.trade_execution_mail_subject,
                        if ok {
                            order_executed_subject(lang, ticket)
                        } else {
                            order_rejected_subject(lang, retcode)
                        },
                        summary,
                    );
                }
                DriverEvent::Error {
                    request_id,
                    message,
                } => {
                    for pane in &mut self.panes {
                        pane.loading_history = false;
                        if !request_id.is_empty()
                            && pane
                                .pending_bars_req
                                .as_ref()
                                .is_some_and(|(id, _)| id == &request_id)
                        {
                            pane.bars_error = Some(message.clone());
                            pane.pending_bars_req = None;
                        }
                    }
                    self.history_loading = false;
                    let worker_tag = self.s().tags.worker;
                    self.push_log(worker_tag, message, false, true);
                }
                DriverEvent::SymbolSpec {
                    symbol,
                    digits,
                    tick_value,
                    tick_size,
                    volume_min,
                    volume_max,
                    volume_step,
                    ..
                } => {
                    self.symbol_spec_pending.remove(&symbol);
                    self.symbol_specs.insert(
                        symbol,
                        super::SymbolSpecCached {
                            digits,
                            tick_value,
                            tick_size,
                            volume_min,
                            volume_max,
                            volume_step,
                        },
                    );
                }
                DriverEvent::Pong { .. } => {}
            }
        }
    }

    pub(super) fn drain_multi_events(&mut self) {
        let lang = self.language;
        while let Ok(ev) = self.multi_bridge.event_rx.try_recv() {
            match ev {
                MultiEvent::Snapshot(slots) => {
                    for s in &slots {
                        self.multi_enabled.entry(s.exe_path.clone()).or_insert(true);
                    }
                    self.multi_slots = slots;
                }
                MultiEvent::BatchLog { title, results } => {
                    for r in results {
                        self.push_log(
                            &multi_log_tag(lang, &r.label),
                            format!("{title}: {}", r.message),
                            r.ok,
                            !r.ok,
                        );
                    }
                }
            }
        }
    }
}
