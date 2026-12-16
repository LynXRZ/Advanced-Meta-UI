use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BridgeMode {
    /// Try Rust Native named pipe first (verified via health check); fall back to Python MT5 RPC on error.
    #[default]
    Auto,
    /// Require Rust Native named pipe only.
    RustOnly,
    /// Force Python MetaTrader5 bridge only.
    PythonOnly,
}

impl BridgeMode {
    pub const ALL: [BridgeMode; 3] = [
        BridgeMode::Auto,
        BridgeMode::RustOnly,
        BridgeMode::PythonOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BridgeMode::Auto => "Auto (Rust -> Python Fallback)",
            BridgeMode::RustOnly => "Rust (Native)",
            BridgeMode::PythonOnly => "Python",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            BridgeMode::Auto => "Auto",
            BridgeMode::RustOnly => "Rust",
            BridgeMode::PythonOnly => "Python",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ActiveBridge {
    #[default]
    None,
    Rust,
    Python,
    PythonFallback,
}

impl ActiveBridge {
    pub fn label(self) -> &'static str {
        match self {
            ActiveBridge::None => "Offline",
            ActiveBridge::Rust => "Rust (Native)",
            ActiveBridge::Python => "Python",
            ActiveBridge::PythonFallback => "Python (Fallback)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Timeframe {
    M1,
    M5,
    M15,
    M30,
    M45,
    H1,
    H4,
    D1,
    W1,
}

impl Timeframe {
    pub const ALL: [Timeframe; 9] = [
        Timeframe::M1,
        Timeframe::M5,
        Timeframe::M15,
        Timeframe::M30,
        Timeframe::M45,
        Timeframe::H1,
        Timeframe::H4,
        Timeframe::D1,
        Timeframe::W1,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Timeframe::M1 => "M1",
            Timeframe::M5 => "M5",
            Timeframe::M15 => "M15",
            Timeframe::M30 => "M30",
            Timeframe::M45 => "M45",
            Timeframe::H1 => "H1",
            Timeframe::H4 => "H4",
            Timeframe::D1 => "D1",
            Timeframe::W1 => "W1",
        }
    }

    pub fn seconds(self) -> i64 {
        match self {
            Timeframe::M1 => 60,
            Timeframe::M5 => 300,
            Timeframe::M15 => 900,
            Timeframe::M30 => 1800,
            Timeframe::M45 => 2700,
            Timeframe::H1 => 3600,
            Timeframe::H4 => 14400,
            Timeframe::D1 => 86400,
            Timeframe::W1 => 604800,
        }
    }

    /// The next timeframe down from this one (the previous entry in `ALL`), or `None`
    /// at the floor (M1). Used by the chart magnifier to pick which lower-timeframe
    /// candles to show for the time under the cursor.
    pub fn one_step_lower(self) -> Option<Timeframe> {
        let idx = Timeframe::ALL.iter().position(|&t| t == self)?;
        if idx == 0 {
            None
        } else {
            Some(Timeframe::ALL[idx - 1])
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BarItem {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickItem {
    pub symbol: String,
    pub bid: f64,
    pub ask: f64,
    pub last: f64,
    pub volume: u64,
    pub time_msc: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionItem {
    pub ticket: u64,
    pub symbol: String,
    pub side: String,
    pub volume: f64,
    pub open_price: f64,
    pub current_price: f64,
    pub sl: f64,
    pub tp: f64,
    pub profit: f64,
    pub swap: f64,
    pub open_time: i64,
    pub comment: String,
    #[serde(default)]
    pub tick_value: f64,
    #[serde(default)]
    pub tick_size: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItem {
    pub ticket: u64,
    pub symbol: String,
    pub order_type: String,
    pub volume: f64,
    pub price: f64,
    pub sl: f64,
    pub tp: f64,
    pub time_setup: i64,
    pub comment: String,
    #[serde(default)]
    pub tick_value: f64,
    #[serde(default)]
    pub tick_size: f64,
}

/// Estimates projected profit/loss in account currency if a trade closes at `target_price`.
/// Uses MT5's `trade_tick_value` / `trade_tick_size` when available, falling back to linear
/// scaling from live `(live_price, live_profit)` on open positions.
#[allow(clippy::too_many_arguments)]
pub fn estimate_price_pnl(
    open_price: f64,
    target_price: f64,
    is_buy: bool,
    volume: f64,
    tick_value: f64,
    tick_size: f64,
    live_price: Option<f64>,
    live_profit: Option<f64>,
) -> Option<f64> {
    if open_price <= 0.0 || target_price <= 0.0 || volume <= 0.0 {
        return None;
    }
    let signed_diff = if is_buy {
        target_price - open_price
    } else {
        open_price - target_price
    };
    if tick_value > 0.0 && tick_size > 0.0 {
        let pnl = (signed_diff / tick_size) * tick_value * volume;
        return Some((pnl * 100.0).round() / 100.0);
    }
    if let (Some(lp), Some(l_prof)) = (live_price, live_profit) {
        let live_move = if is_buy { lp - open_price } else { open_price - lp };
        if live_move.abs() > 1e-6 && l_prof.abs() > 0.01 {
            let pnl = l_prof * (signed_diff / live_move);
            if pnl.is_finite() {
                return Some((pnl * 100.0).round() / 100.0);
            }
        }
    }
    None
}

/// Computes per-entry position sizes for a (possibly laddered/"split") trade setup so
/// that, if *every* entry fills and price reaches `sl_price`, total loss equals exactly
/// `risk_amount` -- entries closer to the stop get proportionally larger size since they
/// have less room (each of `entry_prices.len()` entries carries an equal risk share,
/// `risk_amount / n`). A single-entry setup is just this with a one-element slice.
/// Returns `None` on invalid input (no entries, non-positive risk/tick_value/tick_size,
/// or an entry sitting exactly on the stop price).
pub fn compute_split_entry_sizes(
    entry_prices: &[f64],
    sl_price: f64,
    risk_amount: f64,
    tick_value: f64,
    tick_size: f64,
) -> Option<Vec<f64>> {
    if entry_prices.is_empty()
        || !risk_amount.is_finite()
        || risk_amount <= 0.0
        || !tick_value.is_finite()
        || tick_value <= 0.0
        || !tick_size.is_finite()
        || tick_size <= 0.0
    {
        return None;
    }
    let risk_per_entry = risk_amount / entry_prices.len() as f64;
    let mut sizes = Vec::with_capacity(entry_prices.len());
    for &price in entry_prices {
        let distance_ticks = (price - sl_price).abs() / tick_size;
        if !distance_ticks.is_finite() || distance_ticks <= 0.0 {
            return None;
        }
        sizes.push(risk_per_entry / (distance_ticks * tick_value));
    }
    Some(sizes)
}

pub fn format_pnl_badge(pnl: Option<f64>, hide_sensitive: bool) -> String {
    if hide_sensitive {
        return " (••••)".to_string();
    }
    match pnl {
        Some(v) => format!(" ({:+.2})", v),
        None => String::new(),
    }
}

/// How long a symbol's last tick can go stale before its market is treated as
/// closed (weekend/holiday) rather than just quiet. Forex pairs tick at
/// least this often while actually trading, even thin crosses, so a gap past
/// this is a reliable "no new candle is really forming" signal.
pub const MARKET_CLOSED_STALE_SECS: i64 = 120;

/// Whether a symbol's market should be treated as closed right now, based on
/// how long ago its last tick arrived relative to the live clock. Used to
/// suppress the per-candle countdown (which would otherwise keep ticking
/// down and resetting over a weekend/holiday even though no new candle is
/// actually about to form) in favor of just showing the latest known price.
pub fn is_market_closed(last_tick_time_msc: i64, server_now_sec: i64) -> bool {
    if last_tick_time_msc <= 0 {
        return true;
    }
    let last_tick_sec = last_tick_time_msc / 1000;
    server_now_sec - last_tick_sec > MARKET_CLOSED_STALE_SECS
}

/// Computes seconds remaining until the current candle closes for `tf`.
pub fn candle_countdown_seconds(
    tf: Timeframe,
    last_bar_time: Option<i64>,
    server_now_sec: i64,
) -> i64 {
    let tf_sec = tf.seconds().max(1);
    match last_bar_time {
        Some(open_ts) => {
            let elapsed = (server_now_sec - open_ts).rem_euclid(tf_sec);
            tf_sec - elapsed
        }
        None => tf_sec - server_now_sec.rem_euclid(tf_sec),
    }
}

/// Formats candle countdown cleanly for the chart timeframe (`MM:SS`, `HH:MM:SS`, or `Nd HH:MM:SS`).
pub fn format_candle_countdown(tf: Timeframe, remaining_sec: i64) -> String {
    let secs = remaining_sec.max(0);
    let days = secs / 86400;
    let rem_day = secs % 86400;
    let hours = rem_day / 3600;
    let mins = (rem_day % 3600) / 60;
    let s = rem_day % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{mins:02}:{s:02}")
    } else if tf.seconds() >= 3600 || hours > 0 {
        format!("{hours:02}:{mins:02}:{s:02}")
    } else {
        format!("{mins:02}:{s:02}")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExposureItem {
    pub asset: String,
    pub volume: f64,
    pub rate: f64,
    pub account_value: f64,
    pub pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryDealItem {
    pub ticket: u64,
    pub order: u64,
    #[serde(default)]
    pub position_id: u64,
    pub time: i64,
    pub symbol: String,
    pub deal_type: String,
    pub entry: String,
    pub volume: f64,
    pub price: f64,
    pub commission: f64,
    pub swap: f64,
    pub profit: f64,
    pub fee: f64,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryOrderItem {
    pub ticket: u64,
    pub time_setup: i64,
    pub time_done: i64,
    pub symbol: String,
    pub order_type: String,
    pub state: String,
    pub volume: f64,
    pub price: f64,
    pub sl: f64,
    pub tp: f64,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsItem {
    pub title: String,
    pub link: String,
    pub pub_date: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarItem {
    pub title: String,
    pub country: String,
    pub date: String,
    pub impact: String,
    pub forecast: String,
    pub previous: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodebaseItem {
    pub name: String,
    pub category: String,
    pub kind: String,
    pub rel_path: String,
    pub size_bytes: u64,
    pub modified: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalLogLine {
    pub time: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloPayload {
    pub account: i64,
    pub broker: String,
    pub server: String,
    pub currency: String,
    pub leverage: i64,
    pub trade_mode: String,
    #[serde(default)]
    pub terminal_path: String,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountPayload {
    pub balance: f64,
    pub equity: f64,
    pub margin: f64,
    pub free_margin: f64,
    pub profit: f64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DriverEvent {
    IpcStatus {
        connected: bool,
        #[serde(default)]
        terminal_path: String,
        #[serde(default)]
        active_bridge: ActiveBridge,
    },
    Hello(HelloPayload),
    Account(AccountPayload),
    Tick(TickItem),
    Bars {
        request_id: String,
        symbol: String,
        timeframe: String,
        #[serde(default)]
        digits: i32,
        #[serde(default)]
        start_pos: u32,
        #[serde(default)]
        has_more: bool,
        bars: Vec<BarItem>,
    },
    Positions {
        items: Vec<PositionItem>,
    },
    Orders {
        items: Vec<OrderItem>,
    },
    Exposure {
        items: Vec<ExposureItem>,
    },
    History {
        request_id: String,
        deals: Vec<HistoryDealItem>,
        orders: Vec<HistoryOrderItem>,
    },
    News {
        request_id: String,
        items: Vec<NewsItem>,
        #[serde(default)]
        error: String,
    },
    Calendar {
        request_id: String,
        items: Vec<CalendarItem>,
        #[serde(default)]
        error: String,
    },
    Codebase {
        request_id: String,
        items: Vec<CodebaseItem>,
    },
    TerminalLogs {
        request_id: String,
        experts: Vec<TerminalLogLine>,
        journal: Vec<TerminalLogLine>,
    },
    TradeResult {
        request_id: String,
        ok: bool,
        retcode: u32,
        deal: u64,
        order: u64,
        price: f64,
        volume: f64,
        comment: String,
    },
    Error {
        #[serde(default)]
        request_id: String,
        message: String,
    },
    Pong {
        ts: u64,
    },
    /// On-demand symbol spec for risk-based lot sizing (e.g. the trade Setup tool),
    /// since `tick_value`/`tick_size` are otherwise only cached for symbols with an
    /// open position/order. Requested via `DriverCommand::GetSymbolInfo`.
    SymbolSpec {
        request_id: String,
        symbol: String,
        digits: i32,
        tick_value: f64,
        tick_size: f64,
        volume_min: f64,
        volume_max: f64,
        volume_step: f64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DriverCommand {
    SelectTerminal {
        path: String,
    },
    SetBridgeMode {
        mode: BridgeMode,
    },
    Subscribe {
        symbols: Vec<String>,
    },
    GetBars {
        request_id: String,
        symbol: String,
        timeframe: String,
        count: u32,
        start_pos: u32,
    },
    GetHistory {
        request_id: String,
        days: u32,
    },
    GetNews {
        request_id: String,
    },
    GetCalendar {
        request_id: String,
    },
    GetCodebase {
        request_id: String,
    },
    GetTerminalLogs {
        request_id: String,
        limit: usize,
    },
    PlaceOrder {
        request_id: String,
        symbol: String,
        side: String,
        order_kind: String,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        comment: String,
    },
    ModifyPosition {
        request_id: String,
        ticket: u64,
        sl: f64,
        tp: f64,
    },
    ModifyOrder {
        request_id: String,
        ticket: u64,
        price: f64,
        sl: f64,
        tp: f64,
    },
    ClosePosition {
        request_id: String,
        ticket: u64,
        volume: f64,
    },
    CancelOrder {
        request_id: String,
        ticket: u64,
    },
    SyncState,
    Ping,
    /// Fetches tick_value/tick_size/volume_min/max/step/digits for a symbol that may
    /// not have an open position/order yet (see `DriverEvent::SymbolSpec`).
    GetSymbolInfo {
        request_id: String,
        symbol: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hello_and_m45_bars() {
        let hello = r#"{"type":"hello","account":26813102,"broker":"Five Percent","server":"Real","currency":"USD","leverage":100,"trade_mode":"DEMO","symbols":["EURUSD","XAUUSD"]}"#;
        let ev: DriverEvent = serde_json::from_str(hello).unwrap();
        assert!(matches!(ev, DriverEvent::Hello(_)));

        let bars = r#"{"type":"bars","request_id":"b1","symbol":"EURUSD","timeframe":"M45","digits":5,"start_pos":0,"has_more":true,"bars":[{"time":1796326200,"open":1.08,"high":1.082,"low":1.079,"close":1.081,"volume":120}]}"#;
        let ev2: DriverEvent = serde_json::from_str(bars).unwrap();
        assert!(matches!(ev2, DriverEvent::Bars { .. }));
        assert_eq!(Timeframe::M45.seconds(), 2700);
    }

    #[test]
    fn is_market_closed_detects_stale_ticks() {
        // Fresh tick: market open.
        assert!(!is_market_closed(1_000_000, 1000));
        // Just inside the staleness threshold: still open.
        assert!(!is_market_closed(1_000_000, 1000 + MARKET_CLOSED_STALE_SECS));
        // Past the threshold: closed.
        assert!(is_market_closed(1_000_000, 1000 + MARKET_CLOSED_STALE_SECS + 1));
        // No tick ever received: treated as closed.
        assert!(is_market_closed(0, 1000));
    }

    #[test]
    fn candle_countdown_matches_timeframe_boundaries() {
        assert_eq!(candle_countdown_seconds(Timeframe::M1, Some(1000), 1045), 15);
        assert_eq!(format_candle_countdown(Timeframe::M1, 15), "00:15");

        assert_eq!(candle_countdown_seconds(Timeframe::M15, Some(1800), 1800), 900);
        assert_eq!(format_candle_countdown(Timeframe::M15, 900), "15:00");

        assert_eq!(candle_countdown_seconds(Timeframe::M45, Some(0), 2699), 1);
        assert_eq!(format_candle_countdown(Timeframe::M45, 2699), "44:59");

        assert_eq!(candle_countdown_seconds(Timeframe::H1, Some(3600), 3601), 3599);
        assert_eq!(format_candle_countdown(Timeframe::H1, 3599), "00:59:59");

        assert_eq!(candle_countdown_seconds(Timeframe::H4, Some(0), 3600), 10800);
        assert_eq!(format_candle_countdown(Timeframe::H4, 10800), "03:00:00");

        assert_eq!(format_candle_countdown(Timeframe::W1, 2 * 86400 + 3661), "2d 01:01:01");
    }

    #[test]
    fn one_step_lower_walks_the_all_chain_and_floors_at_m1() {
        assert_eq!(Timeframe::W1.one_step_lower(), Some(Timeframe::D1));
        assert_eq!(Timeframe::D1.one_step_lower(), Some(Timeframe::H4));
        assert_eq!(Timeframe::H4.one_step_lower(), Some(Timeframe::H1));
        // H1's lower step lands on the synthetic M45 timeframe, not M30.
        assert_eq!(Timeframe::H1.one_step_lower(), Some(Timeframe::M45));
        assert_eq!(Timeframe::M45.one_step_lower(), Some(Timeframe::M30));
        assert_eq!(Timeframe::M30.one_step_lower(), Some(Timeframe::M15));
        assert_eq!(Timeframe::M15.one_step_lower(), Some(Timeframe::M5));
        assert_eq!(Timeframe::M5.one_step_lower(), Some(Timeframe::M1));
        assert_eq!(Timeframe::M1.one_step_lower(), None);
    }

    #[test]
    fn get_symbol_info_and_symbol_spec_round_trip() {
        let cmd = DriverCommand::GetSymbolInfo {
            request_id: "sym-1".into(),
            symbol: "EURUSD".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: DriverCommand = serde_json::from_str(&json).unwrap();
        match back {
            DriverCommand::GetSymbolInfo { request_id, symbol } => {
                assert_eq!(request_id, "sym-1");
                assert_eq!(symbol, "EURUSD");
            }
            _ => panic!("wrong variant"),
        }

        let raw = r#"{"type":"symbol_spec","request_id":"sym-1","symbol":"EURUSD","digits":5,"tick_value":1.0,"tick_size":0.00001,"volume_min":0.01,"volume_max":50.0,"volume_step":0.01}"#;
        let ev: DriverEvent = serde_json::from_str(raw).unwrap();
        match ev {
            DriverEvent::SymbolSpec {
                symbol,
                tick_value,
                tick_size,
                volume_min,
                ..
            } => {
                assert_eq!(symbol, "EURUSD");
                assert!((tick_value - 1.0).abs() < 1e-9);
                assert!((tick_size - 0.00001).abs() < 1e-9);
                assert!((volume_min - 0.01).abs() < 1e-9);
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn compute_split_entry_sizes_distributes_risk_evenly_and_sizes_larger_near_sl() {
        // Single entry: risk/1 / (distance_ticks * tick_value).
        let sizes = compute_split_entry_sizes(&[1.1000], 1.0950, 500.0, 1.0, 0.0001).unwrap();
        assert_eq!(sizes.len(), 1);
        assert!((sizes[0] - 10.0).abs() < 1e-9); // 500 / (50 ticks * 1.0)

        // Three entries at different distances from SL (1.0950): 0.0050 / 0.0030 / 0.0010.
        let entries = [1.1000, 1.0980, 1.0960];
        let sizes = compute_split_entry_sizes(&entries, 1.0950, 300.0, 1.0, 0.0001).unwrap();
        assert_eq!(sizes.len(), 3);
        assert!((sizes[0] - 2.0).abs() < 1e-6); // 100 / 50 ticks
        assert!((sizes[1] - (100.0 / 30.0)).abs() < 1e-6); // 100 / 30 ticks
        assert!((sizes[2] - 10.0).abs() < 1e-6); // 100 / 10 ticks
        assert!(sizes[2] > sizes[1] && sizes[1] > sizes[0], "closer to SL -> larger size");

        // If every entry fills and SL is hit, total loss must equal the risk target.
        let total_risk: f64 = sizes
            .iter()
            .zip(entries.iter())
            .map(|(sz, &price)| sz * ((price - 1.0950).abs() / 0.0001) * 1.0)
            .sum();
        assert!((total_risk - 300.0).abs() < 1e-6);
    }

    #[test]
    fn compute_split_entry_sizes_rejects_invalid_input() {
        assert_eq!(compute_split_entry_sizes(&[], 1.0950, 100.0, 1.0, 0.0001), None);
        assert_eq!(
            compute_split_entry_sizes(&[1.1000], 1.1000, 100.0, 1.0, 0.0001),
            None,
            "entry exactly on SL has zero distance"
        );
        assert_eq!(compute_split_entry_sizes(&[1.1000], 1.0950, 0.0, 1.0, 0.0001), None);
        assert_eq!(compute_split_entry_sizes(&[1.1000], 1.0950, 100.0, 0.0, 0.0001), None);
        assert_eq!(compute_split_entry_sizes(&[1.1000], 1.0950, 100.0, 1.0, 0.0), None);
    }
}
