//! News drawer: settings, background refresh, 5-minute alert and the panel UI.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use chrono::{Datelike, Local, TimeZone, Timelike, Utc, Weekday};
use eframe::egui::{self, Color32, RichText};

use crate::config::{workspace_file_path, NewsImpact, NewsSource, WorkspaceConfig};
use crate::news::{
    due_alerts, enrich_missing_actuals, fetch, fmt_countdown, has_pending_actual, load_cache,
    save_cache, CacheEntry, NewsCache, NewsFilter, NewsItem, POST_RELEASE_REFRESH_SEC, REFRESH_SEC,
};
use crate::theme::{contrast_text, ThemePalette};

use super::AdvancedMetaApp;

type FetchResult = Result<Vec<NewsItem>, String>;

pub(super) struct NewsState {
    pub(super) source: NewsSource,
    pub(super) filter: NewsFilter,
    pub(super) show_on_chart: bool,
    pub(super) sound_alert: bool,
    pub(super) pulse_high_impact: bool,
    /// Broker server time minus UTC, to place events on the chart's time axis.
    pub(super) server_offset: i64,
    pub(super) items: Vec<NewsItem>,
    search: String,
    /// Last good calendar per source; `items` is a copy of the selected one.
    cache: NewsCache,
    cache_path: PathBuf,
    errors: HashMap<NewsSource, String>,
    /// Last request per source, so a failing source is not retried on every switch.
    attempted: HashMap<NewsSource, Instant>,
    /// In-flight requests; they survive a source switch and still fill the cache.
    pending: HashMap<NewsSource, Receiver<FetchResult>>,
    alerted: HashSet<(i64, String, String)>,
    last_clock_base: Option<i64>,
}

impl NewsState {
    pub(super) fn new(cfg: &WorkspaceConfig) -> Self {
        Self::with_cache(cfg, workspace_file_path().with_file_name("news_cache.json"))
    }

    fn with_cache(cfg: &WorkspaceConfig, cache_path: PathBuf) -> Self {
        let mut state = Self {
            source: cfg.news_source,
            filter: NewsFilter {
                high: cfg.news_show_high,
                medium: cfg.news_show_medium,
                low: cfg.news_show_low,
                symbol_only: false,
                show_past: cfg.news_show_past,
            },
            show_on_chart: cfg.news_show_on_chart,
            sound_alert: cfg.news_sound_alert,
            pulse_high_impact: cfg.news_pulse_high_impact,
            server_offset: cfg.news_server_offset_sec,
            items: Vec::new(),
            search: String::new(),
            cache: load_cache(&cache_path),
            cache_path,
            errors: HashMap::new(),
            attempted: HashMap::new(),
            pending: HashMap::new(),
            alerted: HashSet::new(),
            last_clock_base: None,
        };
        state.show_cached();
        state
    }

    fn show_cached(&mut self) {
        let mut items = self
            .cache
            .get(&self.source)
            .map(|e| e.items.clone())
            .unwrap_or_default();
        if self.source == NewsSource::ForexFactory {
            let fxs = self.cache.get(&NewsSource::FxStreet).map(|e| e.items.as_slice());
            let tv = self.cache.get(&NewsSource::TradingView).map(|e| e.items.as_slice());
            let donors: Vec<&[NewsItem]> = [fxs, tv].into_iter().flatten().collect();
            if !donors.is_empty() {
                enrich_missing_actuals(&mut items, &donors);
            }
        }
        self.items = items;
    }

    fn set_source(&mut self, source: NewsSource) {
        if self.source != source {
            self.source = source;
            self.show_cached();
        }
    }

    fn needs_fetch_for(&self, source: NewsSource, now: i64, fast_poll: bool) -> bool {
        if self.pending.contains_key(&source) {
            return false;
        }
        let interval = if fast_poll && !self.errors.contains_key(&source) {
            POST_RELEASE_REFRESH_SEC
        } else {
            REFRESH_SEC
        };
        let cache_stale = self
            .cache
            .get(&source)
            .is_none_or(|e| !e.is_fresh_within(now, interval));
        cache_stale
            && self
                .attempted
                .get(&source)
                .is_none_or(|t| t.elapsed().as_secs() >= interval as u64)
    }

    /// Automatic refresh only: the Refresh button ignores cache age.
    /// Uses a shorter interval when a recently-passed numeric/percentage event
    /// is still waiting for its `actual` value.
    fn needs_fetch(&self, now: i64) -> bool {
        let fast_poll = self.source != NewsSource::ForexFactory && has_pending_actual(&self.items, now);
        self.needs_fetch_for(self.source, now, fast_poll)
    }

    /// A failed fetch only records the error; cached items stay.
    fn finish(&mut self, source: NewsSource, result: FetchResult, now: i64) {
        match result {
            Ok(items) => {
                self.errors.remove(&source);
                self.cache.insert(source, CacheEntry { updated_ts: now, items });
                save_cache(&self.cache_path, &self.cache);
                if source == self.source || self.source == NewsSource::ForexFactory {
                    self.show_cached();
                }
            }
            Err(e) => {
                self.errors.insert(source, e);
            }
        }
    }

    /// Only a tick newer than an earlier one proves the market is live, so only
    /// then is `server - utc` a real timezone offset rather than a stale quote.
    fn learn_server_offset(&mut self, clock_base: Option<i64>, server_now: i64, utc_now: i64) {
        let Some(base) = clock_base else { return };
        if self.last_clock_base.replace(base).is_some_and(|prev| base > prev) {
            let offset = ((server_now - utc_now) as f64 / 1800.0).round() as i64 * 1800;
            if offset.abs() <= 14 * 3600 {
                self.server_offset = offset;
            }
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let done: Vec<_> = self
            .pending
            .iter()
            .filter_map(|(source, rx)| match rx.try_recv() {
                Ok(result) => Some((*source, result)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some((*source, Err("news fetch stopped".into()))),
            })
            .collect();
        let now = Utc::now().timestamp();
        for (source, result) in done {
            self.pending.remove(&source);
            self.finish(source, result, now);
        }
        if self.needs_fetch(now) {
            self.refresh(ctx);
        }
        // ForexFactory's public JSON feed omits `actual`, so also fetch FXStreet
        // (or TradingView as fallback) in the background when passed numeric events
        // still need `actual` values.
        if self.source == NewsSource::ForexFactory {
            let any_missing_past_actual = self.items.iter().any(|i| {
                i.time <= now
                    && i.actual.is_empty()
                    && (!i.forecast.is_empty() || !i.previous.is_empty())
            });
            if any_missing_past_actual {
                let fast = has_pending_actual(&self.items, now);
                let donor = if !self.errors.contains_key(&NewsSource::FxStreet) {
                    NewsSource::FxStreet
                } else {
                    NewsSource::TradingView
                };
                if self.needs_fetch_for(donor, now, fast) {
                    self.refresh_source(ctx, donor);
                }
            }
        }
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.refresh_source(ctx, self.source);
    }

    fn refresh_source(&mut self, ctx: &egui::Context, source: NewsSource) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(source));
            ctx.request_repaint();
        });
        self.pending.insert(source, rx);
        self.attempted.insert(source, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_impact_pulse_tiers_match_schedule() {
        assert_eq!(high_impact_pulse_half_period_secs(-1), None);
        assert_eq!(high_impact_pulse_half_period_secs(0), Some(2.0));
        assert_eq!(high_impact_pulse_half_period_secs(30 * 60), Some(2.0));
        assert_eq!(high_impact_pulse_half_period_secs(30 * 60 + 1), Some(3.0));
        assert_eq!(high_impact_pulse_half_period_secs(60 * 60), Some(3.0));
        assert_eq!(high_impact_pulse_half_period_secs(60 * 60 + 1), Some(5.0));
        assert_eq!(high_impact_pulse_half_period_secs(2 * 60 * 60), Some(5.0));
        assert_eq!(high_impact_pulse_half_period_secs(2 * 60 * 60 + 1), Some(10.0));
        assert_eq!(high_impact_pulse_half_period_secs(5 * 60 * 60), Some(10.0));
        assert_eq!(high_impact_pulse_half_period_secs(5 * 60 * 60 + 1), None);
    }

    #[test]
    fn future_news_icon_picks_highest_enabled_future_impact_today() {
        let today = Local::now().date_naive();
        let now = Utc::now().timestamp();
        let mk = |offset_sec: i64, impact: NewsImpact| NewsItem {
            time: now + offset_sec,
            currency: "USD".into(),
            title: "Evt".into(),
            impact,
            actual: String::new(),
            forecast: String::new(),
            previous: String::new(),
            url: String::new(),
        };
        let mut filter = NewsFilter {
            high: true,
            medium: true,
            low: false,
            symbol_only: false,
            show_past: false,
        };
        // Past high impact does not keep icon red
        let items = vec![mk(-60, NewsImpact::High), mk(600, NewsImpact::Medium)];
        assert_eq!(
            future_news_icon_state(&items, &filter, now, today),
            Some((NewsImpact::Medium, 600))
        );
        // If medium is unchecked and low is checked
        filter.medium = false;
        filter.low = true;
        let items2 = vec![mk(600, NewsImpact::Medium), mk(900, NewsImpact::Low)];
        assert_eq!(
            future_news_icon_state(&items2, &filter, now, today),
            Some((NewsImpact::Low, 900))
        );
        // No future matching news -> None
        assert_eq!(
            future_news_icon_state(&[mk(-60, NewsImpact::High)], &filter, now, today),
            None
        );
    }

    #[test]
    fn cache_skips_fetch_until_stale_and_survives_failures() {
        let path = std::env::temp_dir().join(format!("amui_news_state_{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let cfg = WorkspaceConfig::default();
        let now = Utc::now().timestamp();
        let item = NewsItem {
            time: now,
            currency: "USD".into(),
            title: "CPI".into(),
            impact: NewsImpact::High,
            actual: String::new(),
            forecast: String::new(),
            previous: String::new(),
            url: String::new(),
        };

        let mut state = NewsState::with_cache(&cfg, path.clone());
        assert!(state.needs_fetch(now));
        state.finish(NewsSource::ForexFactory, Ok(vec![item.clone()]), now);

        // Restart: items come straight from disk, no request.
        let mut state = NewsState::with_cache(&cfg, path.clone());
        assert_eq!(state.items, [item.clone()]);
        assert!(!state.needs_fetch(now));
        assert!(state.needs_fetch(now + REFRESH_SEC));

        state.set_source(NewsSource::TradingView);
        assert!(state.items.is_empty() && state.needs_fetch(now));
        state.set_source(NewsSource::ForexFactory);
        assert!(!state.needs_fetch(now));

        state.finish(NewsSource::ForexFactory, Err("HTTP 429".into()), now + REFRESH_SEC);
        assert_eq!(state.items, [item]);
        assert_eq!(state.errors[&NewsSource::ForexFactory], "HTTP 429");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fx_sessions_handle_wraparound_and_weekends() {
        // Winter (Dec 29): London 08-17 UTC, NY 13-22 UTC (16:00-01:00 at UTC+3), Sydney 21-06 UTC (AEDT).
        let tue_14 = Utc.with_ymd_and_hms(2026, 12, 29, 14, 0, 0).unwrap();
        assert!(is_fx_market_open_utc(tue_14));
        assert_eq!(session_utc_bounds(SessionRegion::London, tue_14), (8 * 60, 17 * 60));
        assert_eq!(session_utc_bounds(SessionRegion::NewYork, tue_14), (13 * 60, 22 * 60));
        assert_eq!(session_utc_bounds(SessionRegion::Sydney, tue_14), (21 * 60, 6 * 60));
        assert!(!is_session_open_now(SessionRegion::Sydney, tue_14));
        assert!(!is_session_open_now(SessionRegion::Tokyo, tue_14));
        assert!(is_session_open_now(SessionRegion::London, tue_14));
        assert!(is_session_open_now(SessionRegion::NewYork, tue_14));

        // Summer (Jul 15): London 07-16 UTC (BST), NY 12-21 UTC (EDT = 15:00-00:00 at UTC+3), Sydney 22-07 UTC (AEST).
        let jul_15 = Utc.with_ymd_and_hms(2026, 7, 15, 21, 30, 0).unwrap();
        assert_eq!(session_utc_bounds(SessionRegion::London, jul_15), (7 * 60, 16 * 60));
        assert_eq!(session_utc_bounds(SessionRegion::NewYork, jul_15), (12 * 60, 21 * 60));
        assert_eq!(session_utc_bounds(SessionRegion::Sydney, jul_15), (22 * 60, 7 * 60));
        assert!(!is_session_open_now(SessionRegion::NewYork, jul_15));

        // Summer Friday 21:00 UTC (00:00 UTC+3) -> FX week closes 1 hour earlier than winter.
        let fri_21_jul = Utc.with_ymd_and_hms(2026, 7, 17, 21, 0, 0).unwrap();
        assert!(!is_fx_market_open_utc(fri_21_jul));

        // Saturday 12:00 UTC -> weekend closed.
        let sat_12 = Utc.with_ymd_and_hms(2026, 12, 26, 12, 0, 0).unwrap();
        assert!(!is_fx_market_open_utc(sat_12));

        // Sunday 22:00 UTC -> market reopens.
        let sun_22 = Utc.with_ymd_and_hms(2026, 12, 27, 22, 0, 0).unwrap();
        assert!(is_fx_market_open_utc(sun_22));

        // Sydney 22:00-07:00 UTC at UTC+0 splits into [22/24..1.0] and [0.0..7/24].
        let segs = session_local_segments(22 * 60, 7 * 60, 0);
        assert_eq!(segs.len(), 2);
        assert!((segs[0].0 - 22.0 / 24.0).abs() < 1e-4);
        assert!((segs[0].1 - 1.0).abs() < 1e-4);
        assert!((segs[1].0 - 0.0).abs() < 1e-4);
        assert!((segs[1].1 - 7.0 / 24.0).abs() < 1e-4);
    }

    #[test]
    fn fx_sessions_dst_transitions_at_utc_plus_3() {
        let utc3_min = 3 * 60;
        let fmt_utc3 = |region, dt| {
            let (open, close) = session_utc_bounds(region, dt);
            (fmt_hhmm(open + utc3_min), fmt_hhmm(close + utc3_min))
        };

        // US DST starts Sunday 2026-03-08 07:00 UTC:
        // Friday 2026-03-06 (EST): NY is 16:00–01:00 at UTC+3, still open at 21:30 UTC (00:30 UTC+3).
        let fri_before_us_dst = Utc.with_ymd_and_hms(2026, 3, 6, 21, 30, 0).unwrap();
        assert_eq!(fmt_utc3(SessionRegion::NewYork, fri_before_us_dst), ("16:00".into(), "01:00".into()));
        assert!(is_fx_market_open_utc(fri_before_us_dst));

        // Monday 2026-03-09 (EDT): NY shifts to 15:00–00:00 at UTC+3; Friday 2026-03-13 21:00 UTC is closed.
        let mon_after_us_dst = Utc.with_ymd_and_hms(2026, 3, 9, 14, 0, 0).unwrap();
        let fri_after_us_dst = Utc.with_ymd_and_hms(2026, 3, 13, 21, 0, 0).unwrap();
        assert_eq!(fmt_utc3(SessionRegion::NewYork, mon_after_us_dst), ("15:00".into(), "00:00".into()));
        assert!(!is_fx_market_open_utc(fri_after_us_dst));

        // UK DST starts Sunday 2026-03-29 01:00 UTC (GMT 11:00–20:00 -> BST 10:00–19:00 at UTC+3).
        let before_uk_dst = Utc.with_ymd_and_hms(2026, 3, 27, 12, 0, 0).unwrap();
        let after_uk_dst = Utc.with_ymd_and_hms(2026, 3, 30, 12, 0, 0).unwrap();
        assert_eq!(fmt_utc3(SessionRegion::London, before_uk_dst), ("11:00".into(), "20:00".into()));
        assert_eq!(fmt_utc3(SessionRegion::London, after_uk_dst), ("10:00".into(), "19:00".into()));

        // US DST ends Sunday 2026-11-01 06:00 UTC (EDT 15:00–00:00 -> EST 16:00–01:00 at UTC+3).
        let before_us_fall = Utc.with_ymd_and_hms(2026, 10, 30, 15, 0, 0).unwrap();
        let after_us_fall = Utc.with_ymd_and_hms(2026, 11, 2, 15, 0, 0).unwrap();
        assert_eq!(fmt_utc3(SessionRegion::NewYork, before_us_fall), ("15:00".into(), "00:00".into()));
        assert_eq!(fmt_utc3(SessionRegion::NewYork, after_us_fall), ("16:00".into(), "01:00".into()));

        // Australia DST ends Sunday 2026-04-05 (AEDT 00:00–09:00 -> AEST 01:00–10:00 at UTC+3)
        // and starts Sunday 2026-10-04.
        let au_summer = Utc.with_ymd_and_hms(2026, 4, 3, 12, 0, 0).unwrap();
        let au_winter = Utc.with_ymd_and_hms(2026, 4, 6, 12, 0, 0).unwrap();
        let au_spring = Utc.with_ymd_and_hms(2026, 10, 5, 12, 0, 0).unwrap();
        assert_eq!(fmt_utc3(SessionRegion::Sydney, au_summer), ("00:00".into(), "09:00".into()));
        assert_eq!(fmt_utc3(SessionRegion::Sydney, au_winter), ("01:00".into(), "10:00".into()));
        assert_eq!(fmt_utc3(SessionRegion::Sydney, au_spring), ("00:00".into(), "09:00".into()));

        // Tokyo never observes DST (03:00–12:00 at UTC+3 year-round).
        assert_eq!(fmt_utc3(SessionRegion::Tokyo, au_summer), ("03:00".into(), "12:00".into()));
        assert_eq!(fmt_utc3(SessionRegion::Tokyo, au_winter), ("03:00".into(), "12:00".into()));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionRegion {
    Sydney,
    Tokyo,
    London,
    NewYork,
}

struct FxSessionDef {
    region: SessionRegion,
    /// Ordered as [`crate::i18n::Language::pick`].
    names: [&'static str; 10],
    color: Color32,
}

const FX_SESSIONS: [FxSessionDef; 4] = [
    FxSessionDef {
        region: SessionRegion::Sydney,
        names: [
            "Sydney",
            "Sidney",
            "Sydney",
            "Sydney",
            "Sídney",
            "Sydney",
            "Sydney",
            "सिडनी",
            "Сидней",
            "سڈنی",
        ],
        color: Color32::from_rgb(55, 145, 225),
    },
    FxSessionDef {
        region: SessionRegion::Tokyo,
        names: [
            "Tokyo",
            "Tokyo",
            "Tokio",
            "Tokyo",
            "Tokio",
            "Tokyo",
            "Tóquio",
            "टोक्यो",
            "Токио",
            "ٹوکیو",
        ],
        color: Color32::from_rgb(235, 145, 45),
    },
    FxSessionDef {
        region: SessionRegion::London,
        names: [
            "London",
            "Londra",
            "London",
            "Londres",
            "Londres",
            "Londra",
            "Londres",
            "लंदन",
            "Лондон",
            "لندن",
        ],
        color: Color32::from_rgb(45, 180, 110),
    },
    FxSessionDef {
        region: SessionRegion::NewYork,
        names: [
            "New York",
            "New York",
            "New York",
            "New York",
            "Nueva York",
            "New York",
            "Nova York",
            "न्यूयॉर्क",
            "Нью-Йорк",
            "نیویارک",
        ],
        color: Color32::from_rgb(225, 85, 85),
    },
];

fn nth_sunday_of_month(year: i32, month: u32, nth: u32) -> chrono::NaiveDate {
    let first = chrono::NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let offset = (7 - first.weekday().num_days_from_sunday()) % 7;
    first + chrono::Duration::days(i64::from(offset) + i64::from(nth - 1) * 7)
}

fn last_sunday_of_month(year: i32, month: u32) -> chrono::NaiveDate {
    let next_first = if month == 12 {
        chrono::NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        chrono::NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    let last = next_first - chrono::Duration::days(1);
    let back = last.weekday().num_days_from_sunday();
    last - chrono::Duration::days(i64::from(back))
}

fn is_us_edt(utc_dt: chrono::DateTime<Utc>) -> bool {
    let y = utc_dt.year();
    let start = nth_sunday_of_month(y, 3, 2).and_hms_opt(7, 0, 0).unwrap();
    let end = nth_sunday_of_month(y, 11, 1).and_hms_opt(6, 0, 0).unwrap();
    let naive = utc_dt.naive_utc();
    naive >= start && naive < end
}

fn is_uk_bst(utc_dt: chrono::DateTime<Utc>) -> bool {
    let y = utc_dt.year();
    let start = last_sunday_of_month(y, 3).and_hms_opt(1, 0, 0).unwrap();
    let end = last_sunday_of_month(y, 10).and_hms_opt(1, 0, 0).unwrap();
    let naive = utc_dt.naive_utc();
    naive >= start && naive < end
}

fn is_au_aedt(utc_dt: chrono::DateTime<Utc>) -> bool {
    let y = utc_dt.year();
    let apr_end = (nth_sunday_of_month(y, 4, 1) - chrono::Duration::days(1))
        .and_hms_opt(16, 0, 0)
        .unwrap();
    let oct_start = (nth_sunday_of_month(y, 10, 1) - chrono::Duration::days(1))
        .and_hms_opt(16, 0, 0)
        .unwrap();
    let naive = utc_dt.naive_utc();
    naive < apr_end || naive >= oct_start
}

/// Returns `(open_utc_min, close_utc_min)` for `region` at `utc_dt`, adjusting for DST.
fn session_utc_bounds(region: SessionRegion, utc_dt: chrono::DateTime<Utc>) -> (i64, i64) {
    match region {
        SessionRegion::Sydney => {
            if is_au_aedt(utc_dt) {
                (21 * 60, 6 * 60)
            } else {
                (22 * 60, 7 * 60)
            }
        }
        SessionRegion::Tokyo => (0, 9 * 60),
        SessionRegion::London => {
            if is_uk_bst(utc_dt) {
                (7 * 60, 16 * 60)
            } else {
                (8 * 60, 17 * 60)
            }
        }
        SessionRegion::NewYork => {
            if is_us_edt(utc_dt) {
                (12 * 60, 21 * 60)
            } else {
                (13 * 60, 22 * 60)
            }
        }
    }
}

fn is_fx_market_open_utc(utc_dt: chrono::DateTime<Utc>) -> bool {
    let (_, ny_close_utc) = session_utc_bounds(SessionRegion::NewYork, utc_dt);
    let mins = utc_dt.hour() as i64 * 60 + utc_dt.minute() as i64;
    match utc_dt.weekday() {
        Weekday::Sat => false,
        Weekday::Sun => mins >= ny_close_utc,
        Weekday::Fri => mins < ny_close_utc,
        _ => true,
    }
}

fn is_session_open_now(region: SessionRegion, utc_dt: chrono::DateTime<Utc>) -> bool {
    if !is_fx_market_open_utc(utc_dt) {
        return false;
    }
    let (open_utc_min, close_utc_min) = session_utc_bounds(region, utc_dt);
    let now_min = utc_dt.hour() as i64 * 60 + utc_dt.minute() as i64;
    if open_utc_min < close_utc_min {
        now_min >= open_utc_min && now_min < close_utc_min
    } else {
        now_min >= open_utc_min || now_min < close_utc_min
    }
}

fn session_local_segments(open_utc_min: i64, close_utc_min: i64, offset_sec: i64) -> Vec<(f32, f32)> {
    let offset_min = offset_sec / 60;
    let start = (open_utc_min + offset_min).rem_euclid(1440);
    let end = (close_utc_min + offset_min).rem_euclid(1440);
    if start < end {
        vec![(start as f32 / 1440.0, end as f32 / 1440.0)]
    } else {
        vec![(start as f32 / 1440.0, 1.0), (0.0, end as f32 / 1440.0)]
    }
}

fn fmt_hhmm(min_of_day: i64) -> String {
    let m = min_of_day.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn fx_tick_market_closed(ticks: &std::collections::HashMap<String, crate::protocol::TickItem>, server_now_sec: i64) -> bool {
    let mut saw_fx = false;
    for (sym, tick) in ticks {
        let up = sym.to_ascii_uppercase();
        if up.contains("BTC") || up.contains("ETH") || up.contains("SOL") || up.contains("XRP") || up.contains("DOGE") {
            continue;
        }
        if up.contains("USD")
            || up.contains("EUR")
            || up.contains("GBP")
            || up.contains("JPY")
            || up.contains("AUD")
            || up.contains("NZD")
            || up.contains("CAD")
            || up.contains("CHF")
        {
            saw_fx = true;
            if !crate::protocol::is_market_closed(tick.time_msc, server_now_sec) {
                return false;
            }
        }
    }
    saw_fx
}

fn session_holidays_today(items: &[crate::news::NewsItem], utc_now: chrono::DateTime<Utc>) -> [bool; 4] {
    let today_utc = utc_now.date_naive();
    let mut out = [false; 4];
    for item in items {
        let Some(dt) = chrono::DateTime::from_timestamp(item.time, 0) else {
            continue;
        };
        if dt.date_naive() != today_utc {
            continue;
        }
        let title_lc = item.title.to_ascii_lowercase();
        if !title_lc.contains("bank holiday") && !title_lc.contains("holiday") {
            continue;
        }
        match item.currency.to_ascii_uppercase().as_str() {
            "AUD" => out[0] = true,
            "JPY" => out[1] = true,
            "GBP" => out[2] = true,
            "USD" => out[3] = true,
            _ => {}
        }
    }
    out
}

fn render_fx_sessions(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    lang: crate::i18n::Language,
    mt5_fx_closed: bool,
    holiday_currencies: [bool; 4],
) {
    let utc_now = Utc::now();
    let local_now = crate::config::now_in_app_tz();
    let offset_sec = local_now.offset().local_minus_utc() as i64;
    let offset_min = offset_sec / 60;
    let now_local_frac =
        ((local_now.hour() as f32 * 60.0) + local_now.minute() as f32) / 1440.0;
    let weekend_closed = !is_fx_market_open_utc(utc_now);
    let market_open = !weekend_closed && !mt5_fx_closed;

    let active_names: Vec<&str> = FX_SESSIONS
        .iter()
        .enumerate()
        .filter(|(idx, s)| {
            market_open
                && !holiday_currencies[*idx]
                && is_session_open_now(s.region, utc_now)
        })
        .map(|(_, s)| lang.pick(s.names))
        .collect();

    egui::Frame::NONE
        .fill(pal.rail_fill)
        .stroke(egui::Stroke::new(1.0, pal.chart_border))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(lang.pick([
                        "SESSIONS",
                        "SEANSLAR",
                        "SITZUNGEN",
                        "SÉANCES",
                        "SESIONES",
                        "SESSIONI",
                        "SESSÕES",
                        "सत्र",
                        "СЕССИИ",
                        "سیشنز",
                    ]))
                        .small()
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(local_now.format("%H:%M").to_string())
                            .small()
                            .monospace()
                            .color(pal.muted_fg),
                    );
                    if weekend_closed {
                        ui.label(
                            RichText::new(lang.pick([
                                "Weekend",
                                "Hafta Sonu",
                                "Wochenende",
                                "Week-end",
                                "Fin de semana",
                                "Fine settimana",
                                "Fim de semana",
                                "सप्ताहांत",
                                "Выходные",
                                "ویک اینڈ",
                            ]))
                                .small()
                                .color(pal.muted_fg),
                        );
                    } else if !market_open {
                        ui.label(
                            RichText::new(lang.pick([
                                "Market Closed",
                                "Piyasa Kapalı",
                                "Markt geschlossen",
                                "Marché fermé",
                                "Mercado cerrado",
                                "Mercato chiuso",
                                "Mercado fechado",
                                "बाज़ार बंद",
                                "Рынок закрыт",
                                "مارکیٹ بند",
                            ]))
                                .small()
                                .color(pal.muted_fg),
                        );
                    } else if !active_names.is_empty() {
                        ui.label(
                            RichText::new(active_names.join(" · "))
                                .small()
                                .color(pal.ok_fg),
                        );
                    }
                });
            });
            ui.add_space(3.0);

            let label_w = 64.0;
            let row_w = ui.available_width().max(100.0);
            let track_w = (row_w - label_w - 6.0).max(40.0);

            // Hour scale header (00, 06, 12, 18, 24) + small 1h/3h/6h tick marks.
            let (ruler_rect, _) =
                ui.allocate_exact_size(egui::vec2(row_w, 15.0), egui::Sense::hover());
            let ruler_x0 = ruler_rect.left() + label_w + 6.0;
            for h in 0..=24 {
                let frac = h as f32 / 24.0;
                let x = ruler_x0 + track_w * frac;
                let is_major = h % 6 == 0;
                let is_mid = h % 3 == 0;
                let tick_h = if is_major { 4.5 } else if is_mid { 3.5 } else { 2.0 };
                let tick_alpha = if is_major { 0.55 } else if is_mid { 0.35 } else { 0.22 };
                ui.painter().line_segment(
                    [
                        egui::pos2(x, ruler_rect.bottom() - tick_h),
                        egui::pos2(x, ruler_rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, pal.muted_fg.gamma_multiply(tick_alpha)),
                );
                if is_major {
                    let align = match h {
                        0 => egui::Align2::LEFT_TOP,
                        24 => egui::Align2::RIGHT_TOP,
                        _ => egui::Align2::CENTER_TOP,
                    };
                    ui.painter().text(
                        egui::pos2(x, ruler_rect.top()),
                        align,
                        format!("{h:02}"),
                        egui::FontId::monospace(9.5),
                        pal.muted_fg,
                    );
                }
            }

            let mut tracks_top: Option<f32> = None;
            let mut tracks_bot: f32 = 0.0;
            let mut track_x0: f32 = ruler_x0;
            let mut track_x1: f32 = ruler_x0 + track_w;

            for (sess_idx, sess) in FX_SESSIONS.iter().enumerate() {
                let (open_utc_min, close_utc_min) = session_utc_bounds(sess.region, utc_now);
                let is_holiday = holiday_currencies[sess_idx];
                let is_open = market_open
                    && !is_holiday
                    && is_session_open_now(sess.region, utc_now);
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(row_w, 16.0), egui::Sense::hover());
                let t_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + label_w + 6.0, rect.top() + 3.0),
                    egui::pos2(rect.right(), rect.bottom() - 3.0),
                );
                tracks_top.get_or_insert(t_rect.top());
                tracks_bot = t_rect.bottom();
                track_x0 = t_rect.left();
                track_x1 = t_rect.right();

                let dot_c = if is_open {
                    sess.color
                } else {
                    pal.muted_fg.gamma_multiply(0.45)
                };
                ui.painter()
                    .circle_filled(egui::pos2(rect.left() + 4.0, rect.center().y), 3.0, dot_c);
                let name = lang.pick(sess.names);
                let name_col = if is_open {
                    ui.visuals().strong_text_color()
                } else {
                    pal.muted_fg
                };
                ui.painter().text(
                    egui::pos2(rect.left() + 11.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    name,
                    egui::FontId::proportional(11.5),
                    name_col,
                );

                ui.painter().rect_filled(
                    t_rect,
                    egui::CornerRadius::same(3),
                    pal.extreme_bg,
                );
                for h in 1..24 {
                    let x = t_rect.left() + t_rect.width() * (h as f32 / 24.0);
                    let alpha = if h % 6 == 0 {
                        0.26
                    } else if h % 3 == 0 {
                        0.15
                    } else {
                        0.08
                    };
                    ui.painter().line_segment(
                        [egui::pos2(x, t_rect.top()), egui::pos2(x, t_rect.bottom())],
                        egui::Stroke::new(1.0, pal.muted_fg.gamma_multiply(alpha)),
                    );
                }
                let bar_col = if is_open {
                    sess.color
                } else if !market_open || is_holiday {
                    pal.muted_fg.gamma_multiply(0.28)
                } else {
                    sess.color.gamma_multiply(0.28)
                };
                for (a, b) in session_local_segments(open_utc_min, close_utc_min, offset_sec)
                {
                    let seg_rect = egui::Rect::from_min_max(
                        egui::pos2(t_rect.left() + t_rect.width() * a, t_rect.top()),
                        egui::pos2(t_rect.left() + t_rect.width() * b, t_rect.bottom()),
                    );
                    ui.painter()
                        .rect_filled(seg_rect, egui::CornerRadius::same(3), bar_col);
                }

                let open_local = fmt_hhmm(open_utc_min + offset_min);
                let close_local = fmt_hhmm(close_utc_min + offset_min);
                let status = if weekend_closed {
                    lang.pick([
                        "Closed (Weekend)",
                        "Kapalı (Hafta Sonu)",
                        "Geschlossen (Wochenende)",
                        "Fermé (week-end)",
                        "Cerrado (fin de semana)",
                        "Chiuso (fine settimana)",
                        "Fechado (fim de semana)",
                        "बंद (सप्ताहांत)",
                        "Закрыто (выходные)",
                        "بند (ویک اینڈ)",
                    ])
                } else if !market_open || is_holiday {
                    lang.pick([
                        "Closed (Holiday / Halted)",
                        "Kapalı (Tatil / Durdu)",
                        "Geschlossen (Feiertag)",
                        "Fermé (jour férié)",
                        "Cerrado (festivo)",
                        "Chiuso (festività)",
                        "Fechado (feriado)",
                        "बंद (अवकाश)",
                        "Закрыто (выходной)",
                        "بند (تعطیل)",
                    ])
                } else if is_open {
                    lang.pick([
                        "Open",
                        "Açık",
                        "Geöffnet",
                        "Ouvert",
                        "Abierto",
                        "Aperto",
                        "Aberto",
                        "खुला",
                        "Открыто",
                        "کھلا",
                    ])
                } else {
                    lang.pick([
                        "Closed",
                        "Kapalı",
                        "Geschlossen",
                        "Fermé",
                        "Cerrado",
                        "Chiuso",
                        "Fechado",
                        "बंद",
                        "Закрыто",
                        "بند",
                    ])
                };
                resp.on_hover_text(format!("{name}: {open_local} – {close_local} ({status})"));
            }

            // Red current-time vertical marker across all 4 session tracks.
            if let Some(top) = tracks_top {
                let x = track_x0 + (track_x1 - track_x0) * now_local_frac;
                ui.painter().line_segment(
                    [egui::pos2(x, top - 2.0), egui::pos2(x, tracks_bot + 2.0)],
                    egui::Stroke::new(1.5, pal.err_fg),
                );
            }
        });
}

pub(crate) fn impact_color(impact: NewsImpact, pal: &ThemePalette) -> Color32 {
    match impact {
        NewsImpact::High => pal.err_fg,
        NewsImpact::Medium => Color32::from_rgb(245, 140, 30),
        NewsImpact::Low => Color32::from_rgb(230, 200, 60),
        NewsImpact::Holiday => pal.muted_fg,
    }
}

fn pill(ui: &mut egui::Ui, on: &mut bool, label: &str, color: Color32) {
    let text = RichText::new(label).color(if *on { contrast_text(color) } else { color });
    let mut button = egui::Button::new(text).selected(*on);
    if *on {
        button = button.fill(color);
    }
    if ui.add(button).clicked() {
        *on = !*on;
    }
}

impl AdvancedMetaApp {
    pub(super) fn poll_news(&mut self, ctx: &egui::Context) {
        let server_now = self.current_server_now_sec();
        let base = self.server_clock_ref.map(|(base, _)| base);
        let now = Utc::now().timestamp();
        self.news_state.learn_server_offset(base, server_now, now);
        self.news_state.poll(ctx);
        let due: Vec<(String, String)> = due_alerts(&self.news_state.items, now, &mut self.news_state.alerted)
            .into_iter()
            .map(|item| (item.currency.clone(), item.title.clone()))
            .collect();
        if !due.is_empty() {
            for (currency, title) in due {
                self.notify(
                    super::notifications::NotificationKind::News,
                    super::notifications::NotificationSeverity::Warning,
                    format!("{currency} — High Impact News"),
                    title,
                    "",
                    None,
                    12,
                );
            }
            if self.news_state.sound_alert {
                crate::sound::play_alarm_sound();
            }
        }
    }

    pub(super) fn render_right_news(&mut self, ui: &mut egui::Ui) {
        let s = self.s().news;
        let pal = self.palette();
        let lang = self.language;
        let symbol = self.panes.get(self.active_pane).map(|p| p.symbol.clone()).unwrap_or_default();
        let now = Utc::now().timestamp();
        let mt5_fx_closed =
            self.mt5_connected && fx_tick_market_closed(&self.ticks, self.current_server_now_sec());
        let holidays_today = session_holidays_today(&self.news_state.items, Utc::now());
        let ctx = ui.ctx().clone();
        render_fx_sessions(ui, &pal, lang, mt5_fx_closed, holidays_today);
        ui.add_space(4.0);
        let news = &mut self.news_state;

        ui.checkbox(&mut news.show_on_chart, s.show_on_chart);
        ui.horizontal_wrapped(|ui| {
            for source in [NewsSource::ForexFactory, NewsSource::TradingView, NewsSource::FxStreet] {
                if ui.selectable_label(news.source == source, source.name()).clicked() {
                    news.set_source(source);
                }
            }
            let idle = !news.pending.contains_key(&news.source);
            let tint = ui.visuals().text_color();
            if ui
                .add_enabled(
                    idle,
                    egui::Button::image(crate::ui_icons::svg_image(
                        crate::ui_icons::UiIcon::Refresh,
                        14.0,
                        tint,
                    )),
                )
                .on_hover_text(s.refresh)
                .clicked()
            {
                news.refresh(&ctx);
            }
        });
        if news.pending.contains_key(&news.source) {
            ui.label(RichText::new(s.loading).small().color(pal.muted_fg));
        } else if let Some(e) = news.errors.get(&news.source) {
            ui.add(egui::Label::new(RichText::new(format!("{}: {e}", s.failed)).small().color(pal.err_fg)).wrap());
        }
        let updated = news.cache.get(&news.source).and_then(|e| Local.timestamp_opt(e.updated_ts, 0).single());
        if let Some(t) = updated {
            // With the date: a cached list can be days old.
            ui.label(RichText::new(format!("{} {}", s.updated, t.format("%d.%m %H:%M"))).small().color(pal.muted_fg));
        }

        ui.horizontal_wrapped(|ui| {
            pill(ui, &mut news.filter.high, s.high, impact_color(NewsImpact::High, &pal));
            pill(ui, &mut news.filter.medium, s.medium, impact_color(NewsImpact::Medium, &pal));
            pill(ui, &mut news.filter.low, s.low, impact_color(NewsImpact::Low, &pal));
        });
        ui.checkbox(&mut news.filter.symbol_only, format!("{} ({symbol})", s.symbol_only));
        ui.add(egui::TextEdit::singleline(&mut news.search).hint_text(s.search).desired_width(f32::INFINITY));
        ui.checkbox(&mut news.filter.show_past, s.show_past);
        ui.checkbox(&mut news.sound_alert, s.sound_alert);
        let pulse_lbl = lang.pick([
            "Pulse news icon before high impact",
            "Yüksek etkiden önce haber ikonunu yakıp söndür",
            "News-Symbol vor wichtigen Ereignissen blinken lassen",
            "Faire clignoter l'icône avant un fort impact",
            "Parpadear el icono antes de alto impacto",
            "Lampeggia l'icona prima di notizie ad alto impatto",
            "Piscar o ícone antes de alto impacto",
            "उच्च प्रभाव से पहले समाचार आइकन चमकाएँ",
            "Мигать значком новостей перед важными событиями",
            "زیادہ اثر والی خبر سے پہلے خبروں کا آئیکن چمکائیں",
        ]);
        ui.checkbox(&mut news.pulse_high_impact, pulse_lbl);
        ui.separator();

        for item in news.items.iter().filter(|i| i.imminent_high(now)) {
            let fg = contrast_text(pal.err_fg);
            egui::Frame::NONE.fill(pal.err_fg).inner_margin(4).corner_radius(4).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::Warning, 14.0, fg);
                    let text = format!("{} {}  {}", item.currency, item.title, fmt_countdown(item.time - now));
                    ui.add(egui::Label::new(RichText::new(text).strong().color(fg)).wrap());
                });
            });
        }

        let query = news.search.trim().to_lowercase();
        let shown: Vec<&NewsItem> = news
            .items
            .iter()
            .filter(|i| news.filter.shows(i, &symbol, now))
            .filter(|i| {
                query.is_empty()
                    || i.title.to_lowercase().contains(&query)
                    || i.currency.to_lowercase().contains(&query)
            })
            .collect();
        if shown.is_empty() {
            ui.label(RichText::new(s.no_events).color(pal.muted_fg));
            return;
        }

        let draw_now_line = |ui: &mut egui::Ui, color: Color32| {
            let now_str = crate::config::now_in_app_tz().format("%H:%M").to_string();
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(now_str).small().strong().color(color));
                let avail = ui.available_width().max(10.0);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(avail, 8.0), egui::Sense::hover());
                let y = rect.center().y;
                ui.painter().circle_filled(egui::pos2(rect.left() + 3.0, y), 3.0, color);
                ui.painter().line_segment(
                    [egui::pos2(rect.left() + 6.0, y), egui::pos2(rect.right(), y)],
                    egui::Stroke::new(1.5, color),
                );
            });
            ui.add_space(2.0);
        };

        let today = crate::config::now_in_app_tz().date_naive();
        let mut days: Vec<(chrono::NaiveDate, Vec<(&NewsItem, chrono::DateTime<chrono::FixedOffset>)>)> = Vec::new();
        for item in shown {
            let Some(local) = crate::config::ts_in_app_tz(item.time) else { continue };
            let d = local.date_naive();
            if days.last().is_some_and(|(cur, _)| *cur == d) {
                days.last_mut().unwrap().1.push((item, local));
            } else {
                days.push((d, vec![(item, local)]));
            }
        }

        let day_stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        let day_fill = ui.visuals().faint_bg_color;
        let card_border = pal.muted_fg.gamma_multiply(0.45);
        let card_fill = ui.visuals().window_fill.gamma_multiply(0.92);
        let mut now_line_drawn = false;

        egui::ScrollArea::vertical()
            .id_salt("news_list")
            .auto_shrink(false)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
            for (day_idx, (date, day_items)) in days.iter().enumerate() {
                if day_idx > 0 {
                    ui.add_space(6.0);
                }
                egui::Frame::NONE
                    .fill(day_fill)
                    .stroke(day_stroke)
                    .inner_margin(6)
                    .corner_radius(6)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.strong(date.format("%d.%m.%Y").to_string());
                        ui.add_space(4.0);

                        for (idx, (item, local)) in day_items.iter().enumerate() {
                            if !now_line_drawn && item.time > now {
                                draw_now_line(ui, pal.err_fg);
                                now_line_drawn = true;
                            }
                            if idx > 0 {
                                ui.add_space(4.0);
                            }
                            let color = impact_color(item.impact, &pal);
                            let left = item.time - now;
                            let mut frame = egui::Frame::NONE
                                .fill(card_fill)
                                .stroke(egui::Stroke::new(1.0, card_border))
                                .inner_margin(5)
                                .corner_radius(4);
                            if item.imminent_high(now) {
                                frame = frame
                                    .fill(pal.err_fg.gamma_multiply(0.22))
                                    .stroke(egui::Stroke::new(1.25, pal.err_fg));
                            }
                            frame.show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(local.format("%H:%M").to_string()).monospace());
                                    ui.strong(&item.currency);
                                    match item.impact {
                                        NewsImpact::High => {
                                            for _ in 0..3 {
                                                crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::DotFilled, 8.0, color);
                                            }
                                        }
                                        NewsImpact::Medium => {
                                            for _ in 0..2 {
                                                crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::DotFilled, 8.0, color);
                                            }
                                        }
                                        NewsImpact::Low => {
                                            crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::DotFilled, 8.0, color);
                                        }
                                        NewsImpact::Holiday => {
                                            crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::DotEmpty, 8.0, color);
                                        }
                                    }
                                    if left > 0 {
                                        let text = s.countdown.replace("{}", &fmt_countdown(left));
                                        ui.label(RichText::new(text).small().color(color));
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.add_space(6.0);
                                        let read_tip = self.language.pick([
                                            "Read details on website",
                                            "Web sitesinde detayları oku",
                                            "Details auf der Website lesen",
                                            "Lire les détails sur le site",
                                            "Leer detalles en el sitio web",
                                            "Leggi i dettagli sul sito",
                                            "Ler detalhes no site",
                                            "वेबसाइट पर विवरण पढ़ें",
                                            "Подробнее на сайте",
                                            "ویب سائٹ پر تفصیل پڑھیں",
                                        ]);
                                        if crate::ui_icons::small_icon_button(
                                            ui,
                                            crate::ui_icons::UiIcon::BookOpen,
                                            13.0,
                                            pal.muted_fg,
                                        )
                                        .on_hover_text(read_tip)
                                        .clicked()
                                        {
                                            ui.ctx().open_url(egui::OpenUrl::new_tab(item.detail_url(news.source)));
                                        }
                                    });
                                });
                                let text = RichText::new(&item.title);
                                let text = if left < 0 { text.color(pal.muted_fg) } else { text };
                                ui.add(egui::Label::new(text).wrap());
                                let values = [(s.actual, &item.actual), (s.forecast, &item.forecast), (s.previous, &item.previous)]
                                    .iter()
                                    .filter(|(_, v)| !v.is_empty())
                                    .map(|(label, v)| format!("{label} {v}"))
                                    .collect::<Vec<_>>()
                                    .join("  ");
                                if !values.is_empty() {
                                    ui.add(egui::Label::new(RichText::new(values).small().color(pal.muted_fg)).wrap());
                                }
                            });
                        }

                        if !now_line_drawn && *date == today {
                            draw_now_line(ui, pal.err_fg);
                            now_line_drawn = true;
                        }
                    });
            }
        });
    }
}

/// Returns `(highest_impact, secs_until_nearest)` for today's future news
/// matching the user's enabled impact filters (`High` > `Medium` > `Low`).
pub(super) fn future_news_icon_state(
    items: &[NewsItem],
    filter: &crate::news::NewsFilter,
    now_utc: i64,
    today: chrono::NaiveDate,
) -> Option<(NewsImpact, i64)> {
    let mut best: Option<(NewsImpact, i64)> = None;
    let rank = |imp: NewsImpact| -> u8 {
        match imp {
            NewsImpact::High => 3,
            NewsImpact::Medium => 2,
            NewsImpact::Low => 1,
            NewsImpact::Holiday => 0,
        }
    };
    for item in items {
        let enabled = match item.impact {
            NewsImpact::High => filter.high,
            NewsImpact::Medium => filter.medium,
            NewsImpact::Low => filter.low,
            NewsImpact::Holiday => false,
        };
        if !enabled {
            continue;
        }
        let rem = item.time - now_utc;
        if rem < 0 {
            continue;
        }
        let is_today = crate::config::ts_in_app_tz(item.time)
            .is_some_and(|dt| dt.date_naive() == today);
        if !is_today {
            continue;
        }
        let r = rank(item.impact);
        best = match best {
            None => Some((item.impact, rem)),
            Some((cur_imp, cur_rem)) => {
                let cur_r = rank(cur_imp);
                if r > cur_r || (r == cur_r && rem < cur_rem) {
                    Some((item.impact, rem))
                } else {
                    Some((cur_imp, cur_rem))
                }
            }
        };
    }
    best
}

/// Half-period (seconds) for fading/unfading the red high-impact news icon:
/// <=30m -> 2s, <=1h -> 3s, <=2h -> 5s, <=5h -> 10s.
pub(super) fn high_impact_pulse_half_period_secs(secs_until: i64) -> Option<f32> {
    if secs_until < 0 {
        None
    } else if secs_until <= 30 * 60 {
        Some(2.0)
    } else if secs_until <= 60 * 60 {
        Some(3.0)
    } else if secs_until <= 2 * 60 * 60 {
        Some(5.0)
    } else if secs_until <= 5 * 60 * 60 {
        Some(10.0)
    } else {
        None
    }
}
