use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::protocol::{
    ActiveBridge, BarItem, BridgeMode, HistoryDealItem, HistoryOrderItem, TickItem,
};
use crate::worker::{resolve_worker_script_path, spawn_python_script};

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
}

impl DirectMt5Client {
    #[cfg(windows)]
    pub fn connect_existing(terminal_path: &str, role: &str, timeout_ms: u64) -> Result<Self, String> {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_PIPE_BUSY, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING};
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
                    0,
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
                return Err(format!("[{}] MT5 terminal pipe not open ({})", role, pipe_name));
            }
            h
        };

        let mut client = Self {
            role: role.to_string(),
            pipe: Some(PipeHandle(handle)),
            terminal_build: 0,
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

        Ok(client)
    }

    #[cfg(not(windows))]
    pub fn connect_existing(_terminal_path: &str, role: &str, _timeout_ms: u64) -> Result<Self, String> {
        Err(format!("[{}] Direct MT5 Named Pipes require Windows", role))
    }

    #[cfg(windows)]
    fn write_all_pipe(handle: windows_sys::Win32::Foundation::HANDLE, mut data: &[u8]) -> Result<(), String> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::Storage::FileSystem::WriteFile;

        while !data.is_empty() {
            let chunk = &data[..data.len().min(0x4000)];
            let mut written: u32 = 0;
            let ok = unsafe {
                WriteFile(
                    handle,
                    chunk.as_ptr(),
                    chunk.len() as u32,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 || written == 0 {
                let err = unsafe { GetLastError() };
                return Err(format!("Pipe WriteFile failed (Win32 error {})", err));
            }
            data = &data[written as usize..];
        }
        Ok(())
    }

    #[cfg(windows)]
    fn read_exact_pipe(handle: windows_sys::Win32::Foundation::HANDLE, dst: &mut [u8]) -> Result<(), String> {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::Storage::FileSystem::ReadFile;

        let mut offset = 0usize;
        while offset < dst.len() {
            let remain = &mut dst[offset..];
            let chunk_len = remain.len().min(0x1_0000) as u32;
            let mut read: u32 = 0;
            let ok = unsafe {
                ReadFile(
                    handle,
                    remain.as_mut_ptr(),
                    chunk_len,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 || read == 0 {
                let err = unsafe { GetLastError() };
                return Err(format!("Pipe ReadFile failed (Win32 error {})", err));
            }
            offset += read as usize;
        }
        Ok(())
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

        if let Err(e) = Self::write_all_pipe(handle, &frame) {
            self.pipe = None;
            return Err(format!("[{}] {}", self.role, e));
        }

        let mut len_buf = [0u8; 4];
        if let Err(e) = Self::read_exact_pipe(handle, &mut len_buf) {
            self.pipe = None;
            return Err(format!("[{}] {}", self.role, e));
        }
        let resp_len = u32::from_le_bytes(len_buf) as usize;
        if resp_len < 8 || resp_len > 64 * 1024 * 1024 {
            self.pipe = None;
            return Err(format!("[{}] Invalid pipe frame length: {}", self.role, resp_len));
        }

        let mut resp = vec![0u8; resp_len];
        if let Err(e) = Self::read_exact_pipe(handle, &mut resp) {
            self.pipe = None;
            return Err(format!("[{}] {}", self.role, e));
        }

        let resp_cmd = read_u32_le(&resp, 0);
        let status = read_i32_le(&resp, 4);
        let payload = resp[8..].to_vec();
        Ok((resp_cmd, status, payload))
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
        let _ = self.symbol_select(symbol, true);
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
            ok: success && extra_err.is_empty(),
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

/// Fallback single-terminal MetaTrader5 RPC client backed by `mt5_worker.py --rpc`.
pub struct PythonPipeClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl PythonPipeClient {
    pub fn connect(exe_path: &str, timeout_ms: u64) -> Result<Self, String> {
        let script = resolve_worker_script_path()
            .map_err(|e| format!("resolve mt5_worker.py: {e}"))?;
        let timeout_s = timeout_ms.max(2_000).to_string();
        let mut args = vec!["--rpc", "--timeout", &timeout_s];
        if !exe_path.trim().is_empty() {
            args.push("--path");
            args.push(exe_path);
        }
        let mut child = spawn_python_script(&script, &args)
            .map_err(|e| format!("spawn Python RPC worker: {e}"))?;
        let stdin = child.stdin.take().ok_or("missing python rpc stdin")?;
        let stdout_raw = child.stdout.take().ok_or("missing python rpc stdout")?;
        if let Some(mut stderr_raw) = child.stderr.take() {
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut stderr_raw, &mut std::io::sink());
            });
        }
        let mut stdout = BufReader::new(stdout_raw);

        let mut ready_line = String::new();
        let n = stdout
            .read_line(&mut ready_line)
            .map_err(|e| format!("read Python RPC ready: {e}"))?;
        if n == 0 {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Python RPC exited before ready".to_string());
        }
        let ready_val: Value = serde_json::from_str(ready_line.trim())
            .map_err(|e| format!("invalid Python RPC ready JSON: {e}"))?;
        if !ready_val.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            let err = ready_val
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Python RPC failed to initialize MT5");
            let _ = child.kill();
            let _ = child.wait();
            return Err(err.to_string());
        }

        Ok(Self { child, stdin, stdout })
    }

    fn rpc_call(&mut self, payload: Value) -> Result<Value, String> {
        let line = payload.to_string() + "\n";
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("Python RPC write failed: {e}"))?;
        let mut resp = String::new();
        let n = self
            .stdout
            .read_line(&mut resp)
            .map_err(|e| format!("Python RPC read failed: {e}"))?;
        if n == 0 {
            return Err("Python RPC closed pipe unexpectedly".to_string());
        }
        serde_json::from_str(resp.trim())
            .map_err(|e| format!("Python RPC JSON decode failed: {e}"))
    }

    fn rpc_checked(&mut self, payload: Value) -> Result<Value, String> {
        let v = self.rpc_call(payload)?;
        if v.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            Ok(v)
        } else {
            Err(v
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Python RPC call failed")
                .to_string())
        }
    }

    fn decode_positions_orders(v: &Value) -> (Vec<PipePosition>, Vec<PipeOrder>) {
        let positions = v["positions"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| PipePosition {
                pos_id: p["pos_id"].as_i64().unwrap_or(0),
                ticket: p["ticket"].as_i64().unwrap_or(0),
                symbol: p["symbol"].as_str().unwrap_or("").to_string(),
                pos_type: p["pos_type"].as_i64().unwrap_or(0) as i32,
                volume: p["volume"].as_f64().unwrap_or(0.0),
                open_price: p["open_price"].as_f64().unwrap_or(0.0),
                current_price: p["current_price"].as_f64().unwrap_or(0.0),
                sl: p["sl"].as_f64().unwrap_or(0.0),
                tp: p["tp"].as_f64().unwrap_or(0.0),
                swap: p["swap"].as_f64().unwrap_or(0.0),
                profit: p["profit"].as_f64().unwrap_or(0.0),
                open_time: p["open_time"].as_i64().unwrap_or(0),
                magic: p["magic"].as_i64().unwrap_or(0),
                comment: p["comment"].as_str().unwrap_or("").to_string(),
            })
            .collect();
        let orders = v["orders"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| PipeOrder {
                ticket: o["ticket"].as_i64().unwrap_or(0),
                symbol: o["symbol"].as_str().unwrap_or("").to_string(),
                ord_type: o["ord_type"].as_i64().unwrap_or(0) as i32,
                volume: o["volume"].as_f64().unwrap_or(0.0),
                open_price: o["open_price"].as_f64().unwrap_or(0.0),
                sl: o["sl"].as_f64().unwrap_or(0.0),
                tp: o["tp"].as_f64().unwrap_or(0.0),
                setup_time: o["setup_time"].as_i64().unwrap_or(0),
                expiration: o["expiration"].as_i64().unwrap_or(0),
                magic: o["magic"].as_i64().unwrap_or(0),
                comment: o["comment"].as_str().unwrap_or("").to_string(),
            })
            .collect();
        (positions, orders)
    }

    pub fn positions_orders(&mut self) -> Result<(Vec<PipePosition>, Vec<PipeOrder>), String> {
        let v = self.rpc_checked(json!({ "op": "positions_orders" }))?;
        Ok(Self::decode_positions_orders(&v))
    }

    pub fn snapshot(&mut self) -> Result<(PipeAccountInfo, PipeTerminalInfo, Vec<PipePosition>, Vec<PipeOrder>), String> {
        let v = self.rpc_checked(json!({ "op": "snapshot" }))?;
        let a = &v["account"];
        let acct = PipeAccountInfo {
            login: a["login"].as_i64().unwrap_or(0),
            balance: a["balance"].as_f64().unwrap_or(0.0),
            equity: a["equity"].as_f64().unwrap_or(0.0),
            margin: a["margin"].as_f64().unwrap_or(0.0),
            margin_free: a["margin_free"].as_f64().unwrap_or(0.0),
            profit: a["profit"].as_f64().unwrap_or(0.0),
            leverage: a["leverage"].as_i64().unwrap_or(0),
            currency: a["currency"].as_str().unwrap_or("USD").to_string(),
            company: a["company"].as_str().unwrap_or("").to_string(),
            trade_allowed: a["trade_allowed"].as_bool().unwrap_or(false),
        };
        let t = &v["terminal"];
        let term = PipeTerminalInfo {
            connected: t["connected"].as_bool().unwrap_or(false),
            trade_allowed: t["trade_allowed"].as_bool().unwrap_or(false),
            path: t["path"].as_str().unwrap_or("").to_string(),
            data_path: t["data_path"].as_str().unwrap_or("").to_string(),
        };
        let (positions, orders) = Self::decode_positions_orders(&v);
        Ok((acct, term, positions, orders))
    }

    pub fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        let v = self.rpc_checked(json!({ "op": "list_symbols" }))?;
        Ok(v["symbols"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_string))
            .collect())
    }

    pub fn symbol_info(&mut self, symbol: &str) -> Result<PipeSymbolInfo, String> {
        let v = self.rpc_checked(json!({ "op": "symbol_info", "symbol": symbol }))?;
        let s = &v["symbol"];
        Ok(PipeSymbolInfo {
            name: s["name"].as_str().unwrap_or(symbol).to_string(),
            digits: s["digits"].as_i64().unwrap_or(5) as i32,
            point: s["point"].as_f64().unwrap_or(0.0),
            tick_value: s["tick_value"].as_f64().unwrap_or(0.0),
            tick_size: s["tick_size"].as_f64().unwrap_or(0.0),
            volume_min: s["volume_min"].as_f64().unwrap_or(0.01),
            volume_max: s["volume_max"].as_f64().unwrap_or(100.0),
            volume_step: s["volume_step"].as_f64().unwrap_or(0.01),
            filling_mode: s["filling_mode"].as_i64().unwrap_or(0) as i32,
            bid: s["bid"].as_f64().unwrap_or(0.0),
            ask: s["ask"].as_f64().unwrap_or(0.0),
            tick_time: s["tick_time"].as_i64().unwrap_or(0),
        })
    }

    pub fn symbol_tick(&mut self, symbol: &str) -> Result<TickItem, String> {
        let v = self.rpc_checked(json!({ "op": "symbol_tick", "symbol": symbol }))?;
        let t = &v["tick"];
        Ok(TickItem {
            symbol: t["symbol"].as_str().unwrap_or(symbol).to_string(),
            bid: t["bid"].as_f64().unwrap_or(0.0),
            ask: t["ask"].as_f64().unwrap_or(0.0),
            last: t["last"].as_f64().unwrap_or(0.0),
            volume: t["volume"].as_u64().unwrap_or(0),
            time_msc: t["time_msc"].as_i64().unwrap_or(0),
        })
    }

    fn rpc_trade(&mut self, payload: Value) -> PipeTradeResult {
        match self.rpc_call(payload) {
            Ok(v) => PipeTradeResult {
                ok: v["ok"].as_bool().unwrap_or(false),
                retcode: v["retcode"].as_i64().unwrap_or(0) as i32,
                ret_comment: v["ret_comment"].as_str().unwrap_or("").to_string(),
                error: v["error"].as_str().unwrap_or("").to_string(),
                pos_id: v["pos_id"].as_i64().unwrap_or(0),
                order: v["order"].as_i64().unwrap_or(0),
                sl: v["sl"].as_f64().unwrap_or(0.0),
                tp: v["tp"].as_f64().unwrap_or(0.0),
                ..Default::default()
            },
            Err(e) => PipeTradeResult { error: e, ..Default::default() },
        }
    }
}

impl Drop for PythonPipeClient {
    fn drop(&mut self) {
        let _ = self.stdin.write_all(b"{\"op\":\"shutdown\"}\n");
        let _ = self.stdin.flush();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Unified MT5 client: Native Rust Named Pipe (`DirectMt5Client`) or Python RPC fallback (`PythonPipeClient`).
pub enum AnyMt5Client {
    Rust(DirectMt5Client),
    Python(PythonPipeClient),
}

impl AnyMt5Client {
    pub fn fetch_snapshot(
        &mut self,
    ) -> Result<(PipeAccountInfo, bool, Vec<PipePosition>, Vec<PipeOrder>), String> {
        match self {
            AnyMt5Client::Rust(c) => {
                let a = c.fetch_account_info()?;
                let term = c.fetch_terminal_info()?;
                let pos = c.fetch_positions_all()?;
                let ord = c.fetch_orders_all()?;
                Ok((a, term.trade_allowed, pos, ord))
            }
            AnyMt5Client::Python(p) => {
                let (a, term, pos, ord) = p.snapshot()?;
                Ok((a, term.trade_allowed, pos, ord))
            }
        }
    }

    pub fn fetch_positions_orders(&mut self) -> Result<(Vec<PipePosition>, Vec<PipeOrder>), String> {
        match self {
            AnyMt5Client::Rust(c) => {
                let pos = c.fetch_positions_all()?;
                let ord = c.fetch_orders_all()?;
                Ok((pos, ord))
            }
            AnyMt5Client::Python(p) => p.positions_orders(),
        }
    }

    pub fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        match self {
            AnyMt5Client::Rust(c) => c.list_symbols(),
            AnyMt5Client::Python(p) => p.list_symbols(),
        }
    }

    pub fn symbol_info(&mut self, symbol: &str) -> Result<PipeSymbolInfo, String> {
        match self {
            AnyMt5Client::Rust(c) => c.symbol_info(symbol),
            AnyMt5Client::Python(p) => p.symbol_info(symbol),
        }
    }

    #[allow(dead_code)]
    pub fn symbol_tick(&mut self, symbol: &str) -> Result<TickItem, String> {
        match self {
            AnyMt5Client::Rust(c) => c.symbol_tick(symbol),
            AnyMt5Client::Python(p) => p.symbol_tick(symbol),
        }
    }

    pub fn copy_rates_from_pos(
        &mut self,
        symbol: &str,
        tf_code: u32,
        start_pos: u32,
        count: u32,
    ) -> Result<Vec<BarItem>, String> {
        match self {
            AnyMt5Client::Rust(c) => c.copy_rates_from_pos(symbol, tf_code, start_pos, count),
            AnyMt5Client::Python(_) => Ok(Vec::new()),
        }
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
        match self {
            AnyMt5Client::Rust(c) => {
                c.open_market(symbol, pos_type, volume, sl, tp, deviation, magic, comment)
            }
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "open_market",
                "symbol": symbol,
                "pos_type": pos_type,
                "volume": volume,
                "sl": sl,
                "tp": tp,
                "deviation": deviation,
                "magic": magic,
                "comment": comment,
            })),
        }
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
        match self {
            AnyMt5Client::Rust(c) => {
                c.place_pending(symbol, ord_type, volume, price, sl, tp, magic, comment)
            }
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "place_pending",
                "symbol": symbol,
                "ord_type": ord_type,
                "volume": volume,
                "price": price,
                "sl": sl,
                "tp": tp,
                "magic": magic,
                "comment": comment,
            })),
        }
    }

    pub fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> PipeTradeResult {
        match self {
            AnyMt5Client::Rust(c) => c.modify_sltp(position_ticket, symbol, sl, tp),
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "modify_sltp",
                "ticket": position_ticket,
                "symbol": symbol,
                "sl": sl,
                "tp": tp,
            })),
        }
    }

    pub fn modify_sltp_with_digits(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        sl: f64,
        tp: f64,
        digits: i32,
    ) -> PipeTradeResult {
        match self {
            AnyMt5Client::Rust(c) => {
                c.modify_sltp_with_digits(position_ticket, symbol, sl, tp, digits)
            }
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "modify_sltp",
                "ticket": position_ticket,
                "symbol": symbol,
                "sl": sl,
                "tp": tp,
                "digits": digits,
            })),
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
        match self {
            AnyMt5Client::Rust(c) => c.modify_pending(order_ticket, symbol, price, sl, tp),
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "modify_pending",
                "ticket": order_ticket,
                "symbol": symbol,
                "price": price,
                "sl": sl,
                "tp": tp,
            })),
        }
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
        match self {
            AnyMt5Client::Rust(c) => {
                c.modify_pending_with_digits(order_ticket, symbol, price, sl, tp, digits)
            }
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "modify_pending",
                "ticket": order_ticket,
                "symbol": symbol,
                "price": price,
                "sl": sl,
                "tp": tp,
                "digits": digits,
            })),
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
        match self {
            AnyMt5Client::Rust(c) => {
                c.close_position(position_ticket, symbol, pos_type, volume, deviation, magic)
            }
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "close_position",
                "ticket": position_ticket,
                "symbol": symbol,
                "pos_type": pos_type,
                "volume": volume,
                "deviation": deviation,
                "magic": magic,
            })),
        }
    }

    pub fn cancel_pending(&mut self, order_ticket: i64) -> PipeTradeResult {
        match self {
            AnyMt5Client::Rust(c) => c.cancel_pending(order_ticket),
            AnyMt5Client::Python(p) => p.rpc_trade(json!({
                "op": "cancel_pending",
                "ticket": order_ticket,
            })),
        }
    }
}

/// Core bridge selection policy: try Rust Native first in `Auto`, falling back to Python on error.
pub fn select_bridge<T, F1, F2, L>(
    mode: BridgeMode,
    mut try_rust: F1,
    mut try_python: F2,
    mut log: L,
) -> Result<(T, ActiveBridge), String>
where
    F1: FnMut() -> Result<T, String>,
    F2: FnMut() -> Result<T, String>,
    L: FnMut(String),
{
    match mode {
        BridgeMode::NativeBridge => {
            log("Bridge mode NativeBridge: connecting native Rust named pipe...".to_string());
            let v = try_rust()?;
            Ok((v, ActiveBridge::Rust))
        }
        BridgeMode::PythonOnly => {
            log("Bridge mode PythonOnly: connecting Python MetaTrader5 RPC...".to_string());
            let v = try_python()?;
            Ok((v, ActiveBridge::Python))
        }
        BridgeMode::Auto => {
            log("Bridge mode Auto: probing native Rust named pipe...".to_string());
            match try_rust() {
                Ok(v) => Ok((v, ActiveBridge::Rust)),
                Err(rust_err) => {
                    log(format!(
                        "Native Rust pipe failed ({rust_err}); falling back to Python MetaTrader5..."
                    ));
                    match try_python() {
                        Ok(v) => Ok((v, ActiveBridge::PythonFallback)),
                        Err(py_err) => Err(format!(
                            "Rust pipe failed ({rust_err}); Python fallback failed ({py_err})"
                        )),
                    }
                }
            }
        }
    }
}

pub fn connect_slot_with_fallback(
    mode: BridgeMode,
    exe_path: &str,
    role: &str,
    timeout_ms: u64,
    log: &mut dyn FnMut(String),
) -> Result<(AnyMt5Client, ActiveBridge), String> {
    select_bridge(
        mode,
        || {
            let mut client = DirectMt5Client::connect_existing(exe_path, role, timeout_ms)?;
            client.verify_health()?;
            Ok(AnyMt5Client::Rust(client))
        },
        || {
            let py = PythonPipeClient::connect(exe_path, timeout_ms)?;
            Ok(AnyMt5Client::Python(py))
        },
        log,
    )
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
    fn select_bridge_tries_rust_first_and_falls_back_to_python() {
        let mut logs = Vec::new();
        let mut py_called = false;
        let (val, active) = select_bridge(
            BridgeMode::Auto,
            || Ok("rust-ok"),
            || {
                py_called = true;
                Ok("py-ok")
            },
            |m| logs.push(m),
        )
        .unwrap();
        assert_eq!(val, "rust-ok");
        assert_eq!(active, ActiveBridge::Rust);
        assert!(!py_called);

        logs.clear();
        let (val2, active2) = select_bridge(
            BridgeMode::Auto,
            || Err("health failed".to_string()),
            || Ok("py-fallback"),
            |m| logs.push(m),
        )
        .unwrap();
        assert_eq!(val2, "py-fallback");
        assert_eq!(active2, ActiveBridge::PythonFallback);
        assert!(logs.iter().any(|l| l.contains("falling back to Python")));

        assert!(select_bridge::<&str, _, _, _>(
            BridgeMode::NativeBridge,
            || Err("no pipe".to_string()),
            || panic!("Python must not be called in NativeBridge"),
            |_| {},
        )
        .is_err());

        let (val3, active3) = select_bridge(
            BridgeMode::PythonOnly,
            || panic!("Rust must not be called in PythonOnly"),
            || Ok("py-only"),
            |_| {},
        )
        .unwrap();
        assert_eq!(val3, "py-only");
        assert_eq!(active3, ActiveBridge::Python);
    }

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
}
