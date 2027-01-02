use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate, TimeZone};
use eframe::egui::{self, RichText};

use crate::config::{GuardianConfig, GuardianLimitMode, GuardianMode};
use crate::i18n::{
    closing_position_msg, cooldown_active_line, cooldown_breach_desc, daily_drawdown_breach_desc,
    daily_drawdown_breach_desc_masked, daily_loss_breach_desc, daily_loss_breach_desc_masked,
    floating_drawdown_line, floating_drawdown_line_masked, guardian_block_reason_msg, no_sl_countdown_line,
    no_sl_warning_msg, realized_today_line, realized_today_line_masked, sl_reverted_msg,
    terminal_display_label, Language,
};
use crate::mt5_pipe::{normalize_lot, resolve_symbol_for_account, PipeOrder, PipePosition, POS_TYPE_BUY};
use crate::multi_account::{resolve_pair_match_for_accounts, BroadcastLotMode, MultiCommand};
use crate::protocol::{DriverCommand, HistoryDealItem, OrderItem, PositionItem};
use crate::theme::ThemePalette;
use crate::toolbox::ToolboxAction;

use super::{AdvancedMetaApp, SymbolSpecCached};

/// Grace period given to a stop-loss-less open position before Guardian closes it,
/// when `require_sl_enabled` is on. Fixed rather than configurable -- "about 1 minute."
const REQUIRE_SL_GRACE: Duration = Duration::from_secs(60);

/// Minimum spacing between repeated `ModifyPosition` reverts for the same ticket,
/// so a slow broker round-trip doesn't cause a flood of redundant modify requests.
const SL_REVERT_DEBOUNCE: Duration = Duration::from_secs(3);

/// Minimum spacing between repeated `ClosePosition` retries if a broker
/// rejects or requotes a Guardian close.
const CLOSE_RETRY_BACKOFF: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default)]
pub(super) struct SlotGuardianState {
    pub(super) label: String,
    pub(super) day_start_balance: Option<f64>,
    /// `exe|login` the day-start balance belongs to, so an account switch re-latches it.
    pub(super) day_start_key: String,
    pub(super) breaches: Vec<GuardianBreach>,
    pub(super) approved_sl: HashMap<u64, f64>,
    pub(super) no_sl_warned_at: HashMap<u64, Instant>,
    pub(super) close_requested: HashMap<u64, Instant>,
    pub(super) sl_revert_sent_at: HashMap<u64, Instant>,
    pub(super) order_cancel_requested: HashMap<u64, Instant>,
}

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
    pub(super) last_position_count: usize,
    pub(super) breaches: Vec<GuardianBreach>,
    /// Last Guardian-approved stop-loss per open position ticket (protect-SL rule).
    pub(super) approved_sl: HashMap<u64, f64>,
    /// When a currently SL-less position's close-in-60s grace period started.
    pub(super) no_sl_warned_at: HashMap<u64, Instant>,
    /// Tickets a close was last requested for -- allows retry after backoff if rejected.
    pub(super) close_requested: HashMap<u64, Instant>,
    /// Pending orders a cancel was last requested for -- same retry backoff as closes.
    pub(super) order_cancel_requested: HashMap<u64, Instant>,
    /// Last time an SL revert was sent for a ticket -- debounces repeated reverts.
    pub(super) sl_revert_sent_at: HashMap<u64, Instant>,
    /// Last Guardian-tagged `GetHistory` request ID awaiting a response, so stale
    /// history replies from a previous terminal are ignored after switching.
    pub(super) pending_guardian_req_id: Option<String>,
    /// Per-multi-slot Guardian runtime state (keyed by lowercase `exe_path`).
    pub(super) slot_states: HashMap<String, SlotGuardianState>,
    /// Secondary day-start balances, persisted across restarts. Loaded on first use.
    pub(super) slot_day_starts: Option<DayStarts>,
}

/// `exe|login` -> (local date, balance at first sight that day).
type DayStarts = HashMap<String, (String, f64)>;

fn day_starts_file_path() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = std::path::PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("guardian_day_start.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_guardian_day_start.json")
}

/// Returns today's stored balance for `key`, or latches `balance` (second value `true`: needs saving).
fn latch_day_start(map: &mut DayStarts, key: &str, today: &str, balance: f64) -> (f64, bool) {
    if let Some((date, stored)) = map.get(key) {
        if date == today {
            return (*stored, false);
        }
    }
    map.insert(key.to_string(), (today.to_string(), balance));
    (balance, true)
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
    /// `hidden` masks away the dollar figures for the panel's live status
    /// readout under Hide Sensitive Info; `guardian_block_reason()`'s log
    /// message always passes `false` since logs show full detail elsewhere
    /// in this codebase too.
    fn describe(&self, lang: Language, hidden: bool) -> String {
        match self {
            GuardianBreach::DailyLoss { limit, current } => {
                if hidden {
                    daily_loss_breach_desc_masked(lang).to_string()
                } else {
                    daily_loss_breach_desc(lang, *current, *limit)
                }
            }
            GuardianBreach::DailyDrawdown { limit, current } => {
                if hidden {
                    daily_drawdown_breach_desc_masked(lang).to_string()
                } else {
                    daily_drawdown_breach_desc(lang, *current, *limit)
                }
            }
            GuardianBreach::Cooldown { remaining_secs } => {
                let mins = ((*remaining_secs).max(0) + 59) / 60;
                cooldown_breach_desc(lang, mins)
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

/// Whether a deal falls on local day `today`. MT5 stamps deals with the broker's
/// wall clock (`server_offset` seconds ahead of UTC), same as agenda's `local_day`.
fn deal_is_today(d: &HistoryDealItem, server_offset: i64, today: NaiveDate) -> bool {
    Local
        .timestamp_opt(d.time - server_offset, 0)
        .earliest()
        .is_some_and(|t| t.date_naive() == today)
}

/// Net P&L (`profit + commission + swap`) of the BUY/SELL deals in `deals`,
/// opening ones included: brokers charge commission on entry, which already
/// left the balance, so skipping it makes `balance - realized` (the day-start
/// balance) too high and shows a phantom drawdown. Balance/credit ops are excluded.
fn sum_net_realized_pnl<'a>(deals: impl IntoIterator<Item = &'a HistoryDealItem>) -> f64 {
    deals
        .into_iter()
        .filter(|d| matches!(d.deal_type.as_str(), "BUY" | "SELL"))
        .map(|d| d.profit + d.commission + d.swap)
        .sum()
}

/// Deposits/withdrawals/credit etc. (everything that isn't BUY/SELL); they move
/// the balance without being trading P&L, so the day-start balance must back them out.
fn sum_balance_ops<'a>(deals: impl IntoIterator<Item = &'a HistoryDealItem>) -> f64 {
    deals
        .into_iter()
        .filter(|d| !matches!(d.deal_type.as_str(), "BUY" | "SELL"))
        .map(|d| d.profit)
        .sum()
}

/// Whether `current` has crossed `limit`. A non-positive limit means the
/// limit is effectively off (e.g. a user-entered 0), so it never breaches.
fn check_breach(current: f64, limit: f64) -> bool {
    limit > 0.0 && current >= limit
}

/// How much of the post-win cooldown is still outstanding for a deal that closed at
/// `deal_time` (unix seconds), anchored to when the deal actually closed rather than
/// to whenever Guardian happens to notice it. Without this, an app restart (or simply
/// enabling Guardian) well after an earlier win today would restart a *fresh*
/// full-length cooldown counted from "now", even though most or all of the cooldown
/// window had already elapsed. Returns `None` if the cooldown for this deal is
/// already fully spent.
fn cooldown_candidate(
    deal_time: i64,
    now_unix: i64,
    now_instant: Instant,
    cooldown_minutes: u64,
) -> Option<Instant> {
    let elapsed_secs = (now_unix - deal_time).max(0) as u64;
    let total_secs = cooldown_minutes * 60;
    if elapsed_secs >= total_secs {
        return None;
    }
    Some(now_instant + Duration::from_secs(total_secs - elapsed_secs))
}

/// Pure breach-computation core of `recompute_guardian_breaches`: given the
/// account's current equity (if known), today's realized P&L, and any active
/// cooldown, decides which breaches are currently active -- independently, so
/// more than one can be true at once (e.g. Daily Loss AND Daily Drawdown
/// together). Doesn't touch `self`, so it's directly testable with fabricated
/// inputs and an injected clock.
fn compute_breaches(
    cfg: &GuardianConfig,
    account_equity: Option<f64>,
    reference_balance: f64,
    realized_pnl_today: f64,
    cooldown_until: Option<Instant>,
    now: Instant,
) -> Vec<GuardianBreach> {
    let mut breaches = Vec::new();
    if let Some(equity) = account_equity {
        if cfg.daily_loss_enabled {
            let limit = resolve_limit_dollar(cfg.daily_loss_mode, reference_balance);
            let current = -realized_pnl_today;
            if check_breach(current, limit) {
                breaches.push(GuardianBreach::DailyLoss { limit, current });
            }
        }
        // Zero equity is an account that hasn't loaded yet, not a total loss.
        if cfg.daily_drawdown_enabled && equity > 0.0 {
            let limit = resolve_limit_dollar(cfg.daily_drawdown_mode, reference_balance);
            let current = reference_balance - equity;
            if check_breach(current, limit) {
                breaches.push(GuardianBreach::DailyDrawdown { limit, current });
            }
        }
    }
    if cfg.cooldown_enabled {
        if let Some(until) = cooldown_until {
            if until > now {
                let remaining_secs = until.saturating_duration_since(now).as_secs() as i64;
                breaches.push(GuardianBreach::Cooldown { remaining_secs });
            }
        }
    }
    breaches
}

/// Whether the current breach list is severe enough to trigger active
/// enforcement (closing positions) in Block mode. A Cooldown-only breach still
/// blocks new orders via `guardian_block_reason`, but doesn't by itself close
/// anything that's already open.
fn breach_triggers_closure(breaches: &[GuardianBreach]) -> bool {
    breaches
        .iter()
        .any(|b| matches!(b, GuardianBreach::DailyLoss { .. } | GuardianBreach::DailyDrawdown { .. }))
}

/// Remaining daily risk budget in account currency (minimum of remaining daily
/// drawdown and remaining daily loss), or `None` when Guardian Block mode /
/// max-risk-per-trade / limits are not active.
pub(super) fn remaining_daily_budget(
    cfg: &GuardianConfig,
    equity: Option<f64>,
    reference_balance: f64,
    realized_pnl: f64,
    floating_pnl: f64,
) -> Option<f64> {
    if !cfg.enabled
        || cfg.mode != GuardianMode::Block
        || !cfg.max_risk_per_trade_enabled
        || reference_balance <= 0.0
    {
        return None;
    }
    let mut min_rem: Option<f64> = None;
    if cfg.daily_drawdown_enabled {
        let limit_dd = resolve_limit_dollar(cfg.daily_drawdown_mode, reference_balance);
        // Negative when in profit: open SL risk is measured from current price, so the
        // headroom has to include the profit that risk would give back.
        let cur_dd = equity.filter(|&eq| eq > 0.0).map(|eq| reference_balance - eq).unwrap_or(0.0);
        let rem_dd = (limit_dd - cur_dd).max(0.0);
        min_rem = Some(min_rem.map_or(rem_dd, |m| m.min(rem_dd)));
    }
    if cfg.daily_loss_enabled {
        let limit_loss = resolve_limit_dollar(cfg.daily_loss_mode, reference_balance);
        let rem_loss = (limit_loss + realized_pnl + floating_pnl).max(0.0);
        min_rem = Some(min_rem.map_or(rem_loss, |m| m.min(rem_loss)));
    }
    min_rem
}

/// Estimates the dollar SL risk of a market or pending order (`None` if SL or spec is missing).
pub(super) fn estimate_trade_sl_risk_usd(
    side_or_type: &str,
    entry_price: f64,
    sl: f64,
    volume: f64,
    tick_value: f64,
    tick_size: f64,
) -> Option<f64> {
    if sl <= 0.0 || entry_price <= 0.0 || volume <= 0.0 || tick_value <= 0.0 || tick_size <= 0.0 {
        return None;
    }
    let is_buy = side_or_type.to_ascii_uppercase().contains("BUY");
    let loss_dist = if is_buy {
        (entry_price - sl).max(0.0)
    } else {
        (sl - entry_price).max(0.0)
    };
    Some((loss_dist / tick_size) * tick_value * volume)
}

/// SL risk an open position still carries: from the current price, since the move from
/// the open price is already in equity/floating P&L and would be counted twice.
fn position_sl_risk(pos: &PositionItem, tick_value: f64, tick_size: f64) -> Option<f64> {
    let price = if pos.current_price > 0.0 { pos.current_price } else { pos.open_price };
    estimate_trade_sl_risk_usd(&pos.side, price, pos.sl, pos.volume, tick_value, tick_size)
}

/// Total SL risk already committed by open positions and pending orders.
/// `spec_for` supplies `(tick_value, tick_size)` for items that don't carry their own.
// shortcut: legs with no SL or no symbol spec count as 0; the no-SL rules deal with those.
fn open_and_pending_sl_risk(
    positions: &[PositionItem],
    orders: &[OrderItem],
    spec_for: impl Fn(&str) -> (f64, f64),
) -> f64 {
    let pick = |tv: f64, ts: f64, sym: &str| if tv > 0.0 && ts > 0.0 { (tv, ts) } else { spec_for(sym) };
    let open: f64 = positions
        .iter()
        .filter_map(|p| {
            let (tv, ts) = pick(p.tick_value, p.tick_size, &p.symbol);
            position_sl_risk(p, tv, ts)
        })
        .sum();
    let pending: f64 = orders
        .iter()
        .filter_map(|o| {
            let (tv, ts) = pick(o.tick_value, o.tick_size, &o.symbol);
            estimate_trade_sl_risk_usd(&o.order_type, o.price, o.sl, o.volume, tv, ts)
        })
        .sum();
    open + pending
}

fn lookup_spec(
    specs: &HashMap<String, SymbolSpecCached>,
    positions: &[PositionItem],
    symbol: &str,
) -> (f64, f64) {
    specs
        .get(symbol)
        .map(|s| (s.tick_value, s.tick_size))
        .filter(|&(tv, ts)| tv > 0.0 && ts > 0.0)
        .or_else(|| {
            positions
                .iter()
                .find(|p| p.symbol == symbol && p.tick_value > 0.0 && p.tick_size > 0.0)
                .map(|p| (p.tick_value, p.tick_size))
        })
        .unwrap_or((0.0, 0.0))
}

fn slot_position_item(p: &PipePosition) -> PositionItem {
    PositionItem {
        ticket: p.ticket as u64,
        symbol: p.symbol.clone(),
        side: if p.pos_type == POS_TYPE_BUY { "BUY" } else { "SELL" }.into(),
        volume: p.volume,
        open_price: p.open_price,
        current_price: p.current_price,
        sl: p.sl,
        tp: p.tp,
        profit: p.profit,
        swap: p.swap,
        comment: p.comment.clone(),
        open_time: p.open_time,
        tick_value: 0.0,
        tick_size: 0.0,
    }
}

fn slot_order_item(o: &PipeOrder) -> OrderItem {
    OrderItem {
        ticket: o.ticket as u64,
        symbol: o.symbol.clone(),
        order_type: if o.ord_type % 2 == 0 { "BUY" } else { "SELL" }.into(),
        volume: o.volume,
        price: o.open_price,
        sl: o.sl,
        tp: o.tp,
        time_setup: o.setup_time,
        comment: o.comment.clone(),
        tick_value: 0.0,
        tick_size: 0.0,
    }
}

/// `true` (and records `now`) when `ticket` hasn't been requested within `CLOSE_RETRY_BACKOFF`.
fn claim_retry(requested: &mut HashMap<u64, Instant>, ticket: u64, now: Instant) -> bool {
    if requested.get(&ticket).is_some_and(|at| now.duration_since(*at) < CLOSE_RETRY_BACKOFF) {
        return false;
    }
    requested.insert(ticket, now);
    true
}

/// Why a pending order must be cancelled, or `None` to leave it alone.
fn order_cancel_reason(
    order: &OrderItem,
    cfg: &GuardianConfig,
    breached: bool,
    budget: Option<f64>,
    (tick_value, tick_size): (f64, f64),
) -> Option<String> {
    if breached {
        return Some("daily limit breached".into());
    }
    if cfg.max_risk_per_trade_enabled && order.sl == 0.0 {
        return Some("no stop-loss".into());
    }
    let budget = budget?;
    let risk = estimate_trade_sl_risk_usd(&order.order_type, order.price, order.sl, order.volume, tick_value, tick_size)?;
    (risk > budget + 0.01).then(|| format!("SL risk ${risk:.2} exceeds remaining daily limit ${budget:.2}"))
}

/// Whether a position's stop-loss got riskier: removed entirely (`0.0`), or moved
/// further from entry in the direction that increases potential loss. `side` is
/// MT5's `"BUY"`/`"SELL"` convention. A tightened (safer) SL, or an unchanged one,
/// is not "worse".
fn sl_is_worse(side: &str, approved: f64, new: f64) -> bool {
    if new == 0.0 {
        return true;
    }
    const EPS: f64 = 1e-7;
    if side.eq_ignore_ascii_case("BUY") {
        new + EPS < approved
    } else {
        new - EPS > approved
    }
}

/// Why Guardian decided to close a position, purely for the log message.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CloseReason {
    Breach,
    NoStopLoss,
}

/// Pure decision core of Guardian's active enforcement: given the current open
/// positions, config, and breach state, decides what to close/revert/warn about.
/// Mutates `approved_sl`/`no_sl_warned_at` (the only state that needs to persist
/// across polls) but does nothing network- or UI-related -- that's left to the
/// caller, which is what makes this trivially unit-testable with fabricated
/// `PositionItem`s and an injected `now`.
#[derive(Debug, Default, PartialEq)]
struct EnforcementPlan {
    to_close: Vec<(u64, CloseReason)>,
    to_revert: Vec<(u64, f64, f64)>, // (ticket, sl, tp)
    new_no_sl_warnings: Vec<u64>,
}

fn plan_guardian_enforcement(
    positions: &[PositionItem],
    cfg: &GuardianConfig,
    breached: bool,
    now: Instant,
    approved_sl: &mut HashMap<u64, f64>,
    no_sl_warned_at: &mut HashMap<u64, Instant>,
) -> EnforcementPlan {
    let mut plan = EnforcementPlan::default();
    for pos in positions {
        if breached {
            plan.to_close.push((pos.ticket, CloseReason::Breach));
            continue;
        }

        if pos.sl == 0.0 {
            // Prefer restoring a known-good SL immediately over just starting
            // the require-SL countdown, if one was ever approved for this ticket.
            if cfg.protect_sl_enabled {
                if let Some(&approved) = approved_sl.get(&pos.ticket) {
                    plan.to_revert.push((pos.ticket, approved, pos.tp));
                    continue;
                }
            }
            if cfg.require_sl_enabled {
                let is_new = !no_sl_warned_at.contains_key(&pos.ticket);
                let warned_at = *no_sl_warned_at.entry(pos.ticket).or_insert(now);
                if now.duration_since(warned_at) >= REQUIRE_SL_GRACE {
                    plan.to_close.push((pos.ticket, CloseReason::NoStopLoss));
                } else if is_new {
                    plan.new_no_sl_warnings.push(pos.ticket);
                }
            }
            continue;
        }

        // SL is present and non-zero: cancel any pending no-SL grace timer.
        no_sl_warned_at.remove(&pos.ticket);

        if !cfg.protect_sl_enabled {
            continue;
        }
        match approved_sl.get(&pos.ticket).copied() {
            None => {
                approved_sl.insert(pos.ticket, pos.sl);
            }
            Some(approved) => {
                if sl_is_worse(&pos.side, approved, pos.sl) {
                    plan.to_revert.push((pos.ticket, approved, pos.tp));
                }
            }
        }
    }
    plan
}

/// Guarded Accounts only ever receive Guardian SL actions while Guardian itself is enabled.
fn multi_slot_guardian_active(cfg: &GuardianConfig) -> bool {
    cfg.enabled && cfg.monitor_multi_accounts
}

impl AdvancedMetaApp {
    pub(super) fn is_account_guarded(&self, exe_path: &str) -> bool {
        self.guardian_accounts
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(exe_path))
            .map(|(_, v)| *v)
            .unwrap_or(true)
    }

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
            self.guardian_state.last_guardian_poll_at = None;
            self.guardian_state.day_start_balance = None;
            for slot_st in self.guardian_state.slot_states.values_mut() {
                slot_st.day_start_balance = None;
            }
        }

        // Trigger an immediate history poll if an open position just closed so
        // `realized_pnl_today` updates without waiting up to 30s.
        let pos_count = self.positions.len();
        let position_closed = pos_count < self.guardian_state.last_position_count;
        self.guardian_state.last_position_count = pos_count;

        let should_send = self.guardian_config.enabled
            && self.mt5_connected
            && (position_closed
                || self
                    .guardian_state
                    .last_guardian_poll_at
                    .map(|at| at.elapsed() >= Duration::from_secs(30))
                    .unwrap_or(true));
        if should_send {
            self.guardian_state.last_guardian_poll_at = Some(Instant::now());
            let request_id = self.next_req_id("guardian");
            self.guardian_state.pending_guardian_req_id = Some(request_id.clone());
            self.worker.send(&DriverCommand::GetHistory { request_id, days: 0 });
        }

        // day_start_balance is only latched once today's history arrives (handle_guardian_history);
        // until then readers fall back to the current balance.

        self.recompute_guardian_breaches();
        if self.mt5_connected && !self.terminal_switching && self.account.is_some() {
            self.enforce_guardian_actions();
        }
        self.poll_multi_slot_guardian();
    }

    fn poll_multi_slot_guardian(&mut self) {
        if !multi_slot_guardian_active(&self.guardian_config) {
            self.guardian_state.slot_states.clear();
            return;
        }
        let primary_exe = self.active_terminal_exe();
        let now = Instant::now();
        let lang = self.language;
        let tag = self.s().tags.guardian;
        let close_reason_breach = self.s().guardian.close_reason_breach;
        let close_reason_no_sl = self.s().guardian.close_reason_no_sl;

        let mut active_keys: HashSet<String> = HashSet::new();
        let slots_snapshot = self.multi_slots.clone();
        let mut logs_to_push: Vec<String> = Vec::new();
        let mut cmds_to_send: Vec<MultiCommand> = Vec::new();

        for (idx, slot) in slots_snapshot.iter().enumerate() {
            if !self.is_account_guarded(&slot.exe_path) {
                continue;
            }
            if !primary_exe.is_empty() && slot.exe_path.eq_ignore_ascii_case(&primary_exe) {
                continue;
            }
            let key = slot.exe_path.to_lowercase();
            active_keys.insert(key.clone());
            if !slot.connected {
                continue;
            }
            let display_lbl = terminal_display_label(lang, &slot.label, idx, self.hide_sensitive_info);
            let slot_st = self.guardian_state.slot_states.entry(key).or_default();
            slot_st.label = display_lbl.clone();

            // A zero balance means the account isn't loaded yet; don't latch it.
            if let Some(acct) = slot.account.as_ref().filter(|a| a.balance > 0.0) {
                let day_key = format!("{}|{}", slot.exe_path.to_lowercase(), acct.login);
                if slot_st.day_start_balance.is_none() || slot_st.day_start_key != day_key {
                    let map = self.guardian_state.slot_day_starts.get_or_insert_with(|| {
                        std::fs::read_to_string(day_starts_file_path())
                            .ok()
                            .and_then(|s| serde_json::from_str(&s).ok())
                            .unwrap_or_default()
                    });
                    let today = Local::now().date_naive().to_string();
                    let (balance, changed) = latch_day_start(map, &day_key, &today, acct.balance);
                    if changed {
                        if let Ok(json) = serde_json::to_string(map) {
                            crate::config::WorkspaceConfig::save_json_to_path(&json, &day_starts_file_path());
                        }
                    }
                    slot_st.day_start_balance = Some(balance);
                    slot_st.day_start_key = day_key;
                }
            }

            let eq = slot.account.as_ref().map(|a| a.equity);
            let ref_bal = slot_st.day_start_balance.unwrap_or(0.0);
            // shortcut: slots expose no deal history, so realized P&L is the balance change and
            // counts deposits/withdrawals too; use deals once the bridge can fetch them per slot.
            let realized = slot
                .account
                .as_ref()
                .filter(|a| a.balance > 0.0 && ref_bal > 0.0)
                .map_or(0.0, |a| a.balance - ref_bal);
            slot_st.breaches = compute_breaches(
                &self.guardian_config,
                eq,
                ref_bal,
                realized,
                None,
                now,
            );

            if self.guardian_config.mode != GuardianMode::Block || self.restricted_mode {
                continue;
            }

            let live_tickets: HashSet<u64> = slot.positions.iter().map(|p| p.ticket as u64).collect();
            slot_st.approved_sl.retain(|t, _| live_tickets.contains(t));
            slot_st.no_sl_warned_at.retain(|t, _| live_tickets.contains(t));
            slot_st.close_requested.retain(|t, _| live_tickets.contains(t));
            slot_st.sl_revert_sent_at.retain(|t, _| live_tickets.contains(t));

            let pos_items: Vec<PositionItem> = slot.positions.iter().map(slot_position_item).collect();

            let breached = breach_triggers_closure(&slot_st.breaches);
            let had_baseline: HashSet<u64> = slot_st.approved_sl.keys().copied().collect();
            let plan = plan_guardian_enforcement(
                &pos_items,
                &self.guardian_config,
                breached,
                now,
                &mut slot_st.approved_sl,
                &mut slot_st.no_sl_warned_at,
            );

            for ticket in plan.new_no_sl_warnings {
                logs_to_push.push(format!("[{display_lbl}] {}", no_sl_warning_msg(lang, ticket)));
            }
            for (ticket, reason) in plan.to_close {
                let can_close = slot_st
                    .close_requested
                    .get(&ticket)
                    .map(|at| now.duration_since(*at) >= CLOSE_RETRY_BACKOFF)
                    .unwrap_or(true);
                if !can_close {
                    continue;
                }
                slot_st.close_requested.insert(ticket, now);
                let reason_txt = match reason {
                    CloseReason::Breach => close_reason_breach,
                    CloseReason::NoStopLoss => close_reason_no_sl,
                };
                logs_to_push.push(format!("[{display_lbl}] {}", closing_position_msg(lang, ticket, reason_txt)));
                cmds_to_send.push(MultiCommand::CloseSlotPosition {
                    exe_path: slot.exe_path.clone(),
                    ticket,
                });
            }
            let slot_floating: f64 = slot.positions.iter().map(|p| p.profit + p.swap).sum();
            let slot_budget = remaining_daily_budget(
                &self.guardian_config,
                eq,
                ref_bal,
                realized,
                slot_floating,
            );
            let live_order_tickets: HashSet<u64> = slot.orders.iter().map(|o| o.ticket as u64).collect();
            slot_st.order_cancel_requested.retain(|t, _| live_order_tickets.contains(t));

            let reverted_tickets: HashSet<u64> = plan.to_revert.iter().map(|(t, _, _)| *t).collect();
            for (ticket, sl, tp) in plan.to_revert {
                let should_send = slot_st
                    .sl_revert_sent_at
                    .get(&ticket)
                    .map(|at| now.duration_since(*at) >= SL_REVERT_DEBOUNCE)
                    .unwrap_or(true);
                if !should_send {
                    continue;
                }
                slot_st.sl_revert_sent_at.insert(ticket, now);
                logs_to_push.push(format!("[{display_lbl}] {}", sl_reverted_msg(lang, ticket, sl)));
                cmds_to_send.push(MultiCommand::ModifySlotPosition {
                    exe_path: slot.exe_path.clone(),
                    ticket,
                    sl,
                    tp,
                });
            }

            let spec_for = |sym: &str| lookup_spec(&self.symbol_specs, &self.positions, sym);
            if let Some(budget) = slot_budget {
                for p in &pos_items {
                    let ticket = p.ticket;
                    let (tv, ts) = spec_for(&p.symbol);
                    let Some(risk) = position_sl_risk(p, tv, ts).filter(|&r| r > budget + 0.01) else {
                        continue;
                    };
                    // An SL that is already over budget never becomes the protected baseline.
                    if !had_baseline.contains(&ticket) {
                        slot_st.approved_sl.remove(&ticket);
                    }
                    if reverted_tickets.contains(&ticket) || !claim_retry(&mut slot_st.close_requested, ticket, now) {
                        continue;
                    }
                    logs_to_push.push(format!(
                        "[{display_lbl}] Closing #{ticket} ({}): SL risk ${risk:.2} > remaining daily limit ${budget:.2}",
                        p.symbol
                    ));
                    cmds_to_send.push(MultiCommand::CloseSlotPosition {
                        exe_path: slot.exe_path.clone(),
                        ticket,
                    });
                }
            }
            for o in slot.orders.iter().map(slot_order_item) {
                let spec = spec_for(&o.symbol);
                let Some(reason) = order_cancel_reason(&o, &self.guardian_config, breached, slot_budget, spec) else {
                    continue;
                };
                if !claim_retry(&mut slot_st.order_cancel_requested, o.ticket, now) {
                    continue;
                }
                logs_to_push.push(format!("[{display_lbl}] Cancelling order #{} ({}): {reason}", o.ticket, o.symbol));
                cmds_to_send.push(MultiCommand::CancelSlotOrder {
                    exe_path: slot.exe_path.clone(),
                    ticket: o.ticket,
                });
            }
        }

        self.guardian_state.slot_states.retain(|k, _| active_keys.contains(k));
        for msg in logs_to_push {
            self.push_log(tag, msg.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Guardian,
                super::notifications::NotificationSeverity::Warning,
                tag,
                msg,
                "",
                None,
                8,
            );
        }
        for cmd in cmds_to_send {
            self.multi_bridge.send(cmd);
        }
    }

    /// Active enforcement: closing positions on breach, requiring a stop-loss, and
    /// protecting an existing stop-loss from being loosened or removed. Only ever
    /// takes action in Block mode -- Warning mode (or Guardian disabled) is purely
    /// informational, this is a no-op.
    fn enforce_guardian_actions(&mut self) {
        if !self.guardian_config.enabled || self.guardian_config.mode != GuardianMode::Block {
            return;
        }

        // Stale-state sweep: drop tracking for any ticket no longer open.
        let live_tickets: HashSet<u64> = self.positions.iter().map(|p| p.ticket).collect();
        self.guardian_state.approved_sl.retain(|t, _| live_tickets.contains(t));
        self.guardian_state.no_sl_warned_at.retain(|t, _| live_tickets.contains(t));
        self.guardian_state.close_requested.retain(|t, _| live_tickets.contains(t));
        self.guardian_state.sl_revert_sent_at.retain(|t, _| live_tickets.contains(t));
        let live_orders: HashSet<u64> = self.orders.iter().map(|o| o.ticket).collect();
        self.guardian_state.order_cancel_requested.retain(|t, _| live_orders.contains(t));

        let breached = breach_triggers_closure(&self.guardian_state.breaches);

        let positions = self.positions.clone();
        let now = Instant::now();
        let had_baseline: HashSet<u64> = self.guardian_state.approved_sl.keys().copied().collect();
        let plan = plan_guardian_enforcement(
            &positions,
            &self.guardian_config,
            breached,
            now,
            &mut self.guardian_state.approved_sl,
            &mut self.guardian_state.no_sl_warned_at,
        );

        let lang = self.language;
        let tag = self.s().tags.guardian;

        for ticket in plan.new_no_sl_warnings {
            let msg = no_sl_warning_msg(lang, ticket);
            self.push_log(tag, msg.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Guardian,
                super::notifications::NotificationSeverity::Warning,
                tag,
                msg,
                "",
                None,
                8,
            );
        }

        for (ticket, reason) in plan.to_close {
            let can_close = self
                .guardian_state
                .close_requested
                .get(&ticket)
                .map(|at| now.duration_since(*at) >= CLOSE_RETRY_BACKOFF)
                .unwrap_or(true);
            if !can_close {
                continue;
            }
            self.guardian_state.close_requested.insert(ticket, now);
            let reason_txt = match reason {
                CloseReason::Breach => self.s().guardian.close_reason_breach,
                CloseReason::NoStopLoss => self.s().guardian.close_reason_no_sl,
            };
            let msg = closing_position_msg(lang, ticket, reason_txt);
            self.push_log(tag, msg.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Guardian,
                super::notifications::NotificationSeverity::Error,
                tag,
                msg,
                "",
                None,
                10,
            );
            self.apply_toolbox_action(ToolboxAction::ClosePosition(ticket));
        }

        let reverted_tickets: HashSet<u64> = plan.to_revert.iter().map(|(t, _, _)| *t).collect();
        for (ticket, sl, tp) in plan.to_revert {
            let should_send = self
                .guardian_state
                .sl_revert_sent_at
                .get(&ticket)
                .map(|at| now.duration_since(*at) >= SL_REVERT_DEBOUNCE)
                .unwrap_or(true);
            if !should_send {
                continue;
            }
            self.guardian_state.sl_revert_sent_at.insert(ticket, now);
            let msg = sl_reverted_msg(lang, ticket, sl);
            self.push_log(tag, msg.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Guardian,
                super::notifications::NotificationSeverity::Warning,
                tag,
                msg,
                "",
                None,
                8,
            );
            self.apply_toolbox_action(ToolboxAction::ModifyPosition { ticket, sl, tp });
        }

        // Meta-to-Meta per-trade max risk enforcement: close positions and cancel pending
        // orders whose SL risk exceeds the remaining daily drawdown / loss budget.
        let primary_eq = self.account.as_ref().map(|a| a.equity);
        let primary_ref = self
            .guardian_state
            .day_start_balance
            .or_else(|| self.account.as_ref().map(|a| a.balance))
            .unwrap_or(0.0);
        let primary_floating: f64 = positions.iter().map(|p| p.profit + p.swap).sum();
        let budget = remaining_daily_budget(
            &self.guardian_config,
            primary_eq,
            primary_ref,
            self.guardian_state.realized_pnl_today,
            primary_floating,
        );
        if let Some(budget) = budget {
            for pos in &positions {
                if let Some(risk) = position_sl_risk(pos, pos.tick_value, pos.tick_size) {
                    // An SL that is already over budget never becomes the protected baseline.
                    if risk > budget + 0.01 && !had_baseline.contains(&pos.ticket) {
                        self.guardian_state.approved_sl.remove(&pos.ticket);
                    }
                    if reverted_tickets.contains(&pos.ticket) {
                        continue;
                    }
                    if risk > budget + 0.01 {
                        let can_close = self
                            .guardian_state
                            .close_requested
                            .get(&pos.ticket)
                            .map(|at| now.duration_since(*at) >= CLOSE_RETRY_BACKOFF)
                            .unwrap_or(true);
                        if can_close {
                            self.guardian_state.close_requested.insert(pos.ticket, now);
                            let msg = format!(
                                "Closing #{} ({}): SL risk ${risk:.2} exceeds remaining daily limit ${budget:.2}",
                                pos.ticket, pos.symbol
                            );
                            self.push_log(tag, msg.clone(), false, true);
                            self.notify(
                                super::notifications::NotificationKind::Guardian,
                                super::notifications::NotificationSeverity::Error,
                                tag,
                                msg,
                                "",
                                Some(pos.symbol.clone()),
                                10,
                            );
                            self.apply_toolbox_action(ToolboxAction::ClosePosition(pos.ticket));
                        }
                    }
                }
            }
        }

        for ord in &self.orders.clone() {
            let spec = if ord.tick_value > 0.0 && ord.tick_size > 0.0 {
                (ord.tick_value, ord.tick_size)
            } else {
                lookup_spec(&self.symbol_specs, &positions, &ord.symbol)
            };
            let Some(reason) = order_cancel_reason(ord, &self.guardian_config, breached, budget, spec) else {
                continue;
            };
            if !claim_retry(&mut self.guardian_state.order_cancel_requested, ord.ticket, now) {
                continue;
            }
            let msg = format!("Cancelling order #{} ({}): {reason}", ord.ticket, ord.symbol);
            self.push_log(tag, msg.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Guardian,
                super::notifications::NotificationSeverity::Error,
                tag,
                msg,
                "",
                Some(ord.symbol.clone()),
                10,
            );
            self.apply_toolbox_action(ToolboxAction::CancelOrder(ord.ticket));
        }
    }

    /// Routes a Guardian-tagged `DriverEvent::History` response: recomputes
    /// today's realized P&L and detects newly-seen winning closes to
    /// start/extend the cooldown. Does NOT touch `history_deals`/`history_orders`
    /// -- those stay owned by the Toolbox's History tab poll.
    pub(super) fn handle_guardian_history(&mut self, deals: Vec<HistoryDealItem>) {
        self.guardian_state.pending_guardian_req_id = None;
        let offset = self.news_state.server_offset;
        let today = Local::now().date_naive();
        let todays = || deals.iter().filter(|d| deal_is_today(d, offset, today));
        self.guardian_state.realized_pnl_today = sum_net_realized_pnl(todays());
        if let Some(acct) = self.account.as_ref().filter(|a| a.balance > 0.0) {
            self.guardian_state.day_start_balance =
                Some(acct.balance - self.guardian_state.realized_pnl_today - sum_balance_ops(todays()));
        }
        let cooldown_minutes = self.guardian_config.cooldown_minutes.max(1) as u64;
        let now_instant = Instant::now();
        let now_unix = self.current_server_now_sec();
        for deal in &deals {
            let is_new = self.guardian_state.seen_deal_tickets.insert(deal.ticket);
            if !is_new {
                continue;
            }
            if matches!(deal.entry.as_str(), "OUT" | "IN_OUT" | "IN/OUT" | "OUT_BY")
                && self.guardian_config.cooldown_enabled
            {
                let net = deal.profit + deal.commission + deal.swap;
                if net > 0.0 {
                    if let Some(candidate) =
                        cooldown_candidate(deal.time, now_unix, now_instant, cooldown_minutes)
                    {
                        self.guardian_state.cooldown_until = Some(
                            self.guardian_state
                                .cooldown_until
                                .map_or(candidate, |existing| existing.max(candidate)),
                        );
                    }
                }
            }
        }
    }

    fn recompute_guardian_breaches(&mut self) {
        if !self.guardian_config.enabled {
            self.guardian_state.breaches = Vec::new();
            return;
        }
        let now = Instant::now();
        // Clearing an expired cooldown is a state mutation, kept here rather than
        // in the pure `compute_breaches` below.
        if let Some(until) = self.guardian_state.cooldown_until {
            if until <= now {
                self.guardian_state.cooldown_until = None;
            }
        }
        let reference_balance = self
            .guardian_state
            .day_start_balance
            .or_else(|| self.account.as_ref().map(|a| a.balance))
            .unwrap_or(0.0);
        let equity = self.account.as_ref().map(|a| a.equity);
        self.guardian_state.breaches = compute_breaches(
            &self.guardian_config,
            equity,
            reference_balance,
            self.guardian_state.realized_pnl_today,
            self.guardian_state.cooldown_until,
            now,
        );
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
        let lang = self.language;
        let parts: Vec<String> = self.guardian_state.breaches.iter().map(|b| b.describe(lang, false)).collect();
        Some(guardian_block_reason_msg(lang, &parts.join("; ")))
    }

    pub(super) fn guardian_block_reason_for_targets(&self, targets: &[String]) -> Option<String> {
        if let Some(reason) = self.guardian_block_reason() {
            return Some(reason);
        }
        if !self.guardian_config.enabled
            || self.guardian_config.mode != GuardianMode::Block
            || !self.guardian_config.monitor_multi_accounts
        {
            return None;
        }
        let lang = self.language;
        for exe in targets {
            if !self.is_account_guarded(exe) {
                continue;
            }
            if let Some(slot_st) = self.guardian_state.slot_states.get(&exe.to_lowercase()) {
                if !slot_st.breaches.is_empty() {
                    let parts: Vec<String> = slot_st
                        .breaches
                        .iter()
                        .map(|b| b.describe(lang, self.hide_sensitive_info))
                        .collect();
                    return Some(format!(
                        "[{}] {}",
                        slot_st.label,
                        guardian_block_reason_msg(lang, &parts.join("; "))
                    ));
                }
            }
        }
        None
    }

    /// Program-to-Meta pre-trade risk check: blocks new orders before they reach the server
    /// if the planned SL risk exceeds the remaining daily drawdown or daily loss budget.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn guardian_trade_risk_block_reason(
        &self,
        symbol: &str,
        side: &str,
        entry_price: f64,
        sl: f64,
        volume: f64,
        tick_value: f64,
        tick_size: f64,
        targets: &[String],
    ) -> Option<String> {
        let risk = estimate_trade_sl_risk_usd(side, entry_price, sl, volume, tick_value, tick_size)?;
        let blocked = |prefix: String, risk: f64, committed: f64, budget: f64| {
            let text = self.language.pick([
                "Order blocked ({sym}): daily limit not hit yet, but SL risk (${risk} + open/pending ${com}) exceeds remaining daily limit (${bud}).",
                "Emir engellendi ({sym}): günlük limit henüz dolmadı, ama SL riski (${risk} + açık/bekleyen ${com}) kalan günlük limiti (${bud}) aşıyor.",
                "Order blockiert ({sym}): Tageslimit noch nicht erreicht, aber das SL-Risiko (${risk} + offen/ausstehend ${com}) übersteigt das verbleibende Tageslimit (${bud}).",
                "Ordre bloqué ({sym}) : limite quotidienne non atteinte, mais le risque SL (${risk} + ouvert/en attente ${com}) dépasse la limite restante (${bud}).",
                "Orden bloqueada ({sym}): aún no se alcanzó el límite diario, pero el riesgo de SL (${risk} + abierto/pendiente ${com}) supera el límite restante (${bud}).",
                "Ordine bloccato ({sym}): limite giornaliero non raggiunto, ma il rischio SL (${risk} + aperto/pendente ${com}) supera il limite residuo (${bud}).",
                "Ordem bloqueada ({sym}): limite diário ainda não atingido, mas o risco de SL (${risk} + aberto/pendente ${com}) excede o limite restante (${bud}).",
                "ऑर्डर अवरुद्ध ({sym}): दैनिक सीमा अभी पूरी नहीं हुई, लेकिन SL जोखिम (${risk} + खुला/पेंडिंग ${com}) शेष दैनिक सीमा (${bud}) से अधिक है।",
                "Ордер заблокирован ({sym}): дневной лимит ещё не достигнут, но риск по SL (${risk} + открытые/отложенные ${com}) превышает остаток дневного лимита (${bud}).",
                "آرڈر بلاک ({sym}): روزانہ حد ابھی پوری نہیں ہوئی، لیکن SL رسک (${risk} + کھلے/زیر التوا ${com}) باقی روزانہ حد (${bud}) سے زیادہ ہے۔",
            ]);
            prefix
                + &text
                    .replace("{sym}", symbol)
                    .replace("{risk}", &format!("{risk:.2}"))
                    .replace("{com}", &format!("{committed:.2}"))
                    .replace("{bud}", &format!("{budget:.2}"))
        };

        let primary_eq = self.account.as_ref().map(|a| a.equity);
        let primary_ref = self
            .guardian_state
            .day_start_balance
            .or_else(|| self.account.as_ref().map(|a| a.balance))
            .unwrap_or(0.0);
        let primary_floating: f64 = self.positions.iter().map(|p| p.profit + p.swap).sum();
        let spec_for = |sym: &str| lookup_spec(&self.symbol_specs, &self.positions, sym);
        if let Some(budget) = remaining_daily_budget(
            &self.guardian_config,
            primary_eq,
            primary_ref,
            self.guardian_state.realized_pnl_today,
            primary_floating,
        ) {
            let committed = open_and_pending_sl_risk(&self.positions, &self.orders, spec_for);
            if risk + committed > budget + 0.01 {
                return Some(blocked(String::new(), risk, committed, budget));
            }
        }

        if self.guardian_config.monitor_multi_accounts {
            // Mirror the broadcast worker's per-target symbol and volume resolution.
            let primary_exe = self.active_terminal_exe();
            let primary_slot_account = self
                .multi_slots
                .iter()
                .find(|s| s.exe_path.eq_ignore_ascii_case(&primary_exe))
                .and_then(|s| s.account.as_ref());
            let primary_login = primary_slot_account.map_or(0, |a| a.login);
            let reference_equity = primary_eq
                .filter(|&e| e > 0.0)
                .or_else(|| primary_slot_account.map(|a| a.equity))
                .unwrap_or(0.0);
            for exe in targets {
                if !self.is_account_guarded(exe) {
                    continue;
                }
                let Some(slot) = self
                    .multi_slots
                    .iter()
                    .find(|s| s.connected && s.exe_path.eq_ignore_ascii_case(exe))
                else {
                    continue;
                };
                let Some(slot_st) = self.guardian_state.slot_states.get(&exe.to_lowercase()) else {
                    continue;
                };
                let eq = slot.account.as_ref().map(|a| a.equity);
                let ref_bal = slot_st.day_start_balance.unwrap_or(0.0);
                let realized = slot
                    .account
                    .as_ref()
                    .filter(|a| a.balance > 0.0 && ref_bal > 0.0)
                    .map_or(0.0, |a| a.balance - ref_bal);
                let floating: f64 = slot.positions.iter().map(|p| p.profit + p.swap).sum();
                if let Some(budget) = remaining_daily_budget(
                    &self.guardian_config,
                    eq,
                    ref_bal,
                    realized,
                    floating,
                ) {
                    let target_symbol = resolve_pair_match_for_accounts(
                        &self.saved_pair_matches,
                        &primary_exe,
                        primary_login,
                        exe,
                        slot.account.as_ref().map_or(0, |a| a.login),
                        symbol,
                        &slot.symbols,
                    )
                    .unwrap_or_else(|| resolve_symbol_for_account(symbol, &slot.symbols));
                    let mut target_volume = volume;
                    let target_eq = eq.unwrap_or(0.0);
                    if self.broadcast_lot_mode == BroadcastLotMode::ProportionalEquity
                        && reference_equity > 0.0
                        && target_eq > 0.0
                    {
                        let raw = volume * (target_eq / reference_equity);
                        target_volume = match self.symbol_specs.get(&target_symbol) {
                            Some(s) => normalize_lot(raw, s.volume_min, s.volume_max, s.volume_step),
                            None => (raw * 100.0).round() / 100.0,
                        }
                        .max(0.01);
                    }
                    // shortcut: slots carry no symbol specs; an unknown target symbol reuses the
                    // primary's tick value/size until the bridge reports per-slot specs.
                    let (mut tv, mut ts) = spec_for(&target_symbol);
                    if tv <= 0.0 || ts <= 0.0 {
                        (tv, ts) = (tick_value, tick_size);
                    }
                    let risk = estimate_trade_sl_risk_usd(side, entry_price, sl, target_volume, tv, ts).unwrap_or(0.0);
                    let positions: Vec<PositionItem> = slot.positions.iter().map(slot_position_item).collect();
                    let orders: Vec<OrderItem> = slot.orders.iter().map(slot_order_item).collect();
                    let committed = open_and_pending_sl_risk(&positions, &orders, spec_for);
                    if risk + committed > budget + 0.01 {
                        return Some(blocked(format!("[{}] ", slot_st.label), risk, committed, budget));
                    }
                }
            }
        }
        None
    }

    pub(super) fn render_right_guardian(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let s = self.s();

        self.render_trade_match_panel(ui, "tm_guardian", true);
        let g_status = if self.guardian_config.enabled {
            Some((s.accounts.copy_active, pal.ok_fg))
        } else {
            Some((s.accounts.copy_inactive, pal.muted_fg))
        };
        super::main_toggle_switch(
            ui,
            &mut self.guardian_config.enabled,
            s.guardian.enable_guardian,
            g_status,
            &pal,
        );
        ui.horizontal(|ui| {
            ui.label(s.guardian.mode_label);
            if ui
                .selectable_label(self.guardian_config.mode == GuardianMode::Warning, s.guardian.mode_warning)
                .on_hover_text(s.guardian.mode_warning_hover)
                .clicked()
            {
                self.guardian_config.mode = GuardianMode::Warning;
            }
            if ui
                .selectable_label(self.guardian_config.mode == GuardianMode::Block, s.guardian.mode_block)
                .on_hover_text(s.guardian.mode_block_hover)
                .clicked()
            {
                self.guardian_config.mode = GuardianMode::Block;
            }
        });
        ui.add_space(4.0);
        ui.separator();

        if !self.guardian_config.enabled {
            ui.weak(s.guardian.disabled_hint);
        } else if self.guardian_state.breaches.is_empty() {
            ui.colored_label(pal.ok_fg, s.guardian.all_clear);
        } else if self.guardian_config.mode == GuardianMode::Block {
            ui.colored_label(pal.err_fg, s.guardian.blocked_heading);
            for b in &self.guardian_state.breaches {
                ui.colored_label(pal.err_fg, format!("  - {}", b.describe(lang, self.hide_sensitive_info)));
            }
        } else {
            ui.colored_label(pal.warn_fg, s.guardian.warning_heading);
            for b in &self.guardian_state.breaches {
                ui.colored_label(pal.warn_fg, format!("  - {}", b.describe(lang, self.hide_sensitive_info)));
            }
        }
        ui.separator();

        let reference_balance = self
            .guardian_state
            .day_start_balance
            .or_else(|| self.account.as_ref().map(|a| a.balance));

        // --- Daily Loss Limit ---
        ui.label(RichText::new(s.guardian.daily_loss_heading).strong());
        ui.checkbox(&mut self.guardian_config.daily_loss_enabled, s.guardian.enabled_checkbox);
        ui.horizontal(|ui| {
            if ui.selectable_label(self.guardian_config.daily_loss_mode.is_percent(), s.guardian.percent_label).clicked() {
                self.guardian_config.daily_loss_mode =
                    GuardianLimitMode::Percent(self.guardian_config.daily_loss_mode.value());
            }
            if ui.selectable_label(!self.guardian_config.daily_loss_mode.is_percent(), s.guardian.dollar_label).clicked() {
                self.guardian_config.daily_loss_mode =
                    GuardianLimitMode::Dollar(self.guardian_config.daily_loss_mode.value());
            }
            if self.hide_sensitive_info && !self.guardian_config.daily_loss_mode.is_percent() {
                ui.monospace("••••");
            } else {
                let mut val = self.guardian_config.daily_loss_mode.value();
                if crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "guard_loss",
                    &pal,
                    &mut val,
                    |v| egui::DragValue::new(v).speed(0.1).range(0.0..=1_000_000.0),
                    0.5,
                    0.0,
                    1_000_000.0,
                )
                .changed()
                {
                    let val = val.max(0.0);
                    self.guardian_config.daily_loss_mode = self.guardian_config.daily_loss_mode.with_value(val);
                    self.guardian_config.daily_loss_value = val;
                }
            }
        });
        if let Some(reference) = reference_balance {
            if self.hide_sensitive_info {
                ui.weak(realized_today_line_masked(lang));
            } else {
                let limit = resolve_limit_dollar(self.guardian_config.daily_loss_mode, reference);
                let current = self.guardian_state.realized_pnl_today;
                ui.weak(realized_today_line(lang, current, limit));
            }
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Daily Floating Drawdown Limit ---
        ui.label(RichText::new(s.guardian.daily_drawdown_heading).strong());
        ui.checkbox(&mut self.guardian_config.daily_drawdown_enabled, s.guardian.enabled_checkbox);
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.guardian_config.daily_drawdown_mode.is_percent(), s.guardian.percent_label)
                .clicked()
            {
                self.guardian_config.daily_drawdown_mode =
                    GuardianLimitMode::Percent(self.guardian_config.daily_drawdown_mode.value());
            }
            if ui
                .selectable_label(!self.guardian_config.daily_drawdown_mode.is_percent(), s.guardian.dollar_label)
                .clicked()
            {
                self.guardian_config.daily_drawdown_mode =
                    GuardianLimitMode::Dollar(self.guardian_config.daily_drawdown_mode.value());
            }
            if self.hide_sensitive_info && !self.guardian_config.daily_drawdown_mode.is_percent() {
                ui.monospace("••••");
            } else {
                let mut val = self.guardian_config.daily_drawdown_mode.value();
                if crate::ui_icons::drag_with_thumbwheel(
                    ui,
                    "guard_dd",
                    &pal,
                    &mut val,
                    |v| egui::DragValue::new(v).speed(0.1).range(0.0..=1_000_000.0),
                    0.5,
                    0.0,
                    1_000_000.0,
                )
                .changed()
                {
                    let val = val.max(0.0);
                    self.guardian_config.daily_drawdown_mode =
                        self.guardian_config.daily_drawdown_mode.with_value(val);
                    self.guardian_config.daily_drawdown_value = val;
                }
            }
        });
        if let (Some(reference), Some(account)) = (reference_balance, &self.account) {
            if self.hide_sensitive_info {
                ui.weak(floating_drawdown_line_masked(lang));
            } else {
                let limit = resolve_limit_dollar(self.guardian_config.daily_drawdown_mode, reference);
                let current = account.equity - reference;
                ui.weak(floating_drawdown_line(lang, current, limit));
            }
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Post-Win Cooldown ---
        ui.label(RichText::new(s.guardian.cooldown_heading).strong());
        ui.checkbox(&mut self.guardian_config.cooldown_enabled, s.guardian.enabled_checkbox);
        ui.horizontal(|ui| {
            ui.label(s.guardian.minutes_label);
            crate::ui_icons::drag_with_thumbwheel(
                ui,
                "guard_cooldown",
                &pal,
                &mut self.guardian_config.cooldown_minutes,
                |v| egui::DragValue::new(v).range(1..=1440),
                1.0,
                1.0,
                1440.0,
            );
        });
        if let Some(until) = self.guardian_state.cooldown_until {
            let now = Instant::now();
            if until > now {
                let remaining = until.saturating_duration_since(now).as_secs();
                ui.colored_label(
                    pal.warn_fg,
                    cooldown_active_line(lang, remaining / 60, remaining % 60),
                );
            }
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Require Stop-Loss ---
        ui.label(RichText::new(s.guardian.require_sl_heading).strong());
        ui.checkbox(&mut self.guardian_config.require_sl_enabled, s.guardian.enabled_checkbox);
        ui.weak(s.guardian.require_sl_hint);
        if !self.guardian_state.no_sl_warned_at.is_empty() {
            let now = Instant::now();
            for (ticket, warned_at) in &self.guardian_state.no_sl_warned_at {
                let remaining = REQUIRE_SL_GRACE.saturating_sub(now.duration_since(*warned_at)).as_secs();
                ui.colored_label(pal.warn_fg, no_sl_countdown_line(lang, *ticket, remaining));
            }
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Protect Stop-Loss ---
        ui.label(RichText::new(s.guardian.protect_sl_heading).strong());
        ui.checkbox(&mut self.guardian_config.protect_sl_enabled, s.guardian.enabled_checkbox);
        ui.weak(s.guardian.protect_sl_hint);
        if self.guardian_config.protect_sl_enabled && self.guardian_config.mode != GuardianMode::Block {
            ui.colored_label(
                pal.warn_fg,
                lang.pick([
                    "Inactive in Warning mode — switch Mode to Block above.",
                    "Uyarı modunda pasif — yukarıdan Modu Engelle olarak değiştirin.",
                    "Im Warnmodus inaktiv — oben den Modus auf Blockieren stellen.",
                    "Inactif en mode Avertissement — passez le mode sur Blocage ci-dessus.",
                    "Inactivo en modo Aviso — cambie el modo a Bloqueo arriba.",
                    "Inattivo in modalità Avviso — impostare sopra la modalità Blocco.",
                    "Inativo no modo Aviso — altere o modo para Bloqueio acima.",
                    "चेतावनी मोड में निष्क्रिय — ऊपर मोड को ब्लॉक पर बदलें।",
                    "Неактивно в режиме предупреждения — выберите выше режим «Блокировка».",
                    "انتباہ موڈ میں غیر فعال — اوپر موڈ کو بلاک پر تبدیل کریں۔",
                ]),
            );
        }
        ui.add_space(4.0);
        ui.separator();

        // --- Max Risk Per Trade ---
        ui.label(
            RichText::new(lang.pick([
                "Max Risk Per Trade (<= Daily Limit)",
                "İşlem Başı Maks. Risk (<= Günlük Limit)",
                "Max. Risiko pro Trade (<= Tageslimit)",
                "Risque max. par trade (<= limite quotidienne)",
                "Riesgo máx. por operación (<= límite diario)",
                "Rischio max per operazione (<= limite giornaliero)",
                "Risco máx. por operação (<= limite diário)",
                "प्रति ट्रेड अधिकतम जोखिम (<= दैनिक सीमा)",
                "Макс. риск на сделку (<= дневного лимита)",
                "فی ٹریڈ زیادہ سے زیادہ رسک (<= روزانہ حد)",
            ]))
            .strong(),
        );
        ui.checkbox(
            &mut self.guardian_config.max_risk_per_trade_enabled,
            s.guardian.enabled_checkbox,
        );
        ui.weak(lang.pick([
            "Block mode only: blocks app orders and closes/cancels MT5 market/limit orders whose SL risk exceeds your remaining daily drawdown/loss budget.",
            "Sadece Engelle modunda: SL riski kalan günlük düşüş/kayıp limitini aşan uygulama emirlerini engeller; MT5'ten açılan piyasa/limit emirlerini kapatır veya iptal eder.",
            "Nur im Blockiermodus: blockiert App-Orders und schließt/storniert MT5-Markt-/Limit-Orders, deren SL-Risiko das verbleibende Tagesbudget für Drawdown/Verlust übersteigt.",
            "Mode Blocage uniquement : bloque les ordres de l'application et ferme/annule les ordres marché/limite MT5 dont le risque SL dépasse le budget quotidien restant de drawdown/perte.",
            "Solo en modo Bloqueo: bloquea órdenes de la app y cierra/cancela órdenes de mercado/límite de MT5 cuyo riesgo de SL supera el margen diario restante de drawdown/pérdida.",
            "Solo in modalità Blocco: blocca gli ordini dell'app e chiude/annulla gli ordini a mercato/limite di MT5 il cui rischio SL supera il budget giornaliero residuo di drawdown/perdita.",
            "Somente no modo Bloqueio: bloqueia ordens do app e fecha/cancela ordens a mercado/limite do MT5 cujo risco de SL excede o saldo diário restante de drawdown/perda.",
            "केवल ब्लॉक मोड में: ऐप के वे ऑर्डर रोकता है और MT5 के वे मार्केट/लिमिट ऑर्डर बंद/रद्द करता है जिनका SL जोखिम शेष दैनिक ड्रॉडाउन/हानि सीमा से अधिक हो।",
            "Только в режиме блокировки: блокирует ордера приложения и закрывает/отменяет рыночные/лимитные ордера MT5, риск SL которых превышает остаток дневного лимита просадки/убытка.",
            "صرف بلاک موڈ میں: ایپ کے وہ آرڈرز روکتا ہے اور MT5 کے وہ مارکیٹ/لمٹ آرڈرز بند/منسوخ کرتا ہے جن کا SL رسک باقی روزانہ ڈرا ڈاؤن/نقصان کی حد سے زیادہ ہو۔",
        ]));
        ui.add_space(4.0);
        ui.separator();

        // --- Guarded Accounts (Multi-Slot) ---
        ui.label(RichText::new(lang.pick([
            "Guarded Accounts",
            "Korunan Hesaplar",
            "Geschützte Konten",
            "Comptes protégés",
            "Cuentas protegidas",
            "Conti protetti",
            "Contas protegidas",
            "सुरक्षित खाते",
            "Защищаемые счета",
            "محفوظ اکاؤنٹس",
        ])).strong());
        let guardian_on = self.guardian_config.enabled;
        ui.add_enabled_ui(guardian_on, |ui| {
        ui.checkbox(
            &mut self.guardian_config.monitor_multi_accounts,
            lang.pick([
                "Monitor multi-account slots",
                "Çoklu hesap yuvalarını izle",
                "Multi-Konto-Slots überwachen",
                "Surveiller les emplacements multi-comptes",
                "Supervisar ranuras multicuenta",
                "Monitora gli slot multi-conto",
                "Monitorar slots multicontas",
                "मल्टी-अकाउंट स्लॉट की निगरानी करें",
                "Отслеживать слоты мультисчетов",
                "ملٹی اکاؤنٹ سلاٹس کی نگرانی کریں",
            ]),
        );
        if self.guardian_config.monitor_multi_accounts && !self.multi_slots.is_empty() {
            let primary_exe = self.active_terminal_exe();
            for (idx, slot) in self.multi_slots.iter().enumerate() {
                let is_primary = !primary_exe.is_empty() && slot.exe_path.eq_ignore_ascii_case(&primary_exe);
                let display_lbl = terminal_display_label(lang, &slot.label, idx, self.hide_sensitive_info);
                if is_primary {
                    ui.horizontal(|ui| {
                        crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::Check, 13.0, ui.visuals().weak_text_color());
                        ui.weak(format!("{display_lbl} ({})", lang.pick([
                            "Primary",
                            "Birincil",
                            "Primär",
                            "Principal",
                            "Principal",
                            "Principale",
                            "Principal",
                            "प्राथमिक",
                            "Основной",
                            "بنیادی",
                        ])));
                    });
                } else {
                    let key = self
                        .guardian_accounts
                        .keys()
                        .find(|k| k.eq_ignore_ascii_case(&slot.exe_path))
                        .cloned()
                        .unwrap_or_else(|| slot.exe_path.clone());
                    let entry = self.guardian_accounts.entry(key).or_insert(true);
                    ui.checkbox(entry, display_lbl);
                }
            }
        }
        })
        .response
        .on_disabled_hover_text(lang.pick([
            "Enable Guardian to use Guarded Accounts",
            "Korunan Hesapları kullanmak için Guardian'ı etkinleştirin",
            "Guardian aktivieren, um geschützte Konten zu nutzen",
            "Activez Guardian pour utiliser les comptes protégés",
            "Activa Guardian para usar las cuentas protegidas",
            "Attiva Guardian per usare i conti protetti",
            "Ative o Guardian para usar as contas protegidas",
            "सुरक्षित खातों का उपयोग करने के लिए Guardian सक्षम करें",
            "Включите Guardian, чтобы использовать защищаемые счета",
            "محفوظ اکاؤنٹس استعمال کرنے کے لیے Guardian فعال کریں",
        ]));
    }
}

#[cfg(test)]
#[path = "guardian_live_tests.rs"]
mod live_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_start_is_latched_once_per_day() {
        let mut map = DayStarts::new();
        assert_eq!(latch_day_start(&mut map, "a|1", "2026-01-01", 100.0), (100.0, true));
        assert_eq!(latch_day_start(&mut map, "a|1", "2026-01-01", 80.0), (100.0, false));
        assert_eq!(latch_day_start(&mut map, "a|1", "2026-01-02", 80.0), (80.0, true));
    }

    #[test]
    fn inactive_guardian_never_acts_on_checked_guarded_accounts() {
        let mut cfg = GuardianConfig::default();
        cfg.monitor_multi_accounts = true;
        cfg.enabled = false;
        assert!(!multi_slot_guardian_active(&cfg));
        cfg.enabled = true;
        assert!(multi_slot_guardian_active(&cfg));
    }

    fn pos(ticket: u64, side: &str, sl: f64, tp: f64) -> PositionItem {
        PositionItem {
            ticket,
            symbol: "EURUSD".into(),
            side: side.into(),
            volume: 0.1,
            open_price: 1.1000,
            current_price: 1.1000,
            sl,
            tp,
            profit: 0.0,
            swap: 0.0,
            open_time: 0,
            comment: String::new(),
            tick_value: 1.0,
            tick_size: 0.0001,
        }
    }

    fn cfg_with(require_sl: bool, protect_sl: bool) -> GuardianConfig {
        let mut c = GuardianConfig::default();
        c.require_sl_enabled = require_sl;
        c.protect_sl_enabled = protect_sl;
        c
    }

    fn deal(ticket: u64, entry: &str, profit: f64, commission: f64, swap: f64) -> HistoryDealItem {
        HistoryDealItem {
            ticket,
            order: ticket,
            position_id: 0,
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
    fn sum_net_realized_pnl_includes_entry_commission() {
        let deals = vec![
            deal(1, "IN", 0.0, -1.0, 0.0), // entry fee already left the balance
            deal(2, "OUT", 100.0, -2.0, 0.0),
            deal(3, "OUT", -40.0, -2.0, -0.3),
        ];
        let expected = -1.0 + (100.0 - 2.0) + (-40.0 - 2.0 - 0.3);
        assert!((sum_net_realized_pnl(&deals) - expected).abs() < 1e-9);
    }

    /// Profitable day, open position in profit: drawdown must not be positive.
    /// Before the fix IN commissions (-$11) were skipped, so day_start was $11 too high.
    #[test]
    fn profitable_day_has_no_phantom_drawdown() {
        let deals = vec![
            deal(1, "IN", 0.0, -5.0, 0.0),
            deal(2, "OUT", 30.0, -1.0, 0.0),
            deal(3, "IN", 0.0, -5.0, 0.0), // position still open
        ];
        let realized = sum_net_realized_pnl(&deals); // 19
        let floating = 8.0;
        let day_start = 1000.0;
        let balance = day_start + realized;
        let equity = balance + floating;
        let start = balance - realized - sum_balance_ops(&deals);
        assert!(start - equity <= 0.0);
        assert!((start - day_start).abs() < 1e-9);
    }

    #[test]
    fn deposit_is_excluded_from_pnl_and_backed_out_of_day_start() {
        let mut dep = deal(9, "IN", 500.0, 0.0, 0.0);
        dep.deal_type = "BALANCE".into();
        let deals = vec![dep, deal(2, "OUT", 10.0, 0.0, 0.0)];
        assert!((sum_net_realized_pnl(&deals) - 10.0).abs() < 1e-9);
        assert!((sum_balance_ops(&deals) - 500.0).abs() < 1e-9);
    }

    #[test]
    fn deal_is_today_applies_server_offset() {
        let today = Local::now().date_naive();
        let noon = Local
            .from_local_datetime(&today.and_hms_opt(12, 0, 0).unwrap())
            .single()
            .unwrap()
            .timestamp();
        let offset = 3 * 3600;
        let mut d = deal(1, "OUT", 1.0, 0.0, 0.0);
        d.time = noon + offset; // server-stamped noon today
        assert!(deal_is_today(&d, offset, today));
        // Yesterday 23:30 local, server-stamped, is already "today" if the offset is ignored.
        d.time = noon - 12 * 3600 - 1800 + offset;
        assert!(!deal_is_today(&d, offset, today));
        assert!(deal_is_today(&d, 0, today) == (Local.timestamp_opt(d.time, 0).unwrap().date_naive() == today));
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

    #[test]
    fn cooldown_candidate_fresh_win_gets_the_full_window() {
        let now_instant = Instant::now();
        let now_unix = 1_000_000i64;
        let candidate = cooldown_candidate(now_unix, now_unix, now_instant, 20);
        assert_eq!(candidate, Some(now_instant + Duration::from_secs(20 * 60)));
    }

    #[test]
    fn cooldown_candidate_old_win_gets_only_the_remaining_time() {
        // Deal closed 5 minutes (300s) before "now"; a 20-minute cooldown has 15
        // minutes left, not a fresh 20.
        let now_instant = Instant::now();
        let now_unix = 1_000_300i64;
        let deal_time = 1_000_000i64;
        let candidate = cooldown_candidate(deal_time, now_unix, now_instant, 20);
        assert_eq!(candidate, Some(now_instant + Duration::from_secs(15 * 60)));
    }

    #[test]
    fn cooldown_candidate_already_expired_win_yields_none() {
        // Deal closed well over an hour ago; a 20-minute cooldown is long over,
        // e.g. an app restart (or enabling Guardian) hours after an old win must
        // not resurrect a cooldown for it.
        let now_instant = Instant::now();
        let now_unix = 1_010_000i64;
        let deal_time = 1_000_000i64;
        assert_eq!(cooldown_candidate(deal_time, now_unix, now_instant, 20), None);
    }

    #[test]
    fn cooldown_candidate_future_deal_time_is_clamped_not_negative() {
        // Defensive: a deal timestamped slightly ahead of "now" (clock skew) must
        // not be treated as "elapsed_secs" underflowing into a huge number.
        let now_instant = Instant::now();
        let now_unix = 1_000_000i64;
        let deal_time = 1_000_050i64;
        let candidate = cooldown_candidate(deal_time, now_unix, now_instant, 20);
        assert_eq!(candidate, Some(now_instant + Duration::from_secs(20 * 60)));
    }

    #[test]
    fn sl_is_worse_buy_lowered_is_worse() {
        assert!(sl_is_worse("BUY", 1.1000, 1.0950));
    }

    #[test]
    fn sl_is_worse_buy_raised_is_not_worse() {
        assert!(!sl_is_worse("BUY", 1.1000, 1.1050));
    }

    #[test]
    fn sl_is_worse_buy_removed_is_worse() {
        assert!(sl_is_worse("BUY", 1.1000, 0.0));
    }

    #[test]
    fn sl_is_worse_sell_raised_is_worse() {
        assert!(sl_is_worse("SELL", 1.1000, 1.1050));
    }

    #[test]
    fn sl_is_worse_sell_lowered_is_not_worse() {
        assert!(!sl_is_worse("SELL", 1.1000, 1.0950));
    }

    #[test]
    fn sl_is_worse_unchanged_is_not_worse() {
        assert!(!sl_is_worse("BUY", 1.1000, 1.1000));
        assert!(!sl_is_worse("SELL", 1.1000, 1.1000));
    }

    // --- plan_guardian_enforcement scenarios ---

    #[test]
    fn breach_closes_every_open_position_regardless_of_sl_state() {
        let positions = vec![pos(1, "BUY", 1.0950, 1.1100), pos(2, "SELL", 0.0, 0.0)];
        let cfg = cfg_with(true, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let plan = plan_guardian_enforcement(&positions, &cfg, true, Instant::now(), &mut approved, &mut warned);
        assert_eq!(plan.to_close.len(), 2);
        assert!(plan.to_close.iter().all(|(_, r)| *r == CloseReason::Breach));
        assert!(plan.to_revert.is_empty());
        assert!(plan.new_no_sl_warnings.is_empty());
    }

    #[test]
    fn no_breach_and_rules_disabled_does_nothing() {
        let positions = vec![pos(1, "BUY", 0.0, 0.0)];
        let cfg = cfg_with(false, false);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let plan = plan_guardian_enforcement(&positions, &cfg, false, Instant::now(), &mut approved, &mut warned);
        assert_eq!(plan, EnforcementPlan::default());
        assert!(approved.is_empty());
        assert!(warned.is_empty());
    }

    #[test]
    fn require_sl_warns_once_on_first_sight_then_closes_after_grace() {
        let positions = vec![pos(1, "BUY", 0.0, 0.0)];
        let cfg = cfg_with(true, false);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();

        let plan1 = plan_guardian_enforcement(&positions, &cfg, false, t0, &mut approved, &mut warned);
        assert_eq!(plan1.new_no_sl_warnings, vec![1]);
        assert!(plan1.to_close.is_empty());

        // Still within the grace period: no repeat warning, no close yet.
        let plan2 = plan_guardian_enforcement(&positions, &cfg, false, t0 + Duration::from_secs(30), &mut approved, &mut warned);
        assert!(plan2.new_no_sl_warnings.is_empty());
        assert!(plan2.to_close.is_empty());

        // Past the 60s grace period: closes, citing no-stop-loss.
        let plan3 = plan_guardian_enforcement(&positions, &cfg, false, t0 + Duration::from_secs(61), &mut approved, &mut warned);
        assert_eq!(plan3.to_close, vec![(1, CloseReason::NoStopLoss)]);
    }

    #[test]
    fn require_sl_disabled_ignores_missing_sl_entirely() {
        let positions = vec![pos(1, "BUY", 0.0, 0.0)];
        let cfg = cfg_with(false, false);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        for elapsed in [0, 30, 120] {
            let plan = plan_guardian_enforcement(&positions, &cfg, false, t0 + Duration::from_secs(elapsed), &mut approved, &mut warned);
            assert!(plan.to_close.is_empty());
            assert!(plan.new_no_sl_warnings.is_empty());
        }
    }

    #[test]
    fn sl_added_before_grace_expires_clears_the_warning_and_never_closes() {
        let cfg = cfg_with(true, false);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();

        let no_sl = vec![pos(1, "BUY", 0.0, 0.0)];
        plan_guardian_enforcement(&no_sl, &cfg, false, t0, &mut approved, &mut warned);
        assert!(warned.contains_key(&1));

        // SL gets added at t0+10s, well before the 60s grace period would elapse.
        let with_sl = vec![pos(1, "BUY", 1.0950, 0.0)];
        let plan = plan_guardian_enforcement(&with_sl, &cfg, false, t0 + Duration::from_secs(10), &mut approved, &mut warned);
        assert!(plan.to_close.is_empty());
        assert!(!warned.contains_key(&1));

        // Even well past where the original countdown would have fired, it's not closed.
        let plan2 = plan_guardian_enforcement(&with_sl, &cfg, false, t0 + Duration::from_secs(90), &mut approved, &mut warned);
        assert!(plan2.to_close.is_empty());
    }

    #[test]
    fn protect_sl_establishes_baseline_on_first_sight_without_acting() {
        let positions = vec![pos(1, "BUY", 1.0950, 1.1100)];
        let cfg = cfg_with(false, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let plan = plan_guardian_enforcement(&positions, &cfg, false, Instant::now(), &mut approved, &mut warned);
        assert!(plan.to_revert.is_empty());
        assert_eq!(approved.get(&1), Some(&1.0950));
    }

    #[test]
    fn protect_sl_reverts_buy_position_sl_loosened() {
        let cfg = cfg_with(false, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        plan_guardian_enforcement(&[pos(1, "BUY", 1.0950, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);

        // SL moved further away (lower) from entry -- riskier for a BUY.
        let plan = plan_guardian_enforcement(&[pos(1, "BUY", 1.0900, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert_eq!(plan.to_revert, vec![(1, 1.0950, 1.1100)]);
    }

    #[test]
    fn protect_sl_reverts_sell_position_sl_loosened() {
        let cfg = cfg_with(false, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        plan_guardian_enforcement(&[pos(1, "SELL", 1.1050, 1.0900)], &cfg, false, t0, &mut approved, &mut warned);

        // SL moved further away (higher) from entry -- riskier for a SELL.
        let plan = plan_guardian_enforcement(&[pos(1, "SELL", 1.1100, 1.0900)], &cfg, false, t0, &mut approved, &mut warned);
        assert_eq!(plan.to_revert, vec![(1, 1.1050, 1.0900)]);
    }

    #[test]
    fn protect_sl_tightened_allows_widening_back_up_to_initial_sl() {
        let cfg = cfg_with(false, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        plan_guardian_enforcement(&[pos(1, "BUY", 1.0950, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);

        // SL tightened (raised closer to entry) -- allowed, initial baseline stays 1.0950.
        let plan = plan_guardian_enforcement(&[pos(1, "BUY", 1.0980, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert!(plan.to_revert.is_empty());
        assert_eq!(approved.get(&1), Some(&1.0950));

        // Widened back to 1.0960 (still >= initial 1.0950) -- allowed without reverting.
        let plan2 = plan_guardian_enforcement(&[pos(1, "BUY", 1.0960, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert!(plan2.to_revert.is_empty());

        // Widened past initial 1.0950 -> reverts to 1.0950.
        let plan3 = plan_guardian_enforcement(&[pos(1, "BUY", 1.0940, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert_eq!(plan3.to_revert, vec![(1, 1.0950, 1.1100)]);
    }

    #[test]
    fn protect_sl_reverts_immediately_when_sl_fully_removed() {
        let cfg = cfg_with(true, true); // both rules on
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        plan_guardian_enforcement(&[pos(1, "BUY", 1.0950, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);

        // SL removed entirely: protect-SL should restore it immediately, NOT fall
        // through to the require-SL 60s countdown (it already knows the right value).
        let plan = plan_guardian_enforcement(&[pos(1, "BUY", 0.0, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert_eq!(plan.to_revert, vec![(1, 1.0950, 1.1100)]);
        assert!(plan.to_close.is_empty());
        assert!(plan.new_no_sl_warnings.is_empty());
        assert!(!warned.contains_key(&1));
    }

    #[test]
    fn protect_sl_disabled_never_reverts_even_when_loosened() {
        let cfg = cfg_with(false, false);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        plan_guardian_enforcement(&[pos(1, "BUY", 1.0950, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert!(approved.is_empty()); // never tracked since the rule is off

        let plan = plan_guardian_enforcement(&[pos(1, "BUY", 1.0800, 1.1100)], &cfg, false, t0, &mut approved, &mut warned);
        assert!(plan.to_revert.is_empty());
    }

    #[test]
    fn removed_sl_with_no_prior_baseline_falls_back_to_require_sl_countdown() {
        // protect_sl is on but this ticket was never seen with a real SL before,
        // so there's nothing to revert to -- require-SL's countdown should still apply.
        let cfg = cfg_with(true, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        let plan = plan_guardian_enforcement(&[pos(1, "BUY", 0.0, 0.0)], &cfg, false, t0, &mut approved, &mut warned);
        assert!(plan.to_revert.is_empty());
        assert_eq!(plan.new_no_sl_warnings, vec![1]);
    }

    #[test]
    fn multiple_positions_are_handled_independently_in_one_pass() {
        let cfg = cfg_with(true, true);
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();
        // Ticket 1: establishes a baseline. Ticket 2: starts a no-SL warning.
        plan_guardian_enforcement(
            &[pos(1, "BUY", 1.0950, 1.1100), pos(2, "SELL", 0.0, 0.0)],
            &cfg,
            false,
            t0,
            &mut approved,
            &mut warned,
        );

        // Ticket 1's SL loosened; ticket 2 still has no SL and grace has expired;
        // ticket 3 is a brand-new, healthy position.
        let plan = plan_guardian_enforcement(
            &[
                pos(1, "BUY", 1.0900, 1.1100),
                pos(2, "SELL", 0.0, 0.0),
                pos(3, "BUY", 1.0500, 1.2000),
            ],
            &cfg,
            false,
            t0 + Duration::from_secs(61),
            &mut approved,
            &mut warned,
        );
        assert_eq!(plan.to_revert, vec![(1, 1.0950, 1.1100)]);
        assert_eq!(plan.to_close, vec![(2, CloseReason::NoStopLoss)]);
        assert_eq!(approved.get(&3), Some(&1.0500));
    }

    // --- compute_breaches / breach_triggers_closure scenarios ---

    fn cfg_with_limits(daily_loss: bool, daily_drawdown: bool, cooldown: bool) -> GuardianConfig {
        let mut c = GuardianConfig::default();
        c.daily_loss_enabled = daily_loss;
        c.daily_loss_mode = GuardianLimitMode::Dollar(100.0);
        c.daily_drawdown_enabled = daily_drawdown;
        c.daily_drawdown_mode = GuardianLimitMode::Dollar(200.0);
        c.cooldown_enabled = cooldown;
        c
    }

    #[test]
    fn daily_loss_and_daily_drawdown_can_breach_simultaneously() {
        let cfg = cfg_with_limits(true, true, false);
        // Reference balance 10_000; realized loss of 150 (> 100 limit) AND
        // equity down to 9_700, i.e. a 300 drawdown from reference (> 200 limit).
        let breaches = compute_breaches(&cfg, Some(9_700.0), 10_000.0, -150.0, None, Instant::now());
        assert_eq!(breaches.len(), 2);
        assert!(breaches.iter().any(|b| matches!(b, GuardianBreach::DailyLoss { .. })));
        assert!(breaches.iter().any(|b| matches!(b, GuardianBreach::DailyDrawdown { .. })));
        // Both being active simultaneously must still trigger enforcement.
        assert!(breach_triggers_closure(&breaches));
    }

    #[test]
    fn only_one_of_daily_loss_or_drawdown_breaching_is_reported_alone() {
        let cfg = cfg_with_limits(true, true, false);
        // Realized loss of only 50 (under the 100 limit); equity unchanged (no drawdown).
        let breaches = compute_breaches(&cfg, Some(10_000.0), 10_000.0, -50.0, None, Instant::now());
        assert!(breaches.is_empty());
        assert!(!breach_triggers_closure(&breaches));
    }

    #[test]
    fn cooldown_only_breach_does_not_trigger_close_all() {
        let cfg = cfg_with_limits(false, false, true);
        let now = Instant::now();
        let breaches = compute_breaches(&cfg, Some(10_000.0), 10_000.0, 0.0, Some(now + Duration::from_secs(300)), now);
        assert_eq!(breaches.len(), 1);
        assert!(matches!(breaches[0], GuardianBreach::Cooldown { .. }));
        // A cooldown alone must still block new orders (checked elsewhere via
        // guardian_block_reason, which only needs a non-empty breach list) but
        // must NOT, by itself, close anything already open.
        assert!(!breach_triggers_closure(&breaches));

        // Also confirm it doesn't flip to true even when combined with an
        // unrelated, non-breaching loss/drawdown check.
        let cfg2 = cfg_with_limits(true, true, true);
        let breaches2 = compute_breaches(&cfg2, Some(10_000.0), 10_000.0, 0.0, Some(now + Duration::from_secs(300)), now);
        assert_eq!(breaches2.len(), 1);
        assert!(!breach_triggers_closure(&breaches2));
    }

    #[test]
    fn expired_cooldown_produces_no_breach() {
        let cfg = cfg_with_limits(false, false, true);
        let now = Instant::now();
        let breaches = compute_breaches(&cfg, Some(10_000.0), 10_000.0, 0.0, Some(now - Duration::from_secs(1)), now);
        assert!(breaches.is_empty());
    }

    #[test]
    fn unloaded_account_with_zero_equity_is_not_a_drawdown() {
        let cfg = GuardianConfig {
            enabled: true,
            mode: GuardianMode::Block,
            daily_drawdown_enabled: true,
            daily_drawdown_mode: GuardianLimitMode::Percent(1.0),
            daily_loss_enabled: false,
            max_risk_per_trade_enabled: true,
            ..Default::default()
        };
        assert!(compute_breaches(&cfg, Some(0.0), 10_000.0, 0.0, None, Instant::now()).is_empty());
        assert_eq!(remaining_daily_budget(&cfg, Some(0.0), 10_000.0, 0.0, 0.0), Some(100.0));
    }

    #[test]
    fn no_account_means_no_loss_or_drawdown_breach_even_if_realized_pnl_is_very_negative() {
        let cfg = cfg_with_limits(true, true, false);
        let breaches = compute_breaches(&cfg, None, 10_000.0, -5_000.0, None, Instant::now());
        assert!(breaches.is_empty());
    }

    // --- all three enforcement mechanisms together, with pre-existing state ---

    #[test]
    fn breach_overrides_in_progress_sl_tracking_for_every_position() {
        let cfg = cfg_with(true, true); // require_sl + protect_sl both on
        let mut approved = HashMap::new();
        let mut warned = HashMap::new();
        let t0 = Instant::now();

        // Build up real in-progress state across three positions while not breached:
        // ticket 1 gets an approved SL baseline, ticket 2 starts a no-SL warning,
        // ticket 3 is healthy from the start.
        let positions = vec![
            pos(1, "BUY", 1.0950, 1.1100),
            pos(2, "SELL", 0.0, 0.0),
            pos(3, "BUY", 1.0500, 1.2000),
        ];
        let plan0 = plan_guardian_enforcement(&positions, &cfg, false, t0, &mut approved, &mut warned);
        assert_eq!(plan0.new_no_sl_warnings, vec![2]);
        assert!(approved.contains_key(&1));
        assert!(approved.contains_key(&3));
        assert!(warned.contains_key(&2));

        // Now a daily loss/drawdown breach fires, well before ticket 2's grace
        // period would have expired and with ticket 1's SL untouched. Every
        // position must be closed, and nothing should also get a revert or a
        // fresh no-SL warning in this same pass.
        let plan1 = plan_guardian_enforcement(
            &positions,
            &cfg,
            true,
            t0 + Duration::from_secs(5),
            &mut approved,
            &mut warned,
        );
        assert_eq!(plan1.to_close.len(), 3);
        assert!(plan1.to_close.iter().all(|(_, r)| *r == CloseReason::Breach));
        assert!(plan1.to_revert.is_empty());
        assert!(plan1.new_no_sl_warnings.is_empty());
    }

    #[test]
    fn open_risk_is_measured_from_current_price() {
        // Opened 1.1000, now 1.0970, SL 1.0950: only 20 ticks ($2) are still at risk, not $5.
        let mut p = pos(1, "BUY", 1.0950, 0.0);
        p.current_price = 1.0970;
        assert!((position_sl_risk(&p, 1.0, 0.0001).unwrap() - 2.0).abs() < 1e-6);
        p.current_price = 0.0; // no quote yet: fall back to the open price
        assert!((position_sl_risk(&p, 1.0, 0.0001).unwrap() - 5.0).abs() < 1e-6);
    }

    fn pending(sl: f64) -> OrderItem {
        OrderItem {
            ticket: 2,
            symbol: "EURUSD".into(),
            order_type: "BUY LIMIT".into(),
            volume: 0.1,
            price: 1.1000,
            sl,
            tp: 0.0,
            time_setup: 0,
            comment: String::new(),
            tick_value: 0.0, // resolved through the spec fallback
            tick_size: 0.0,
        }
    }

    #[test]
    fn stacked_orders_add_up_against_the_budget() {
        let committed =
            open_and_pending_sl_risk(&[pos(1, "BUY", 1.0950, 0.0)], &[pending(1.0950)], |_| (1.0, 0.0001));
        assert!((committed - 10.0).abs() < 1e-6);
    }

    #[test]
    fn pending_orders_are_cancelled_on_breach_missing_sl_or_oversize() {
        let mut cfg = GuardianConfig::default();
        cfg.max_risk_per_trade_enabled = true;
        let spec = (1.0, 0.0001);
        let ok = pending(1.0950);
        assert!(order_cancel_reason(&ok, &cfg, false, Some(10.0), spec).is_none());
        assert!(order_cancel_reason(&ok, &cfg, false, Some(1.0), spec).is_some());
        assert!(order_cancel_reason(&ok, &cfg, true, None, spec).is_some());
        assert!(order_cancel_reason(&pending(0.0), &cfg, false, None, spec).is_some());
    }

    #[test]
    fn floating_profit_counts_toward_drawdown_headroom() {
        let mut cfg = cfg_with_limits(false, true, false);
        cfg.enabled = true;
        cfg.mode = GuardianMode::Block;
        cfg.max_risk_per_trade_enabled = true;
        let budget = remaining_daily_budget(&cfg, Some(10_300.0), 10_000.0, 0.0, 300.0);
        assert_eq!(budget, Some(500.0));
    }

    #[test]
    fn per_trade_max_risk_budget_and_sl_estimation() {
        let mut cfg = cfg_with_limits(true, true, false);
        cfg.enabled = true;
        cfg.mode = GuardianMode::Block;
        cfg.max_risk_per_trade_enabled = true;

        // Ref balance 10_000, equity 9_920 (dd=80 out of 200 -> rem=120),
        // realized -30, floating -20 (loss=50 out of 100 -> rem=50). Min budget = 50.
        let budget = remaining_daily_budget(&cfg, Some(9_920.0), 10_000.0, -30.0, -20.0).unwrap();
        assert!((budget - 50.0).abs() < 1e-6);

        // BUY at 50000 with SL at 49200 (800 pts), 0.10 lot, tick_size=0.01, tick_value=0.01 -> $80 risk (> $50).
        let risk_buy = estimate_trade_sl_risk_usd("BUY", 50000.0, 49200.0, 0.10, 0.01, 0.01).unwrap();
        assert!((risk_buy - 80.0).abs() < 1e-6);
        assert!(risk_buy > budget);

        // SL in profit on a BUY -> 0 risk.
        let risk_profit = estimate_trade_sl_risk_usd("BUY_LIMIT", 50000.0, 50100.0, 0.10, 0.01, 0.01).unwrap();
        assert_eq!(risk_profit, 0.0);

        // Warning mode disables budget enforcement.
        cfg.mode = GuardianMode::Warning;
        assert!(remaining_daily_budget(&cfg, Some(9_920.0), 10_000.0, -30.0, -20.0).is_none());
    }
}
