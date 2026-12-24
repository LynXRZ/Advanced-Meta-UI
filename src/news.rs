//! Economic calendar: sources, parsing, filtering and the high-impact alert window.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Duration, SecondsFormat, Utc};

use crate::config::{NewsImpact, NewsSource, WorkspaceConfig};

/// High-impact events this close (seconds) trigger the warning.
pub const ALERT_WINDOW_SEC: i64 = 300;
/// A cached calendar younger than this is not fetched again.
pub const REFRESH_SEC: i64 = 15 * 60;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NewsItem {
    /// Unix seconds, UTC.
    pub time: i64,
    pub currency: String,
    pub title: String,
    pub impact: NewsImpact,
    pub actual: String,
    pub forecast: String,
    pub previous: String,
}

impl NewsItem {
    pub fn imminent_high(&self, now: i64) -> bool {
        self.impact == NewsImpact::High && self.time > now && self.time - now <= ALERT_WINDOW_SEC
    }
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CacheEntry {
    pub updated_ts: i64,
    pub items: Vec<NewsItem>,
}

impl CacheEntry {
    /// A timestamp in the future (clock moved back) counts as stale.
    pub fn is_fresh(&self, now: i64) -> bool {
        (0..REFRESH_SEC).contains(&(now - self.updated_ts))
    }
}

pub type NewsCache = HashMap<NewsSource, CacheEntry>;

/// A missing or damaged cache file is just an empty cache.
pub fn load_cache(path: &Path) -> NewsCache {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_cache(path: &Path, cache: &NewsCache) {
    if let Ok(json) = serde_json::to_string(cache) {
        WorkspaceConfig::save_json_to_path(&json, path);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NewsFilter {
    pub high: bool,
    pub medium: bool,
    pub low: bool,
    pub symbol_only: bool,
    pub show_past: bool,
}

impl NewsFilter {
    /// What the list and chart markers display: `allows`, minus past events unless `show_past`.
    pub fn shows(&self, item: &NewsItem, symbol: &str, now: i64) -> bool {
        (self.show_past || item.time >= now) && self.allows(item, symbol)
    }

    /// `symbol` only matters when `symbol_only` is set. Holidays follow the Low toggle.
    pub fn allows(&self, item: &NewsItem, symbol: &str) -> bool {
        let impact = match item.impact {
            NewsImpact::High => self.high,
            NewsImpact::Medium => self.medium,
            NewsImpact::Low | NewsImpact::Holiday => self.low,
        };
        impact && (!self.symbol_only || symbol_has_currency(symbol, &item.currency))
    }
}

fn symbol_has_currency(symbol: &str, currency: &str) -> bool {
    let symbol = symbol.to_ascii_uppercase();
    if currency == "All" || symbol.contains(&currency.to_ascii_uppercase()) {
        return true;
    }
    // Index CFDs don't carry their currency in the name.
    let index_names: &[&str] = match currency {
        "USD" => &["US30", "US500", "US100", "NAS", "SPX", "DJ30"],
        "EUR" => &["GER", "DE30", "DE40", "EU50", "FRA40"],
        "GBP" => &["UK100"],
        "JPY" => &["JP225", "JPN225"],
        _ => &[],
    };
    index_names.iter().any(|n| symbol.contains(n))
}

/// High-impact items that just entered the alert window; each is returned only once.
pub fn due_alerts<'a>(
    items: &'a [NewsItem],
    now: i64,
    alerted: &mut HashSet<(i64, String, String)>,
) -> Vec<&'a NewsItem> {
    items
        .iter()
        .filter(|i| i.imminent_high(now))
        .filter(|i| alerted.insert((i.time, i.currency.clone(), i.title.clone())))
        .collect()
}

/// The nearest upcoming filtered event; the highest impact wins a shared time.
pub fn next_event<'a>(
    items: &'a [NewsItem],
    filter: &NewsFilter,
    symbol: &str,
    now: i64,
) -> Option<&'a NewsItem> {
    items
        .iter()
        .filter(|i| i.time >= now && filter.allows(i, symbol))
        .min_by_key(|i| (i.time, i.impact as u8))
}

/// "04:32", "02:15:08", "1d 02:15:08".
pub fn fmt_countdown(secs: i64) -> String {
    let s = secs.max(0);
    let (d, h, m, sec) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60, s % 60);
    match s {
        0..3600 => format!("{m:02}:{sec:02}"),
        3600..86_400 => format!("{h:02}:{m:02}:{sec:02}"),
        _ => format!("{d}d {h:02}:{m:02}:{sec:02}"),
    }
}

pub fn parse_forexfactory(json: &str) -> Result<Vec<NewsItem>, String> {
    #[derive(Default, serde::Deserialize)]
    #[serde(default)]
    struct Raw {
        title: String,
        country: String,
        date: String,
        impact: String,
        actual: String,
        forecast: String,
        previous: String,
    }
    let raw: Vec<Raw> = serde_json::from_str(json).map_err(|e| format!("bad ForexFactory data: {e}"))?;
    let mut items: Vec<NewsItem> = raw
        .into_iter()
        .filter_map(|r| {
            let time = DateTime::parse_from_rfc3339(&r.date).ok()?.timestamp();
            let impact = match r.impact.as_str() {
                "High" => NewsImpact::High,
                "Medium" => NewsImpact::Medium,
                "Low" => NewsImpact::Low,
                _ => NewsImpact::Holiday,
            };
            Some(NewsItem {
                time,
                currency: r.country,
                title: r.title,
                impact,
                actual: r.actual,
                forecast: r.forecast,
                previous: r.previous,
            })
        })
        .collect();
    items.sort_by_key(|i| (i.time, i.impact as u8));
    Ok(items)
}

/// "0.3%", "250K"; empty when the value is not published yet.
fn fmt_value(value: Option<f64>, scale: Option<&str>, unit: Option<&str>) -> String {
    let Some(value) = value else { return String::new() };
    let scale = scale.filter(|s| *s != "ZERO").unwrap_or_default();
    // Currency units are dropped: the row already shows the currency.
    let percent = if unit == Some("%") { "%" } else { "" };
    format!("{value}{scale}{percent}")
}

pub fn parse_tradingview(json: &str) -> Result<Vec<NewsItem>, String> {
    #[derive(serde::Deserialize)]
    struct Response {
        result: Vec<Raw>,
    }
    #[derive(Default, serde::Deserialize)]
    #[serde(default)]
    struct Raw {
        title: String,
        currency: String,
        importance: i64,
        date: String,
        actual: Option<f64>,
        forecast: Option<f64>,
        previous: Option<f64>,
        unit: Option<String>,
        scale: Option<String>,
    }
    let raw: Response = serde_json::from_str(json).map_err(|e| format!("bad TradingView data: {e}"))?;
    let mut items: Vec<NewsItem> = raw
        .result
        .into_iter()
        .filter_map(|r| {
            let time = DateTime::parse_from_rfc3339(&r.date).ok()?.timestamp();
            let impact = match r.importance {
                1.. => NewsImpact::High,
                0 => NewsImpact::Medium,
                _ => NewsImpact::Low,
            };
            let value = |v| fmt_value(v, r.scale.as_deref(), r.unit.as_deref());
            let (actual, forecast, previous) = (value(r.actual), value(r.forecast), value(r.previous));
            Some(NewsItem { time, currency: r.currency, title: r.title, impact, actual, forecast, previous })
        })
        .collect();
    items.sort_by_key(|i| (i.time, i.impact as u8));
    Ok(items)
}

pub fn parse_fxstreet(json: &str) -> Result<Vec<NewsItem>, String> {
    #[derive(Default, serde::Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Raw {
        name: String,
        currency_code: Option<String>,
        volatility: Option<String>,
        date_utc: String,
        actual: Option<f64>,
        consensus: Option<f64>,
        previous: Option<f64>,
        unit: Option<String>,
        potency: Option<String>,
    }
    let raw: Vec<Raw> = serde_json::from_str(json).map_err(|e| format!("bad FXStreet data: {e}"))?;
    let mut items: Vec<NewsItem> = raw
        .into_iter()
        .filter_map(|r| {
            let time = DateTime::parse_from_rfc3339(&r.date_utc).ok()?.timestamp();
            let impact = match r.volatility.as_deref() {
                Some("HIGH") => NewsImpact::High,
                Some("MEDIUM") => NewsImpact::Medium,
                Some("LOW") => NewsImpact::Low,
                _ => NewsImpact::Holiday,
            };
            let value = |v| fmt_value(v, r.potency.as_deref(), r.unit.as_deref());
            let (actual, forecast, previous) = (value(r.actual), value(r.consensus), value(r.previous));
            let currency = r.currency_code.unwrap_or_default();
            Some(NewsItem { time, currency, title: r.name, impact, actual, forecast, previous })
        })
        .collect();
    items.sort_by_key(|i| (i.time, i.impact as u8));
    Ok(items)
}

/// Blocking download and parse; call from a background thread.
pub fn fetch(source: NewsSource) -> Result<Vec<NewsItem>, String> {
    let now = Utc::now();
    let (from, to) = (now - Duration::days(3), now + Duration::days(7));
    let (url, origin) = match source {
        NewsSource::ForexFactory => ("https://nfs.faireconomy.media/ff_calendar_thisweek.json".to_string(), None),
        NewsSource::TradingView => (
            format!(
                "https://economic-calendar.tradingview.com/events?from={}&to={}&countries=US,EU,GB,JP,CA,AU,NZ,CH,CN",
                from.to_rfc3339_opts(SecondsFormat::Millis, true),
                to.to_rfc3339_opts(SecondsFormat::Millis, true),
            ),
            Some("https://www.tradingview.com"),
        ),
        NewsSource::FxStreet => (
            format!(
                "https://calendar-api.fxstreet.com/en/api/v1/eventDates/{}/{}",
                from.to_rfc3339_opts(SecondsFormat::Secs, true),
                to.to_rfc3339_opts(SecondsFormat::Secs, true),
            ),
            Some("https://www.fxstreet.com"),
        ),
    };
    let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    // No --fail: the status code is appended to the body so 429 can be told apart.
    cmd.args(["-sS", "-L", "--compressed", "--max-time", "30", "-A", "Mozilla/5.0", "-w", "\n%{http_code}"]);
    if let Some(origin) = origin {
        cmd.arg("-H").arg(format!("Origin: {origin}"));
        cmd.arg("-H").arg(format!("Referer: {origin}/"));
    }
    cmd.arg(&url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().map_err(|e| format!("cannot run curl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let body = http_body(source, &stdout)?;
    match source {
        NewsSource::ForexFactory => parse_forexfactory(body),
        NewsSource::TradingView => parse_tradingview(body),
        NewsSource::FxStreet => parse_fxstreet(body),
    }
}

/// Splits curl's trailing `-w` status line off the body; non-2xx is an error.
fn http_body(source: NewsSource, stdout: &str) -> Result<&str, String> {
    let (body, code) = stdout.rsplit_once('\n').unwrap_or(("", stdout));
    match code.trim().parse::<u16>() {
        Ok(200..=299) => Ok(body),
        Ok(429) => {
            let others = match source {
                NewsSource::ForexFactory => "TradingView / FXStreet",
                NewsSource::TradingView => "ForexFactory / FXStreet",
                NewsSource::FxStreet => "ForexFactory / TradingView",
            };
            Err(format!(
                "Rate limited by {} (HTTP 429). Please wait a few minutes or use {others}.",
                source.name()
            ))
        }
        Ok(code) => Err(format!("HTTP {code}")),
        Err(_) => Err("no HTTP status from curl".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FF: &str = r#"[
        {"title":"CPI m/m","country":"USD","date":"2026-12-17T08:30:00-05:00","impact":"High","forecast":"0.3%","previous":"0.2%"},
        {"title":"Bank Holiday","country":"JPY","date":"2026-12-16T00:00:00+00:00","impact":"Holiday","forecast":"","previous":""}
    ]"#;

    #[test]
    fn parses_forexfactory_sorted_with_utc_times() {
        let items = parse_forexfactory(FF).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].impact, NewsImpact::Holiday);
        let cpi = &items[1];
        assert_eq!(cpi.time, 1_797_514_200); // 2026-12-17 13:30 UTC
        assert_eq!((cpi.currency.as_str(), cpi.impact), ("USD", NewsImpact::High));
        assert_eq!((cpi.forecast.as_str(), cpi.previous.as_str()), ("0.3%", "0.2%"));
        assert!(parse_forexfactory("<html>").is_err());
    }

    #[test]
    fn splits_http_status_from_body() {
        let ff = NewsSource::ForexFactory;
        assert_eq!(http_body(ff, "[\n]\n200"), Ok("[\n]"));
        assert_eq!(
            http_body(ff, "<html>\n429").unwrap_err(),
            "Rate limited by ForexFactory (HTTP 429). Please wait a few minutes or use TradingView / FXStreet."
        );
        assert_eq!(http_body(ff, "\n503").unwrap_err(), "HTTP 503");
        assert!(http_body(ff, "").is_err());
    }

    #[test]
    fn cache_round_trips_and_expires() {
        let path = std::env::temp_dir().join(format!("amui_news_cache_{}.json", std::process::id()));
        let entry = CacheEntry { updated_ts: 1000, items: parse_forexfactory(FF).unwrap() };
        let cache = NewsCache::from([(NewsSource::FxStreet, entry.clone())]);
        save_cache(&path, &cache);
        assert_eq!(load_cache(&path), cache);
        std::fs::write(&path, "{broken").unwrap();
        assert!(load_cache(&path).is_empty());
        let _ = std::fs::remove_file(&path);
        assert!(entry.is_fresh(1000 + REFRESH_SEC - 1));
        assert!(!entry.is_fresh(1000 + REFRESH_SEC));
        assert!(!entry.is_fresh(999));
    }

    #[test]
    fn parses_tradingview_events() {
        let json = r#"{"status":"ok","result":[
            {"title":"Trade Balance","currency":"USD","importance":-1,"date":"2026-12-17T15:00:00.000Z","actual":null,"forecast":-60.5,"previous":-58,"unit":"$","scale":"B"},
            {"title":"CPI","currency":"GBP","importance":1,"date":"2026-12-17T13:30:00.000Z","actual":0.4,"forecast":0.3,"previous":0,"unit":"%"},
            {"title":"PMI","currency":"EUR","importance":0,"date":"2026-12-17T14:00:00.000Z","actual":null,"forecast":null,"previous":null,"unit":null}
        ]}"#;
        let items = parse_tradingview(json).unwrap();
        let impacts: Vec<_> = items.iter().map(|i| i.impact).collect();
        assert_eq!(impacts, [NewsImpact::High, NewsImpact::Medium, NewsImpact::Low]);
        let cpi = &items[0];
        assert_eq!((cpi.time, cpi.currency.as_str()), (1_797_514_200, "GBP"));
        assert_eq!((cpi.actual.as_str(), cpi.forecast.as_str(), cpi.previous.as_str()), ("0.4%", "0.3%", "0%"));
        assert_eq!((items[2].actual.as_str(), items[2].forecast.as_str()), ("", "-60.5B"));
        assert!(parse_tradingview("<html>blocked</html>").is_err());
    }

    #[test]
    fn parses_fxstreet_events() {
        let json = r#"[
            {"name":"Holiday","currencyCode":"JPY","volatility":"NONE","dateUtc":"2026-12-17T15:00:00Z","actual":null,"consensus":null,"previous":null,"unit":null,"potency":null},
            {"name":"Payrolls","currencyCode":"USD","volatility":"HIGH","dateUtc":"2026-12-17T13:30:00Z","actual":250,"consensus":180.5,"previous":200,"unit":null,"potency":"K"},
            {"name":"CPI","currencyCode":"GBP","volatility":"MEDIUM","dateUtc":"2026-12-17T14:00:00Z","actual":0.4,"consensus":null,"previous":0.2,"unit":"%","potency":"ZERO"}
        ]"#;
        let items = parse_fxstreet(json).unwrap();
        let impacts: Vec<_> = items.iter().map(|i| i.impact).collect();
        assert_eq!(impacts, [NewsImpact::High, NewsImpact::Medium, NewsImpact::Holiday]);
        let jobs = &items[0];
        assert_eq!((jobs.time, jobs.title.as_str()), (1_797_514_200, "Payrolls"));
        assert_eq!((jobs.actual.as_str(), jobs.forecast.as_str(), jobs.previous.as_str()), ("250K", "180.5K", "200K"));
        assert_eq!((items[1].actual.as_str(), items[1].forecast.as_str()), ("0.4%", ""));
        assert!(parse_fxstreet("<html>blocked</html>").is_err());
    }

    #[test]
    fn removed_news_source_in_config_falls_back_to_forexfactory() {
        let mut json = serde_json::to_value(crate::config::WorkspaceConfig::default()).unwrap();
        for (saved, loaded) in [
            ("Investing", NewsSource::ForexFactory),
            ("TradingView", NewsSource::TradingView),
            ("FxStreet", NewsSource::FxStreet),
        ] {
            json["news_source"] = saved.into();
            let cfg: crate::config::WorkspaceConfig = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(cfg.news_source, loaded);
        }
    }

    #[test]
    fn filters_by_impact_and_symbol() {
        let items = parse_forexfactory(FF).unwrap();
        let mut f = NewsFilter { high: true, medium: true, low: false, symbol_only: false, show_past: false };
        assert!(!f.allows(&items[0], "EURUSD"));
        assert!(f.allows(&items[1], "EURGBP"));
        f.symbol_only = true;
        assert!(f.allows(&items[1], "XAUUSD.m") && f.allows(&items[1], "US30"));
        assert!(!f.allows(&items[1], "EURGBP"));
    }

    #[test]
    fn past_news_is_hidden_unless_requested() {
        let items = parse_forexfactory(FF).unwrap();
        let mut f = NewsFilter { high: true, medium: true, low: true, symbol_only: false, show_past: false };
        let t = items[1].time;
        assert!(f.shows(&items[1], "EURUSD", t));
        assert!(!f.shows(&items[1], "EURUSD", t + 1));
        f.show_past = true;
        assert!(f.shows(&items[1], "EURUSD", t + 1));
        assert!(next_event(&items[1..2], &f, "EURUSD", t + 1).is_none());
    }

    #[test]
    fn next_event_picks_nearest_filtered_then_highest_impact() {
        let base = parse_forexfactory(FF).unwrap().remove(1);
        let at = |time, impact| NewsItem { time, impact, ..base.clone() };
        let items = [
            at(10, NewsImpact::High),
            at(110, NewsImpact::Low),
            at(120, NewsImpact::Medium),
            at(9000, NewsImpact::High),
            at(9999, NewsImpact::High),
        ];
        let mut f = NewsFilter { high: true, medium: true, low: true, symbol_only: false, show_past: false };
        assert_eq!(next_event(&items, &f, "EURUSD", 100).map(|i| i.time), Some(110));
        f.low = false;
        assert_eq!(next_event(&items, &f, "EURUSD", 100).map(|i| i.time), Some(120));
        f.low = true;
        let tied = [at(200, NewsImpact::Low), at(200, NewsImpact::High)];
        assert_eq!(next_event(&tied, &f, "EURUSD", 100).map(|i| i.impact), Some(NewsImpact::High));
    }

    #[test]
    fn countdown_always_shows_seconds() {
        assert_eq!(fmt_countdown(-5), "00:00");
        assert_eq!(fmt_countdown(272), "04:32");
        assert_eq!(fmt_countdown(2 * 3600 + 15 * 60 + 8), "02:15:08");
        assert_eq!(fmt_countdown(86_400 + 2 * 3600 + 15 * 60 + 8), "1d 02:15:08");
    }

    #[test]
    fn high_impact_alerts_once_inside_five_minutes() {
        let items = parse_forexfactory(FF).unwrap();
        let t = items[1].time;
        let mut seen = HashSet::new();
        assert!(due_alerts(&items, t - 301, &mut seen).is_empty());
        assert_eq!(due_alerts(&items, t - 300, &mut seen).len(), 1);
        assert!(due_alerts(&items, t - 299, &mut seen).is_empty());
        assert!(due_alerts(&items, t, &mut HashSet::new()).is_empty());
    }
}
