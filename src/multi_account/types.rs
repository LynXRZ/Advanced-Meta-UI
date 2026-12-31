use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::mt5_pipe::{sha256, AnyMt5Client, PipeAccountInfo, PipeOrder, PipePosition};
use crate::protocol::{ActiveBridge, BridgeMode};
use crate::worker::Mt5TerminalInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BroadcastLotMode {
    SameLot,
    ProportionalEquity,
}

impl BroadcastLotMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::SameLot => "Same Lot on All",
            Self::ProportionalEquity => "Proportional Equity",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AccountSlotState {
    #[allow(dead_code)]
    pub terminal_id: String,
    pub exe_path: String,
    pub label: String,
    pub connected: bool,
    /// Terminal is connected to the broker; position/order lists are trustworthy only then.
    pub terminal_connected: bool,
    pub active_bridge: ActiveBridge,
    pub status: String,
    pub account: Option<PipeAccountInfo>,
    pub terminal_trade_allowed: bool,
    pub symbols: Vec<String>,
    pub positions: Vec<PipePosition>,
    pub orders: Vec<PipeOrder>,
}

#[derive(Debug, Clone)]
pub enum MultiCommand {
    RefreshNow,
    #[allow(dead_code)]
    SetBridgeMode(BridgeMode),
    SetManualLinks(Vec<ManualTicketLink>),
    SetSyncConfig {
        primary_exe: String,
        enabled_exes: Vec<String>,
        sync_linked: bool,
        auto_copy_active: bool,
    },
    BroadcastOrder {
        batch_id: u64,
        targets: Vec<String>,
        symbol: String,
        side: String,
        order_kind: String,
        base_volume: f64,
        reference_equity: f64,
        lot_mode: BroadcastLotMode,
        price: f64,
        sl: f64,
        tp: f64,
    },
    ModifyPositionAll {
        primary_exe: String,
        primary_ticket: u64,
        symbol: String,
        sl: f64,
        tp: f64,
        sync_linked: bool,
    },
    ModifyOrderAll {
        primary_exe: String,
        primary_ticket: u64,
        symbol: String,
        price: f64,
        sl: f64,
        tp: f64,
        sync_linked: bool,
    },
    ClosePositionAll {
        primary_exe: String,
        primary_ticket: u64,
        sync_linked: bool,
    },
    PartialClosePositionAll {
        primary_exe: String,
        primary_ticket: u64,
        close_fraction: f64,
        sync_linked: bool,
    },
    CancelOrderAll {
        primary_exe: String,
        primary_ticket: u64,
        sync_linked: bool,
    },
    CloseSlotPosition {
        exe_path: String,
        ticket: u64,
    },
    CancelSlotOrder {
        exe_path: String,
        ticket: u64,
    },
    ModifySlotPosition {
        exe_path: String,
        ticket: u64,
        sl: f64,
        tp: f64,
    },
    SetPairMatches(Vec<SavedPairMatch>),
    ScanPairMatches {
        exe_a: String,
        exe_b: String,
    },
    RefreshPairMatchPrices {
        exe_a: String,
        exe_b: String,
        pairs: Vec<(String, String)>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPairMatch {
    pub exe_a: String,
    pub exe_b: String,
    pub sym_a: String,
    pub sym_b: String,
    #[serde(default)]
    pub similarity: f32,
    #[serde(default)]
    pub account_a: i64,
    #[serde(default)]
    pub account_b: i64,
    #[serde(default)]
    pub verification_hash: String,
}

#[derive(Debug, Clone)]
pub struct PairMatchCandidate {
    pub sym_a: String,
    pub bid_a: f64,
    pub ask_a: f64,
    pub sym_b: String,
    pub bid_b: f64,
    pub ask_b: f64,
    pub price_diff_pct: f64,
    pub bar_similarity: Option<f32>,
    pub confirmed: bool,
}

#[derive(Debug, Clone)]
pub struct AccountExecLog {
    pub label: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub enum MultiEvent {
    Snapshot(Vec<AccountSlotState>),
    BatchLog {
        title: String,
        results: Vec<AccountExecLog>,
    },
    /// Automatically confirmed & hashed ticket pairs (Market, Limit, Stop, or AMUI-tagged).
    ConfirmedLinks(Vec<ManualTicketLink>),
    PairMatchScanPartial {
        exe_a: String,
        exe_b: String,
        candidates: Vec<PairMatchCandidate>,
        progress: Option<String>,
    },
    PairMatchScanResult {
        exe_a: String,
        exe_b: String,
        candidates: Vec<PairMatchCandidate>,
        error: Option<String>,
    },
    PairMatchPricesUpdated {
        exe_a: String,
        exe_b: String,
        quotes: Vec<(String, String, f64, f64, f64, f64)>,
    },
}

pub(super) struct ManagedPipe {
    pub(super) info: Mt5TerminalInfo,
    pub(super) client: Option<AnyMt5Client>,
    pub(super) connecting: bool,
    pub(super) next_connect_at: Instant,
    pub(super) state: AccountSlotState,
}

#[derive(Debug, Clone)]
pub(super) struct LinkedEntry {
    pub(super) exe_path: String,
    pub(super) ticket: i64,
    pub(super) symbol: String,
}

/// Manual Trade Match link: a primary ticket explicitly matched to a ticket on another account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualTicketLink {
    pub primary_exe: String,
    pub primary_ticket: i64,
    pub target_exe: String,
    pub target_ticket: i64,
    pub target_symbol: String,
    #[serde(default)]
    pub match_hash: String,
}

/// Deterministic 12-hex-char SHA-256 hash of a matched `(primary_exe, primary_ticket, target_exe, target_ticket)` pair.
pub fn ticket_match_hash(
    primary_exe: &str,
    primary_ticket: i64,
    target_exe: &str,
    target_ticket: i64,
) -> String {
    let mut data = Vec::with_capacity(primary_exe.len() + target_exe.len() + 20);
    data.extend_from_slice(primary_exe.to_ascii_lowercase().as_bytes());
    data.push(b':');
    data.extend_from_slice(&primary_ticket.to_le_bytes());
    data.extend_from_slice(b"->");
    data.extend_from_slice(target_exe.to_ascii_lowercase().as_bytes());
    data.push(b':');
    data.extend_from_slice(&target_ticket.to_le_bytes());
    let digest = sha256(&data);
    let mut hex = String::with_capacity(12);
    for b in &digest[..6] {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

impl ManualTicketLink {
    pub fn new(
        primary_exe: String,
        primary_ticket: i64,
        target_exe: String,
        target_ticket: i64,
        target_symbol: String,
    ) -> Self {
        let match_hash = ticket_match_hash(&primary_exe, primary_ticket, &target_exe, target_ticket);
        Self {
            primary_exe,
            primary_ticket,
            target_exe,
            target_ticket,
            target_symbol,
            match_hash,
        }
    }

    pub fn ensure_hash(&mut self) {
        if self.match_hash.is_empty() {
            self.match_hash = ticket_match_hash(
                &self.primary_exe,
                self.primary_ticket,
                &self.target_exe,
                self.target_ticket,
            );
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct SyncConfigState {
    pub(super) primary_exe: String,
    pub(super) enabled_exes: Vec<String>,
    pub(super) sync_linked: bool,
    pub(super) auto_copy_active: bool,
}

#[derive(Debug, Clone)]
pub(super) struct SltpRetryState {
    pub(super) last_target_sl: f64,
    pub(super) last_target_tp: f64,
    pub(super) last_live_sl: f64,
    pub(super) last_live_tp: f64,
    pub(super) fail_count: u8,
    pub(super) last_attempt: Instant,
}

#[derive(Debug, Clone)]
pub(super) struct OrdRetryState {
    pub(super) last_target_price: f64,
    pub(super) last_target_sl: f64,
    pub(super) last_target_tp: f64,
    pub(super) last_live_price: f64,
    pub(super) last_live_sl: f64,
    pub(super) last_live_tp: f64,
    pub(super) fail_count: u8,
    pub(super) last_attempt: Instant,
}

#[derive(Debug, Clone)]
pub(super) struct TrackedLinkedPosition {
    pub(super) master_login: i64,
    pub(super) primary_exe_lower: String,
    pub(super) primary_ticket: i64,
    pub(super) primary_pos_id: i64,
    pub(super) fail_count: u8,
    pub(super) last_attempt: Instant,
}

#[derive(Debug, Clone)]
pub(super) struct TrackedLinkedOrder {
    pub(super) master_login: i64,
    pub(super) primary_exe_lower: String,
    pub(super) primary_ticket: i64,
    pub(super) primary_comment: String,
    pub(super) fail_count: u8,
    pub(super) last_attempt: Instant,
}
