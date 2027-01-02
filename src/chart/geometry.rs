use chrono::{DateTime, Datelike, TimeZone, Weekday};
use eframe::egui::{self, Pos2, Rect, Stroke};

use crate::i18n::Language;
use crate::protocol::{BarItem, Timeframe};
use crate::theme::LineStyle;

use super::{ChartState, DragMode, SharedCrosshair};

pub(crate) fn fmt_price(v: f64, digits: usize) -> String {
    format!("{v:.digits$}")
}

/// Used for every language but English, which chrono formats itself.
fn weekday_name(lang: Language, w: Weekday) -> &'static str {
    let names = lang.strings().agenda.weekdays;
    lang.pick([
        names,
        ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"],
        ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
        ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
        ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
        ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
        ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"],
        ["सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार", "रविवार"],
        ["Понедельник", "Вторник", "Среда", "Четверг", "Пятница", "Суббота", "Воскресенье"],
        ["پیر", "منگل", "بدھ", "جمعرات", "جمعہ", "ہفتہ", "اتوار"],
    ])[w.num_days_from_monday() as usize]
}

fn month_full(lang: Language, m: u32) -> &'static str {
    let months = match lang {
        // Dates take the genitive; the agenda title keeps the nominative.
        Language::Russian => [
            "января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября",
            "октября", "ноября", "декабря",
        ],
        _ => lang.strings().agenda.months,
    };
    months.get(m.saturating_sub(1) as usize).copied().unwrap_or("")
}

fn month_short(lang: Language, m: u32) -> &'static str {
    let months = lang.pick([
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
        ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"],
        ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"],
        ["janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc"],
        ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"],
        ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"],
        ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"],
        ["जन", "फ़र", "मार्च", "अप्रै", "मई", "जून", "जुल", "अग", "सित", "अक्टू", "नव", "दिस"],
        ["янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"],
        ["جنوری", "فروری", "مارچ", "اپریل", "مئی", "جون", "جولائی", "اگست", "ستمبر", "اکتوبر", "نومبر", "دسمبر"],
    ]);
    months.get(m.saturating_sub(1) as usize).copied().unwrap_or("")
}

fn fmt_time_dt<Tz: TimeZone>(dt: &DateTime<Tz>, lang: Language) -> String
where
    Tz::Offset: std::fmt::Display,
{
    match lang {
        Language::English => dt.format("%A %d %B %Y %H:%M").to_string(),
        lang => format!(
            "{} {:02} {} {} {}",
            weekday_name(lang, dt.weekday()),
            dt.day(),
            month_full(lang, dt.month()),
            dt.year(),
            dt.format("%H:%M")
        ),
    }
}

fn fmt_axis_time_dt<Tz: TimeZone>(dt: &DateTime<Tz>, tf: Timeframe, lang: Language) -> String
where
    Tz::Offset: std::fmt::Display,
{
    // Date-style labels for custom day/week/month timeframes too.
    let tf = match tf {
        _ if tf.months().is_some() => Timeframe::MN1,
        _ if tf.is_weekly() => Timeframe::W1,
        _ if tf.seconds() >= 86_400 => Timeframe::D1,
        _ => tf,
    };
    match (tf, lang) {
        (Timeframe::D1, Language::English) => dt.format("%d %b").to_string(),
        (Timeframe::D1, lang) => {
            format!("{:02} {}", dt.day(), month_short(lang, dt.month()))
        }
        (Timeframe::W1, Language::English) => dt.format("W%V %d %b").to_string(),
        (Timeframe::W1, lang) => format!(
            "{}{:02} {:02} {}",
            lang.pick(["W", "H", "KW", "S", "S", "S", "S", "स", "Н", "ہ"]),
            dt.iso_week().week(),
            dt.day(),
            month_short(lang, dt.month())
        ),
        (Timeframe::MN1, Language::English) => dt.format("%b %Y").to_string(),
        (Timeframe::MN1, lang) => {
            format!("{} {}", month_short(lang, dt.month()), dt.year())
        }
        _ => dt.format("%H:%M").to_string(),
    }
}

#[cfg(test)]
pub(crate) fn fmt_time(ts: i64, _tf: Timeframe, lang: Language) -> String {
    let Some(dt) = DateTime::from_timestamp(ts, 0) else {
        return String::new();
    };
    fmt_time_dt(&dt, lang)
}

#[cfg(test)]
pub(crate) fn fmt_axis_time(ts: i64, tf: Timeframe, lang: Language) -> String {
    let Some(dt) = DateTime::from_timestamp(ts, 0) else {
        return String::new();
    };
    fmt_axis_time_dt(&dt, tf, lang)
}

/// Converts a broker-server-clock timestamp (`ts`) to app timezone using `server_offset`.
pub(crate) fn fmt_time_local(ts: i64, _tf: Timeframe, lang: Language, server_offset: i64) -> String {
    let utc_ts = ts - server_offset;
    if let Some(dt) = crate::config::ts_in_app_tz(utc_ts) {
        fmt_time_dt(&dt, lang)
    } else if let Some(dt) = DateTime::from_timestamp(utc_ts, 0) {
        fmt_time_dt(&dt, lang)
    } else {
        String::new()
    }
}

/// Converts a broker-server-clock timestamp (`ts`) to app timezone axis label using `server_offset`.
pub(crate) fn fmt_axis_time_local(ts: i64, tf: Timeframe, lang: Language, server_offset: i64) -> String {
    let utc_ts = ts - server_offset;
    if let Some(dt) = crate::config::ts_in_app_tz(utc_ts) {
        fmt_axis_time_dt(&dt, tf, lang)
    } else if let Some(dt) = DateTime::from_timestamp(utc_ts, 0) {
        fmt_axis_time_dt(&dt, tf, lang)
    } else {
        String::new()
    }
}

pub(crate) fn nice_step(range: f64, target_ticks: usize) -> f64 {
    if range <= 0.0 || target_ticks == 0 {
        return 1.0;
    }
    let rough = range / target_ticks as f64;
    let mag = 10.0_f64.powf(rough.log10().floor());
    let norm = rough / mag;
    let nice = if norm < 1.5 {
        1.0
    } else if norm < 3.5 {
        2.0
    } else if norm < 7.5 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

pub(crate) fn draw_styled_hline(
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    stroke: Stroke,
    style: LineStyle,
) {
    match style {
        LineStyle::Solid => {
            painter.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], stroke);
        }
        LineStyle::Dashed | LineStyle::Dotted => {
            let (dash, gap) = match style {
                LineStyle::Dashed => (6.0, 4.0),
                LineStyle::Dotted => (2.0, 3.0),
                LineStyle::Solid => unreachable!(),
            };
            let mut x = x0;
            while x < x1 {
                let end = (x + dash).min(x1);
                painter.line_segment([Pos2::new(x, y), Pos2::new(end, y)], stroke);
                x += dash + gap;
            }
        }
    }
}

pub(crate) fn draw_dashed_hline(painter: &egui::Painter, x0: f32, x1: f32, y: f32, stroke: Stroke) {
    draw_styled_hline(painter, x0, x1, y, stroke, LineStyle::Dashed);
}

pub(crate) fn draw_dashed_segment(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
) {
    draw_patterned_segment(painter, p0, p1, stroke, 5.0, 4.0);
}

pub(crate) fn draw_dotted_segment(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
) {
    draw_patterned_segment(painter, p0, p1, stroke, 2.0, 3.0);
}

fn draw_patterned_segment(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let diff = p1 - p0;
    let len = diff.length();
    if len <= 1e-3 {
        return;
    }
    let dir = diff / len;
    let mut d = 0.0;
    while d < len {
        let end = (d + dash).min(len);
        painter.line_segment([p0 + dir * d, p0 + dir * end], stroke);
        d += dash + gap;
    }
}

pub(crate) fn round_price(price: f64, digits: usize) -> f64 {
    let factor = 10.0_f64.powi(digits as i32);
    ((price * factor).round() / factor).max(1.0 / factor)
}

pub fn should_show_synced_horizontal(synced: &SharedCrosshair, chart_symbol: &str) -> bool {
    synced.symbol.eq_ignore_ascii_case(chart_symbol)
}

pub(crate) fn plus_button_rect(plot_rect: Rect, y: f32) -> Rect {
    let cy = y.clamp(plot_rect.min.y + 10.0, (plot_rect.max.y - 10.0).max(plot_rect.min.y + 10.0));
    Rect::from_min_max(
        Pos2::new((plot_rect.max.x - 21.0).max(plot_rect.min.x + 2.0), cy - 9.0),
        Pos2::new((plot_rect.max.x - 3.0).max(plot_rect.min.x + 20.0), cy + 9.0),
    )
}

pub(crate) fn bar_x_signed(plot_rect: Rect, right_idx_f: f32, bar_spacing: f32, idx: isize) -> f32 {
    plot_rect.max.x - (right_idx_f - idx as f32) * bar_spacing - bar_spacing * 0.5
}

pub(crate) fn bar_time_signed(bars: &[BarItem], tf: Timeframe, idx: isize) -> Option<i64> {
    if bars.is_empty() {
        return None;
    }
    let n = bars.len() as isize;
    if idx >= 0 && idx < n {
        return Some(bars[idx as usize].time);
    }
    let tf_sec = tf.seconds().max(1);
    if idx < 0 {
        Some(bars[0].time + (idx as i64) * tf_sec)
    } else {
        Some(bars[bars.len() - 1].time + ((idx - (n - 1)) as i64) * tf_sec)
    }
}

pub fn sync_chart_dataset_state(
    state: &mut ChartState,
    symbol: &str,
    timeframe: Timeframe,
    bar_count: usize,
) {
    let dataset_key = format!("{}:{}", symbol, timeframe.as_str());
    let is_switch = state.last_dataset_key != dataset_key;
    // A symbol change needs a full reset (totally different price range), but a pure
    // timeframe change on the same symbol should not force the price axis back into
    // auto-scale mode if the user had set it manually.
    // Empty = first load of a pane restored from config, which must keep its saved view.
    let is_symbol_switch =
        !state.last_dataset_symbol.is_empty() && state.last_dataset_symbol != symbol;
    let default_shift = if state.chart_shift { -4.0 } else { 0.0 };
    if is_switch && bar_count > 0 {
        state.last_dataset_key = dataset_key;
        state.last_dataset_symbol = symbol.to_string();
        if is_symbol_switch {
            state.right_offset_bars = default_shift;
            state.bar_spacing = 9.0;
            state.auto_price_scale = true;
        }
        state.drag_mode = DragMode::None;
        state.trade_drag = None;
        state.alarm_drag = None;
        state.context_menu_price = None;
        state.context_menu_alarm = None;
        state.context_menu_trade = None;
    }
    state.prev_bar_count = bar_count;
}
