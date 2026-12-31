use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::protocol::{BarItem, Timeframe};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndicatorKind {
    Ema,
    Sma,
    BollingerBands,
    Rsi,
    Macd,
}

impl IndicatorKind {
    pub fn short_name(self) -> &'static str {
        match self {
            IndicatorKind::Ema => "EMA",
            IndicatorKind::Sma => "SMA",
            IndicatorKind::BollingerBands => "BB",
            IndicatorKind::Rsi => "RSI",
            IndicatorKind::Macd => "MACD",
        }
    }

    pub fn is_oscillator(self) -> bool {
        matches!(self, IndicatorKind::Rsi | IndicatorKind::Macd)
    }

    pub fn full_name(self, lang: crate::i18n::Language) -> &'static str {
        lang.pick(match self {
            IndicatorKind::Ema => [
                "Exponential Moving Average",
                "Üssel Hareketli Ortalama",
                "Exponentieller gleitender Durchschnitt",
                "Moyenne mobile exponentielle",
                "Media móvil exponencial",
                "Media mobile esponenziale",
                "Média móvel exponencial",
                "एक्सपोनेंशियल मूविंग एवरेज",
                "Экспоненциальная скользящая средняя",
                "ایکسپونینشل موونگ ایوریج",
            ],
            IndicatorKind::Sma => [
                "Simple Moving Average",
                "Basit Hareketli Ortalama",
                "Einfacher gleitender Durchschnitt",
                "Moyenne mobile simple",
                "Media móvil simple",
                "Media mobile semplice",
                "Média móvel simples",
                "सिंपल मूविंग एवरेज",
                "Простая скользящая средняя",
                "سمپل موونگ ایوریج",
            ],
            IndicatorKind::BollingerBands => [
                "Bollinger Bands (MT5 BB.mq5)",
                "Bollinger Bantları (MT5 BB.mq5)",
                "Bollinger-Bänder (MT5 BB.mq5)",
                "Bandes de Bollinger (MT5 BB.mq5)",
                "Bandas de Bollinger (MT5 BB.mq5)",
                "Bande di Bollinger (MT5 BB.mq5)",
                "Bandas de Bollinger (MT5 BB.mq5)",
                "बोलिंजर बैंड (MT5 BB.mq5)",
                "Полосы Боллинджера (MT5 BB.mq5)",
                "بولنجر بینڈز (MT5 BB.mq5)",
            ],
            IndicatorKind::Rsi => [
                "Relative Strength Index (RSI)",
                "Göreceli Güç Endeksi (RSI)",
                "Relativer Stärke-Index (RSI)",
                "Indice de force relative (RSI)",
                "Índice de fuerza relativa (RSI)",
                "Indice di forza relativa (RSI)",
                "Índice de Força Relativa (RSI)",
                "रिलेटिव स्ट्रेंथ इंडेक्स (RSI)",
                "Индекс относительной силы (RSI)",
                "ریلیٹیو اسٹرینتھ انڈیکس (RSI)",
            ],
            IndicatorKind::Macd => [
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
                "MACD (12, 26, 9)",
            ],
        })
    }

    pub const ALL: [IndicatorKind; 5] = [
        IndicatorKind::Ema,
        IndicatorKind::Sma,
        IndicatorKind::BollingerBands,
        IndicatorKind::Rsi,
        IndicatorKind::Macd,
    ];
}

fn default_bb_deviations() -> f64 {
    2.0
}

fn default_macd_slow() -> usize {
    26
}

fn default_macd_signal() -> usize {
    9
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartIndicator {
    pub id: u64,
    pub kind: IndicatorKind,
    pub enabled: bool,
    pub period: usize,
    pub color: [u8; 4],
    pub line_width: f32,
    #[serde(default = "default_bb_deviations")]
    pub deviations: f64,
    #[serde(default = "default_macd_slow")]
    pub slow_period: usize,
    #[serde(default = "default_macd_signal")]
    pub signal_period: usize,
}

pub fn infer_digits(symbol: &str, explicit: Option<i32>) -> usize {
    if let Some(d) = explicit {
        if d > 0 {
            return d as usize;
        }
    }
    let upper = symbol.to_uppercase();
    if upper.contains("JPY") {
        3
    } else if upper.contains("XAU") || upper.contains("GOLD") || upper.contains("BTC") {
        2
    } else if upper.contains("US30") || upper.contains("NAS") || upper.contains("SPX") {
        1
    } else {
        5
    }
}

pub fn compute_ema(bars: &[BarItem], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; bars.len()];
    if period == 0 || bars.len() < period {
        return out;
    }
    let k = 2.0 / (period as f64 + 1.0);
    let sum: f64 = bars[..period].iter().map(|b| b.close).sum();
    let mut ema = sum / period as f64;
    out[period - 1] = Some(ema);

    for i in period..bars.len() {
        ema = bars[i].close * k + ema * (1.0 - k);
        out[i] = Some(ema);
    }
    out
}

pub fn compute_sma(bars: &[BarItem], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; bars.len()];
    if period == 0 || bars.len() < period {
        return out;
    }
    let mut sum: f64 = bars[..period].iter().map(|b| b.close).sum();
    out[period - 1] = Some(sum / period as f64);
    for i in period..bars.len() {
        sum += bars[i].close - bars[i - period].close;
        out[i] = Some(sum / period as f64);
    }
    out
}

/// Converted from MT5 `MQL5/Indicators/Examples/BB.mq5` (`SimpleMA` + `StdDev_Func`):
/// returns `(middle, upper, lower)` buffers.
pub fn compute_bollinger_bands(
    bars: &[BarItem],
    period: usize,
    deviations: f64,
) -> (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>) {
    let n = bars.len();
    let mid = compute_sma(bars, period);
    let mut upper = vec![None; n];
    let mut lower = vec![None; n];
    if period < 2 || n < period || !deviations.is_finite() || deviations <= 0.0 {
        return (mid, upper, lower);
    }
    for i in (period - 1)..n {
        if let Some(ma) = mid[i] {
            let mut var_sum = 0.0;
            for k in 0..period {
                let d = bars[i - k].close - ma;
                var_sum += d * d;
            }
            let std_dev = (var_sum / period as f64).sqrt();
            upper[i] = Some(ma + deviations * std_dev);
            lower[i] = Some(ma - deviations * std_dev);
        }
    }
    (mid, upper, lower)
}

/// Standard Wilder's RSI (0.0..=100.0), matching MT5 `iRSI`.
pub fn compute_rsi(bars: &[BarItem], period: usize) -> Vec<Option<f64>> {
    let n = bars.len();
    let mut out = vec![None; n];
    if period == 0 || n <= period {
        return out;
    }
    let mut gain_sum = 0.0;
    let mut loss_sum = 0.0;
    for i in 1..=period {
        let diff = bars[i].close - bars[i - 1].close;
        if diff >= 0.0 {
            gain_sum += diff;
        } else {
            loss_sum -= diff;
        }
    }
    let p = period as f64;
    let mut avg_gain = gain_sum / p;
    let mut avg_loss = loss_sum / p;
    let calc_rsi = |ag: f64, al: f64| -> f64 {
        if al <= 1e-12 {
            if ag <= 1e-12 { 50.0 } else { 100.0 }
        } else {
            let rs = ag / al;
            100.0 - (100.0 / (1.0 + rs))
        }
    };
    out[period] = Some(calc_rsi(avg_gain, avg_loss));
    for i in (period + 1)..n {
        let diff = bars[i].close - bars[i - 1].close;
        let g = if diff > 0.0 { diff } else { 0.0 };
        let l = if diff < 0.0 { -diff } else { 0.0 };
        avg_gain = (avg_gain * (p - 1.0) + g) / p;
        avg_loss = (avg_loss * (p - 1.0) + l) / p;
        out[i] = Some(calc_rsi(avg_gain, avg_loss));
    }
    out
}

/// Standard MACD: returns `(macd_line, signal_line, histogram)`.
pub fn compute_macd(
    bars: &[BarItem],
    fast_period: usize,
    slow_period: usize,
    signal_period: usize,
) -> (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>) {
    let n = bars.len();
    let fast_p = fast_period.max(1);
    let slow_p = slow_period.max(fast_p + 1);
    let sig_p = signal_period.max(1);

    let fast_ema = compute_ema(bars, fast_p);
    let slow_ema = compute_ema(bars, slow_p);

    let mut macd = vec![None; n];
    for i in 0..n {
        if let (Some(f), Some(s)) = (fast_ema[i], slow_ema[i]) {
            macd[i] = Some(f - s);
        }
    }

    let mut signal = vec![None; n];
    let mut hist = vec![None; n];
    let first_valid = slow_p - 1;
    if first_valid + sig_p <= n {
        let k = 2.0 / (sig_p as f64 + 1.0);
        let mut sum = 0.0;
        for i in first_valid..(first_valid + sig_p) {
            sum += macd[i].unwrap_or(0.0);
        }
        let mut sig = sum / sig_p as f64;
        let sig_start = first_valid + sig_p - 1;
        signal[sig_start] = Some(sig);
        if let Some(m) = macd[sig_start] {
            hist[sig_start] = Some(m - sig);
        }
        for i in (sig_start + 1)..n {
            if let Some(m) = macd[i] {
                sig = m * k + sig * (1.0 - k);
                signal[i] = Some(sig);
                hist[i] = Some(m - sig);
            }
        }
    }

    (macd, signal, hist)
}

/// Start of the month bucket containing `sec`, `buckets_ahead` buckets later. Buckets are
/// `months` wide, counted as `year * 12 + month0`.
fn month_bucket(sec: i64, months: u32, buckets_ahead: i64) -> Option<i64> {
    use chrono::Datelike;
    let date = chrono::DateTime::from_timestamp(sec, 0)?.date_naive();
    let n = i64::from(months.max(1));
    let index = i64::from(date.year()) * 12 + i64::from(date.month0());
    let start = (index.div_euclid(n) + buckets_ahead) * n;
    let year = i32::try_from(start.div_euclid(12)).ok()?;
    let first = chrono::NaiveDate::from_ymd_opt(year, start.rem_euclid(12) as u32 + 1, 1)?;
    Some(first.and_hms_opt(0, 0, 0)?.and_utc().timestamp())
}

pub fn next_month_bucket(sec: i64, tf: Timeframe) -> i64 {
    month_bucket(sec, tf.months().unwrap_or(1), 1).unwrap_or(sec)
}

pub fn bar_bucket_time(sec: i64, tf: Timeframe) -> i64 {
    if let Some(months) = tf.months() {
        return month_bucket(sec, months, 0).unwrap_or(sec);
    }
    let tf_sec = tf.seconds().max(1);
    if tf.is_weekly() {
        // Unix epoch 1970-01-01 was a Thursday; shift by 3 days so weekly
        // candles align to Monday 00:00 UTC instead of Thursday 00:00 UTC.
        const THREE_DAYS: i64 = 3 * 86_400;
        (sec + THREE_DAYS).div_euclid(tf_sec) * tf_sec - THREE_DAYS
    } else {
        sec.div_euclid(tf_sec) * tf_sec
    }
}

pub fn needs_latest_bar_refresh(
    bars: &[BarItem],
    server_now_sec: i64,
    tf: Timeframe,
    last_verified_bucket: Option<i64>,
) -> bool {
    if bars.is_empty() {
        return true;
    }
    if server_now_sec > 0 {
        let expected = bar_bucket_time(server_now_sec, tf);
        if bars.last().is_none_or(|b| b.time < expected) {
            return true;
        }
        if last_verified_bucket != Some(expected) {
            return true;
        }
    }
    let tail_start = bars.len().saturating_sub(32);
    find_suspicious_gap(&bars[tail_start..], tf)
}

pub fn merge_tick_into_bars(
    bars: &mut Vec<BarItem>,
    price: f64,
    tick_volume: u64,
    time_msc: i64,
    tf: Timeframe,
) {
    let tick_sec = time_msc / 1000;
    let bucket_time = bar_bucket_time(tick_sec, tf);

    if let Some(last) = bars.last_mut() {
        if bucket_time > last.time {
            bars.push(BarItem {
                time: bucket_time,
                open: price,
                high: price,
                low: price,
                close: price,
                volume: tick_volume.max(1),
            });
        } else if bucket_time == last.time {
            last.high = last.high.max(price);
            last.low = last.low.min(price);
            last.close = price;
            last.volume = last.volume.saturating_add(tick_volume.max(1));
        }
    } else {
        bars.push(BarItem {
            time: bucket_time,
            open: price,
            high: price,
            low: price,
            close: price,
            volume: tick_volume.max(1),
        });
    }
}

/// How many multiples of a timeframe's own candle length a jump between two
/// adjacent bars must exceed before it's treated as a suspicious hole in the
/// data -- most often MT5 still finishing its background history sync for a
/// symbol/timeframe it hadn't fully cached yet, which can return an
/// incomplete chunk instead of erring -- rather than a normal single-candle
/// step or a real, lasting market closure.
const SUSPICIOUS_GAP_MULTIPLE: i64 = 3;

/// Whether a freshly-fetched chunk of bars has an abnormally large time jump
/// between two adjacent entries. Used to decide whether to re-request the
/// same chunk once more, on the theory that MT5 will have finished syncing
/// by then; callers bound how many times they retry so a gap that's real
/// (e.g. a forex weekend) doesn't get retried forever.
pub fn find_suspicious_gap(bars: &[BarItem], tf: Timeframe) -> bool {
    let tf_sec = tf.seconds().max(1);
    let threshold = tf_sec * SUSPICIOUS_GAP_MULTIPLE;
    // Standard forex/CFD weekend closure (~48-52h) is normal on intraday TFs;
    // don't treat a ~46h-54h weekend jump as a missing-sync hole.
    bars.windows(2).any(|w| {
        let dt = w[1].time - w[0].time;
        if dt <= threshold {
            return false;
        }
        if tf_sec <= 43_200 && (46 * 3600..=54 * 3600).contains(&dt) {
            return false;
        }
        true
    })
}

fn merge_bars_ordered(existing: &mut Vec<BarItem>, incoming: Vec<BarItem>, existing_wins: bool) -> usize {
    if incoming.is_empty() {
        return 0;
    }
    let prev_oldest = existing.first().map(|b| b.time).unwrap_or(i64::MAX);
    let mut map = BTreeMap::new();
    if existing_wins {
        for b in incoming {
            map.insert(b.time, b);
        }
        for b in existing.drain(..) {
            map.insert(b.time, b);
        }
    } else {
        for b in existing.drain(..) {
            map.insert(b.time, b);
        }
        for b in incoming {
            map.insert(b.time, b);
        }
    }
    let mut added = 0usize;
    for (t, b) in map {
        if t < prev_oldest {
            added += 1;
        }
        existing.push(b);
    }
    added
}

pub fn prepend_historical_bars(existing: &mut Vec<BarItem>, incoming: Vec<BarItem>) -> usize {
    merge_bars_ordered(existing, incoming, true)
}

pub fn merge_latest_bars(existing: &mut Vec<BarItem>, incoming: Vec<BarItem>) {
    merge_bars_ordered(existing, incoming, false);
}

/// Converts standard OHLC `bars` into Renko bricks.
/// When `brick_size_override <= 0.0`, an automatic brick size is derived from recent ATR.
pub fn build_renko_bars(bars: &[BarItem], digits: usize, brick_size_override: f64) -> Vec<BarItem> {
    if bars.is_empty() {
        return Vec::new();
    }
    let min_step = 10.0_f64.powi(-(digits.min(8) as i32));
    let brick_size = if brick_size_override.is_finite() && brick_size_override > 0.0 {
        brick_size_override.max(min_step)
    } else {
        let start = bars.len().saturating_sub(50);
        let mut tr_sum = 0.0;
        let mut tr_cnt = 0usize;
        for i in start..bars.len() {
            let b = &bars[i];
            let tr = if i == 0 {
                (b.high - b.low).abs()
            } else {
                let pc = bars[i - 1].close;
                (b.high - b.low)
                    .abs()
                    .max((b.high - pc).abs())
                    .max((b.low - pc).abs())
            };
            if tr.is_finite() && tr > 0.0 {
                tr_sum += tr;
                tr_cnt += 1;
            }
        }
        let raw_atr = if tr_cnt > 0 {
            tr_sum / tr_cnt as f64
        } else {
            min_step * 10.0
        };
        ((raw_atr / min_step).round().max(1.0)) * min_step
    };

    const MAX_BRICKS_TOTAL: usize = 5000;
    const MAX_BRICKS_PER_BAR: usize = 200;

    let mut out = Vec::with_capacity(bars.len().min(MAX_BRICKS_TOTAL));
    let mut anchor = (bars[0].open / brick_size).round() * brick_size;
    let mut dir: i8 = 0;

    for b in bars {
        if !b.close.is_finite() {
            continue;
        }
        let mut emitted = 0usize;
        let mut vol_left = b.volume;
        loop {
            if out.len() >= MAX_BRICKS_TOTAL || emitted >= MAX_BRICKS_PER_BAR {
                break;
            }
            if dir >= 0 && b.close >= anchor + brick_size {
                let open = anchor;
                let close = anchor + brick_size;
                out.push(BarItem {
                    time: b.time,
                    open,
                    high: close,
                    low: open,
                    close,
                    volume: vol_left,
                });
                vol_left = 0;
                anchor = close;
                dir = 1;
                emitted += 1;
            } else if dir == -1 && b.close >= anchor + 2.0 * brick_size {
                let open = anchor + brick_size;
                let close = anchor + 2.0 * brick_size;
                out.push(BarItem {
                    time: b.time,
                    open,
                    high: close,
                    low: open,
                    close,
                    volume: vol_left,
                });
                vol_left = 0;
                anchor = close;
                dir = 1;
                emitted += 1;
            } else if dir <= 0 && b.close <= anchor - brick_size {
                let open = anchor;
                let close = anchor - brick_size;
                out.push(BarItem {
                    time: b.time,
                    open,
                    high: open,
                    low: close,
                    close,
                    volume: vol_left,
                });
                vol_left = 0;
                anchor = close;
                dir = -1;
                emitted += 1;
            } else if dir == 1 && b.close <= anchor - 2.0 * brick_size {
                let open = anchor - brick_size;
                let close = anchor - 2.0 * brick_size;
                out.push(BarItem {
                    time: b.time,
                    open,
                    high: open,
                    low: close,
                    close,
                    volume: vol_left,
                });
                vol_left = 0;
                anchor = close;
                dir = -1;
                emitted += 1;
            } else {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ema_and_prepend_deduplicate_properly() {
        let mut existing = vec![
            BarItem { time: 200, open: 1.0, high: 1.1, low: 0.9, close: 1.05, volume: 10 },
            BarItem { time: 300, open: 1.05, high: 1.2, low: 1.0, close: 1.15, volume: 12 },
        ];
        let incoming = vec![
            BarItem { time: 100, open: 0.9, high: 1.0, low: 0.85, close: 1.0, volume: 8 },
            BarItem { time: 200, open: 1.0, high: 1.1, low: 0.9, close: 1.05, volume: 10 },
        ];
        let added = prepend_historical_bars(&mut existing, incoming);
        assert_eq!(added, 1);
        assert_eq!(existing.len(), 3);
        assert_eq!(existing[0].time, 100);

        merge_latest_bars(
            &mut existing,
            vec![
                BarItem { time: 300, open: 1.05, high: 1.25, low: 1.0, close: 1.22, volume: 19 },
                BarItem { time: 400, open: 1.22, high: 1.30, low: 1.20, close: 1.28, volume: 5 },
            ],
        );
        assert_eq!(existing.len(), 4);
        assert_eq!(existing[0].time, 100);
        assert!((existing[2].close - 1.22).abs() < 1e-6);
        assert_eq!(existing[3].time, 400);

        let ema2 = compute_ema(&existing, 2);
        assert!(ema2[0].is_none());
        assert!(ema2[1].is_some());
        assert!(ema2[2].is_some());
    }

    #[test]
    fn find_suspicious_gap_flags_oversized_jumps_only() {
        let tf = Timeframe::M15;
        let tf_sec = tf.seconds();
        let bar = |time: i64| BarItem { time, open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 1 };

        let clean = vec![bar(0), bar(tf_sec), bar(tf_sec * 2)];
        assert!(!find_suspicious_gap(&clean, tf));

        let gappy = vec![bar(0), bar(tf_sec), bar(tf_sec * 10)];
        assert!(find_suspicious_gap(&gappy, tf));

        assert!(!find_suspicious_gap(&[], tf));
        assert!(!find_suspicious_gap(&[bar(0)], tf));
    }

    #[test]
    fn build_renko_bars_emits_up_and_reversal_bricks() {
        let bars = vec![
            BarItem { time: 100, open: 1.000, high: 1.012, low: 1.000, close: 1.012, volume: 10 },
            BarItem { time: 200, open: 1.012, high: 1.022, low: 1.010, close: 1.021, volume: 12 },
            BarItem { time: 300, open: 1.021, high: 1.021, low: 0.999, close: 0.999, volume: 15 },
        ];
        let renko = build_renko_bars(&bars, 3, 0.010);
        assert_eq!(renko.len(), 3);
        assert!((renko[0].open - 1.000).abs() < 1e-6);
        assert!((renko[0].close - 1.010).abs() < 1e-6);
        assert!((renko[1].open - 1.010).abs() < 1e-6);
        assert!((renko[1].close - 1.020).abs() < 1e-6);
        assert!((renko[2].open - 1.010).abs() < 1e-6);
        assert!((renko[2].close - 1.000).abs() < 1e-6);
    }

    #[test]
    fn monthly_buckets_follow_the_calendar() {
        let jan1 = 1_767_225_600; // 2026-01-01 00:00 UTC
        let jan31 = jan1 + 30 * 86_400;
        let feb1 = jan1 + 31 * 86_400;
        assert_eq!(bar_bucket_time(jan31, Timeframe::MN1), jan1);
        assert_eq!(next_month_bucket(jan31, Timeframe::MN1), feb1);
        assert_eq!(bar_bucket_time(feb1, Timeframe::MN1), feb1);
    }

    #[test]
    fn needs_latest_bar_refresh_detects_missing_and_boundary_bars() {
        let tf = Timeframe::M5;
        let step = tf.seconds();
        let bar = |time: i64| BarItem { time, open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 5 };

        assert!(needs_latest_bar_refresh(&[], step * 10, tf, None));

        let bars = vec![bar(step * 8), bar(step * 9)];
        // Current server bucket is step*10, but bars only reach step*9.
        assert!(needs_latest_bar_refresh(&bars, step * 10 + 5, tf, Some(step * 9)));

        // Even if a tick created step*10, we verify once with MT5 for that bucket.
        let with_cur = vec![bar(step * 8), bar(step * 9), bar(step * 10)];
        assert!(needs_latest_bar_refresh(&with_cur, step * 10 + 5, tf, Some(step * 9)));
        assert!(!needs_latest_bar_refresh(&with_cur, step * 10 + 5, tf, Some(step * 10)));
    }

    #[test]
    fn compute_sma_and_chart_indicator_round_trip() {
        let bar = |time: i64, close: f64| BarItem {
            time,
            open: close,
            high: close,
            low: close,
            close,
            volume: 1,
        };
        let bars = vec![bar(1, 10.0), bar(2, 20.0), bar(3, 30.0), bar(4, 40.0)];
        let sma = compute_sma(&bars, 3);
        assert_eq!(sma[0], None);
        assert_eq!(sma[1], None);
        assert!((sma[2].unwrap() - 20.0).abs() < 1e-9);
        assert!((sma[3].unwrap() - 30.0).abs() < 1e-9);

        let ind = ChartIndicator {
            id: 1,
            kind: IndicatorKind::Ema,
            enabled: true,
            period: 20,
            color: [255, 200, 0, 255],
            line_width: 1.5,
            deviations: 2.0,
            slow_period: 26,
            signal_period: 9,
        };
        let json = serde_json::to_string(&ind).unwrap();
        let back: ChartIndicator = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ind);
    }

    #[test]
    fn bollinger_bands_matches_mt5_bb_mq5_formula() {
        let bar = |time: i64, close: f64| BarItem {
            time,
            open: close,
            high: close,
            low: close,
            close,
            volume: 1,
        };
        // Closes: 10, 20, 30 -> SMA(3) = 20, population StdDev = sqrt(((10-20)^2 + 0 + (30-20)^2)/3) = sqrt(200/3)
        let bars = vec![bar(1, 10.0), bar(2, 20.0), bar(3, 30.0)];
        let (mid, upper, lower) = compute_bollinger_bands(&bars, 3, 2.0);
        let expected_sd = (200.0_f64 / 3.0).sqrt();
        assert_eq!(mid[1], None);
        assert!((mid[2].unwrap() - 20.0).abs() < 1e-9);
        assert!((upper[2].unwrap() - (20.0 + 2.0 * expected_sd)).abs() < 1e-9);
        assert!((lower[2].unwrap() - (20.0 - 2.0 * expected_sd)).abs() < 1e-9);
    }
}
