use std::thread;
use std::time::{Duration, Instant};

use crate::protocol::{
    ActiveBridge, BarItem, BridgeMode, HistoryDealItem, HistoryOrderItem, TickItem,
};

pub const MAGIC_MULTI_TRADER: u64 = 20261206;

const CMD_HANDSHAKE_REQ: u32 = 4;
const CMD_HANDSHAKE_RESP: u32 = 4;
const CMD_WAIT_READY: u32 = 0x6d;
const CMD_COPY_RATES_POS: u32 = 0x6c;
const CMD_POSITIONS_ALL: u32 = 0x79;
const CMD_POSITIONS_SYMBOL: u32 = 0x7a;
const CMD_POSITIONS_TICKET: u32 = 0x7b;
const CMD_ORDERS_ALL: u32 = 0x83;
const CMD_HISTORY_ORDERS_RANGE: u32 = 0x8d;
const CMD_HISTORY_ORDER_TICKET: u32 = 0x8f;
const CMD_HISTORY_DEALS_RANGE: u32 = 0x97;
const CMD_HISTORY_DEAL_TICKET: u32 = 0x99;
const CMD_ORDER_SEND: u32 = 0xa1;
const CMD_SYMBOL_INFO: u32 = 0xaa;
const CMD_SYMBOL_SELECT: u32 = 0xab;
const CMD_SYMBOL_TICK: u32 = 0xac;
const CMD_SYMBOLS_ALL: u32 = 0xae;
const CMD_TERMINAL_INFO: u32 = 0xb4;
const CMD_ACCOUNT_INFO: u32 = 0xbe;

const STATUS_NOT_FOUND: i32 = -4;
const STATUS_AUTH_UNSUPPORTED: i32 = -7;
const STATUS_AUTO_TRADING_DISABLED: i32 = -8;

const TRADE_ACTION_DEAL: u32 = 1;
const TRADE_ACTION_PENDING: u32 = 5;
const TRADE_ACTION_SLTP: u32 = 6;
const TRADE_ACTION_MODIFY: u32 = 7;
const TRADE_ACTION_REMOVE: u32 = 8;

pub const POS_TYPE_BUY: i32 = 0;
pub const POS_TYPE_SELL: i32 = 1;

pub const ORDER_TYPE_BUY: u32 = 0;
pub const ORDER_TYPE_SELL: u32 = 1;
pub const ORDER_TYPE_BUY_LIMIT: u32 = 2;
pub const ORDER_TYPE_SELL_LIMIT: u32 = 3;
pub const ORDER_TYPE_BUY_STOP: u32 = 4;
pub const ORDER_TYPE_SELL_STOP: u32 = 5;

const ORDER_FILLING_FOK: u32 = 0;
const ORDER_FILLING_IOC: u32 = 1;
const ORDER_FILLING_RETURN: u32 = 2;

const ORDER_TIME_GTC: u32 = 0;

const TRADE_RETCODE_PLACED: i32 = 10008;
const TRADE_RETCODE_DONE: i32 = 10009;
const TRADE_RETCODE_DONE_PARTIAL: i32 = 10010;
const TRADE_RETCODE_INVALID_STOPS: i32 = 10016;
const TRADE_RETCODE_INVALID_FILL: i32 = 10030;

const ACCOUNT_INFO_SIZE: usize = 0x353; // 851
const TERMINAL_INFO_SIZE: usize = 0xc5a; // 3162
const POSITION_SIZE: usize = 0x140; // 320
const ORDER_SIZE: usize = 0x154; // 340
const DEAL_SIZE: usize = 300;
const SYMBOL_INFO_SIZE: usize = 0xbb1; // 2993
const TICK_SIZE: usize = 0x3c; // 60
const RATE_SIZE: usize = 0x3c; // 60 (MqlRates)
const TRADE_REQUEST_SIZE: usize = 0xe8; // 232
const TRADE_RESULT_SIZE: usize = 0x104; // 260

#[derive(Debug, Clone, Default)]
pub struct PipeAccountInfo {
    pub login: i64,
    pub balance: f64,
    pub equity: f64,
    pub margin: f64,
    pub margin_free: f64,
    pub profit: f64,
    pub leverage: i64,
    pub currency: String,
    pub company: String,
    pub trade_allowed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PipeTerminalInfo {
    pub connected: bool,
    pub trade_allowed: bool,
    pub path: String,
    pub data_path: String,
}

#[derive(Debug, Clone, Default)]
pub struct PipePosition {
    pub pos_id: i64,
    pub ticket: i64,
    pub symbol: String,
    pub pos_type: i32,
    pub volume: f64,
    pub open_price: f64,
    pub current_price: f64,
    pub sl: f64,
    pub tp: f64,
    pub swap: f64,
    pub profit: f64,
    pub open_time: i64,
    pub magic: i64,
    pub comment: String,
}

#[derive(Debug, Clone, Default)]
pub struct PipeOrder {
    pub ticket: i64,
    pub symbol: String,
    pub ord_type: i32,
    pub volume: f64,
    pub open_price: f64,
    pub sl: f64,
    pub tp: f64,
    pub setup_time: i64,
    #[allow(dead_code)]
    pub expiration: i64,
    #[allow(dead_code)]
    pub magic: i64,
    pub comment: String,
}

#[derive(Debug, Clone, Default)]
pub struct PipeSymbolInfo {
    #[allow(dead_code)]
    pub name: String,
    pub digits: i32,
    pub point: f64,
    pub tick_value: f64,
    pub tick_size: f64,
    pub volume_min: f64,
    pub volume_max: f64,
    pub volume_step: f64,
    pub filling_mode: i32,
    pub bid: f64,
    pub ask: f64,
    #[allow(dead_code)]
    pub tick_time: i64,
}

#[allow(dead_code)]
pub struct OrderCheckResult {
    pub retcode: i32,
    pub balance: f64,
    pub equity: f64,
    pub profit: f64,
    pub margin: f64,
    pub margin_free: f64,
    pub margin_level: f64,
    pub comment: String,
}

#[derive(Debug, Clone, Default)]
pub struct PipeTradeResult {
    pub ok: bool,
    pub retcode: i32,
    pub ret_comment: String,
    pub error: String,
    pub deal: i64,
    pub pos_id: i64,
    pub order: i64,
    pub price: f64,
    pub volume: f64,
    pub sl: f64,
    pub tp: f64,
}

/// Pure-Rust FIPS 180-4 SHA-256 digest used to derive the MT5 Named Pipe name.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn pipe_name_from_final_path_utf16(utf16_no_nul: &[u16]) -> String {
    let mut lower_bytes = Vec::with_capacity(utf16_no_nul.len() * 2);
    for &unit in utf16_no_nul {
        lower_bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let digest = sha256(&lower_bytes);
    let mut s = String::from("\\\\.\\pipe\\MT5.Terminal.");
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{:02X}", b);
    }
    s
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn resolve_mt5_pipe_name(terminal_exe_path: &str) -> Result<String, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFinalPathNameByHandleW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::CharLowerBuffW;

    let trimmed = terminal_exe_path.trim();
    if trimmed.is_empty() {
        return Err("Empty terminal64.exe path".to_string());
    }

    let wide_input = to_wide_null(trimmed);
    let mut final_units: Vec<u16> = Vec::new();

    unsafe {
        let h = CreateFileW(
            wide_input.as_ptr(),
            0x8000_0000, // GENERIC_READ
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if h != INVALID_HANDLE_VALUE && !h.is_null() {
            let mut buf = vec![0u16; 520];
            let len = GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as u32, 0);
            CloseHandle(h);
            if len > 0 && (len as usize) < buf.len() {
                final_units.extend_from_slice(&buf[..len as usize]);
            }
        }
        if final_units.is_empty() {
            let no_nul_len = wide_input.len().saturating_sub(1);
            final_units.extend_from_slice(&wide_input[..no_nul_len]);
        }
        CharLowerBuffW(final_units.as_mut_ptr(), final_units.len() as u32);
    }

    Ok(pipe_name_from_final_path_utf16(&final_units))
}

#[cfg(not(windows))]
pub fn resolve_mt5_pipe_name(terminal_exe_path: &str) -> Result<String, String> {
    let lower = terminal_exe_path.trim().to_lowercase();
    let units: Vec<u16> = lower.encode_utf16().collect();
    Ok(pipe_name_from_final_path_utf16(&units))
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_i32_le(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_u64_le(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_i64_le(buf: &[u8], off: usize) -> i64 {
    i64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_f64_le(buf: &[u8], off: usize) -> f64 {
    f64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn decode_utf16_fixed(slice: &[u8]) -> String {
    let mut units = Vec::with_capacity(slice.len() / 2);
    for pair in slice.chunks_exact(2) {
        let u = u16::from_le_bytes([pair[0], pair[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

fn write_utf16_fixed(dst: &mut [u8], text: &str) {
    dst.fill(0);
    let max_units = (dst.len() / 2).saturating_sub(1);
    for (i, u) in text.encode_utf16().take(max_units).enumerate() {
        let b = u.to_le_bytes();
        dst[i * 2] = b[0];
        dst[i * 2 + 1] = b[1];
    }
}

fn encode_string_arg_body(cmd: u32, text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = Vec::with_capacity(8 + units.len() * 2);
    out.extend_from_slice(&cmd.to_le_bytes());
    out.extend_from_slice(&(units.len() as u32).to_le_bytes());
    for u in units {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

fn encode_u64_arg_body(cmd: u32, value: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(12);
    out.extend_from_slice(&cmd.to_le_bytes());
    out.extend_from_slice(&value.to_le_bytes());
    out
}

pub fn timeframe_to_mt5_code(tf_str: &str) -> u32 {
    match tf_str {
        "M1" => 1,
        "M2" => 2,
        "M3" => 3,
        "M10" => 10,
        "M4" => 4,
        "M6" => 6,
        "M12" => 12,
        "M20" => 20,
        "H3" => 16387,
        "H2" => 16386,
        "H6" => 16390,
        "H8" => 16392,
        "H12" => 16396,
        "MN1" => 49153,
        "M5" => 5,
        "M15" => 15,
        "M30" => 30,
        "H1" => 16385,
        "H4" => 16388,
        "D1" => 16408,
        "W1" => 32769,
        _ => 15,
    }
}

fn encode_copy_rates_pos_body(symbol: &str, tf_code: u32, start_pos: u32, count: u32) -> Vec<u8> {
    let units: Vec<u16> = symbol.encode_utf16().collect();
    let mut out = Vec::with_capacity(20 + units.len() * 2);
    out.extend_from_slice(&CMD_COPY_RATES_POS.to_le_bytes());
    out.extend_from_slice(&(units.len() as u32).to_le_bytes());
    for u in units {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out.extend_from_slice(&tf_code.to_le_bytes());
    out.extend_from_slice(&start_pos.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out
}

fn encode_time_range_body(cmd: u32, from_ts: i64, to_ts: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(&cmd.to_le_bytes());
    out.extend_from_slice(&from_ts.to_le_bytes());
    out.extend_from_slice(&to_ts.to_le_bytes());
    out
}

fn pipe_deal_type_name(t: u32) -> &'static str {
    match t {
        0 => "BUY",
        1 => "SELL",
        2 => "BALANCE",
        3 => "CREDIT",
        4 => "CHARGE",
        5 => "CORRECTION",
        6 => "BONUS",
        7 => "COMMISSION",
        12 => "INTEREST",
        _ => "OTHER",
    }
}

fn pipe_deal_entry_name(e: u32) -> &'static str {
    match e {
        0 => "IN",
        1 => "OUT",
        2 => "IN/OUT",
        3 => "OUT_BY",
        _ => "OTHER",
    }
}

fn pipe_order_state_name(s: u32) -> &'static str {
    match s {
        0 => "STARTED",
        1 => "PLACED",
        2 => "CANCELED",
        3 => "PARTIAL",
        4 => "FILLED",
        5 => "REJECTED",
        6 => "EXPIRED",
        _ => "OTHER",
    }
}

fn pipe_order_type_str(t: u32) -> &'static str {
    match t {
        0 => "BUY",
        1 => "SELL",
        2 => "BUY_LIMIT",
        3 => "SELL_LIMIT",
        4 => "BUY_STOP",
        5 => "SELL_STOP",
        6 => "BUY_STOP_LIMIT",
        7 => "SELL_STOP_LIMIT",
        _ => "ORDER",
    }
}

pub fn decode_rate(buf: &[u8]) -> Result<BarItem, String> {
    if buf.len() < RATE_SIZE {
        return Err(format!("MqlRate truncated: {} < {}", buf.len(), RATE_SIZE));
    }
    Ok(BarItem {
        time: read_i64_le(buf, 0x00),
        open: read_f64_le(buf, 0x08),
        high: read_f64_le(buf, 0x10),
        low: read_f64_le(buf, 0x18),
        close: read_f64_le(buf, 0x20),
        volume: read_u64_le(buf, 0x28),
    })
}

pub fn decode_history_deal(buf: &[u8]) -> Result<HistoryDealItem, String> {
    if buf.len() < DEAL_SIZE {
        return Err(format!("TradeDeal truncated: {} < {}", buf.len(), DEAL_SIZE));
    }
    Ok(HistoryDealItem {
        ticket: read_u64_le(buf, 0x00),
        order: read_u64_le(buf, 0x08),
        position_id: read_u64_le(buf, 0x30),
        time: read_i64_le(buf, 0x10),
        deal_type: pipe_deal_type_name(read_u32_le(buf, 0x20)).to_string(),
        entry: pipe_deal_entry_name(read_u32_le(buf, 0x24)).to_string(),
        volume: read_f64_le(buf, 0x3c),
        price: read_f64_le(buf, 0x44),
        commission: (read_f64_le(buf, 0x4c) * 100.0).round() / 100.0,
        swap: (read_f64_le(buf, 0x54) * 100.0).round() / 100.0,
        profit: (read_f64_le(buf, 0x5c) * 100.0).round() / 100.0,
        fee: (read_f64_le(buf, 0x64) * 100.0).round() / 100.0,
        symbol: decode_utf16_fixed(&buf[0x6c..0xac]),
        comment: decode_utf16_fixed(&buf[0xac..0xec]),
    })
}

pub fn decode_history_order(buf: &[u8]) -> Result<HistoryOrderItem, String> {
    if buf.len() < ORDER_SIZE {
        return Err(format!("HistoryOrder truncated: {} < {}", buf.len(), ORDER_SIZE));
    }
    let price_open = read_f64_le(buf, 0x6c);
    let price_cur = read_f64_le(buf, 0x84);
    Ok(HistoryOrderItem {
        ticket: read_u64_le(buf, 0x00),
        time_setup: read_i64_le(buf, 0x08),
        time_done: read_i64_le(buf, 0x18),
        order_type: pipe_order_type_str(read_u32_le(buf, 0x30)).to_string(),
        state: pipe_order_state_name(read_u32_le(buf, 0x3c)).to_string(),
        volume: read_f64_le(buf, 0x5c),
        price: if price_open > 0.0 { price_open } else { price_cur },
        sl: read_f64_le(buf, 0x74),
        tp: read_f64_le(buf, 0x7c),
        symbol: decode_utf16_fixed(&buf[0x94..0xd4]),
        comment: decode_utf16_fixed(&buf[0xd4..0x114]),
    })
}

pub fn decode_account_info(buf: &[u8]) -> Result<PipeAccountInfo, String> {
    if buf.len() < ACCOUNT_INFO_SIZE {
        return Err(format!("AccountInfo truncated: {} < {}", buf.len(), ACCOUNT_INFO_SIZE));
    }
    Ok(PipeAccountInfo {
        login: read_u64_le(buf, 0x00) as i64,
        leverage: read_u32_le(buf, 0x0c) as i64,
        trade_allowed: buf[0x18] != 0,
        balance: read_f64_le(buf, 0x23),
        profit: read_f64_le(buf, 0x33),
        equity: read_f64_le(buf, 0x3b),
        margin: read_f64_le(buf, 0x43),
        margin_free: read_f64_le(buf, 0x4b),
        currency: decode_utf16_fixed(&buf[0x213..0x253]),
        company: decode_utf16_fixed(&buf[0x253..0x353]),
    })
}

pub fn decode_terminal_info(buf: &[u8]) -> Result<PipeTerminalInfo, String> {
    if buf.len() < TERMINAL_INFO_SIZE {
        return Err(format!("TerminalInfo truncated: {} < {}", buf.len(), TERMINAL_INFO_SIZE));
    }
    Ok(PipeTerminalInfo {
        connected: buf[0x06] != 0,
        trade_allowed: buf[0x08] != 0,
        path: decode_utf16_fixed(&buf[0x641..0x849]),
        data_path: decode_utf16_fixed(&buf[0x849..0xa51]),
    })
}

pub fn decode_position(buf: &[u8]) -> Result<PipePosition, String> {
    if buf.len() < POSITION_SIZE {
        return Err(format!("Position truncated: {} < {}", buf.len(), POSITION_SIZE));
    }
    Ok(PipePosition {
        ticket: read_u64_le(buf, 0x00) as i64,
        open_time: read_i64_le(buf, 0x08),
        pos_type: read_u32_le(buf, 0x28) as i32,
        magic: read_u64_le(buf, 0x2c) as i64,
        pos_id: read_u64_le(buf, 0x34) as i64,
        volume: read_f64_le(buf, 0x40),
        open_price: read_f64_le(buf, 0x48),
        sl: read_f64_le(buf, 0x50),
        tp: read_f64_le(buf, 0x58),
        current_price: read_f64_le(buf, 0x60),
        // NOTE: there is an 8-byte reserved/internal field at 0x68 between
        // current_price and swap in MT5's internal position struct (confirmed live:
        // reading 0x68 for swap always returned 0.00). swap is actually at 0x70.
        swap: read_f64_le(buf, 0x70),
        profit: read_f64_le(buf, 0x78),
        symbol: decode_utf16_fixed(&buf[0x80..0xc0]),
        comment: decode_utf16_fixed(&buf[0xc0..0x100]),
    })
}

pub fn decode_order(buf: &[u8]) -> Result<(PipeOrder, i64), String> {
    if buf.len() < ORDER_SIZE {
        return Err(format!("Order truncated: {} < {}", buf.len(), ORDER_SIZE));
    }
    let position_id = read_u64_le(buf, 0x48) as i64;
    let ord = PipeOrder {
        ticket: read_u64_le(buf, 0x00) as i64,
        setup_time: read_i64_le(buf, 0x08),
        expiration: read_i64_le(buf, 0x28),
        ord_type: read_u32_le(buf, 0x30) as i32,
        magic: read_u64_le(buf, 0x40) as i64,
        volume: read_f64_le(buf, 0x64),
        open_price: read_f64_le(buf, 0x6c),
        sl: read_f64_le(buf, 0x74),
        tp: read_f64_le(buf, 0x7c),
        symbol: decode_utf16_fixed(&buf[0x94..0xd4]),
        comment: decode_utf16_fixed(&buf[0xd4..0x114]),
    };
    Ok((ord, position_id))
}

fn decode_deal_position_id(buf: &[u8]) -> Result<i64, String> {
    if buf.len() < DEAL_SIZE {
        return Err(format!("TradeDeal truncated: {} < {}", buf.len(), DEAL_SIZE));
    }
    Ok(read_u64_le(buf, 0x30) as i64)
}

fn decode_symbol_name_only(buf: &[u8]) -> Result<String, String> {
    if buf.len() < SYMBOL_INFO_SIZE {
        return Err(format!("SymbolInfo truncated: {} < {}", buf.len(), SYMBOL_INFO_SIZE));
    }
    Ok(decode_utf16_fixed(&buf[0xb71..0xbb1]))
}

pub fn decode_symbol_and_tick(sym_buf: &[u8], tick_buf: &[u8]) -> Result<PipeSymbolInfo, String> {
    if sym_buf.len() < SYMBOL_INFO_SIZE {
        return Err(format!("SymbolInfo truncated: {} < {}", sym_buf.len(), SYMBOL_INFO_SIZE));
    }
    if tick_buf.len() < TICK_SIZE {
        return Err(format!("Tick truncated: {} < {}", tick_buf.len(), TICK_SIZE));
    }
    Ok(PipeSymbolInfo {
        name: decode_utf16_fixed(&sym_buf[0xb71..0xbb1]),
        digits: read_u32_le(sym_buf, 0x3f) as i32,
        filling_mode: read_i32_le(sym_buf, 0x7d),
        point: read_f64_le(sym_buf, 0xf9),
        tick_value: read_f64_le(sym_buf, 0x101),
        tick_size: read_f64_le(sym_buf, 0x119),
        volume_min: read_f64_le(sym_buf, 0x141),
        volume_max: read_f64_le(sym_buf, 0x149),
        volume_step: read_f64_le(sym_buf, 0x151),
        tick_time: read_i64_le(tick_buf, 0x00),
        bid: read_f64_le(tick_buf, 0x08),
        ask: read_f64_le(tick_buf, 0x10),
    })
}

pub fn decode_tick_item(symbol: &str, tick_buf: &[u8]) -> Result<TickItem, String> {
    if tick_buf.len() < TICK_SIZE {
        return Err(format!("Tick truncated: {} < {}", tick_buf.len(), TICK_SIZE));
    }
    let sec = read_i64_le(tick_buf, 0x00);
    Ok(TickItem {
        symbol: symbol.to_string(),
        bid: read_f64_le(tick_buf, 0x08),
        ask: read_f64_le(tick_buf, 0x10),
        last: 0.0,
        volume: 0,
        time_msc: sec * 1000,
    })
}

#[derive(Debug, Clone, Default)]
pub struct WireTradeRequest {
    pub action: u32,
    pub magic: u64,
    pub order: u64,
    pub symbol: String,
    pub volume: f64,
    pub price: f64,
    pub stoplimit: f64,
    pub sl: f64,
    pub tp: f64,
    pub deviation: u64,
    pub order_type: u32,
    pub type_filling: u32,
    pub type_time: u32,
    pub expiration: i64,
    pub comment: String,
    pub position: u64,
    pub position_by: u64,
}

impl WireTradeRequest {
    pub fn encode(&self) -> [u8; TRADE_REQUEST_SIZE] {
        let mut buf = [0u8; TRADE_REQUEST_SIZE];
        buf[0x00..0x04].copy_from_slice(&self.action.to_le_bytes());
        buf[0x04..0x0c].copy_from_slice(&self.magic.to_le_bytes());
        buf[0x0c..0x14].copy_from_slice(&self.order.to_le_bytes());
        write_utf16_fixed(&mut buf[0x14..0x54], &self.symbol);
        buf[0x54..0x5c].copy_from_slice(&self.volume.to_le_bytes());
        buf[0x5c..0x64].copy_from_slice(&self.price.to_le_bytes());
        buf[0x64..0x6c].copy_from_slice(&self.stoplimit.to_le_bytes());
        buf[0x6c..0x74].copy_from_slice(&self.sl.to_le_bytes());
        buf[0x74..0x7c].copy_from_slice(&self.tp.to_le_bytes());
        buf[0x7c..0x84].copy_from_slice(&self.deviation.to_le_bytes());
        buf[0x84..0x88].copy_from_slice(&self.order_type.to_le_bytes());
        buf[0x88..0x8c].copy_from_slice(&self.type_filling.to_le_bytes());
        buf[0x8c..0x90].copy_from_slice(&self.type_time.to_le_bytes());
        buf[0x90..0x98].copy_from_slice(&self.expiration.to_le_bytes());
        write_utf16_fixed(&mut buf[0x98..0xd8], &self.comment);
        buf[0xd8..0xe0].copy_from_slice(&self.position.to_le_bytes());
        buf[0xe0..0xe8].copy_from_slice(&self.position_by.to_le_bytes());
        buf
    }
}

#[derive(Debug, Clone, Default)]
struct WireTradeResult {
    retcode: i32,
    deal: i64,
    order: i64,
    volume: f64,
    price: f64,
    comment: String,
}

fn decode_trade_result(buf: &[u8]) -> Result<WireTradeResult, String> {
    if buf.len() < TRADE_RESULT_SIZE {
        return Err(format!("OrderSendResult truncated: {} < {}", buf.len(), TRADE_RESULT_SIZE));
    }
    Ok(WireTradeResult {
        retcode: read_u32_le(buf, 0x00) as i32,
        deal: read_u64_le(buf, 0x04) as i64,
        order: read_u64_le(buf, 0x0c) as i64,
        volume: read_f64_le(buf, 0x14),
        price: read_f64_le(buf, 0x1c),
        comment: decode_utf16_fixed(&buf[0x34..0xfc]),
    })
}

fn filling_candidates(symbol_filling_mode: i32) -> Vec<u32> {
    let mut candidates = Vec::with_capacity(3);
    if (symbol_filling_mode & 1) != 0 {
        candidates.push(ORDER_FILLING_FOK);
    }
    if (symbol_filling_mode & 2) != 0 {
        candidates.push(ORDER_FILLING_IOC);
    }
    if !candidates.contains(&ORDER_FILLING_RETURN) {
        candidates.push(ORDER_FILLING_RETURN);
    }
    for m in [ORDER_FILLING_FOK, ORDER_FILLING_IOC, ORDER_FILLING_RETURN] {
        if !candidates.contains(&m) {
            candidates.push(m);
        }
    }
    candidates
}

pub fn round_to_digits(price: f64, digits: i32) -> f64 {
    if price <= 0.0 {
        return 0.0;
    }
    let factor = 10f64.powi(digits.max(0));
    (price * factor).round() / factor
}

fn step_decimals(step: f64) -> usize {
    let s = format!("{:.8}", step);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    match trimmed.find('.') {
        Some(idx) => trimmed.len() - idx - 1,
        None => 0,
    }
}

pub fn normalize_lot(raw_vol: f64, min_vol: f64, max_vol: f64, step_vol: f64) -> f64 {
    if min_vol <= 0.0 || step_vol <= 0.0 {
        return raw_vol.max(0.01);
    }
    let clamped = raw_vol.max(min_vol).min(max_vol);
    let stepped = ((clamped / step_vol).round() * step_vol).clamp(min_vol, max_vol);
    let factor = 10f64.powi(step_decimals(step_vol) as i32);
    (stepped * factor).round() / factor
}

/// Resolves a requested symbol against an account's symbol list, handling common broker suffixes.
pub fn resolve_symbol_for_account(requested: &str, available: &[String]) -> String {
    if available.is_empty() {
        return requested.to_string();
    }
    if let Some(exact) = available.iter().find(|s| s.as_str() == requested) {
        return exact.clone();
    }
    if let Some(ci) = available.iter().find(|s| s.eq_ignore_ascii_case(requested)) {
        return ci.clone();
    }
    let base = strip_common_suffix(requested);
    if let Some(m) = available
        .iter()
        .find(|s| strip_common_suffix(s).eq_ignore_ascii_case(&base))
    {
        return m.clone();
    }
    requested.to_string()
}

pub fn strip_common_suffix(sym: &str) -> String {
    for sep in ['.', '_', '-', '#'] {
        if let Some(idx) = sym.find(sep) {
            if idx >= 4 {
                return sym[..idx].to_string();
            }
        }
    }
    if sym.is_ascii()
        && sym.len() == 7
        && matches!(sym.as_bytes()[6], b'm' | b'M' | b'c' | b'C' | b'i' | b'I')
    {
        return sym[..6].to_string();
    }
    sym.to_string()
}

#[cfg(windows)]
struct PipeHandle(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for PipeHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
unsafe impl Send for PipeHandle {}

#[cfg(not(windows))]
struct PipeHandle;

pub struct DirectMt5Client {
    role: String,
    pipe: Option<PipeHandle>,
    pub terminal_build: u32,
    last_status: i32,
    last_error_msg: String,
    read_timeout: Option<std::time::Duration>,
}

impl DirectMt5Client {
    #[cfg(windows)]
    pub fn connect_existing(terminal_path: &str, role: &str, timeout_ms: u64) -> Result<Self, String> {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_PIPE_BUSY, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING};
        use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

        let pipe_name = resolve_mt5_pipe_name(terminal_path)?;
        let pipe_wide = to_wide_null(&pipe_name);
        let access: u32 = 0xC000_0000; // GENERIC_READ | GENERIC_WRITE

        let handle = unsafe {
            let deadline = std::time::Instant::now()
                + std::time::Duration::from_millis(timeout_ms.clamp(100, 10_000));
            let mut h;
            loop {
                h = CreateFileW(
                    pipe_wide.as_ptr(),
                    access,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    std::ptr::null_mut(),
                );
                if h != INVALID_HANDLE_VALUE || GetLastError() != ERROR_PIPE_BUSY {
                    break;
                }
                let rem = deadline.saturating_duration_since(std::time::Instant::now());
                if rem.is_zero() {
                    break;
                }
                let wait_ms = rem.as_millis().clamp(1, 10_000) as u32;
                if WaitNamedPipeW(pipe_wide.as_ptr(), wait_ms) == 0 {
                    break;
                }
            }
            if h == INVALID_HANDLE_VALUE || h.is_null() {
                let err = GetLastError();
                return Err(format!(
                    "[{}] MT5 terminal pipe not open (err={}): {}",
                    role, err, pipe_name
                ));
            }
            h
        };

        let timeout_dur = std::time::Duration::from_millis(timeout_ms.clamp(500, 10_000));
        let mut client = Self {
            role: role.to_string(),
            pipe: Some(PipeHandle(handle)),
            terminal_build: 0,
            last_status: 0,
            last_error_msg: String::new(),
            read_timeout: Some(timeout_dur),
        };

        // Handshake command 3 -> expect 4 + u32 build number
        let mut init_body = Vec::with_capacity(20);
        init_body.extend_from_slice(&CMD_HANDSHAKE_REQ.to_le_bytes());
        init_body.extend_from_slice(&3u32.to_le_bytes());
        let client_tag: Vec<u16> = "Python".encode_utf16().collect();
        init_body.extend_from_slice(&(client_tag.len() as u32).to_le_bytes());
        for u in client_tag {
            init_body.extend_from_slice(&u.to_le_bytes());
        }

        let (resp_cmd, status, payload) = client.exchange(&init_body)?;
        if resp_cmd != CMD_HANDSHAKE_RESP || status < 0 {
            return Err(format!(
                "[{}] MT5 handshake rejected (resp_cmd={}, status={})",
                role, resp_cmd, status
            ));
        }
        if payload.len() >= 4 {
            client.terminal_build = read_u32_le(&payload, 0);
        }

        let wait_start = Instant::now();
        loop {
            let (rc, st, pl) = client.exchange(&CMD_WAIT_READY.to_le_bytes())?;
            if rc != CMD_WAIT_READY || st < 0 {
                return Err(format!("[{}] Terminal ready check failed (cmd={}, status={})", role, rc, st));
            }
            let state = if pl.len() >= 4 { read_u32_le(&pl, 0) } else { 0 };
            if state == 2 {
                break;
            }
            if state == 3 || wait_start.elapsed() >= Duration::from_millis(timeout_ms.max(2000)) {
                return Err(format!("[{}] Terminal initialization timeout/failed (state={})", role, state));
            }
            thread::sleep(Duration::from_millis(50));
        }

        // Stays bounded so a frozen terminal cannot hang the caller's poll loop.
        client.read_timeout = Some(Duration::from_secs(8));
        Ok(client)
    }

    #[cfg(not(windows))]
    pub fn connect_existing(_terminal_path: &str, role: &str, _timeout_ms: u64) -> Result<Self, String> {
        Err(format!("[{}] Direct MT5 Named Pipes require Windows", role))
    }

    #[cfg(windows)]
    fn write_all_pipe(
        handle: windows_sys::Win32::Foundation::HANDLE,
        mut data: &[u8],
        write_timeout: Option<std::time::Duration>,
    ) -> Result<(), String> {
        use windows_sys::Win32::Foundation::{
            CloseHandle, GetLastError, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0,
        };
        use windows_sys::Win32::Storage::FileSystem::WriteFile;
        use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

        struct EventGuard(HANDLE);
        impl Drop for EventGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe { CloseHandle(self.0); }
                }
            }
        }

        let timeout = write_timeout.unwrap_or(std::time::Duration::from_secs(5));
        let deadline = std::time::Instant::now() + timeout;
        let ev = EventGuard(unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) });
        if ev.0.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format!("Pipe CreateEventW failed (Win32 error {})", err));
        }

        while !data.is_empty() {
            let chunk = &data[..data.len().min(0x4000)];
            let mut written: u32 = 0;
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            ov.hEvent = ev.0;
            let ok = unsafe {
                WriteFile(
                    handle,
                    chunk.as_ptr(),
                    chunk.len() as u32,
                    &mut written,
                    &mut ov,
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                if err != ERROR_IO_PENDING {
                    return Err(format!("Pipe WriteFile failed (Win32 error {})", err));
                }
                let rem = deadline.saturating_duration_since(std::time::Instant::now());
                if rem.is_zero() {
                    unsafe {
                        CancelIoEx(handle, &ov);
                        let _ = GetOverlappedResult(handle, &ov, &mut written, 1);
                    }
                    return Err(format!(
                        "Pipe write timed out after {}ms",
                        timeout.as_millis()
                    ));
                }
                let wait_ms = rem.as_millis().clamp(1, u32::MAX as u128) as u32;
                let w = unsafe { WaitForSingleObject(ev.0, wait_ms) };
                if w != WAIT_OBJECT_0 {
                    unsafe {
                        CancelIoEx(handle, &ov);
                        let _ = GetOverlappedResult(handle, &ov, &mut written, 1);
                    }
                    return Err(format!(
                        "Pipe write timed out after {}ms",
                        timeout.as_millis()
                    ));
                }
                let gor = unsafe { GetOverlappedResult(handle, &ov, &mut written, 0) };
                if gor == 0 {
                    let gerr = unsafe { GetLastError() };
                    return Err(format!("Pipe WriteFile failed (Win32 error {})", gerr));
                }
            }
            if written == 0 {
                return Err("Pipe WriteFile wrote 0 bytes".to_string());
            }
            data = &data[written as usize..];
        }
        Ok(())
    }

    pub fn set_read_timeout(&mut self, timeout: Option<std::time::Duration>) {
        self.read_timeout = timeout;
    }

    #[cfg(windows)]
    fn read_exact_pipe(
        handle: windows_sys::Win32::Foundation::HANDLE,
        dst: &mut [u8],
        read_timeout: Option<std::time::Duration>,
    ) -> Result<(), String> {
        use windows_sys::Win32::Foundation::{
            CloseHandle, GetLastError, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0,
        };
        use windows_sys::Win32::Storage::FileSystem::ReadFile;
        use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

        struct EventGuard(HANDLE);
        impl Drop for EventGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe { CloseHandle(self.0); }
                }
            }
        }

        let deadline = read_timeout.map(|d| std::time::Instant::now() + d);
        let ev = EventGuard(unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) });
        if ev.0.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format!("Pipe CreateEventW failed (Win32 error {})", err));
        }

        let mut offset = 0usize;
        while offset < dst.len() {
            let remain = &mut dst[offset..];
            let chunk_len = remain.len().min(0x1_0000) as u32;
            let mut read: u32 = 0;
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            ov.hEvent = ev.0;
            let ok = unsafe {
                ReadFile(
                    handle,
                    remain.as_mut_ptr(),
                    chunk_len,
                    &mut read,
                    &mut ov,
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                if err != ERROR_IO_PENDING {
                    return Err(format!("Pipe ReadFile failed (Win32 error {})", err));
                }
                let wait_ms = match deadline {
                    Some(dl) => {
                        let rem = dl.saturating_duration_since(std::time::Instant::now());
                        if rem.is_zero() {
                            unsafe {
                                CancelIoEx(handle, &ov);
                                let _ = GetOverlappedResult(handle, &ov, &mut read, 1);
                            }
                            return Err(format!(
                                "Pipe read timed out after {}ms",
                                read_timeout.unwrap_or_default().as_millis()
                            ));
                        }
                        rem.as_millis().clamp(1, u32::MAX as u128) as u32
                    }
                    None => u32::MAX,
                };
                let w = unsafe { WaitForSingleObject(ev.0, wait_ms) };
                if w != WAIT_OBJECT_0 {
                    unsafe {
                        CancelIoEx(handle, &ov);
                        let _ = GetOverlappedResult(handle, &ov, &mut read, 1);
                    }
                    return Err(format!(
                        "Pipe read timed out after {}ms",
                        read_timeout.unwrap_or_default().as_millis()
                    ));
                }
                let gor = unsafe { GetOverlappedResult(handle, &ov, &mut read, 0) };
                if gor == 0 {
                    let gerr = unsafe { GetLastError() };
                    return Err(format!("Pipe ReadFile failed (Win32 error {})", gerr));
                }
            }
            if read == 0 {
                return Err("Pipe ReadFile returned 0 bytes (EOF)".to_string());
            }
            offset += read as usize;
        }
        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        self.pipe.is_some()
    }

    #[cfg(windows)]
    fn exchange(&mut self, body: &[u8]) -> Result<(u32, i32, Vec<u8>), String> {
        let handle = self
            .pipe
            .as_ref()
            .map(|p| p.0)
            .ok_or_else(|| format!("[{}] Pipe is closed", self.role))?;

        let mut frame = Vec::with_capacity(4 + body.len());
        frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
        frame.extend_from_slice(body);

        if let Err(e) = Self::write_all_pipe(handle, &frame, self.read_timeout) {
            self.pipe = None;
            return Err(format!("[{}] {}", self.role, e));
        }

        let mut len_buf = [0u8; 4];
        if let Err(e) = Self::read_exact_pipe(handle, &mut len_buf, self.read_timeout) {
            self.pipe = None;
            return Err(format!("[{}] {}", self.role, e));
        }
        let resp_len = u32::from_le_bytes(len_buf) as usize;
        if resp_len < 8 || resp_len > 64 * 1024 * 1024 {
            self.pipe = None;
            return Err(format!("[{}] Invalid pipe frame length: {}", self.role, resp_len));
        }

        let mut resp = vec![0u8; resp_len];
        if let Err(e) = Self::read_exact_pipe(handle, &mut resp, self.read_timeout) {
            self.pipe = None;
            return Err(format!("[{}] {}", self.role, e));
        }

        let resp_cmd = read_u32_le(&resp, 0);
        let status = read_i32_le(&resp, 4);
        let payload = resp[8..].to_vec();
        self.last_status = if status < 0 { status } else { 0 };
        self.last_error_msg = if status < 0 {
            format!("pipe status={status}")
        } else {
            String::new()
        };
        Ok((resp_cmd, status, payload))
    }

    #[allow(dead_code)]
    pub fn version(&self) -> (u32, u32) {
        (5, self.terminal_build)
    }

    #[allow(dead_code)]
    pub fn last_error(&self) -> (i32, &str) {
        (self.last_status, &self.last_error_msg)
    }

    #[cfg(not(windows))]
    fn exchange(&mut self, _body: &[u8]) -> Result<(u32, i32, Vec<u8>), String> {
        Err(format!("[{}] Unsupported platform", self.role))
    }

    pub fn fetch_account_info(&mut self) -> Result<PipeAccountInfo, String> {
        let (rc, st, pl) = self.exchange(&CMD_ACCOUNT_INFO.to_le_bytes())?;
        if rc != CMD_ACCOUNT_INFO || st < 0 {
            return Err(format!("account_info failed (cmd={}, status={})", rc, st));
        }
        decode_account_info(&pl)
    }

    /// ENUM_ACCOUNT_TRADE_MODE (0 = demo); lets live tests refuse to trade a real account.
    #[cfg(test)]
    pub fn fetch_trade_mode(&mut self) -> Result<u32, String> {
        let (rc, st, pl) = self.exchange(&CMD_ACCOUNT_INFO.to_le_bytes())?;
        if rc != CMD_ACCOUNT_INFO || st < 0 || pl.len() < ACCOUNT_INFO_SIZE {
            return Err(format!("account_info failed (cmd={}, status={})", rc, st));
        }
        Ok(read_u32_le(&pl, 0x08))
    }

    pub fn fetch_terminal_info(&mut self) -> Result<PipeTerminalInfo, String> {
        let (rc, st, pl) = self.exchange(&CMD_TERMINAL_INFO.to_le_bytes())?;
        if rc != CMD_TERMINAL_INFO || st < 0 {
            return Err(format!("terminal_info failed (cmd={}, status={})", rc, st));
        }
        decode_terminal_info(&pl)
    }

    pub fn fetch_positions_all(&mut self) -> Result<Vec<PipePosition>, String> {
        let (rc, st, pl) = self.exchange(&CMD_POSITIONS_ALL.to_le_bytes())?;
        if rc != CMD_POSITIONS_ALL {
            return Err(format!("positions_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || st >= 0 && pl.len() < 4 {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("positions_get failed (status={})", st));
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = count.min(records.len() / POSITION_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_position(&records[i * POSITION_SIZE..(i + 1) * POSITION_SIZE])?);
        }
        Ok(out)
    }

    pub fn fetch_positions_by_symbol(&mut self, symbol: &str) -> Result<Vec<PipePosition>, String> {
        let body = encode_string_arg_body(CMD_POSITIONS_SYMBOL, symbol);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_POSITIONS_SYMBOL {
            return Err(format!("positions_get(symbol) unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || (st >= 0 && pl.len() < 4) {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("positions_get(symbol) failed (status={})", st));
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = count.min(records.len() / POSITION_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_position(&records[i * POSITION_SIZE..(i + 1) * POSITION_SIZE])?);
        }
        Ok(out)
    }

    pub fn fetch_position_by_ticket(&mut self, ticket: i64) -> Result<Option<PipePosition>, String> {
        if ticket <= 0 {
            return Ok(None);
        }
        let body = encode_u64_arg_body(CMD_POSITIONS_TICKET, ticket as u64);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_POSITIONS_TICKET {
            return Err(format!("positions_get(ticket) unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || pl.len() < POSITION_SIZE {
            return Ok(None);
        }
        if st < 0 {
            return Err(format!("positions_get(ticket) failed (status={})", st));
        }
        Ok(Some(decode_position(&pl[..POSITION_SIZE])?))
    }

    pub fn fetch_orders_all(&mut self) -> Result<Vec<PipeOrder>, String> {
        let (rc, st, pl) = self.exchange(&CMD_ORDERS_ALL.to_le_bytes())?;
        if rc != CMD_ORDERS_ALL {
            return Err(format!("orders_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || (st >= 0 && pl.len() < 4) {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("orders_get failed (status={})", st));
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = count.min(records.len() / ORDER_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (ord, _) = decode_order(&records[i * ORDER_SIZE..(i + 1) * ORDER_SIZE])?;
            out.push(ord);
        }
        Ok(out)
    }

    #[allow(dead_code)]
    pub fn fetch_orders_by_symbol(&mut self, symbol: &str) -> Result<Vec<PipeOrder>, String> {
        let all = self.fetch_orders_all()?;
        Ok(all
            .into_iter()
            .filter(|o| o.symbol.eq_ignore_ascii_case(symbol))
            .collect())
    }

    #[allow(dead_code)]
    pub fn fetch_order_by_ticket(&mut self, ticket: i64) -> Result<Option<PipeOrder>, String> {
        let all = self.fetch_orders_all()?;
        Ok(all.into_iter().find(|o| o.ticket == ticket))
    }

    #[allow(dead_code)]
    pub fn symbols_total(&mut self) -> Result<usize, String> {
        Ok(self.list_symbols()?.len())
    }

    #[allow(dead_code)]
    pub fn positions_total(&mut self) -> Result<usize, String> {
        Ok(self.fetch_positions_all()?.len())
    }

    #[allow(dead_code)]
    pub fn orders_total(&mut self) -> Result<usize, String> {
        Ok(self.fetch_orders_all()?.len())
    }

    pub fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        let (rc, st, pl) = self.exchange(&CMD_SYMBOLS_ALL.to_le_bytes())?;
        if rc != CMD_SYMBOLS_ALL {
            return Err(format!("symbols_get unexpected cmd {}", rc));
        }
        if st < 0 || pl.len() < 4 {
            return Ok(Vec::new());
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = count.min(records.len() / SYMBOL_INFO_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_symbol_name_only(
                &records[i * SYMBOL_INFO_SIZE..(i + 1) * SYMBOL_INFO_SIZE],
            )?);
        }
        Ok(out)
    }

    pub fn symbol_select(&mut self, symbol: &str, enable: bool) -> Result<(), String> {
        let mut body = encode_string_arg_body(CMD_SYMBOL_SELECT, symbol);
        body.push(if enable { 1 } else { 0 });
        let (rc, st, _pl) = self.exchange(&body)?;
        if rc != CMD_SYMBOL_SELECT || st < 0 {
            return Err(format!("symbol_select failed for {} (status={})", symbol, st));
        }
        Ok(())
    }

    pub fn symbol_info(&mut self, symbol: &str) -> Result<PipeSymbolInfo, String> {
        if let Err(err) = self.symbol_select(symbol, true) {
            if !self.is_connected() {
                return Err(err);
            }
        }
        self.symbol_info_no_select(symbol)
    }

    /// Query `CMD_SYMBOL_INFO` + `CMD_SYMBOL_TICK` without forcing `symbol_select(symbol, true)`.
    pub fn symbol_info_no_select(&mut self, symbol: &str) -> Result<PipeSymbolInfo, String> {
        let sym_body = encode_string_arg_body(CMD_SYMBOL_INFO, symbol);
        let (rc1, st1, sym_pl) = self.exchange(&sym_body)?;
        if rc1 != CMD_SYMBOL_INFO || st1 < 0 {
            return Err(format!("symbol_info unavailable for {} (status={})", symbol, st1));
        }
        let tick_body = encode_string_arg_body(CMD_SYMBOL_TICK, symbol);
        let (rc2, st2, tick_pl) = self.exchange(&tick_body)?;
        if rc2 != CMD_SYMBOL_TICK || st2 < 0 {
            return Err(format!("symbol_info_tick unavailable for {} (status={})", symbol, st2));
        }
        decode_symbol_and_tick(&sym_pl, &tick_pl)
    }

    pub fn symbol_tick(&mut self, symbol: &str) -> Result<TickItem, String> {
        let tick_body = encode_string_arg_body(CMD_SYMBOL_TICK, symbol);
        let (rc, st, tick_pl) = self.exchange(&tick_body)?;
        if rc != CMD_SYMBOL_TICK || st < 0 {
            return Err(format!("symbol_tick unavailable for {} (status={})", symbol, st));
        }
        decode_tick_item(symbol, &tick_pl)
    }

    #[allow(dead_code)]
    pub fn copy_rates_from_pos(
        &mut self,
        symbol: &str,
        tf_code: u32,
        start_pos: u32,
        count: u32,
    ) -> Result<Vec<BarItem>, String> {
        let body = encode_copy_rates_pos_body(symbol, tf_code, start_pos, count);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_COPY_RATES_POS {
            return Err(format!("copy_rates_from_pos unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || (st >= 0 && pl.len() < 4) {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!(
                "copy_rates_from_pos failed for {} (status={})",
                symbol, st
            ));
        }
        let n_header = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = n_header.min(records.len() / RATE_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_rate(&records[i * RATE_SIZE..(i + 1) * RATE_SIZE])?);
        }
        Ok(out)
    }

    /// Mirrors `mt5.copy_rates_from`: fetches `count` bars ending at or before `date_from`.
    #[allow(dead_code)]
    pub fn copy_rates_from(
        &mut self,
        symbol: &str,
        tf_code: u32,
        date_from: i64,
        count: u32,
    ) -> Result<Vec<BarItem>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut start_pos = 0u32;
        let page = 500u32.max(count);
        for _ in 0..20 {
            let bars = self.copy_rates_from_pos(symbol, tf_code, start_pos, page)?;
            if bars.is_empty() {
                return Ok(Vec::new());
            }
            if bars.first().is_some_and(|b| b.time <= date_from) {
                let filtered: Vec<BarItem> =
                    bars.into_iter().filter(|b| b.time <= date_from).collect();
                let take = count as usize;
                return Ok(if filtered.len() > take {
                    filtered[filtered.len() - take..].to_vec()
                } else {
                    filtered
                });
            }
            start_pos = start_pos.saturating_add(bars.len() as u32);
        }
        Ok(Vec::new())
    }

    /// Mirrors `mt5.copy_rates_range`: fetches bars in `[date_from, date_to]`.
    #[allow(dead_code)]
    pub fn copy_rates_range(
        &mut self,
        symbol: &str,
        tf_code: u32,
        date_from: i64,
        date_to: i64,
    ) -> Result<Vec<BarItem>, String> {
        if date_to < date_from {
            return Ok(Vec::new());
        }
        let mut acc: Vec<BarItem> = Vec::new();
        let mut start_pos = 0u32;
        let page = 500u32;
        for _ in 0..24 {
            let bars = self.copy_rates_from_pos(symbol, tf_code, start_pos, page)?;
            if bars.is_empty() {
                break;
            }
            let oldest = bars.first().map(|b| b.time).unwrap_or(i64::MAX);
            for b in bars.iter() {
                if b.time >= date_from && b.time <= date_to {
                    acc.push(b.clone());
                }
            }
            if oldest <= date_from || bars.len() < page as usize {
                break;
            }
            start_pos = start_pos.saturating_add(bars.len() as u32);
        }
        acc.sort_by_key(|b| b.time);
        acc.dedup_by_key(|b| b.time);
        Ok(acc)
    }

    #[allow(dead_code)]
    pub fn history_deals_total(&mut self, from_ts: i64, to_ts: i64) -> Result<usize, String> {
        Ok(self.fetch_history_deals_range(from_ts, to_ts)?.len())
    }

    #[allow(dead_code)]
    pub fn history_orders_total(&mut self, from_ts: i64, to_ts: i64) -> Result<usize, String> {
        Ok(self.fetch_history_orders_range(from_ts, to_ts)?.len())
    }

    #[allow(dead_code)]
    pub fn fetch_history_deal_by_ticket(
        &mut self,
        deal_ticket: i64,
    ) -> Result<Option<HistoryDealItem>, String> {
        if deal_ticket <= 0 {
            return Ok(None);
        }
        let body = encode_u64_arg_body(CMD_HISTORY_DEAL_TICKET, deal_ticket as u64);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_HISTORY_DEAL_TICKET {
            return Err(format!("history_deal_ticket unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || st < 0 || pl.len() < DEAL_SIZE {
            return Ok(None);
        }
        Ok(Some(decode_history_deal(&pl[..DEAL_SIZE])?))
    }

    #[allow(dead_code)]
    pub fn fetch_history_order_by_ticket(
        &mut self,
        order_ticket: i64,
    ) -> Result<Option<HistoryOrderItem>, String> {
        if order_ticket <= 0 {
            return Ok(None);
        }
        let body = encode_u64_arg_body(CMD_HISTORY_ORDER_TICKET, order_ticket as u64);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_HISTORY_ORDER_TICKET {
            return Err(format!("history_order_ticket unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || st < 0 || pl.len() < ORDER_SIZE {
            return Ok(None);
        }
        Ok(Some(decode_history_order(&pl[..ORDER_SIZE])?))
    }

    #[allow(dead_code)]
    pub fn fetch_history_deals_by_position(
        &mut self,
        from_ts: i64,
        to_ts: i64,
        position_id: u64,
    ) -> Result<Vec<HistoryDealItem>, String> {
        let all = self.fetch_history_deals_range(from_ts, to_ts)?;
        Ok(all
            .into_iter()
            .filter(|d| d.position_id == position_id)
            .collect())
    }

    #[allow(dead_code)]
    pub fn fetch_history_orders_by_position(
        &mut self,
        from_ts: i64,
        to_ts: i64,
        position_id: u64,
    ) -> Result<Vec<HistoryOrderItem>, String> {
        let body = encode_time_range_body(CMD_HISTORY_ORDERS_RANGE, from_ts, to_ts);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_HISTORY_ORDERS_RANGE {
            return Err(format!("history_orders_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || (st >= 0 && pl.len() < 4) {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("history_orders_get failed (status={})", st));
        }
        let n_header = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = n_header.min(records.len() / ORDER_SIZE);
        let mut out = Vec::new();
        for i in (0..n).rev() {
            let rec = &records[i * ORDER_SIZE..(i + 1) * ORDER_SIZE];
            if read_u64_le(rec, 0x48) == position_id {
                out.push(decode_history_order(rec)?);
            }
        }
        Ok(out)
    }

    /// Estimates profit using symbol `tick_value` / `tick_size` (mirrors `mt5.order_calc_profit`).
    #[allow(dead_code)]
    pub fn order_calc_profit(
        &mut self,
        symbol: &str,
        is_buy: bool,
        volume: f64,
        price_open: f64,
        price_close: f64,
    ) -> Result<f64, String> {
        let si = self.symbol_info(symbol)?;
        let tick_size = if si.tick_size > 0.0 { si.tick_size } else { si.point };
        if tick_size <= 0.0 || si.tick_value <= 0.0 {
            return Err(format!("Invalid tick spec for {symbol}"));
        }
        let diff = if is_buy {
            price_close - price_open
        } else {
            price_open - price_close
        };
        Ok((diff / tick_size) * si.tick_value * volume)
    }

    /// Estimates required margin from `tick_value` / `tick_size`, price, and account leverage
    /// (mirrors `mt5.order_calc_margin`).
    #[allow(dead_code)]
    pub fn order_calc_margin(
        &mut self,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<f64, String> {
        let acct = self.fetch_account_info()?;
        let si = self.symbol_info(symbol)?;
        let tick_size = if si.tick_size > 0.0 { si.tick_size } else { si.point };
        if tick_size <= 0.0 || si.tick_value <= 0.0 || acct.leverage <= 0 {
            return Err(format!("Cannot compute margin for {symbol}"));
        }
        let notional_in_acct_ccy = (price / tick_size) * si.tick_value * volume;
        Ok(notional_in_acct_ccy / acct.leverage as f64)
    }

    /// Pre-trade margin/permission check mirroring `mt5.order_check`.
    #[allow(dead_code)]
    pub fn order_check(
        &mut self,
        symbol: &str,
        volume: f64,
        price: f64,
    ) -> Result<OrderCheckResult, String> {
        let acct = self.fetch_account_info()?;
        let term = self.fetch_terminal_info()?;
        let si = self.symbol_info(symbol)?;
        let margin = self.order_calc_margin(symbol, volume, price).unwrap_or(0.0);
        let new_margin = acct.margin + margin;
        let new_free = acct.equity - new_margin;
        let margin_level = if new_margin > 0.0 {
            (acct.equity / new_margin) * 100.0
        } else {
            0.0
        };
        let (retcode, comment) = if !term.trade_allowed || !acct.trade_allowed {
            (10027, "AutoTrading disabled".to_string())
        } else if volume < si.volume_min || volume > si.volume_max {
            (10014, "Invalid volume".to_string())
        } else if new_free < 0.0 {
            (10019, "No money".to_string())
        } else {
            (0, "Done".to_string())
        };
        Ok(OrderCheckResult {
            retcode,
            balance: acct.balance,
            equity: acct.equity,
            profit: acct.profit,
            margin: new_margin,
            margin_free: new_free,
            margin_level,
            comment,
        })
    }

    pub fn fetch_history_deals_range(
        &mut self,
        from_ts: i64,
        to_ts: i64,
    ) -> Result<Vec<HistoryDealItem>, String> {
        self.fetch_history_deals_limited(from_ts, to_ts, 5_000)
    }

    /// Newest first, at most `limit` deals.
    pub fn fetch_history_deals_limited(
        &mut self,
        from_ts: i64,
        to_ts: i64,
        limit: usize,
    ) -> Result<Vec<HistoryDealItem>, String> {
        let body = encode_time_range_body(CMD_HISTORY_DEALS_RANGE, from_ts, to_ts);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_HISTORY_DEALS_RANGE {
            return Err(format!("history_deals_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || (st >= 0 && pl.len() < 4) {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("history_deals_get failed (status={})", st));
        }
        let n_header = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = n_header.min(records.len() / DEAL_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in (0..n).rev() {
            out.push(decode_history_deal(&records[i * DEAL_SIZE..(i + 1) * DEAL_SIZE])?);
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    pub fn fetch_history_orders_range(
        &mut self,
        from_ts: i64,
        to_ts: i64,
    ) -> Result<Vec<HistoryOrderItem>, String> {
        let body = encode_time_range_body(CMD_HISTORY_ORDERS_RANGE, from_ts, to_ts);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_HISTORY_ORDERS_RANGE {
            return Err(format!("history_orders_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND || (st >= 0 && pl.len() < 4) {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("history_orders_get failed (status={})", st));
        }
        let n_header = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let n = n_header.min(records.len() / ORDER_SIZE);
        let mut out = Vec::with_capacity(n);
        for i in (0..n).rev() {
            out.push(decode_history_order(&records[i * ORDER_SIZE..(i + 1) * ORDER_SIZE])?);
            if out.len() >= 500 {
                break;
            }
        }
        Ok(out)
    }

    /// Probes the Rust Named Pipe against MT5 terminal structs so binary layout mismatches
    /// trigger an automatic Python fallback instead of silent garbage values.
    pub fn verify_health(&mut self) -> Result<(), String> {
        let acct = self.fetch_account_info()?;
        if acct.login <= 0 {
            return Err("Rust pipe returned invalid account login (not logged in)".to_string());
        }
        let term = self.fetch_terminal_info()?;
        if term.path.trim().is_empty() {
            return Err("Rust pipe returned empty terminal path".to_string());
        }
        let syms = self.list_symbols()?;
        let probe = syms
            .iter()
            .find(|s| s.eq_ignore_ascii_case("EURUSD"))
            .or_else(|| syms.first())
            .ok_or_else(|| "Rust pipe returned empty symbol list".to_string())?
            .clone();
        let si = self.symbol_info(&probe)?;
        if si.point <= 0.0 || !si.point.is_finite() {
            return Err(format!("Rust pipe symbol_info sanity check failed for {probe}"));
        }
        Ok(())
    }

    fn fetch_history_order_position_id(&mut self, order_ticket: i64) -> Option<i64> {
        if order_ticket <= 0 {
            return None;
        }
        let body = encode_u64_arg_body(CMD_HISTORY_ORDER_TICKET, order_ticket as u64);
        let Ok((rc, st, pl)) = self.exchange(&body) else {
            return None;
        };
        if rc != CMD_HISTORY_ORDER_TICKET || st < 0 || pl.len() < ORDER_SIZE {
            return None;
        }
        decode_order(&pl[..ORDER_SIZE]).ok().map(|(_, pid)| pid)
    }

    fn fetch_history_deal_position_id(&mut self, deal_ticket: i64) -> Option<i64> {
        if deal_ticket <= 0 {
            return None;
        }
        let body = encode_u64_arg_body(CMD_HISTORY_DEAL_TICKET, deal_ticket as u64);
        let Ok((rc, st, pl)) = self.exchange(&body) else {
            return None;
        };
        if rc != CMD_HISTORY_DEAL_TICKET || st < 0 || pl.len() < DEAL_SIZE {
            return None;
        }
        decode_deal_position_id(&pl[..DEAL_SIZE]).ok()
    }

    fn send_order_raw(&mut self, req: &WireTradeRequest) -> Result<WireTradeResult, String> {
        let mut body = Vec::with_capacity(4 + TRADE_REQUEST_SIZE);
        body.extend_from_slice(&CMD_ORDER_SEND.to_le_bytes());
        body.extend_from_slice(&req.encode());
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_ORDER_SEND {
            return Err(format!("order_send unexpected cmd {}", rc));
        }
        if st == STATUS_AUTO_TRADING_DISABLED {
            return Err("Auto-Trading disabled in Terminal (enable Algo Trading)".to_string());
        }
        if st == STATUS_AUTH_UNSUPPORTED {
            return Err("Unsupported authorization mode in Terminal".to_string());
        }
        if st < 0 {
            return Err(format!("order_send IPC error (status={})", st));
        }
        decode_trade_result(&pl)
    }

    fn send_with_filling_fallback(
        &mut self,
        base: &WireTradeRequest,
        symbol_filling_mode: i32,
    ) -> Result<WireTradeResult, String> {
        let mut last: Option<WireTradeResult> = None;
        for fill in filling_candidates(symbol_filling_mode) {
            let mut req = base.clone();
            req.type_filling = fill;
            match self.send_order_raw(&req) {
                Ok(res) => {
                    if res.retcode != TRADE_RETCODE_INVALID_FILL {
                        return Ok(res);
                    }
                    last = Some(res);
                }
                Err(e) => return Err(e),
            }
        }
        last.ok_or_else(|| "order_send returned no result".to_string())
    }

    fn resolve_position_id(
        &mut self,
        deal_ticket: i64,
        order_ticket: i64,
        symbol: &str,
        magic: i64,
        comment: &str,
    ) -> (i64, f64, f64) {
        let comment_prefix: String = comment.chars().take(12).collect();
        for attempt in 0..8 {
            if deal_ticket > 0 {
                if let Some(pid) = self.fetch_history_deal_position_id(deal_ticket) {
                    if pid > 0 {
                        if let Ok(Some(pos)) = self.fetch_position_by_ticket(pid) {
                            return (pos.ticket, pos.sl, pos.tp);
                        }
                        return (pid, 0.0, 0.0);
                    }
                }
            }
            if order_ticket > 0 {
                if let Some(pid) = self.fetch_history_order_position_id(order_ticket) {
                    if pid > 0 {
                        if let Ok(Some(pos)) = self.fetch_position_by_ticket(pid) {
                            return (pos.ticket, pos.sl, pos.tp);
                        }
                        return (pid, 0.0, 0.0);
                    }
                }
                if let Ok(Some(pos)) = self.fetch_position_by_ticket(order_ticket) {
                    return (pos.ticket, pos.sl, pos.tp);
                }
            }
            if let Ok(positions) = self.fetch_positions_by_symbol(symbol) {
                for pos in positions.iter().rev() {
                    let comment_matches = pos.comment == comment
                        || (!comment_prefix.is_empty() && pos.comment.starts_with(&comment_prefix));
                    if pos.magic == magic && comment_matches {
                        return (pos.ticket, pos.sl, pos.tp);
                    }
                }
            }
            if attempt < 7 {
                thread::sleep(Duration::from_millis(35));
            }
        }
        (0, 0.0, 0.0)
    }

    pub fn open_market(
        &mut self,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        sl: f64,
        tp: f64,
        deviation: i32,
        magic: u64,
        comment: &str,
    ) -> PipeTradeResult {
        let info = match self.symbol_info(symbol) {
            Ok(i) => i,
            Err(e) => return PipeTradeResult { error: e, ..Default::default() },
        };
        let order_type = if pos_type == POS_TYPE_BUY { ORDER_TYPE_BUY } else { ORDER_TYPE_SELL };
        let price = if order_type == ORDER_TYPE_BUY { info.ask } else { info.bid };
        if price <= 0.0 {
            return PipeTradeResult {
                error: format!("Zero quote price for {}", symbol),
                ..Default::default()
            };
        }

        let norm_vol = normalize_lot(volume, info.volume_min, info.volume_max, info.volume_step);
        let norm_sl = round_to_digits(sl, info.digits);
        let norm_tp = round_to_digits(tp, info.digits);
        let has_stops = norm_sl > 0.0 || norm_tp > 0.0;

        let req = WireTradeRequest {
            action: TRADE_ACTION_DEAL,
            magic,
            symbol: symbol.to_string(),
            volume: norm_vol,
            price,
            sl: norm_sl,
            tp: norm_tp,
            deviation: deviation.max(0) as u64,
            order_type,
            type_time: ORDER_TIME_GTC,
            comment: comment.to_string(),
            ..Default::default()
        };

        let mut used_two_step = false;
        let res = match self.send_with_filling_fallback(&req, info.filling_mode) {
            Ok(r) if has_stops && r.retcode == TRADE_RETCODE_INVALID_STOPS => {
                // Fallback for Market Execution accounts rejecting SL/TP on TRADE_ACTION_DEAL
                used_two_step = true;
                let base_req = WireTradeRequest {
                    sl: 0.0,
                    tp: 0.0,
                    ..req
                };
                match self.send_with_filling_fallback(&base_req, info.filling_mode) {
                    Ok(r2) => r2,
                    Err(e) => return PipeTradeResult { error: e, ..Default::default() },
                }
            }
            Ok(r) => r,
            Err(e) => return PipeTradeResult { error: e, ..Default::default() },
        };

        let success = res.retcode == TRADE_RETCODE_DONE || res.retcode == TRADE_RETCODE_DONE_PARTIAL;
        let (pos_id, mut live_sl, mut live_tp) = if success {
            self.resolve_position_id(res.deal, res.order, symbol, magic as i64, comment)
        } else {
            (0, 0.0, 0.0)
        };

        let mut extra_err = String::new();
        let needs_sltp_attach = has_stops
            && (used_two_step
                || (norm_sl > 0.0 && (live_sl - norm_sl).abs() > info.point * 0.5)
                || (norm_tp > 0.0 && (live_tp - norm_tp).abs() > info.point * 0.5));
        if success && needs_sltp_attach {
            if pos_id > 0 {
                let sltp = self.modify_sltp(pos_id, symbol, norm_sl, norm_tp);
                if sltp.ok {
                    live_sl = norm_sl;
                    live_tp = norm_tp;
                } else {
                    extra_err = format!("Opened #{}, SL/TP failed: {} {}", pos_id, sltp.retcode, sltp.ret_comment);
                }
            } else {
                extra_err = "Opened market position, but ticket was not found to attach SL/TP".to_string();
            }
        }

        PipeTradeResult {
            // Opened even if SL/TP attach failed; `error` carries the warning.
            ok: success,
            retcode: res.retcode,
            ret_comment: res.comment,
            error: extra_err,
            deal: res.deal,
            pos_id,
            order: res.order,
            price: if res.price > 0.0 { res.price } else { price },
            volume: if res.volume > 0.0 { res.volume } else { norm_vol },
            sl: live_sl,
            tp: live_tp,
        }
    }

    pub fn place_pending(
        &mut self,
        symbol: &str,
        ord_type: u32,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        magic: u64,
        comment: &str,
    ) -> PipeTradeResult {
        let info = match self.symbol_info(symbol) {
            Ok(i) => i,
            Err(e) => return PipeTradeResult { error: e, ..Default::default() },
        };
        let norm_vol = normalize_lot(volume, info.volume_min, info.volume_max, info.volume_step);
        let req = WireTradeRequest {
            action: TRADE_ACTION_PENDING,
            magic,
            symbol: symbol.to_string(),
            volume: norm_vol,
            price: round_to_digits(price, info.digits),
            sl: round_to_digits(sl, info.digits),
            tp: round_to_digits(tp, info.digits),
            order_type: ord_type,
            type_time: ORDER_TIME_GTC,
            comment: comment.to_string(),
            ..Default::default()
        };
        match self.send_with_filling_fallback(&req, info.filling_mode) {
            Ok(res) => PipeTradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE || res.retcode == TRADE_RETCODE_PLACED,
                retcode: res.retcode,
                ret_comment: res.comment,
                order: res.order,
                sl: req.sl,
                tp: req.tp,
                ..Default::default()
            },
            Err(e) => PipeTradeResult { error: e, ..Default::default() },
        }
    }

    pub fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> PipeTradeResult {
        let digits = self.symbol_info(symbol).map(|s| s.digits).unwrap_or(5);
        self.modify_sltp_with_digits(position_ticket, symbol, sl, tp, digits)
    }

    pub fn modify_sltp_with_digits(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        sl: f64,
        tp: f64,
        digits: i32,
    ) -> PipeTradeResult {
        let req = WireTradeRequest {
            action: TRADE_ACTION_SLTP,
            position: position_ticket as u64,
            symbol: symbol.to_string(),
            sl: round_to_digits(sl, digits),
            tp: round_to_digits(tp, digits),
            ..Default::default()
        };
        match self.send_order_raw(&req) {
            Ok(res) => PipeTradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE,
                retcode: res.retcode,
                ret_comment: res.comment,
                sl: req.sl,
                tp: req.tp,
                ..Default::default()
            },
            Err(e) => PipeTradeResult { error: e, ..Default::default() },
        }
    }

    pub fn modify_pending(
        &mut self,
        order_ticket: i64,
        symbol: &str,
        price: f64,
        sl: f64,
        tp: f64,
    ) -> PipeTradeResult {
        let digits = self.symbol_info(symbol).map(|s| s.digits).unwrap_or(5);
        self.modify_pending_with_digits(order_ticket, symbol, price, sl, tp, digits)
    }

    pub fn modify_pending_with_digits(
        &mut self,
        order_ticket: i64,
        symbol: &str,
        price: f64,
        sl: f64,
        tp: f64,
        digits: i32,
    ) -> PipeTradeResult {
        let req = WireTradeRequest {
            action: TRADE_ACTION_MODIFY,
            order: order_ticket as u64,
            symbol: symbol.to_string(),
            price: round_to_digits(price, digits),
            sl: round_to_digits(sl, digits),
            tp: round_to_digits(tp, digits),
            type_time: ORDER_TIME_GTC,
            ..Default::default()
        };
        match self.send_order_raw(&req) {
            Ok(res) => PipeTradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE,
                retcode: res.retcode,
                ret_comment: res.comment,
                sl: req.sl,
                tp: req.tp,
                ..Default::default()
            },
            Err(e) => PipeTradeResult { error: e, ..Default::default() },
        }
    }

    pub fn close_position(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        deviation: i32,
        magic: u64,
    ) -> PipeTradeResult {
        let info = match self.symbol_info(symbol) {
            Ok(i) => i,
            Err(e) => return PipeTradeResult { error: e, ..Default::default() },
        };
        let close_type = if pos_type == POS_TYPE_BUY { ORDER_TYPE_SELL } else { ORDER_TYPE_BUY };
        let price = if close_type == ORDER_TYPE_SELL { info.bid } else { info.ask };
        if price <= 0.0 {
            return PipeTradeResult {
                error: format!("Zero quote price for {}", symbol),
                ..Default::default()
            };
        }
        let norm_vol = normalize_lot(volume, info.volume_min, info.volume_max, info.volume_step);
        let req = WireTradeRequest {
            action: TRADE_ACTION_DEAL,
            position: position_ticket as u64,
            symbol: symbol.to_string(),
            volume: norm_vol,
            price,
            deviation: deviation.max(0) as u64,
            magic,
            order_type: close_type,
            type_time: ORDER_TIME_GTC,
            comment: "Close AMUI".to_string(),
            ..Default::default()
        };
        match self.send_with_filling_fallback(&req, info.filling_mode) {
            Ok(res) => PipeTradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE || res.retcode == TRADE_RETCODE_DONE_PARTIAL,
                retcode: res.retcode,
                ret_comment: res.comment,
                ..Default::default()
            },
            Err(e) => PipeTradeResult { error: e, ..Default::default() },
        }
    }

    pub fn cancel_pending(&mut self, order_ticket: i64) -> PipeTradeResult {
        let req = WireTradeRequest {
            action: TRADE_ACTION_REMOVE,
            order: order_ticket as u64,
            ..Default::default()
        };
        match self.send_order_raw(&req) {
            Ok(res) => PipeTradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE,
                retcode: res.retcode,
                ret_comment: res.comment,
                ..Default::default()
            },
            Err(e) => PipeTradeResult { error: e, ..Default::default() },
        }
    }
}

/// Native Rust Named Pipe MT5 client wrapper.
pub enum AnyMt5Client {
    Rust(DirectMt5Client),
}

impl AnyMt5Client {
    /// Returns (account, trade_allowed, terminal_connected, positions, orders).
    pub fn fetch_snapshot(
        &mut self,
    ) -> Result<(PipeAccountInfo, bool, bool, Vec<PipePosition>, Vec<PipeOrder>), String> {
        let AnyMt5Client::Rust(c) = self;
        let login_before = c.fetch_account_info()?.login;
        let connected_before = c.fetch_terminal_info()?.connected;
        // Orders before positions: an order filling mid-poll then shows up in at least one list.
        let ord = c.fetch_orders_all()?;
        let pos = c.fetch_positions_all()?;
        let term = c.fetch_terminal_info()?;
        let a = c.fetch_account_info()?;
        // A disconnect or account switch during the poll makes the lists untrustworthy.
        let connected = connected_before && term.connected && a.login == login_before;
        Ok((a, term.trade_allowed, connected, pos, ord))
    }

    pub fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        let AnyMt5Client::Rust(c) = self;
        c.list_symbols()
    }

    pub fn symbol_info(&mut self, symbol: &str) -> Result<PipeSymbolInfo, String> {
        let AnyMt5Client::Rust(c) = self;
        c.symbol_info(symbol)
    }

    #[allow(dead_code)]
    pub fn symbol_tick(&mut self, symbol: &str) -> Result<TickItem, String> {
        let AnyMt5Client::Rust(c) = self;
        c.symbol_tick(symbol)
    }

    #[allow(dead_code)]
    pub fn copy_rates_from_pos(
        &mut self,
        symbol: &str,
        tf_code: u32,
        start_pos: u32,
        count: u32,
    ) -> Result<Vec<BarItem>, String> {
        let AnyMt5Client::Rust(c) = self;
        c.copy_rates_from_pos(symbol, tf_code, start_pos, count)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_market(
        &mut self,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        sl: f64,
        tp: f64,
        deviation: i32,
        magic: u64,
        comment: &str,
    ) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.open_market(symbol, pos_type, volume, sl, tp, deviation, magic, comment)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn place_pending(
        &mut self,
        symbol: &str,
        ord_type: u32,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        magic: u64,
        comment: &str,
    ) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.place_pending(symbol, ord_type, volume, price, sl, tp, magic, comment)
    }

    pub fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.modify_sltp(position_ticket, symbol, sl, tp)
    }

    pub fn modify_sltp_with_digits(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        sl: f64,
        tp: f64,
        digits: i32,
    ) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.modify_sltp_with_digits(position_ticket, symbol, sl, tp, digits)
    }

    pub fn modify_pending(
        &mut self,
        order_ticket: i64,
        symbol: &str,
        price: f64,
        sl: f64,
        tp: f64,
    ) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.modify_pending(order_ticket, symbol, price, sl, tp)
    }

    pub fn modify_pending_with_digits(
        &mut self,
        order_ticket: i64,
        symbol: &str,
        price: f64,
        sl: f64,
        tp: f64,
        digits: i32,
    ) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.modify_pending_with_digits(order_ticket, symbol, price, sl, tp, digits)
    }

    pub fn close_position(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        deviation: i32,
        magic: u64,
    ) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.close_position(position_ticket, symbol, pos_type, volume, deviation, magic)
    }

    pub fn cancel_pending(&mut self, order_ticket: i64) -> PipeTradeResult {
        let AnyMt5Client::Rust(c) = self;
        c.cancel_pending(order_ticket)
    }
}

pub fn connect_slot_with_fallback(
    _mode: BridgeMode,
    exe_path: &str,
    role: &str,
    timeout_ms: u64,
    log: &mut dyn FnMut(String),
) -> Result<(AnyMt5Client, ActiveBridge), String> {
    log("Connecting native Rust named pipe...".to_string());
    let mut client = DirectMt5Client::connect_existing(exe_path, role, timeout_ms)?;
    client.verify_health()?;
    Ok((AnyMt5Client::Rust(client), ActiveBridge::Rust))
}

#[cfg(windows)]
pub fn pipe_exists_in_namespace(terminal_exe_path: &str) -> bool {
    let Ok(full) = resolve_mt5_pipe_name(terminal_exe_path) else {
        return false;
    };
    let leaf = full.rsplit('\\').next().unwrap_or("");
    if leaf.is_empty() {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(r"\\.\pipe\") else {
        return false;
    };
    entries
        .flatten()
        .any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(leaf))
}

#[cfg(not(windows))]
pub fn pipe_exists_in_namespace(_terminal_exe_path: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_and_pipe_name_match_mt5_format() {
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

        let units: Vec<u16> = "c:\\program files\\metatrader 5\\terminal64.exe"
            .encode_utf16()
            .collect();
        let name = pipe_name_from_final_path_utf16(&units);
        assert!(name.starts_with("\\\\.\\pipe\\MT5.Terminal."));
        assert_eq!(name.len(), "\\\\.\\pipe\\MT5.Terminal.".len() + 64);
    }

    #[test]
    fn lot_and_symbol_resolution_handle_suffixes_and_steps() {
        assert_eq!(normalize_lot(0.126, 0.01, 50.0, 0.01), 0.13);
        assert_eq!(normalize_lot(0.002, 0.01, 50.0, 0.01), 0.01);

        let broker_syms = vec!["EURUSD.m".to_string(), "XAUUSD.pro".to_string()];
        assert_eq!(resolve_symbol_for_account("EURUSD", &broker_syms), "EURUSD.m");
        assert_eq!(resolve_symbol_for_account("XAUUSD", &broker_syms), "XAUUSD.pro");
        assert_eq!(resolve_symbol_for_account("GBPUSD", &broker_syms), "GBPUSD");
    }

    #[test]
    fn decode_account_and_position_include_live_profit_margin_and_current_price() {
        let mut abuf = vec![0u8; ACCOUNT_INFO_SIZE];
        abuf[0x00..0x08].copy_from_slice(&26813102u64.to_le_bytes());
        abuf[0x23..0x2b].copy_from_slice(&4813.54f64.to_le_bytes());
        abuf[0x33..0x3b].copy_from_slice(&(-18.45f64).to_le_bytes());
        abuf[0x3b..0x43].copy_from_slice(&4795.09f64.to_le_bytes());
        abuf[0x43..0x4b].copy_from_slice(&162.71f64.to_le_bytes());
        abuf[0x4b..0x53].copy_from_slice(&4632.38f64.to_le_bytes());
        let acct = decode_account_info(&abuf).unwrap();
        assert_eq!(acct.login, 26813102);
        assert!((acct.profit - (-18.45)).abs() < 1e-6);
        assert!((acct.margin - 162.71).abs() < 1e-6);

        let mut pbuf = vec![0u8; POSITION_SIZE];
        pbuf[0x00..0x08].copy_from_slice(&642944757u64.to_le_bytes());
        pbuf[0x48..0x50].copy_from_slice(&1.08453f64.to_le_bytes());
        pbuf[0x60..0x68].copy_from_slice(&1.08596f64.to_le_bytes());
        // 0x68..0x70 is the reserved field between current_price and swap - left zeroed.
        pbuf[0x70..0x78].copy_from_slice(&(-0.55f64).to_le_bytes());
        pbuf[0x78..0x80].copy_from_slice(&(-14.30f64).to_le_bytes());
        write_utf16_fixed(&mut pbuf[0x80..0xc0], "EURUSD");
        let pos = decode_position(&pbuf).unwrap();
        assert_eq!(pos.ticket, 642944757);
        assert!((pos.current_price - 1.08596).abs() < 1e-6);
        assert!((pos.swap - (-0.55)).abs() < 1e-6);
        assert!((pos.profit - (-14.30)).abs() < 1e-6);
    }

    #[test]
    fn copy_rates_and_history_wire_codecs_match_mt5_layout() {
        let req = encode_copy_rates_pos_body("EURUSD", 15, 0, 5);
        assert_eq!(req.len(), 20 + 6 * 2);
        assert_eq!(read_u32_le(&req, 0), CMD_COPY_RATES_POS);
        assert_eq!(read_u32_le(&req, 4), 6);
        assert_eq!(read_u32_le(&req, 20), 15);
        assert_eq!(read_u32_le(&req, 24), 0);
        assert_eq!(read_u32_le(&req, 28), 5);

        let mut rbuf = vec![0u8; RATE_SIZE];
        rbuf[0x00..0x08].copy_from_slice(&1796641200i64.to_le_bytes());
        rbuf[0x08..0x10].copy_from_slice(&1.08517f64.to_le_bytes());
        rbuf[0x10..0x18].copy_from_slice(&1.08602f64.to_le_bytes());
        rbuf[0x18..0x20].copy_from_slice(&1.08514f64.to_le_bytes());
        rbuf[0x20..0x28].copy_from_slice(&1.08584f64.to_le_bytes());
        rbuf[0x28..0x30].copy_from_slice(&1994u64.to_le_bytes());
        let bar = decode_rate(&rbuf).unwrap();
        assert_eq!(bar.time, 1796641200);
        assert!((bar.close - 1.08584).abs() < 1e-6);
        assert_eq!(bar.volume, 1994);

        let mut dbuf = vec![0u8; DEAL_SIZE];
        dbuf[0x00..0x08].copy_from_slice(&452183529u64.to_le_bytes());
        dbuf[0x08..0x10].copy_from_slice(&642944613u64.to_le_bytes());
        dbuf[0x10..0x18].copy_from_slice(&1796638930i64.to_le_bytes());
        dbuf[0x20..0x24].copy_from_slice(&0u32.to_le_bytes());
        dbuf[0x24..0x28].copy_from_slice(&1u32.to_le_bytes());
        dbuf[0x3c..0x44].copy_from_slice(&0.24f64.to_le_bytes());
        dbuf[0x44..0x4c].copy_from_slice(&1.08448f64.to_le_bytes());
        dbuf[0x5c..0x64].copy_from_slice(&(-11.52f64).to_le_bytes());
        write_utf16_fixed(&mut dbuf[0x6c..0xac], "EURUSD");
        let deal = decode_history_deal(&dbuf).unwrap();
        assert_eq!(deal.ticket, 452183529);
        assert_eq!(deal.deal_type, "BUY");
        assert_eq!(deal.entry, "OUT");
        assert!((deal.profit - (-11.52)).abs() < 1e-6);
        assert_eq!(deal.symbol, "EURUSD");

        let mut obuf = vec![0u8; ORDER_SIZE];
        obuf[0x00..0x08].copy_from_slice(&642945017u64.to_le_bytes());
        obuf[0x08..0x10].copy_from_slice(&1796638952i64.to_le_bytes());
        obuf[0x18..0x20].copy_from_slice(&1796638952i64.to_le_bytes());
        obuf[0x30..0x34].copy_from_slice(&0u32.to_le_bytes());
        obuf[0x3c..0x40].copy_from_slice(&4u32.to_le_bytes());
        obuf[0x5c..0x64].copy_from_slice(&0.20f64.to_le_bytes());
        obuf[0x6c..0x74].copy_from_slice(&1.08468f64.to_le_bytes());
        write_utf16_fixed(&mut obuf[0x94..0xd4], "EURUSD");
        let ord = decode_history_order(&obuf).unwrap();
        assert_eq!(ord.ticket, 642945017);
        assert_eq!(ord.order_type, "BUY");
        assert_eq!(ord.state, "FILLED");
        assert_eq!(ord.symbol, "EURUSD");
    }

    #[test]
    fn strip_common_suffix_handles_non_ascii_without_panic() {
        assert_eq!(strip_common_suffix("EURUSD.pro"), "EURUSD");
        assert_eq!(strip_common_suffix("EURUSDm"), "EURUSD");
        assert_eq!(strip_common_suffix("İSTANBUL"), "İSTANBUL");
        assert_eq!(strip_common_suffix("İŞÇÖÜĞ.m"), "İŞÇÖÜĞ");
    }

    #[test]
    #[ignore]
    fn test_live_native_bridge_all_functions_btcusd() {
        let terminals = crate::multi_account::copier::worker::discover_terminals();
        let mut client_opt = None;
        let mut chosen_exe = String::new();
        for t in &terminals {
            if pipe_exists_in_namespace(&t.exe_path) {
                if let Ok(c) = DirectMt5Client::connect_existing(&t.exe_path, "LiveTest", 3000) {
                    chosen_exe = t.exe_path.clone();
                    client_opt = Some(c);
                    break;
                }
            }
        }
        let mut c = client_opt.expect("Expected at least one free open MT5 terminal pipe");
        println!("Connected NativeBridge to: {chosen_exe}");

        c.verify_health().expect("verify_health");
        let acct = c.fetch_account_info().expect("fetch_account_info");
        let term = c.fetch_terminal_info().expect("fetch_terminal_info");
        println!(
            "Account login={}, company={}, trade_allowed={} (term={}), balance={:.2}",
            acct.login, acct.company, acct.trade_allowed, term.trade_allowed, acct.balance
        );
        assert!(term.connected);
        assert!(term.trade_allowed, "Algo Trading must be enabled for trade tests");
        assert!(acct.trade_allowed, "Account trade_allowed must be true");

        let syms = c.list_symbols().expect("list_symbols");
        assert!(!syms.is_empty());
        let btc = resolve_symbol_for_account("BTCUSD", &syms);
        println!("Resolved BTCUSD -> {btc}");
        c.symbol_select(&btc, true).expect("symbol_select");

        let si = c.symbol_info(&btc).expect("symbol_info");
        let tick = c.symbol_tick(&btc).expect("symbol_tick");
        println!("Symbol info: digits={}, point={}, vol_min={}, bid={}, ask={}", si.digits, si.point, si.volume_min, tick.bid, tick.ask);
        assert!(tick.bid > 0.0 && tick.ask > 0.0);

        let (maj, bld) = c.version();
        assert_eq!(maj, 5);
        assert!(bld > 0);
        assert_eq!(c.last_error().0, 0);

        let sym_total = c.symbols_total().expect("symbols_total");
        let pos_total = c.positions_total().expect("positions_total");
        let ord_total = c.orders_total().expect("orders_total");
        println!("version=({maj}, {bld}), totals: syms={sym_total}, pos={pos_total}, ord={ord_total}");

        let rates = c.copy_rates_from_pos(&btc, timeframe_to_mt5_code("M1"), 0, 20).expect("copy_rates_from_pos");
        println!("copy_rates_from_pos(M1, 20) -> {} bars, latest close={}", rates.len(), rates.last().map(|b| b.close).unwrap_or(0.0));
        assert!(!rates.is_empty());

        let last_t = rates.last().unwrap().time;
        let first_t = rates.first().unwrap().time;
        let rates_from = c.copy_rates_from(&btc, timeframe_to_mt5_code("M1"), last_t, 5).expect("copy_rates_from");
        let rates_range = c.copy_rates_range(&btc, timeframe_to_mt5_code("M1"), first_t, last_t).expect("copy_rates_range");
        assert_eq!(rates_from.len(), 5);
        assert!(!rates_range.is_empty());

        let est_margin = c.order_calc_margin(&btc, si.volume_min, tick.ask).expect("order_calc_margin");
        let est_profit = c.order_calc_profit(&btc, true, si.volume_min, tick.ask, tick.ask + 100.0).expect("order_calc_profit");
        let chk = c.order_check(&btc, si.volume_min, tick.ask).expect("order_check");
        println!("order_calc_margin={est_margin:.2}, order_calc_profit(+100)={est_profit:.2}, order_check={} ({})", chk.retcode, chk.comment);
        assert_eq!(chk.retcode, 0);

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let deals = c.fetch_history_deals_limited(now - 7 * 86400, now + 3600, 50).expect("fetch_history_deals_limited");
        let h_orders = c.fetch_history_orders_range(now - 7 * 86400, now + 3600).expect("fetch_history_orders_range");
        let deals_tot = c.history_deals_total(now - 7 * 86400, now + 3600).expect("history_deals_total");
        let orders_tot = c.history_orders_total(now - 7 * 86400, now + 3600).expect("history_orders_total");
        println!("History (7d): {} deals (total={deals_tot}), {} orders (total={orders_tot})", deals.len(), h_orders.len());
        if let Some(d0) = deals.first() {
            assert!(c.fetch_history_deal_by_ticket(d0.ticket as i64).expect("deal_by_ticket").is_some());
            assert!(!c.fetch_history_deals_by_position(now - 7 * 86400, now + 3600, d0.position_id).expect("deals_by_pos").is_empty());
        }
        if let Some(o0) = h_orders.first() {
            assert!(c.fetch_history_order_by_ticket(o0.ticket as i64).expect("order_by_ticket").is_some());
            if let Some(d0) = deals.first() {
                let _ = c.fetch_history_orders_by_position(now - 7 * 86400, now + 3600, d0.position_id).expect("orders_by_pos");
            }
        }

        // 1. Pending Buy Limit lifecycle (far below market so it does not fill)
        let lim_p1 = round_to_digits(tick.bid * 0.50, si.digits);
        let lim_sl1 = round_to_digits(tick.bid * 0.40, si.digits);
        let lim_tp1 = round_to_digits(tick.bid * 0.70, si.digits);
        let p_res = c.place_pending(&btc, ORDER_TYPE_BUY_LIMIT, si.volume_min, lim_p1, lim_sl1, lim_tp1, 0, "AMUI:TEST_LIM");
        println!("place_pending -> ok={}, retcode={}, order={}, msg={}, err={}", p_res.ok, p_res.retcode, p_res.order, p_res.ret_comment, p_res.error);
        assert!(p_res.ok, "place_pending failed: {:?}", p_res);

        let orders = c.fetch_orders_all().expect("fetch_orders_all");
        assert!(orders.iter().any(|o| o.ticket == p_res.order), "pending order not found in fetch_orders_all");
        assert!(c.fetch_orders_by_symbol(&btc).expect("orders_by_sym").iter().any(|o| o.ticket == p_res.order));
        assert!(c.fetch_order_by_ticket(p_res.order).expect("order_by_ticket").is_some());

        let lim_p2 = round_to_digits(tick.bid * 0.52, si.digits);
        let lim_sl2 = round_to_digits(tick.bid * 0.42, si.digits);
        let lim_tp2 = round_to_digits(tick.bid * 0.72, si.digits);
        let m_res = c.modify_pending(p_res.order, &btc, lim_p2, lim_sl2, lim_tp2);
        println!("modify_pending -> ok={}, retcode={}, msg={}, err={}", m_res.ok, m_res.retcode, m_res.ret_comment, m_res.error);
        assert!(m_res.ok, "modify_pending failed: {:?}", m_res);

        let c_res = c.cancel_pending(p_res.order);
        println!("cancel_pending -> ok={}, retcode={}, msg={}, err={}", c_res.ok, c_res.retcode, c_res.ret_comment, c_res.error);
        assert!(c_res.ok, "cancel_pending failed: {:?}", c_res);
        let orders_after = c.fetch_orders_all().expect("fetch_orders_all after cancel");
        assert!(!orders_after.iter().any(|o| o.ticket == p_res.order), "cancelled order still present");

        // 2. Market Buy + modify SL/TP + close lifecycle
        let o_res = c.open_market(&btc, POS_TYPE_BUY, si.volume_min, 0.0, 0.0, 20, 0, "AMUI:TEST_MKT");
        println!("open_market -> ok={}, retcode={}, order={}, deal={}, pos_id={}, msg={}, err={}", o_res.ok, o_res.retcode, o_res.order, o_res.deal, o_res.pos_id, o_res.ret_comment, o_res.error);
        assert!(o_res.ok, "open_market failed: {:?}", o_res);

        let pos_list = c.fetch_positions_by_symbol(&btc).expect("fetch_positions_by_symbol");
        let pos = pos_list
            .iter()
            .find(|p| p.ticket == o_res.pos_id || p.comment == "AMUI:TEST_MKT" || p.ticket == o_res.order)
            .or_else(|| pos_list.first())
            .expect("opened position not found")
            .clone();
        let fetched_by_t = c.fetch_position_by_ticket(pos.ticket).expect("fetch_position_by_ticket");
        assert!(fetched_by_t.is_some());

        let mkt_sl = round_to_digits(pos.current_price * 0.80, si.digits);
        let mkt_tp = round_to_digits(pos.current_price * 1.20, si.digits);
        let sltp_res = c.modify_sltp(pos.ticket, &btc, mkt_sl, mkt_tp);
        println!("modify_sltp -> ok={}, retcode={}, msg={}, err={}", sltp_res.ok, sltp_res.retcode, sltp_res.ret_comment, sltp_res.error);
        assert!(sltp_res.ok, "modify_sltp failed: {:?}", sltp_res);

        let close_res = c.close_position(pos.ticket, &btc, POS_TYPE_BUY, pos.volume, 20, 0);
        println!("close_position -> ok={}, retcode={}, msg={}, err={}", close_res.ok, close_res.retcode, close_res.ret_comment, close_res.error);
        assert!(close_res.ok, "close_position failed: {:?}", close_res);
    }
}
