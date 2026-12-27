use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const STATE_ACTIVE: u8 = 1;
pub const STATE_IGNORED: u8 = 2;

pub const POS_TYPE_BUY: i32 = 0;

pub const ORD_TYPE_BUY_LIMIT: i32 = 2;
pub const ORD_TYPE_SELL_LIMIT: i32 = 3;
pub const ORD_TYPE_BUY_STOP: i32 = 4;
pub const ORD_TYPE_SELL_STOP: i32 = 5;

pub const MARGIN_MODE_HEDGING: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    English,
    Turkish,
}

impl Default for Language {
    fn default() -> Self {
        Self::English
    }
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Turkish => "Türkçe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeMode {
    Auto,
    #[serde(alias = "RustOnly", alias = "rust_only")]
    NativeBridge,
    PythonOnly,
}

impl Default for BridgeMode {
    fn default() -> Self {
        Self::NativeBridge
    }
}

impl BridgeMode {
    pub fn label_lang(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::Auto, Language::English) => "Auto (NativeBridge -> Python)",
            (Self::NativeBridge, Language::English) => "NativeBridge",
            (Self::PythonOnly, Language::English) => "Python",
            (Self::Auto, Language::Turkish) => "Otomatik (NativeBridge -> Python)",
            (Self::NativeBridge, Language::Turkish) => "NativeBridge",
            (Self::PythonOnly, Language::Turkish) => "Python",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveBridge {
    None,
    Rust,
    Python,
    PythonFallback,
}

impl Default for ActiveBridge {
    fn default() -> Self {
        Self::None
    }
}

impl ActiveBridge {
    pub fn label_lang(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::None, Language::English) => "-",
            (Self::Rust, Language::English) => "Rust (Native)",
            (Self::Python, Language::English) => "Python",
            (Self::PythonFallback, Language::English) => "Python (Fallback)",
            (Self::None, Language::Turkish) => "-",
            (Self::Rust, Language::Turkish) => "Rust (Yerel)",
            (Self::Python, Language::Turkish) => "Python",
            (Self::PythonFallback, Language::Turkish) => "Python (Yedek)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LotMode {
    ProportionalEquity,
    ProportionalBalance,
    Multiplier,
    Fixed,
}

impl Default for LotMode {
    fn default() -> Self {
        Self::ProportionalEquity
    }
}

impl LotMode {
    pub fn label_lang(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::ProportionalEquity, Language::English) => "Proportional to Equity",
            (Self::ProportionalBalance, Language::English) => "Proportional to Balance",
            (Self::Multiplier, Language::English) => "Fixed Multiplier",
            (Self::Fixed, Language::English) => "Fixed Lot Size",
            (Self::ProportionalEquity, Language::Turkish) => "Varlığa (Equity) Orantılı",
            (Self::ProportionalBalance, Language::Turkish) => "Bakiyeye Orantılı",
            (Self::Multiplier, Language::Turkish) => "Sabit Çarpan",
            (Self::Fixed, Language::Turkish) => "Sabit Lot Boyutu",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CopierConfig {
    /// Main Copy Trader switch: when false nothing starts and all options are locked.
    pub enabled: bool,
    pub master_terminal_path: String,
    pub copier_terminal_path: String,
    pub master_portable: bool,
    pub copier_portable: bool,
    pub python_executable: String,
    pub worker_script_path: String,
    pub channel_name: String,
    pub poll_interval_ms: u64,
    pub magic_number: i64,

    // Lot sizing
    pub lot_mode: LotMode,
    pub risk_multiplier: f64,
    pub master_to_copier_fx: f64,
    pub fixed_lot: f64,
    pub min_lot_clamp: bool,
    pub max_lot_cap: f64,

    // Filters
    pub magic_filter: Option<i64>,
    pub symbol_filter: Vec<String>,
    pub comment_filter: String,

    // Symbol mapping
    pub master_prefix: String,
    pub master_suffix: String,
    pub copier_prefix: String,
    pub copier_suffix: String,
    pub symbol_map: HashMap<String, String>,
    pub auto_match_symbol: bool,

    // Safety & copy rules
    pub copy_existing_on_start: bool,
    pub copy_sl_tp: bool,
    pub copy_pending_orders: bool,
    pub close_on_master_close: bool,
    pub max_slippage_points: i32,
    pub max_price_diff_pips: f64,
    pub min_equity_stop: f64,

    pub state_dir: String,
    pub verbose: bool,
    pub language: Language,
    pub bridge_mode: BridgeMode,
}

impl Default for CopierConfig {
    fn default() -> Self {
        Self {
            enabled: true, // true keeps existing users' behavior unchanged
            master_terminal_path: String::new(),
            copier_terminal_path: String::new(),
            master_portable: false,
            copier_portable: false,
            python_executable: "python".to_string(),
            worker_script_path: String::new(),
            channel_name: "CopyTrader_Ch1".to_string(),
            poll_interval_ms: 100,
            magic_number: 20261202,
            lot_mode: LotMode::ProportionalEquity,
            risk_multiplier: 1.0,
            master_to_copier_fx: 1.0,
            fixed_lot: 0.01,
            min_lot_clamp: true,
            max_lot_cap: 0.0,
            magic_filter: None,
            symbol_filter: Vec::new(),
            comment_filter: String::new(),
            master_prefix: String::new(),
            master_suffix: String::new(),
            copier_prefix: String::new(),
            copier_suffix: String::new(),
            symbol_map: HashMap::new(),
            auto_match_symbol: true,
            copy_existing_on_start: false,
            copy_sl_tp: true,
            copy_pending_orders: true,
            close_on_master_close: true,
            max_slippage_points: 30,
            max_price_diff_pips: 0.0,
            min_equity_stop: 0.0,
            state_dir: ".".to_string(),
            verbose: true,
            language: Language::English,
            bridge_mode: BridgeMode::NativeBridge,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountInfo {
    pub login: i64,
    pub balance: f64,
    pub equity: f64,
    pub margin_free: f64,
    pub leverage: i64,
    pub currency: String,
    pub company: String,
    pub margin_mode: i32,
    pub trade_allowed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TerminalInfo {
    pub connected: bool,
    pub trade_allowed: bool,
    pub path: String,
    pub data_path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Position {
    pub pos_id: i64,
    pub ticket: i64,
    pub symbol: String,
    #[serde(rename = "type")]
    pub pos_type: i32,
    pub volume: f64,
    pub open_price: f64,
    pub sl: f64,
    pub tp: f64,
    pub open_time: i64,
    pub magic: i64,
    pub comment: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Order {
    pub ticket: i64,
    pub symbol: String,
    #[serde(rename = "type")]
    pub ord_type: i32,
    pub volume: f64,
    pub open_price: f64,
    pub sl: f64,
    pub tp: f64,
    pub setup_time: i64,
    pub expiration: i64,
    pub magic: i64,
    pub comment: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub name: String,
    pub digits: i32,
    pub point: f64,
    pub volume_min: f64,
    pub volume_max: f64,
    pub volume_step: f64,
    pub filling_mode: i32,
    pub bid: f64,
    pub ask: f64,
    pub tick_time: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PosMapRecord {
    pub master_pos_id: i64,
    pub copier_pos_id: i64,
    pub copier_symbol: String,
    pub master_last_vol: f64,
    pub copier_last_vol: f64,
    pub last_sl_sent: f64,
    pub last_tp_sent: f64,
    pub state: u8,
    #[serde(skip)]
    pub last_attempt_ts: f64,
    #[serde(skip)]
    pub fail_count: u32,
    #[serde(skip)]
    pub sltp_last_attempt_ts: f64,
    #[serde(skip)]
    pub sltp_fail_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrdMapRecord {
    pub master_ticket: i64,
    pub copier_ticket: i64,
    pub copier_symbol: String,
    pub master_last_vol: f64,
    pub last_price_sent: f64,
    pub last_sl_sent: f64,
    pub last_tp_sent: f64,
    pub last_exp_sent: i64,
    pub state: u8,
    #[serde(skip)]
    pub last_attempt_ts: f64,
    #[serde(skip)]
    pub fail_count: u32,
}

#[derive(Debug, Clone)]
pub struct DiscoveredTerminal {
    pub exe_path: String,
    #[allow(dead_code)]
    pub folder: String,
}

#[derive(Debug, Clone, Default)]
pub struct PositionViewRow {
    pub master_pos_id: i64,
    pub master_symbol: String,
    pub side: String,
    pub master_vol: f64,
    pub copier_pos_id: i64,
    pub copier_symbol: String,
    pub copier_vol: f64,
    pub sl: f64,
    pub tp: f64,
    pub status: String,
}

#[derive(Debug, Clone, Default)]
pub struct CopierSnapshotView {
    pub running: bool,
    #[allow(dead_code)]
    pub paused_new_entries: bool,
    pub status_text: String,
    pub bridge_type: ActiveBridge,
    pub master_account: AccountInfo,
    pub copier_account: AccountInfo,
    #[allow(dead_code)]
    pub copier_terminal_trade_allowed: bool,
    pub current_ratio: f64,
    pub master_positions_count: usize,
    pub master_orders_count: usize,
    pub active_copied_count: usize,
    pub rows: Vec<PositionViewRow>,
}

#[cfg(test)]
mod bridge_mode_tests {
    use super::*;

    #[test]
    fn default_is_native_bridge_and_legacy_loads() {
        assert_eq!(BridgeMode::default(), BridgeMode::NativeBridge);
        assert_eq!(CopierConfig::default().bridge_mode, BridgeMode::NativeBridge);
        for legacy in ["\"RustOnly\"", "\"rust_only\""] {
            assert_eq!(serde_json::from_str::<BridgeMode>(legacy).unwrap(), BridgeMode::NativeBridge);
        }
    }
}
