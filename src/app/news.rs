//! News drawer: settings, background refresh, 5-minute alert and the panel UI.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use chrono::{Local, TimeZone, Utc};
use eframe::egui::{self, Color32, RichText};

use crate::config::{workspace_file_path, NewsImpact, NewsSource, WorkspaceConfig};
use crate::news::{
    due_alerts, fetch, fmt_countdown, load_cache, save_cache, CacheEntry, NewsCache, NewsFilter, NewsItem,
    REFRESH_SEC,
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
        self.items = self.cache.get(&self.source).map(|e| e.items.clone()).unwrap_or_default();
    }

    fn set_source(&mut self, source: NewsSource) {
        if self.source != source {
            self.source = source;
            self.show_cached();
        }
    }

    /// Automatic refresh only: the Refresh button ignores cache age.
    fn needs_fetch(&self, now: i64) -> bool {
        !self.pending.contains_key(&self.source)
            && !self.cache.get(&self.source).is_some_and(|e| e.is_fresh(now))
            && self.attempted.get(&self.source).is_none_or(|t| t.elapsed().as_secs() >= REFRESH_SEC as u64)
    }

    /// A failed fetch only records the error; cached items stay.
    fn finish(&mut self, source: NewsSource, result: FetchResult, now: i64) {
        match result {
            Ok(items) => {
                self.errors.remove(&source);
                self.cache.insert(source, CacheEntry { updated_ts: now, items });
                save_cache(&self.cache_path, &self.cache);
                if source == self.source {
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
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (source, ctx) = (self.source, ctx.clone());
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
        let symbol = self.panes.get(self.active_pane).map(|p| p.symbol.clone()).unwrap_or_default();
        let now = Utc::now().timestamp();
        let ctx = ui.ctx().clone();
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
        let pulse_lbl = match self.language {
            crate::i18n::Language::English => "Pulse news icon before high impact",
            crate::i18n::Language::Turkish => "Yüksek etkiden önce haber ikonunu yakıp söndür",
        };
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

        egui::ScrollArea::vertical().id_salt("news_list").auto_shrink(false).show(ui, |ui| {
            let mut day = None;
            for item in shown {
                let Some(local) = Local.timestamp_opt(item.time, 0).single() else { continue };
                if day != Some(local.date_naive()) {
                    day = Some(local.date_naive());
                    ui.add_space(4.0);
                    ui.strong(local.format("%d.%m.%Y").to_string());
                }
                let color = impact_color(item.impact, &pal);
                let left = item.time - now;
                let mut frame = egui::Frame::NONE.inner_margin(3).corner_radius(4);
                if item.imminent_high(now) {
                    frame = frame.fill(pal.err_fg.gamma_multiply(0.22)).stroke(egui::Stroke::new(1.0, pal.err_fg));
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
        let is_today = chrono::DateTime::from_timestamp(item.time, 0)
            .is_some_and(|dt| dt.with_timezone(&Local).date_naive() == today);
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
