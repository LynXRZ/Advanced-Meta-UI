use crate::i18n::{
    alert_triggered_mail_subject, alert_triggered_msg, connected_account_mail_body,
    connected_account_msg, multi_log_tag, order_executed_subject, order_rejected_subject,
    order_result_msg,
};
use crate::indicators::{
    infer_digits, merge_latest_bars, merge_tick_into_bars, prepend_historical_bars,
};
use crate::multi_account::MultiEvent;
use crate::protocol::{daily_ref, DriverCommand, DriverEvent};

use super::notifications::{NotificationKind, NotificationSeverity};
use super::side_panels::save_alerts;
use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn drain_bg_fired_alarms(&mut self) {
        let fired_list = self.worker.take_fired_alarms();
        if fired_list.is_empty() {
            return;
        }
        let lang = self.language;
        let tag = self.s().tags.alert;
        let from = self.s().events.price_alert_mail_from;
        for f in fired_list {
            if let Some(a) = self.alerts.iter_mut().find(|a| a.id == f.alert_id) {
                a.enabled = false;
                a.hits += 1;
                a.condition = f.condition;
                a.last_triggered = f.triggered_at.clone();
            }
            if f.focus_chart {
                self.pending_focus_alarm_symbol = Some(f.symbol.clone());
            }
            let msg = alert_triggered_msg(lang, &f.symbol, f.condition.label(lang), f.value, f.bid, f.ask);
            self.push_log(tag, msg.clone(), true, false);
            let sev = match f.priority {
                1 => NotificationSeverity::Error,
                2 => NotificationSeverity::Warning,
                _ => NotificationSeverity::Info,
            };
            self.notify(
                NotificationKind::PriceAlarm {
                    alert_id: f.alert_id,
                    symbol: f.symbol.clone(),
                    priority: f.priority,
                },
                sev,
                f.symbol.clone(),
                msg.clone(),
                f.note.clone(),
                Some(f.symbol.clone()),
                12,
            );
            let body = if f.note.is_empty() {
                msg
            } else {
                let note_lbl = lang.pick([
                    "Note",
                    "Not",
                    "Notiz",
                    "Note",
                    "Nota",
                    "Nota",
                    "Nota",
                    "नोट",
                    "Заметка",
                    "نوٹ",
                ]);
                format!("{msg}\n{note_lbl}: {}", f.note)
            };
            self.push_mail(from, alert_triggered_mail_subject(lang, &f.symbol), body);
        }
        save_alerts(&self.alerts);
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
                        self.history_fetched_once = false;
                        self.last_positions_count = 0;
                    }
                }
                DriverEvent::Hello(h) => {
                    self.mt5_connected = true;
                    self.terminal_switching = false;
                    self.mt5_wait_dismissed = false;
                    self.unavailable_symbols.clear();
                    if self.hello.as_ref().is_some_and(|prev| prev.account != h.account) {
                        self.bar_cache.clear();
                    }
                    let bridge_tag = self.active_primary_bridge.label();
                    let msg = if self.hide_sensitive_info {
                        format!("Connected ({}, {bridge_tag})", h.trade_mode)
                    } else {
                        connected_account_msg(lang, h.account, &h.broker, &h.trade_mode, bridge_tag)
                    };
                    let tag = self.s().tags.mt5_ipc;
                    self.push_log(tag, msg.clone(), true, false);
                    if !self.hide_sensitive_info {
                        self.push_mail(
                            &h.broker,
                            msg,
                            connected_account_mail_body(lang, &h.server, &h.currency, h.leverage, &h.terminal_path),
                        );
                    }
                    let dst_exe = self.active_terminal_exe();
                    let dst_login = h.account;
                    let dst_symbols = h.symbols.clone();
                    let (prev_exe, prev_login) = self
                        .prev_terminal_for_remap
                        .take()
                        .unwrap_or_default();
                    self.hello = Some(h);
                    if !dst_symbols.is_empty() {
                        let resolve_on_broker = |sym: &str| -> Option<String> {
                            if let Some(exact) = dst_symbols.iter().find(|s| s.eq_ignore_ascii_case(sym)) {
                                return (exact != sym).then(|| exact.clone());
                            }
                            let direct = crate::mt5_pipe::resolve_symbol_for_account(sym, &dst_symbols);
                            if let Some(found) = dst_symbols.iter().find(|s| s.eq_ignore_ascii_case(&direct)) {
                                return Some(found.clone());
                            }
                            crate::multi_account::resolve_pair_match_for_target(
                                &self.saved_pair_matches,
                                (!prev_exe.is_empty()).then_some(prev_exe.as_str()),
                                prev_login,
                                &dst_exe,
                                dst_login,
                                sym,
                                &dst_symbols,
                            )
                        };
                        for pane in &mut self.panes {
                            if let Some(new_sym) = resolve_on_broker(&pane.symbol) {
                                pane.symbol = new_sym;
                                pane.digits = infer_digits(&pane.symbol, None);
                                pane.bars.clear();
                            }
                        }
                        for tab in &mut self.chart_tabs {
                            for pane in &mut tab.panes {
                                if let Some(new_sym) = resolve_on_broker(&pane.symbol) {
                                    pane.symbol = new_sym;
                                    pane.digits = infer_digits(&pane.symbol, None);
                                    pane.bars.clear();
                                }
                            }
                        }
                        for w in &mut self.watchlist {
                            if let Some(new_sym) = resolve_on_broker(w) {
                                *w = new_sym;
                            }
                        }
                    }
                    for pane in &mut self.panes {
                        pane.has_more_history = true;
                        pane.loading_history = false;
                        pane.pending_bars_req = None;
                        pane.bars_error = None;
                        pane.empty_retry = None;
                        pane.empty_retry_count = 0;
                    }
                    self.sync_subscriptions();
                    self.request_all_pane_bars();
                    if !self.history_fetched_once {
                        self.history_fetched_once = true;
                        let req_id = self.next_req_id("chart-hist");
                        self.worker.send(&DriverCommand::GetHistory {
                            request_id: req_id,
                            days: self.history_days,
                        });
                    }
                }
                DriverEvent::Account(a) => {
                    if !self.terminal_switching {
                        self.account = Some(a);
                    }
                }
                DriverEvent::Tick(t) => {
                    if self.terminal_switching {
                        continue;
                    }
                    if t.time_msc > 0 {
                        let tick_sec = t.time_msc / 1000;
                        let cur = self.current_server_now_sec();
                        if self.server_clock_ref.is_none() || tick_sec > cur || (cur - tick_sec).abs() > 5 {
                            self.server_clock_ref = Some((tick_sec, std::time::Instant::now()));
                        }
                    }
                    for pane in &mut self.panes {
                        if pane.symbol.eq_ignore_ascii_case(&t.symbol) && !pane.bars.is_empty() {
                            merge_tick_into_bars(&mut pane.bars, t.bid, t.volume, t.time_msc, pane.timeframe);
                        }
                    }
                    self.ticks.insert(t.symbol.clone(), t);
                }
                DriverEvent::Bars {
                    request_id,
                    symbol,
                    timeframe,
                    digits,
                    start_pos,
                    has_more,
                    bars,
                    ..
                } => {
                    if timeframe == "D1" && start_pos == 0 {
                        if let Some(ref_price) = daily_ref(&bars) {
                            self.daily_ref_prices.insert(symbol.clone(), ref_price);
                        }
                    }
                    let mut auto_backfill: Vec<(usize, u32)> = Vec::new();
                    for (idx, pane) in self.panes.iter_mut().enumerate() {
                        if pane.symbol == symbol && pane.timeframe.as_str() == timeframe {
                            if start_pos == 0
                                && !request_id.is_empty()
                                && request_id.starts_with("bars-")
                                && pane
                                    .pending_bars_req
                                    .as_ref()
                                    .is_some_and(|(id, _)| id != &request_id)
                            {
                                continue;
                            }
                            pane.digits = infer_digits(&symbol, Some(digits));
                            let was_empty = pane.bars.is_empty();
                            let mut history_exhausted = false;
                            let mut added_hist = 0usize;
                            if start_pos > 0 {
                                added_hist = prepend_historical_bars(&mut pane.bars, bars.clone());
                                if added_hist == 0 || !has_more {
                                    history_exhausted = true;
                                } else {
                                    pane.has_more_history = true;
                                }
                            } else {
                                merge_latest_bars(&mut pane.bars, bars.clone());
                                if was_empty {
                                    pane.has_more_history = has_more;
                                }
                                pane.last_verified_bucket = bars.last().map(|b| b.time);
                            }
                            if !pane.bars.is_empty() {
                                if self.bar_cache.len() >= 24 {
                                    self.bar_cache.clear();
                                }
                                self.bar_cache.insert(
                                    (pane.symbol.clone(), pane.timeframe),
                                    (pane.bars.clone(), pane.digits),
                                );
                            }
                            pane.pending_bars_req = None;
                            pane.bars_error = None;
                            if !pane.bars.is_empty() {
                                pane.empty_retry = None;
                                pane.empty_retry_count = 0;
                            } else if start_pos == 0 {
                                super::pane::schedule_empty_retry(
                                    &mut pane.empty_retry,
                                    &mut pane.empty_retry_count,
                                    std::time::Instant::now(),
                                );
                            }

                            if history_exhausted {
                                pane.has_more_history = false;
                                pane.loading_history = false;
                                pane.gap_retry = None;
                                pane.gap_retry_count = 0;
                            } else if pane.gap_retry.is_none() {
                                pane.loading_history = false;
                                pane.gap_retry_count = 0;
                            }
                            if !pane.loading_history
                                && pane.has_more_history
                                && pane.gap_retry.is_none()
                                && !pane.bars.is_empty()
                                && pane.bars.len() < 2000
                                && (was_empty || (start_pos > 0 && added_hist > 0))
                            {
                                let sp = pane.bars.len().saturating_sub(10) as u32;
                                if !auto_backfill.iter().any(|&(_, s)| s == sp) {
                                    pane.last_history_req_at = std::time::Instant::now();
                                    pane.loading_history = true;
                                    auto_backfill.push((idx, sp));
                                }
                            }
                        }
                        // Magnifier fetch for this pane's lower timeframe (initial or older backfill).
                        if pane.symbol == symbol
                            && pane.magnifier_timeframe.is_some_and(|t| t.as_str() == timeframe)
                        {
                            if start_pos == 0 {
                                pane.magnifier_bars = bars.clone();
                            } else {
                                prepend_historical_bars(&mut pane.magnifier_bars, bars.clone());
                            }
                            pane.magnifier_loading = false;
                        }
                    }
                    for (idx, sp) in auto_backfill {
                        self.request_pane_bars(idx, sp);
                    }
                }
                DriverEvent::Positions { items } => {
                    if self.terminal_switching {
                        continue;
                    }
                    let count_changed = items.len() != self.last_positions_count;
                    self.last_positions_count = items.len();
                    self.positions = items;
                    let acct_key = self.selected_terminal.to_ascii_lowercase();
                    self.sync_account_initial_risk(&acct_key, true);
                    if count_changed {
                        self.agenda.invalidate();
                    }
                    if count_changed && self.history_fetched_once {
                        let req_id = self.next_req_id("chart-hist");
                        self.worker.send(&DriverCommand::GetHistory {
                            request_id: req_id,
                            days: self.history_days,
                        });
                    }
                }
                DriverEvent::Orders { items } => {
                    if !self.terminal_switching {
                        self.orders = items;
                        let acct_key = self.selected_terminal.to_ascii_lowercase();
                        self.sync_account_initial_risk(&acct_key, true);
                    }
                }
                DriverEvent::Exposure { items } => {
                    if !self.terminal_switching {
                        self.exposure = items;
                    }
                }
                DriverEvent::History { request_id, deals, orders } => {
                    if self.terminal_switching {
                        continue;
                    }
                    if request_id.starts_with("agenda-") {
                        self.agenda.on_history(&request_id, deals);
                    } else if request_id.starts_with("guardian-") {
                        if self.guardian_state.pending_guardian_req_id.as_deref()
                            == Some(request_id.as_str())
                        {
                            self.handle_guardian_history(deals);
                        }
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
                    let subj = if ok {
                        order_executed_subject(lang, ticket)
                    } else {
                        order_rejected_subject(lang, retcode)
                    };
                    self.push_log(trade_tag, summary.clone(), ok, !ok);
                    self.notify(
                        NotificationKind::Trade,
                        if ok {
                            NotificationSeverity::Success
                        } else {
                            NotificationSeverity::Error
                        },
                        subj.clone(),
                        summary.clone(),
                        "",
                        None,
                        8,
                    );
                    self.push_mail(
                        self.s().events.trade_execution_mail_subject,
                        subj,
                        summary,
                    );
                    if self.alarm_sound {
                        if ok {
                            crate::sound::play_order_executed_sound();
                        } else {
                            crate::sound::play_sl_hit_sound();
                        }
                    }
                    if ok {
                        let req_id = self.next_req_id("chart-hist");
                        self.worker.send(&DriverCommand::GetHistory {
                            request_id: req_id,
                            days: self.history_days,
                        });
                    } else if is_algo_trading_disabled_msg(&comment) {
                        self.show_algo_trading_warning = true;
                    }
                }
                DriverEvent::Error {
                    request_id,
                    message,
                } => {
                    for pane in &mut self.panes {
                        let matches_pane = !request_id.is_empty()
                            && pane
                                .pending_bars_req
                                .as_ref()
                                .is_some_and(|(id, _)| id == &request_id);
                        if request_id.is_empty() || matches_pane {
                            pane.loading_history = false;
                            pane.magnifier_loading = false;
                        }
                        if matches_pane {
                            pane.bars_error = Some(message.clone());
                            pane.pending_bars_req = None;
                            if pane.bars.is_empty() && self.mt5_connected {
                                super::pane::schedule_empty_retry(
                                    &mut pane.empty_retry,
                                    &mut pane.empty_retry_count,
                                    std::time::Instant::now(),
                                );
                            }
                        }
                    }
                    self.agenda.on_error(&request_id);
                    if request_id.is_empty() || request_id.starts_with("hist") {
                        self.history_loading = false;
                    }
                    if request_id.is_empty() || request_id.starts_with("news") {
                        self.news_loading = false;
                    }
                    if request_id.is_empty() || request_id.starts_with("cal") {
                        self.calendar_loading = false;
                    }
                    let worker_tag = self.s().tags.worker;
                    let is_pipe_boot = !self.mt5_connected
                        && message.starts_with("NativeBridge pipe failed:");
                    let is_sym_unavail = message.contains("status=-4")
                        || message.contains("symbol info unavailable")
                        || message.contains("symbol_not_found");
                    let suppress_toast = is_pipe_boot || is_sym_unavail;
                    self.push_log(worker_tag, message.clone(), false, !suppress_toast);
                    if !suppress_toast {
                        self.notify(
                            NotificationKind::System,
                            NotificationSeverity::Error,
                            worker_tag,
                            message,
                            "",
                            None,
                            8,
                        );
                    }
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
                DriverEvent::DailyRef { symbol, ref_price } => {
                    self.daily_ref_prices.insert(symbol, ref_price);
                }
                DriverEvent::SymbolUnavailable { symbol } => {
                    self.symbol_spec_pending.remove(&symbol);
                    if self.unavailable_symbols.insert(symbol.clone()) {
                        let target_price = self
                            .ticks
                            .get(&symbol)
                            .map(|t| 0.5 * (t.bid + t.ask))
                            .filter(|&p| p > 0.0)
                            .or_else(|| {
                                self.panes
                                    .iter()
                                    .find(|p| p.symbol == symbol)
                                    .and_then(|p| p.bars.last().map(|b| b.close))
                                    .filter(|&p| p > 0.0)
                            });
                        self.symbol_scan_ui = super::SymbolScanUiState {
                            open: true,
                            missing_symbol: symbol,
                            target_price,
                            confirmed_prompt: false,
                            scanning: false,
                            filter: String::new(),
                            selected_symbol: None,
                            candidates: Vec::new(),
                            error: None,
                        };
                    }
                }
                DriverEvent::BrokerSymbolScanResult {
                    missing_symbol,
                    target_price,
                    candidates,
                    error,
                } => {
                    if self.symbol_scan_ui.missing_symbol == missing_symbol {
                        self.symbol_scan_ui.scanning = false;
                        self.symbol_scan_ui.target_price = target_price;
                        self.symbol_scan_ui.selected_symbol =
                            candidates.first().map(|c| c.symbol.clone());
                        self.symbol_scan_ui.candidates = candidates;
                        self.symbol_scan_ui.error = error;
                    }
                }
                DriverEvent::Pong { .. } => {}
            }
        }
    }

    fn sync_account_initial_risk(&mut self, acct_key: &str, from_viewed: bool) {
        if acct_key.is_empty() {
            return;
        }
        let mut active = std::collections::HashSet::new();
        if from_viewed {
            for p in &self.positions {
                active.insert(p.ticket);
                if p.sl > 0.0 {
                    let d = (p.open_price - p.sl).abs();
                    if d > 1e-12 {
                        self.initial_risk_by_account_ticket
                            .entry((acct_key.to_string(), p.ticket))
                            .or_insert(d);
                    }
                }
            }
            for o in &self.orders {
                active.insert(o.ticket);
                if o.sl > 0.0 {
                    let d = (o.price - o.sl).abs();
                    if d > 1e-12 {
                        self.initial_risk_by_account_ticket
                            .entry((acct_key.to_string(), o.ticket))
                            .or_insert(d);
                    }
                }
            }
        }
        self.initial_risk_by_account_ticket
            .retain(|(k, t), _| k != acct_key || active.contains(t));
    }

    pub(super) fn drain_multi_events(&mut self) {
        let lang = self.language;
        while let Ok(ev) = self.multi_bridge.event_rx.try_recv() {
            match ev {
                MultiEvent::Snapshot(slots) => {
                    for s in &slots {
                        self.multi_enabled.entry(s.exe_path.clone()).or_insert(true);
                        if s.connected && s.terminal_connected {
                            let acct_key = s.exe_path.to_ascii_lowercase();
                            let mut active = std::collections::HashSet::new();
                            for p in &s.positions {
                                let t = p.ticket as u64;
                                active.insert(t);
                                if p.sl > 0.0 {
                                    let d = (p.open_price - p.sl).abs();
                                    if d > 1e-12 {
                                        self.initial_risk_by_account_ticket
                                            .entry((acct_key.clone(), t))
                                            .or_insert(d);
                                    }
                                }
                            }
                            for o in &s.orders {
                                let t = o.ticket as u64;
                                active.insert(t);
                                if o.sl > 0.0 {
                                    let d = (o.open_price - o.sl).abs();
                                    if d > 1e-12 {
                                        self.initial_risk_by_account_ticket
                                            .entry((acct_key.clone(), t))
                                            .or_insert(d);
                                    }
                                }
                            }
                            self.initial_risk_by_account_ticket
                                .retain(|(k, t), _| k != &acct_key || active.contains(t));
                        }
                    }
                    self.multi_slots = slots;
                }
                MultiEvent::BatchLog { title, results } => {
                    for (idx, r) in results.into_iter().enumerate() {
                        if !r.ok && is_algo_trading_disabled_msg(&r.message) {
                            self.show_algo_trading_warning = true;
                        }
                        if self.hide_sensitive_info {
                            // Results skip terminals, so number by slot; `idx` only if the slot is gone.
                            let slot_idx = self.multi_slots.iter().position(|s| s.label == r.label);
                            let label = format!("Terminal {}", slot_idx.unwrap_or(idx) + 1);
                            let status = if r.ok { "OK" } else { "Failed" };
                            self.push_log(
                                &multi_log_tag(lang, &label),
                                format!("{title}: {status}"),
                                r.ok,
                                !r.ok,
                            );
                        } else {
                            self.push_log(
                                &multi_log_tag(lang, &r.label),
                                format!("{title}: {}", r.message),
                                r.ok,
                                !r.ok,
                            );
                        }
                    }
                }
                MultiEvent::ConfirmedLinks(links) => {
                    for mut link in links {
                        link.ensure_hash();
                        let dup = self.manual_ticket_links.iter().any(|l| {
                            l.primary_exe.eq_ignore_ascii_case(&link.primary_exe)
                                && l.primary_ticket == link.primary_ticket
                                && l.target_exe.eq_ignore_ascii_case(&link.target_exe)
                                && l.target_ticket == link.target_ticket
                        });
                        if !dup {
                            self.manual_ticket_links.push(link);
                        }
                    }
                }
                MultiEvent::PairMatchScanPartial {
                    exe_a,
                    exe_b,
                    candidates,
                    progress,
                } => {
                    let is_auto = self.pair_match_ui.auto_scan_active.as_ref().is_some_and(
                        |(aa, ab, _, _)| {
                            aa.eq_ignore_ascii_case(&exe_a) && ab.eq_ignore_ascii_case(&exe_b)
                        },
                    );
                    if is_auto {
                        self.pair_match_ui.auto_scan_progress = progress.clone();
                    }
                    if self.pair_match_ui.exe_a.eq_ignore_ascii_case(&exe_a)
                        && self.pair_match_ui.exe_b.eq_ignore_ascii_case(&exe_b)
                    {
                        self.pair_match_ui.candidates = candidates;
                        self.pair_match_ui.progress_text = progress;
                    }
                }
                MultiEvent::PairMatchScanResult {
                    exe_a,
                    exe_b,
                    candidates,
                    error,
                } => {
                    self.pair_match_ui.scanning = false;
                    self.pair_match_ui.progress_text = None;
                    let is_auto = self.pair_match_ui.auto_scan_active.as_ref().is_some_and(
                        |(aa, ab, _, _)| {
                            aa.eq_ignore_ascii_case(&exe_a) && ab.eq_ignore_ascii_case(&exe_b)
                        },
                    );
                    if is_auto {
                        self.pair_match_ui.auto_scan_progress = None;
                        let (_, _, login_a, login_b) =
                            self.pair_match_ui.auto_scan_active.take().unwrap();
                        if error.is_some() {
                            let hash = crate::multi_account::compute_account_pair_hash(login_a, login_b);
                            self.pair_match_ui.auto_scan_failed.push((std::time::Instant::now(), hash));
                        } else if login_a > 0 && login_b > 0 {
                            crate::multi_account::replace_matches_for_pair(
                                &mut self.saved_pair_matches,
                                &exe_a,
                                login_a,
                                &exe_b,
                                login_b,
                                &candidates,
                            );
                            crate::multi_account::save_pair_matches(&self.saved_pair_matches);
                            self.multi_bridge.send(
                                crate::multi_account::MultiCommand::SetPairMatches(
                                    self.saved_pair_matches.clone(),
                                ),
                            );
                            self.worker.send(&crate::protocol::DriverCommand::ReloadPairMatches);
                        }
                    }
                    let same_ui_pair = self.pair_match_ui.exe_a.eq_ignore_ascii_case(&exe_a)
                        && self.pair_match_ui.exe_b.eq_ignore_ascii_case(&exe_b);
                    if !is_auto || !self.pair_match_ui.open || same_ui_pair {
                        self.pair_match_ui.exe_a = exe_a;
                        self.pair_match_ui.exe_b = exe_b;
                        self.pair_match_ui.candidates = candidates;
                        self.pair_match_ui.error = error;
                        self.pair_match_ui.last_price_refresh = Some(std::time::Instant::now());
                    }
                }
                MultiEvent::PairMatchPricesUpdated {
                    exe_a,
                    exe_b,
                    quotes,
                } => {
                    if self.pair_match_ui.exe_a.eq_ignore_ascii_case(&exe_a)
                        && self.pair_match_ui.exe_b.eq_ignore_ascii_case(&exe_b)
                    {
                        for (sa, sb, ba, aa, bb, ab) in quotes {
                            if let Some(c) = self.pair_match_ui.candidates.iter_mut().find(|c| {
                                c.sym_a.eq_ignore_ascii_case(&sa)
                                    && c.sym_b.eq_ignore_ascii_case(&sb)
                            }) {
                                c.bid_a = ba;
                                c.ask_a = aa;
                                c.bid_b = bb;
                                c.ask_b = ab;
                                let mid_a = (ba + aa) * 0.5;
                                let mid_b = (bb + ab) * 0.5;
                                let denom = mid_a.max(mid_b);
                                if denom > 0.0 {
                                    c.price_diff_pct = (mid_a - mid_b).abs() / denom;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn is_algo_trading_disabled_msg(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("auto-trading disabled")
        || lower.contains("autotrading disabled")
        || lower.contains("enable algo trading")
        || lower.contains("10027")
}
