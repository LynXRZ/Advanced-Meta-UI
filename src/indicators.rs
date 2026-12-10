use std::collections::BTreeMap;

use crate::protocol::{BarItem, Timeframe};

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

pub fn merge_tick_into_bars(
    bars: &mut Vec<BarItem>,
    price: f64,
    tick_volume: u64,
    time_msc: i64,
    tf: Timeframe,
) {
    let tf_sec = tf.seconds();
    let tick_sec = time_msc / 1000;
    let bucket_time = (tick_sec / tf_sec) * tf_sec;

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
        } else {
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
}
