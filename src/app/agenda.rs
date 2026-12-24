//! Agenda drawer: a monthly calendar of daily PnL (realized, plus live floating today).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate, TimeZone};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Stroke, StrokeKind};

use crate::protocol::{DriverCommand, HistoryDealItem, PositionItem};
use crate::theme::ThemePalette;

use super::AdvancedMetaApp;

/// How often an unfinished month is re-fetched (also the retry delay after a failure).
const REFRESH: Duration = Duration::from_secs(60);
const MASK: &str = "••••";

/// (year, month 1..=12)
type Month = (i32, u32);

#[derive(Default)]
pub(super) struct AgendaState {
    /// `None` follows the current month.
    month: Option<Month>,
    selected: Option<NaiveDate>,
    cache: HashMap<Month, CachedMonth>,
    pending: Option<Pending>,
    login: Option<i64>,
}

struct CachedMonth {
    deals: Vec<HistoryDealItem>,
    fetched_at: Instant,
    /// Fetched after the month was over, so it cannot change any more.
    complete: bool,
}

struct Pending {
    id: String,
    month: Month,
    sent: Instant,
    failed: bool,
}

impl AgendaState {
    pub(super) fn on_history(&mut self, request_id: &str, deals: Vec<HistoryDealItem>) {
        let Some(p) = self.pending.take_if(|p| p.id == request_id) else {
            return;
        };
        // Two days of slack for the server/local clock offset.
        let complete = Local::now().timestamp() > month_range(p.month).1 + 2 * 86_400;
        self.cache.insert(p.month, CachedMonth { deals, fetched_at: Instant::now(), complete });
    }

    pub(super) fn on_error(&mut self, request_id: &str) {
        if let Some(p) = self.pending.as_mut().filter(|p| p.id == request_id) {
            p.failed = true;
        }
    }

    /// A position opened or closed: unfinished months are out of date.
    pub(super) fn invalidate(&mut self) {
        self.cache.retain(|_, c| c.complete);
    }
}

fn prev_month((y, m): Month) -> Month {
    if m == 1 { (y - 1, 12) } else { (y, m - 1) }
}

fn next_month((y, m): Month) -> Month {
    if m == 12 { (y + 1, 1) } else { (y, m + 1) }
}

fn first_day((y, m): Month) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default()
}

/// Unix seconds of the local start of this month and of the next one.
fn month_range(month: Month) -> (i64, i64) {
    let ts = |d: NaiveDate| {
        let midnight = d.and_hms_opt(0, 0, 0).unwrap_or_default();
        Local
            .from_local_datetime(&midnight)
            .earliest()
            .map_or_else(|| midnight.and_utc().timestamp(), |t| t.timestamp())
    };
    (ts(first_day(month)), ts(first_day(next_month(month))))
}

/// MT5 stamps deals with the broker server's wall clock (`server_offset` seconds ahead of UTC),
/// so the offset has to come off before converting to the local day.
// shortcut: today's offset is applied to all deals, so across a broker DST change a deal within
// an hour of midnight can land a day off; store offsets per date if that ever matters.
fn local_day(ts: i64, server_offset: i64) -> Option<NaiveDate> {
    Local
        .timestamp_opt(ts - server_offset, 0)
        .earliest()
        .map(|t| t.date_naive())
}

fn net(d: &HistoryDealItem) -> f64 {
    d.profit + d.commission + d.swap
}

/// Combines same-day entry (`IN`) commission deals into their matching closing trade (`position_id > 0`)
/// so the day-details list shows net PnL per trade instead of a separate commission line.
fn day_trade_rows<'a>(deals: &[&'a HistoryDealItem]) -> Vec<(&'a HistoryDealItem, f64)> {
    let mut entry_by_pos: HashMap<u64, f64> = HashMap::new();
    let mut has_closing: HashSet<u64> = HashSet::new();
    for &d in deals {
        if d.position_id == 0 {
            continue;
        }
        if d.entry == "IN" {
            *entry_by_pos.entry(d.position_id).or_insert(0.0) += net(d);
        } else {
            has_closing.insert(d.position_id);
        }
    }
    let mut sorted: Vec<&'a HistoryDealItem> = deals.to_vec();
    sorted.sort_by_key(|d| d.time);
    let mut rows = Vec::with_capacity(sorted.len());
    for d in sorted {
        if d.entry == "IN" && d.position_id > 0 && has_closing.contains(&d.position_id) {
            continue;
        }
        let extra = if d.entry != "IN" && d.position_id > 0 {
            entry_by_pos.remove(&d.position_id).unwrap_or(0.0)
        } else {
            0.0
        };
        rows.push((d, net(d) + extra));
    }
    rows
}

#[derive(Default)]
struct Day<'a> {
    net: f64,
    trades: usize,
    deals: Vec<&'a HistoryDealItem>,
}

#[derive(Default)]
struct Summary {
    net: f64,
    total_win: f64,
    total_loss: f64,
    wins: usize,
    losses: usize,
    trades: usize,
    trading_days: usize,
    win_days: usize,
    loss_days: usize,
}

/// Groups the month's BUY/SELL deals by local day; balance, credit etc. are ignored.
/// Opening deals count towards net (brokers charge commission there) but are not trades.
fn aggregate<'a>(
    deals: impl Iterator<Item = &'a HistoryDealItem>,
    month: Month,
    server_offset: i64,
) -> (BTreeMap<NaiveDate, Day<'a>>, Summary) {
    let mut days: BTreeMap<NaiveDate, Day<'a>> = BTreeMap::new();
    let mut sum = Summary::default();
    let mut seen = HashSet::new();
    for d in deals {
        if !matches!(d.deal_type.as_str(), "BUY" | "SELL") {
            continue;
        }
        let Some(date) = local_day(d.time, server_offset).filter(|x| (x.year(), x.month()) == month) else {
            continue;
        };
        let pnl = net(d);
        let closing = d.entry != "IN";
        // A free opening deal carries no information.
        if !seen.insert(d.ticket) || (!closing && pnl == 0.0) {
            continue;
        }
        let day = days.entry(date).or_default();
        day.net += pnl;
        day.deals.push(d);
        sum.net += pnl;
        if closing {
            day.trades += 1;
            sum.trades += 1;
            if pnl > 0.0 {
                sum.wins += 1;
                sum.total_win += pnl;
            } else if pnl < 0.0 {
                sum.losses += 1;
                sum.total_loss += pnl;
            }
        }
    }
    for day in days.values().filter(|d| !d.deals.is_empty()) {
        sum.trading_days += 1;
        if day.net > 0.004 {
            sum.win_days += 1;
        } else if day.net < -0.004 {
            sum.loss_days += 1;
        }
    }
    (days, sum)
}

/// Open positions' live PnL, only for the month containing `today`. MT5 positions carry no
/// commission: it is on the opening deal, so already counted as realized.
fn live_floating(positions: &[PositionItem], month: Month, today: NaiveDate) -> Option<f64> {
    (month == (today.year(), today.month()) && !positions.is_empty())
        .then(|| positions.iter().map(|p| p.profit + p.swap).sum())
}

/// What a calendar day shows: its realized PnL, plus `floating` if it is today.
fn day_pnl(days: &BTreeMap<NaiveDate, Day>, date: NaiveDate, today: NaiveDate, floating: Option<f64>) -> Option<f64> {
    let realized = days.get(&date).map(|d| d.net);
    match floating.filter(|_| date == today) {
        Some(f) => Some(realized.unwrap_or(0.0) + f),
        None => realized,
    }
}

impl Summary {
    /// Month net including live PnL; `net` itself stays realized for the closed-trade stats.
    fn live_net(&self, floating: Option<f64>) -> f64 {
        self.net + floating.unwrap_or(0.0)
    }

    fn win_rate(&self) -> Option<f64> {
        (self.trades > 0).then(|| self.wins as f64 * 100.0 / self.trades as f64)
    }

    /// Infinite when there are wins and no losses, `None` when there is neither.
    fn profit_factor(&self) -> Option<f64> {
        (self.total_win > 0.0 || self.total_loss < 0.0).then(|| self.total_win / self.total_loss.abs())
    }

    /// Net per closed trade, opening commissions included.
    fn expectancy(&self) -> Option<f64> {
        (self.trades > 0).then(|| self.net / self.trades as f64)
    }

    fn avg_win(&self) -> Option<f64> {
        (self.wins > 0).then(|| self.total_win / self.wins as f64)
    }

    fn avg_loss(&self) -> Option<f64> {
        (self.losses > 0).then(|| self.total_loss / self.losses as f64)
    }

    fn risk_reward(&self) -> Option<f64> {
        Some(self.avg_win()? / self.avg_loss()?.abs())
    }
}

#[derive(Default)]
struct Performance {
    best: Option<f64>,
    worst: Option<f64>,
    /// Largest peak-to-trough fall of realized PnL within the month, >= 0.
    max_drawdown: f64,
    sharpe: Option<f64>,
}

fn performance(days: &BTreeMap<NaiveDate, Day>) -> Performance {
    let mut perf = Performance::default();
    let (mut equity, mut peak) = (0.0_f64, 0.0_f64);
    for day in days.values() {
        let mut deals = day.deals.clone();
        deals.sort_by_key(|d| (d.time, d.ticket));
        for d in deals {
            let pnl = net(d);
            equity += pnl;
            peak = peak.max(equity);
            perf.max_drawdown = perf.max_drawdown.max(peak - equity);
            if d.entry != "IN" {
                perf.best = Some(perf.best.map_or(pnl, |b| b.max(pnl)));
                perf.worst = Some(perf.worst.map_or(pnl, |w| w.min(pnl)));
            }
        }
    }
    let daily: Vec<f64> = days.values().map(|d| d.net).collect();
    perf.sharpe = sharpe(&daily);
    perf
}

/// Annualized (sqrt 252) Sharpe of daily PnL over trading days, risk-free rate 0.
fn sharpe(daily: &[f64]) -> Option<f64> {
    if daily.len() < 2 {
        return None;
    }
    let n = daily.len() as f64;
    let mean = daily.iter().sum::<f64>() / n;
    let std = (daily.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    (std > 1e-9).then(|| mean / std * 252f64.sqrt())
}

/// Month return on `balance - realized` (starting capital plus the month's deposits/withdrawals;
/// the balance holds no floating PnL, so only `realized` is taken back out of it).
/// Only meaningful for the current month, whose end balance is the live one.
fn return_pct(balance: f64, realized: f64, net: f64) -> Option<f64> {
    let base = balance - realized;
    (base > 0.0).then(|| net * 100.0 / base)
}

fn ratio(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_infinite() => "∞".to_string(),
        Some(x) => format!("{x:.2}"),
        None => "—".to_string(),
    }
}

fn stat(ui: &mut egui::Ui, label: &str, value: String, color: Color32, tip: &str, pal: &ThemePalette) {
    let resp = egui::Frame::new()
        .stroke(Stroke::new(1.0, pal.muted_fg.gamma_multiply(0.25)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).size(10.0).color(pal.muted_fg));
            ui.label(RichText::new(value).size(13.0).strong().color(color));
        })
        .response;
    if !tip.is_empty() {
        resp.on_hover_text(tip);
    }
}

fn sign(v: f64) -> &'static str {
    if v > 0.004 {
        "+"
    } else if v < -0.004 {
        "-"
    } else {
        ""
    }
}

fn money(v: f64, hidden: bool) -> String {
    if hidden {
        return MASK.to_string();
    }
    format!("{}${:.2}", sign(v), v.abs())
}

/// Short form for a calendar cell: `+$245`, `-$1.2k`.
fn compact(v: f64) -> String {
    let a = v.abs();
    let body = if a >= 999_500.0 {
        format!("{:.1}M", a / 1_000_000.0)
    } else if a >= 9_950.0 {
        format!("{:.0}k", a / 1_000.0)
    } else if a >= 999.5 {
        format!("{:.1}k", a / 1_000.0)
    } else if a >= 9.995 {
        format!("{a:.0}")
    } else {
        format!("{a:.1}")
    };
    format!("{}${body}", sign(v))
}

fn pnl_color(v: f64, pal: &ThemePalette) -> Color32 {
    match sign(v) {
        "+" => pal.ok_fg,
        "-" => pal.err_fg,
        _ => pal.muted_fg,
    }
}

fn card(ui: &mut egui::Ui, color: Color32, label: &str, value: String, note: String, pal: &ThemePalette) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).size(12.0).color(pal.muted_fg));
            ui.label(RichText::new(value).size(18.0).strong().color(color));
            ui.label(RichText::new(note).size(12.0).color(pal.muted_fg));
        });
}

impl AdvancedMetaApp {
    fn agenda_fetch_if_needed(&mut self, month: Month, current: Month) {
        let login = self.hello.as_ref().map(|h| h.account);
        if login.is_some() && login != self.agenda.login {
            self.agenda.cache.clear();
            self.agenda.pending = None;
            self.agenda.login = login;
        }
        if !self.mt5_connected || self.terminal_switching || month > current {
            return;
        }
        let fresh = self
            .agenda
            .cache
            .get(&month)
            .is_some_and(|c| c.complete || c.fetched_at.elapsed() < REFRESH);
        let waiting = self
            .agenda
            .pending
            .as_ref()
            .is_some_and(|p| p.month == month && p.sent.elapsed() < REFRESH);
        if fresh || waiting {
            return;
        }
        let (from, to) = month_range(month);
        let id = self.next_req_id("agenda");
        self.agenda.pending = Some(Pending { id: id.clone(), month, sent: Instant::now(), failed: false });
        self.worker.send(&DriverCommand::GetDeals {
            request_id: id,
            from_ts: from - 2 * 86_400,
            to_ts: to + 2 * 86_400,
        });
    }

    pub(super) fn current_month_live_net(&self) -> Option<f64> {
        let today = Local::now().date_naive();
        let current = (today.year(), today.month());
        let month = self.agenda.month.unwrap_or(current);
        let cached = self
            .agenda
            .cache
            .get(&month)
            .map(|c| c.deals.as_slice())
            .unwrap_or(&[]);
        let (_, sum) = aggregate(
            self.history_deals.iter().chain(cached),
            month,
            self.news_state.server_offset,
        );
        let floating = live_floating(&self.positions, month, today);
        if sum.trades == 0 && floating.is_none() {
            None
        } else {
            Some(sum.live_net(floating))
        }
    }

    pub(super) fn render_right_agenda(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let s = self.s().agenda;
        let hidden = self.hide_sensitive_info;
        let today = Local::now().date_naive();
        let current = (today.year(), today.month());
        let month = self.agenda.month.unwrap_or(current);
        self.agenda_fetch_if_needed(month, current);
        let loading = self.agenda.pending.as_ref().is_some_and(|p| p.month == month && !p.failed);
        let failed = self.agenda.pending.as_ref().is_some_and(|p| p.month == month && p.failed);

        let mut go_to = None;
        let mut selected = self.agenda.selected;

        // Month navigator
        ui.horizontal(|ui| {
            if ui.button("<").on_hover_text(s.prev_month).clicked() {
                go_to = Some(prev_month(month));
            }
            ui.strong(format!("{} {}", s.months[month.1 as usize - 1], month.0));
            if ui.add_enabled(month < current, egui::Button::new(">")).on_hover_text(s.next_month).clicked() {
                go_to = Some(next_month(month));
            }
            if month != current && ui.small_button(s.today).clicked() {
                go_to = Some(current);
            }
            if loading {
                ui.add(egui::Spinner::new().size(12.0));
            }
        });
        if failed {
            ui.colored_label(pal.err_fg, s.load_failed);
        }
        ui.add_space(4.0);

        egui::ScrollArea::vertical().id_salt("agenda_scroll").auto_shrink([false, false]).show(ui, |ui| {
            // The Toolbox history (when loaded) is merged in so fresh closes show at once.
            let cached = self.agenda.cache.get(&month).map(|c| c.deals.as_slice()).unwrap_or(&[]);
            let (days, sum) = aggregate(
                self.history_deals.iter().chain(cached),
                month,
                self.news_state.server_offset,
            );

            let floating = live_floating(&self.positions, month, today);
            let total = sum.live_net(floating);
            let win_rate = sum.win_rate().map_or_else(|| "—".to_string(), |r| format!("{r:.0}%"));
            let mut net_note = format!("{} {} · {} {}", sum.trading_days, s.trading_days, sum.trades, s.trades);
            // Needs the whole month loaded, or the net (and so the base) would be partial.
            let month_return = self
                .account
                .as_ref()
                .filter(|_| month == current && self.agenda.cache.contains_key(&month))
                .and_then(|a| return_pct(a.balance, sum.net, total));
            if let Some(r) = month_return {
                net_note = format!("{}: {r:+.2}% · {net_note}", s.return_label);
            }
            card(ui, pnl_color(total, &pal), s.net_pnl, money(total, hidden), net_note, &pal);
            ui.columns(2, |cols| {
                card(&mut cols[0], pal.ok_fg, s.total_win, money(sum.total_win, hidden),
                    format!("{} · {win_rate}", sum.wins), &pal);
                card(&mut cols[1], pal.err_fg, s.total_loss, money(sum.total_loss, hidden),
                    format!("{}", sum.losses), &pal);
            });
            ui.label(
                RichText::new(format!("{}: {} / {}: {}", s.win_days, sum.win_days, s.loss_days, sum.loss_days))
                    .size(12.0)
                    .color(pal.muted_fg),
            );
            ui.add_space(6.0);

            // Calendar grid, Monday first
            const GAP: f32 = 3.0;
            let cell_w = ((ui.available_width() - 6.0 * GAP) / 7.0).floor().max(10.0);
            let cell = egui::vec2(cell_w, (cell_w * 0.95).clamp(30.0, 48.0));
            let font = FontId::proportional((cell_w * 0.24).clamp(10.0, 12.5));
            ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
            ui.horizontal(|ui| {
                for name in s.weekdays {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(cell_w, 14.0), egui::Sense::hover());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, name, font.clone(), pal.muted_fg);
                }
            });
            let first = first_day(month);
            let lead = first.weekday().num_days_from_monday() as usize;
            let len = (first_day(next_month(month)) - first).num_days() as usize;
            for week in 0..(lead + len).div_ceil(7) {
                ui.horizontal(|ui| {
                    for col in 0..7 {
                        let (rect, resp) = ui.allocate_exact_size(cell, egui::Sense::click());
                        let Some(date) = (week * 7 + col)
                            .checked_sub(lead)
                            .filter(|i| *i < len)
                            .and_then(|i| first.with_day(i as u32 + 1))
                        else {
                            continue;
                        };
                        let pnl = day_pnl(&days, date, today, floating);
                        let fill = match pnl {
                            Some(v) if sign(v) != "" => pnl_color(v, &pal).gamma_multiply(0.18),
                            _ => Color32::TRANSPARENT,
                        };
                        let stroke = if selected == Some(date) {
                            Stroke::new(2.0, pal.accent)
                        } else if date == today {
                            Stroke::new(1.5, pal.accent)
                        } else if resp.hovered() {
                            Stroke::new(1.0, pal.muted_fg)
                        } else {
                            Stroke::new(1.0, pal.muted_fg.gamma_multiply(0.25))
                        };
                        let p = ui.painter();
                        p.rect(rect, CornerRadius::same(5), fill, stroke, StrokeKind::Inside);
                        p.text(
                            rect.left_top() + egui::vec2(3.0, 2.0),
                            Align2::LEFT_TOP,
                            date.day(),
                            font.clone(),
                            if date == today { pal.accent } else { ui.visuals().text_color() },
                        );
                        // Below this width the tint alone carries the result.
                        if let Some(v) = pnl.filter(|_| cell_w >= 28.0) {
                            let text = if hidden { "••".to_string() } else { compact(v) };
                            p.with_clip_rect(rect).text(
                                rect.center_bottom() - egui::vec2(0.0, 3.0),
                                Align2::CENTER_BOTTOM,
                                text,
                                font.clone(),
                                pnl_color(v, &pal),
                            );
                        }
                        let tip = match pnl {
                            Some(v) => {
                                let trades = days.get(&date).map_or(0, |d| d.trades);
                                format!("{date}  {}  ({trades} {})", money(v, hidden), s.trades)
                            }
                            None => date.to_string(),
                        };
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
                        if resp.on_hover_text(tip).clicked() {
                            selected = Some(date);
                        }
                    }
                });
            }

            // Day details
            if let Some(date) = selected.filter(|d| (d.year(), d.month()) == month) {
                ui.add_space(8.0);
                let day = days.get(&date);
                ui.horizontal(|ui| {
                    ui.strong(date.to_string());
                    if let Some(v) = day_pnl(&days, date, today, floating) {
                        ui.colored_label(pnl_color(v, &pal), money(v, hidden));
                    }
                });
                if let Some(f) = floating.filter(|_| date == today) {
                    let realized = money(day.map_or(0.0, |d| d.net), hidden);
                    ui.label(
                        RichText::new(format!("{}: {realized} · {}: {}", s.realized, s.floating, money(f, hidden)))
                            .size(11.5)
                            .color(pal.muted_fg),
                    );
                }
                ui.separator();
                let deals = day.map(|d| d.deals.as_slice()).unwrap_or(&[]);
                let rows = day_trade_rows(deals);
                if rows.is_empty() {
                    ui.colored_label(pal.muted_fg, s.no_trades);
                }
                for (d, trade_pnl) in rows {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&d.symbol).strong().size(11.0));
                        ui.label(
                            RichText::new(format!("{} {}", d.deal_type, d.entry)).size(11.5).color(pal.muted_fg),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(money(trade_pnl, hidden))
                                    .size(11.0)
                                    .color(pnl_color(trade_pnl, &pal)),
                            );
                        });
                    });
                }
            }

            // Performance of the month shown above
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            let perf = performance(&days);
            let title = format!("{} · {} {}", s.performance, s.months[month.1 as usize - 1], month.0);
            egui::CollapsingHeader::new(RichText::new(title).strong().size(11.0))
                .id_salt("agenda_performance")
                .default_open(true)
                .show_unindented(ui, |ui| {
                    let text = ui.visuals().text_color();
                    let cash = |v: Option<f64>| match v {
                        Some(v) => (money(v, hidden), pnl_color(v, &pal)),
                        None => ("—".to_string(), pal.muted_fg),
                    };
                    let breakeven = sum.trades - sum.wins - sum.losses;
                    let rate = format!("{win_rate} ({}/{})", sum.wins, sum.trades);
                    let split = format!(
                        "{}: {} · {}: {} · {}: {breakeven}",
                        s.wins, sum.wins, s.losses, sum.losses, s.breakeven
                    );
                    let drawdown = cash((sum.trades > 0).then_some(-perf.max_drawdown));
                    let rows = [
                        [
                            (s.win_rate, (rate, text), split.as_str()),
                            (s.profit_factor, (ratio(sum.profit_factor()), text), s.tip_profit_factor),
                        ],
                        [
                            (s.expectancy, cash(sum.expectancy()), s.tip_expectancy),
                            (s.risk_reward, (ratio(sum.risk_reward()), text), s.tip_risk_reward),
                        ],
                        [(s.avg_win, cash(sum.avg_win()), ""), (s.avg_loss, cash(sum.avg_loss()), "")],
                        [(s.best_trade, cash(perf.best), ""), (s.worst_trade, cash(perf.worst), "")],
                        [
                            (s.max_drawdown, drawdown, s.tip_max_drawdown),
                            (s.sharpe, (ratio(perf.sharpe), text), s.tip_sharpe),
                        ],
                    ];
                    for row in rows {
                        ui.columns(2, |cols| {
                            for (col, (label, (value, color), tip)) in cols.iter_mut().zip(row) {
                                stat(col, label, value, color, tip, &pal);
                            }
                        });
                    }
                });
        });

        self.agenda.selected = selected;
        if let Some(m) = go_to {
            self.agenda.month = (m != current).then_some(m);
            self.agenda.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deal(ticket: u64, day: (i32, u32, u32), deal_type: &str, entry: &str, profit: f64) -> HistoryDealItem {
        let noon = NaiveDate::from_ymd_opt(day.0, day.1, day.2).unwrap().and_hms_opt(12, 0, 0).unwrap();
        HistoryDealItem {
            ticket,
            order: ticket,
            position_id: ticket,
            time: Local.from_local_datetime(&noon).earliest().unwrap().timestamp(),
            symbol: "EURUSD".into(),
            deal_type: deal_type.into(),
            entry: entry.into(),
            volume: 0.1,
            price: 1.1,
            commission: -1.0,
            swap: -0.5,
            profit,
            fee: 0.0,
            comment: String::new(),
        }
    }

    fn position(profit: f64, swap: f64) -> PositionItem {
        PositionItem {
            ticket: 1,
            symbol: "EURUSD".into(),
            side: "BUY".into(),
            volume: 0.1,
            open_price: 1.1,
            current_price: 1.1,
            sl: 0.0,
            tp: 0.0,
            profit,
            swap,
            open_time: 0,
            comment: String::new(),
            tick_value: 0.0,
            tick_size: 0.0,
        }
    }

    #[test]
    fn todays_cell_and_month_net_include_floating() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let yesterday = today.pred_opt().unwrap();
        let deals = [deal(1, (2026, 3, 9), "SELL", "OUT", 11.5), deal(2, (2026, 3, 10), "SELL", "OUT", 21.5)];
        let (days, sum) = aggregate(deals.iter(), (2026, 3), 0);
        for (profit, swap) in [(30.0, -5.0), (-70.0, -5.0)] {
            let open = [position(profit, swap), position(1.0, 0.0)];
            let floating = live_floating(&open, (2026, 3), today);
            let live = profit + swap + 1.0;
            assert_eq!(floating, Some(live));
            assert_eq!(day_pnl(&days, today, today, floating), Some(20.0 + live));
            assert_eq!(day_pnl(&days, yesterday, today, floating), Some(10.0));
            assert_eq!(sum.live_net(floating), 30.0 + live);
            assert_eq!((sum.net, sum.trades, sum.wins), (30.0, 2, 2));
        }
        // Open positions with nothing closed today still show on today's cell.
        let tomorrow = today.succ_opt().unwrap();
        assert_eq!(day_pnl(&days, tomorrow, tomorrow, Some(-4.0)), Some(-4.0));
    }

    #[test]
    fn day_trade_rows_merges_entry_commission_into_closing_trade() {
        let mut entry = deal(1, (2026, 3, 10), "BUY", "IN", 0.0);
        entry.position_id = 777;
        entry.commission = -3.5;
        entry.swap = 0.0;
        let mut exit = deal(2, (2026, 3, 10), "SELL", "OUT", 50.0);
        exit.position_id = 777;
        exit.commission = 0.0;
        exit.swap = 0.0;
        let mut orphan_in = deal(3, (2026, 3, 10), "BUY", "IN", 0.0);
        orphan_in.position_id = 888;
        orphan_in.commission = -2.0;
        orphan_in.swap = 0.0;

        let rows = day_trade_rows(&[&entry, &exit, &orphan_in]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0.ticket, 2);
        assert!((rows[0].1 - 46.5).abs() < 1e-9);
        assert_eq!(rows[1].0.ticket, 3);
        assert!((rows[1].1 - (-2.0)).abs() < 1e-9);
    }

    #[test]
    fn server_time_deals_stay_on_their_local_day() {
        // Late on Mar 10 and on the last evening of March, as a UTC+3 broker stamps them.
        let offset = 3 * 3600;
        let at = |ticket, d| {
            let mut x = deal(ticket, (2026, 3, d), "SELL", "OUT", 11.5);
            x.time += 11 * 3600 + 1800 + offset; // noon -> 23:30 local, in server time
            x
        };
        let deals = [at(1, 10), at(2, 31)];
        let date = |d| NaiveDate::from_ymd_opt(2026, 3, d).unwrap();
        let (days, _) = aggregate(deals.iter(), (2026, 3), offset);
        assert_eq!(days.keys().copied().collect::<Vec<_>>(), [date(10), date(31)]);
        // Today's cell gets its own close plus floating; tomorrow gets nothing.
        assert_eq!(day_pnl(&days, date(10), date(10), Some(5.0)), Some(15.0));
        assert_eq!(day_pnl(&days, date(11), date(10), Some(5.0)), None);
        // Ignoring the offset is the bug: one deal hops a day, the other out of the month.
        let (hopped, _) = aggregate(deals.iter(), (2026, 3), 0);
        assert_eq!(hopped.keys().copied().collect::<Vec<_>>(), [date(11)]);
    }

    #[test]
    fn floating_leaves_other_months_alone() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let open = [position(50.0, 0.0)];
        for month in [(2026, 2), (2026, 4), (2025, 3)] {
            assert_eq!(live_floating(&open, month, today), None);
        }
        assert_eq!(live_floating(&[], (2026, 3), today), None);
    }

    #[test]
    fn groups_by_local_day_and_totals_the_month() {
        let deals = [
            deal(1, (2026, 3, 2), "BUY", "IN", 0.0),
            deal(2, (2026, 3, 2), "SELL", "OUT", 101.5),
            deal(3, (2026, 3, 3), "BUY", "OUT", -48.5),
            deal(4, (2026, 3, 3), "BALANCE", "IN", 10_000.0),
            deal(5, (2026, 3, 3), "CREDIT", "IN", 500.0),
            deal(6, (2026, 4, 1), "SELL", "OUT", 999.0),
        ];
        // Chained twice: history and cache overlap, tickets must count once.
        let (days, sum) = aggregate(deals.iter().chain(deals.iter()), (2026, 3), 0);
        assert_eq!(days.len(), 2);
        let d2 = &days[&NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()];
        assert!((d2.net - 98.5).abs() < 1e-9);
        assert_eq!((d2.trades, d2.deals.len()), (1, 2));
        assert!((sum.net - 48.5).abs() < 1e-9);
        assert!((sum.total_win - 100.0).abs() < 1e-9);
        assert!((sum.total_loss + 50.0).abs() < 1e-9);
        assert_eq!((sum.wins, sum.losses, sum.trades), (1, 1, 2));
        assert_eq!((sum.trading_days, sum.win_days, sum.loss_days), (2, 1, 1));
    }

    fn metrics(profits: &[(u32, f64)]) -> (Summary, Performance) {
        let deals: Vec<_> = profits
            .iter()
            .enumerate()
            // +1.5 cancels the helper's commission and swap, so net == the given value.
            .map(|(i, &(day, p))| deal(i as u64 + 1, (2026, 3, day), "SELL", "OUT", p + 1.5))
            .collect();
        let (days, sum) = aggregate(deals.iter(), (2026, 3), 0);
        let perf = performance(&days);
        (sum, perf)
    }

    #[test]
    fn performance_of_a_mixed_month() {
        let (sum, perf) = metrics(&[(2, 100.0), (3, -40.0), (3, -30.0), (4, 50.0), (4, 0.0)]);
        assert_eq!(sum.win_rate(), Some(40.0));
        assert_eq!(sum.profit_factor(), Some(150.0 / 70.0));
        assert_eq!(sum.expectancy(), Some(16.0));
        assert_eq!((sum.avg_win(), sum.avg_loss()), (Some(75.0), Some(-35.0)));
        assert_eq!(sum.risk_reward(), Some(75.0 / 35.0));
        assert_eq!((perf.best, perf.worst, perf.max_drawdown), (Some(100.0), Some(-40.0), 70.0));
        // Daily PnL is 100, -70, 50: mean 80/3, sample variance 22900/3.
        let expected = (80.0 / 3.0) / (22_900.0f64 / 3.0).sqrt() * 252f64.sqrt();
        assert!((perf.sharpe.unwrap() - expected).abs() < 1e-9);
    }

    #[test]
    fn performance_edge_cases() {
        let (none, perf) = metrics(&[]);
        assert_eq!((none.win_rate(), none.profit_factor()), (None, None));
        assert_eq!((none.expectancy(), none.risk_reward()), (None, None));
        assert_eq!((perf.best, perf.worst, perf.max_drawdown, perf.sharpe), (None, None, 0.0, None));

        let (wins, perf) = metrics(&[(2, 10.0), (3, 10.0)]);
        assert_eq!(wins.win_rate(), Some(100.0));
        assert_eq!(ratio(wins.profit_factor()), "∞");
        assert_eq!((wins.avg_loss(), wins.risk_reward()), (None, None));
        assert_eq!((perf.max_drawdown, perf.sharpe), (0.0, None)); // zero stddev

        let (losses, perf) = metrics(&[(2, -10.0), (3, -20.0)]);
        assert_eq!((losses.win_rate(), losses.profit_factor()), (Some(0.0), Some(0.0)));
        assert_eq!((losses.avg_win(), perf.max_drawdown), (None, 30.0));
        assert!(perf.sharpe.unwrap() < 0.0);

        assert_eq!(sharpe(&[5.0]), None);
        assert_eq!(ratio(None), "—");
        assert_eq!(return_pct(1100.0, 100.0, 100.0), Some(10.0));
        assert_eq!(return_pct(50.0, 100.0, 100.0), None);
        // Floating is not in the balance: the base ignores it.
        assert_eq!(return_pct(1100.0, 100.0, 50.0), Some(5.0));
    }

    #[test]
    fn month_navigation_crosses_years() {
        assert_eq!(prev_month((2026, 1)), (2025, 12));
        assert_eq!(next_month((2025, 12)), (2026, 1));
        assert_eq!(next_month((2026, 5)), (2026, 6));
        assert_eq!(prev_month((2026, 5)), (2026, 4));
    }

    #[test]
    fn compact_and_masked_money() {
        assert_eq!(compact(245.0), "+$245");
        assert_eq!(compact(-1234.0), "-$1.2k");
        assert_eq!(compact(0.0), "$0.0");
        assert_eq!(money(-3.5, false), "-$3.50");
        assert_eq!(money(-3.5, true), MASK);
    }
}
