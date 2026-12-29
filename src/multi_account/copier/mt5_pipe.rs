use crate::multi_account::copier::types::{
    AccountInfo, ActiveBridge, BridgeMode, CopierConfig, Order, Position, SymbolInfo, TerminalInfo,
    POS_TYPE_BUY,
};
use crate::multi_account::copier::worker::{
    resolve_worker_script, Mt5Worker, SnapshotResponse, SubprocessMt5Worker, TradeResult,
};
use std::thread;
use std::time::{Duration, Instant};

const CMD_HANDSHAKE_REQ: u32 = 4;
const CMD_HANDSHAKE_RESP: u32 = 4;
const CMD_WAIT_READY: u32 = 0x6d;
const CMD_POSITIONS_ALL: u32 = 0x79;
const CMD_POSITIONS_SYMBOL: u32 = 0x7a;
const CMD_POSITIONS_TICKET: u32 = 0x7b;
const CMD_ORDERS_ALL: u32 = 0x83;
const CMD_HISTORY_ORDER_TICKET: u32 = 0x8f;
const CMD_HISTORY_DEAL_TICKET: u32 = 0x99;
const CMD_ORDER_SEND: u32 = 0xa1;
const CMD_SYMBOL_INFO: u32 = 0xaa;
const CMD_SYMBOL_SELECT: u32 = 0xab;
const CMD_SYMBOL_TICK: u32 = 0xac;
const CMD_SYMBOLS_ALL: u32 = 0xae;
const CMD_TERMINAL_INFO: u32 = 0xb4;
const CMD_ACCOUNT_INFO: u32 = 0xbe;

/// Longest wait for one whole read; generous because order_send waits on the broker.
#[cfg(windows)]
const PIPE_READ_TIMEOUT: Duration = Duration::from_secs(30);

const STATUS_NOT_FOUND: i32 = -4;
const STATUS_AUTH_UNSUPPORTED: i32 = -7;
const STATUS_AUTO_TRADING_DISABLED: i32 = -8;

const TRADE_ACTION_DEAL: u32 = 1;
const TRADE_ACTION_PENDING: u32 = 5;
const TRADE_ACTION_SLTP: u32 = 6;
const TRADE_ACTION_MODIFY: u32 = 7;
const TRADE_ACTION_REMOVE: u32 = 8;

const ORDER_TYPE_BUY: u32 = 0;
const ORDER_TYPE_SELL: u32 = 1;

const ORDER_FILLING_FOK: u32 = 0;
const ORDER_FILLING_IOC: u32 = 1;
const ORDER_FILLING_RETURN: u32 = 2;

const ORDER_TIME_GTC: u32 = 0;
const ORDER_TIME_SPECIFIED: u32 = 2;

const TRADE_RETCODE_PLACED: i32 = 10008;
const TRADE_RETCODE_DONE: i32 = 10009;
const TRADE_RETCODE_DONE_PARTIAL: i32 = 10010;
const TRADE_RETCODE_INVALID_FILL: i32 = 10030;

const ACCOUNT_INFO_SIZE: usize = 0x353; // 851
const TERMINAL_INFO_SIZE: usize = 0xc5a; // 3162
const POSITION_SIZE: usize = 0x140; // 320
const ORDER_SIZE: usize = 0x154; // 340
const DEAL_SIZE: usize = 300;
const SYMBOL_INFO_SIZE: usize = 0xbb1; // 2993
const TICK_SIZE: usize = 0x3c; // 60
const TRADE_REQUEST_SIZE: usize = 0xe8; // 232
const TRADE_RESULT_SIZE: usize = 0x104; // 260

/// Pure-Rust FIPS 180-4 SHA-256 digest (used to derive the MT5 Named Pipe name).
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

/// Computes `\\.\pipe\MT5.Terminal.<UPPER_SHA256_HEX>` from a canonical final path string.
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

/// Resolves the canonical Win32 path via `GetFinalPathNameByHandleW`, lowercases via
/// `CharLowerBuffW`, and hashes UTF-16LE bytes with SHA-256, matching `_core.pyd` and `terminal64.exe`.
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

pub fn decode_account_info(buf: &[u8]) -> Result<AccountInfo, String> {
    if buf.len() < ACCOUNT_INFO_SIZE {
        return Err(format!("AccountInfo truncated: {} < {}", buf.len(), ACCOUNT_INFO_SIZE));
    }
    Ok(AccountInfo {
        login: read_u64_le(buf, 0x00) as i64,
        leverage: read_u32_le(buf, 0x0c) as i64,
        trade_allowed: buf[0x18] != 0,
        margin_mode: read_u32_le(buf, 0x1a) as i32,
        balance: read_f64_le(buf, 0x23),
        equity: read_f64_le(buf, 0x3b),
        margin_free: read_f64_le(buf, 0x4b),
        currency: decode_utf16_fixed(&buf[0x213..0x253]),
        company: decode_utf16_fixed(&buf[0x253..0x353]),
    })
}

pub fn decode_terminal_info(buf: &[u8]) -> Result<TerminalInfo, String> {
    if buf.len() < TERMINAL_INFO_SIZE {
        return Err(format!("TerminalInfo truncated: {} < {}", buf.len(), TERMINAL_INFO_SIZE));
    }
    Ok(TerminalInfo {
        connected: buf[0x06] != 0,
        trade_allowed: buf[0x08] != 0,
        path: decode_utf16_fixed(&buf[0x641..0x849]),
        data_path: decode_utf16_fixed(&buf[0x849..0xa51]),
    })
}

pub fn decode_position(buf: &[u8]) -> Result<Position, String> {
    if buf.len() < POSITION_SIZE {
        return Err(format!("Position truncated: {} < {}", buf.len(), POSITION_SIZE));
    }
    Ok(Position {
        ticket: read_u64_le(buf, 0x00) as i64,
        open_time: read_i64_le(buf, 0x08),
        pos_type: read_u32_le(buf, 0x28) as i32,
        magic: read_u64_le(buf, 0x2c) as i64,
        pos_id: read_u64_le(buf, 0x34) as i64,
        volume: read_f64_le(buf, 0x40),
        open_price: read_f64_le(buf, 0x48),
        sl: read_f64_le(buf, 0x50),
        tp: read_f64_le(buf, 0x58),
        symbol: decode_utf16_fixed(&buf[0x80..0xc0]),
        comment: decode_utf16_fixed(&buf[0xc0..0x100]),
    })
}

pub fn decode_order(buf: &[u8]) -> Result<(Order, i64), String> {
    if buf.len() < ORDER_SIZE {
        return Err(format!("Order truncated: {} < {}", buf.len(), ORDER_SIZE));
    }
    let position_id = read_u64_le(buf, 0x48) as i64;
    let ord = Order {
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

pub fn decode_deal_position_id(buf: &[u8]) -> Result<i64, String> {
    if buf.len() < DEAL_SIZE {
        return Err(format!("TradeDeal truncated: {} < {}", buf.len(), DEAL_SIZE));
    }
    Ok(read_u64_le(buf, 0x30) as i64)
}

pub fn decode_symbol_name_only(buf: &[u8]) -> Result<String, String> {
    if buf.len() < SYMBOL_INFO_SIZE {
        return Err(format!("SymbolInfo truncated: {} < {}", buf.len(), SYMBOL_INFO_SIZE));
    }
    Ok(decode_utf16_fixed(&buf[0xb71..0xbb1]))
}

pub fn decode_symbol_and_tick(sym_buf: &[u8], tick_buf: &[u8]) -> Result<SymbolInfo, String> {
    if sym_buf.len() < SYMBOL_INFO_SIZE {
        return Err(format!("SymbolInfo truncated: {} < {}", sym_buf.len(), SYMBOL_INFO_SIZE));
    }
    if tick_buf.len() < TICK_SIZE {
        return Err(format!("Tick truncated: {} < {}", tick_buf.len(), TICK_SIZE));
    }
    Ok(SymbolInfo {
        name: decode_utf16_fixed(&sym_buf[0xb71..0xbb1]),
        digits: read_u32_le(sym_buf, 0x3f) as i32,
        filling_mode: read_i32_le(sym_buf, 0x7d),
        point: read_f64_le(sym_buf, 0xf9),
        volume_min: read_f64_le(sym_buf, 0x141),
        volume_max: read_f64_le(sym_buf, 0x149),
        volume_step: read_f64_le(sym_buf, 0x151),
        tick_time: read_i64_le(tick_buf, 0x00),
        bid: read_f64_le(tick_buf, 0x08),
        ask: read_f64_le(tick_buf, 0x10),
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

pub struct DirectMt5Worker {
    role: String,
    terminal_path: String,
    portable: bool,
    pipe: Option<PipeHandle>,
    pub init_account: AccountInfo,
    pub terminal_build: u32,
}

impl DirectMt5Worker {
    #[cfg(windows)]
    pub fn connect(
        terminal_path: &str,
        portable: bool,
        role: &str,
        timeout_ms: u64,
    ) -> Result<Self, String> {
        use windows_sys::Win32::Foundation::{
            CloseHandle, GetLastError, ERROR_PIPE_BUSY, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, OPEN_EXISTING,
        };
        use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
        use windows_sys::Win32::System::Threading::{
            CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
        };

        let pipe_name = resolve_mt5_pipe_name(terminal_path)?;
        let pipe_wide = to_wide_null(&pipe_name);
        let access: u32 = 0xC000_0000; // GENERIC_READ | GENERIC_WRITE

        let try_open_pipe = || -> Option<windows_sys::Win32::Foundation::HANDLE> {
            unsafe {
                let mut h = CreateFileW(
                    pipe_wide.as_ptr(),
                    access,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                );
                if h == INVALID_HANDLE_VALUE {
                    if GetLastError() == ERROR_PIPE_BUSY && WaitNamedPipeW(pipe_wide.as_ptr(), 5000) != 0
                    {
                        h = CreateFileW(
                            pipe_wide.as_ptr(),
                            access,
                            0,
                            std::ptr::null(),
                            OPEN_EXISTING,
                            0,
                            std::ptr::null_mut(),
                        );
                    }
                }
                if h == INVALID_HANDLE_VALUE || h.is_null() {
                    None
                } else {
                    Some(h)
                }
            }
        };

        let handle = match try_open_pipe() {
            Some(h) => h,
            None => {
                // Launch terminal64.exe if it isn't running yet (same as MetaTrader5.initialize)
                let exe_wide = to_wide_null(terminal_path.trim());
                let mut cmd_wide = if portable {
                    to_wide_null(&format!("\"{}\" /portable", terminal_path.trim()))
                } else {
                    Vec::new()
                };
                let cmd_ptr = if cmd_wide.is_empty() {
                    std::ptr::null_mut()
                } else {
                    cmd_wide.as_mut_ptr()
                };

                unsafe {
                    let mut si: STARTUPINFOW = std::mem::zeroed();
                    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
                    let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
                    let ok = CreateProcessW(
                        exe_wide.as_ptr(),
                        cmd_ptr,
                        std::ptr::null(),
                        std::ptr::null(),
                        0,
                        0,
                        std::ptr::null(),
                        std::ptr::null(),
                        &si,
                        &mut pi,
                    );
                    if ok == 0 {
                        let err = GetLastError();
                        return Err(format!(
                            "[{}] Failed to launch terminal '{}' (Win32 error {})",
                            role, terminal_path, err
                        ));
                    }
                    if !pi.hThread.is_null() {
                        CloseHandle(pi.hThread);
                    }
                    if !pi.hProcess.is_null() {
                        CloseHandle(pi.hProcess);
                    }
                }

                let start = Instant::now();
                let mut opened = None;
                while start.elapsed() < Duration::from_millis(timeout_ms.max(10_000)) {
                    if let Some(h) = try_open_pipe() {
                        opened = Some(h);
                        break;
                    }
                    thread::sleep(Duration::from_millis(300));
                }
                match opened {
                    Some(h) => h,
                    None => {
                        return Err(format!(
                            "[{}] Timed out waiting for MT5 Named Pipe ({})",
                            role, pipe_name
                        ));
                    }
                }
            }
        };

        let mut worker = Self {
            role: role.to_string(),
            terminal_path: terminal_path.to_string(),
            portable,
            pipe: Some(PipeHandle(handle)),
            init_account: AccountInfo::default(),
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

        let (resp_cmd, status, payload) = worker.exchange(&init_body)?;
        if resp_cmd != CMD_HANDSHAKE_RESP || status < 0 {
            return Err(format!(
                "[{}] MT5 handshake rejected (resp_cmd={}, status={})",
                role, resp_cmd, status
            ));
        }
        if payload.len() >= 4 {
            worker.terminal_build = read_u32_le(&payload, 0);
        }

        // Wait until terminal state == 2 via CMD_WAIT_READY (0x6d)
        let wait_start = Instant::now();
        loop {
            let (rc, st, pl) = worker.exchange(&CMD_WAIT_READY.to_le_bytes())?;
            if rc != CMD_WAIT_READY {
                return Err(format!("[{}] Unexpected ready response cmd {}", role, rc));
            }
            if st < 0 {
                return Err(format!("[{}] Terminal ready check error {}", role, st));
            }
            let state = if pl.len() >= 4 { read_u32_le(&pl, 0) } else { 0 };
            if state == 2 {
                break;
            }
            if state == 3 || wait_start.elapsed() >= Duration::from_millis(timeout_ms.max(10_000)) {
                return Err(format!(
                    "[{}] Terminal initialization timeout/failed (state={})",
                    role, state
                ));
            }
            thread::sleep(Duration::from_millis(100));
        }

        let acc = worker.fetch_account_info()?;
        let _term = worker.fetch_terminal_info()?;
        worker.init_account = acc;

        Ok(worker)
    }

    #[cfg(not(windows))]
    pub fn connect(
        _terminal_path: &str,
        _portable: bool,
        role: &str,
        _timeout_ms: u64,
    ) -> Result<Self, String> {
        Err(format!(
            "[{}] Direct MT5 Named Pipes are only supported on Windows",
            role
        ))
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
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;

        let start = Instant::now();
        let mut offset = 0usize;
        while offset < dst.len() {
            // ReadFile blocks forever on a frozen terminal, so only read what is already there.
            let mut avail: u32 = 0;
            let ok = unsafe {
                PeekNamedPipe(
                    handle,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut avail,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(format!("Pipe PeekNamedPipe failed (Win32 error {})", err));
            }
            if avail == 0 {
                if start.elapsed() >= PIPE_READ_TIMEOUT {
                    return Err("Pipe read timed out".to_string());
                }
                // Spin briefly for fast replies, then back off.
                if start.elapsed() < Duration::from_millis(2) {
                    thread::yield_now();
                } else {
                    thread::sleep(Duration::from_millis(1));
                }
                continue;
            }
            let remain = &mut dst[offset..];
            let chunk_len = remain.len().min(0x1_0000).min(avail as usize) as u32;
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
        // Every reply echoes its command id; anything else means the stream is out of step.
        if body.get(..4) != Some(&resp[..4]) {
            self.pipe = None;
            return Err(format!("[{}] Pipe stream desync (reply cmd {})", self.role, resp_cmd));
        }
        let payload = resp[8..].to_vec();
        Ok((resp_cmd, status, payload))
    }

    #[cfg(not(windows))]
    fn exchange(&mut self, _body: &[u8]) -> Result<(u32, i32, Vec<u8>), String> {
        Err(format!("[{}] Unsupported platform", self.role))
    }

    fn fetch_account_info(&mut self) -> Result<AccountInfo, String> {
        let (rc, st, pl) = self.exchange(&CMD_ACCOUNT_INFO.to_le_bytes())?;
        if rc != CMD_ACCOUNT_INFO || st < 0 {
            return Err(format!("account_info failed (cmd={}, status={})", rc, st));
        }
        decode_account_info(&pl)
    }

    fn fetch_terminal_info(&mut self) -> Result<TerminalInfo, String> {
        let (rc, st, pl) = self.exchange(&CMD_TERMINAL_INFO.to_le_bytes())?;
        if rc != CMD_TERMINAL_INFO || st < 0 {
            return Err(format!("terminal_info failed (cmd={}, status={})", rc, st));
        }
        decode_terminal_info(&pl)
    }

    fn fetch_positions_all(&mut self) -> Result<Vec<Position>, String> {
        let (rc, st, pl) = self.exchange(&CMD_POSITIONS_ALL.to_le_bytes())?;
        if rc != CMD_POSITIONS_ALL {
            return Err(format!("positions_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("positions_get failed (status={})", st));
        }
        if pl.len() < 4 {
            return Ok(Vec::new());
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let avail = records.len() / POSITION_SIZE;
        let n = count.min(avail);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_position(&records[i * POSITION_SIZE..(i + 1) * POSITION_SIZE])?);
        }
        Ok(out)
    }

    fn fetch_positions_by_symbol(&mut self, symbol: &str) -> Result<Vec<Position>, String> {
        let body = encode_string_arg_body(CMD_POSITIONS_SYMBOL, symbol);
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_POSITIONS_SYMBOL {
            return Err(format!("positions_get(symbol) unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("positions_get(symbol) failed (status={})", st));
        }
        if pl.len() < 4 {
            return Ok(Vec::new());
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let avail = records.len() / POSITION_SIZE;
        let n = count.min(avail);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_position(&records[i * POSITION_SIZE..(i + 1) * POSITION_SIZE])?);
        }
        Ok(out)
    }

    fn fetch_position_by_ticket(&mut self, ticket: i64) -> Result<Option<Position>, String> {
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

    fn fetch_orders_all(&mut self) -> Result<Vec<Order>, String> {
        let (rc, st, pl) = self.exchange(&CMD_ORDERS_ALL.to_le_bytes())?;
        if rc != CMD_ORDERS_ALL {
            return Err(format!("orders_get unexpected cmd {}", rc));
        }
        if st == STATUS_NOT_FOUND {
            return Ok(Vec::new());
        }
        if st < 0 {
            return Err(format!("orders_get failed (status={})", st));
        }
        if pl.len() < 4 {
            return Ok(Vec::new());
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let avail = records.len() / ORDER_SIZE;
        let n = count.min(avail);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (ord, _) = decode_order(&records[i * ORDER_SIZE..(i + 1) * ORDER_SIZE])?;
            out.push(ord);
        }
        Ok(out)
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

    fn symbol_select(&mut self, symbol: &str, enable: bool) -> Result<(), String> {
        let mut body = encode_string_arg_body(CMD_SYMBOL_SELECT, symbol);
        body.push(if enable { 1 } else { 0 });
        let (rc, st, _pl) = self.exchange(&body)?;
        if rc != CMD_SYMBOL_SELECT || st < 0 {
            return Err(format!("symbol_select failed for {} (status={})", symbol, st));
        }
        Ok(())
    }

    fn raw_symbol_and_tick(&mut self, symbol: &str) -> Result<SymbolInfo, String> {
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

    fn send_order_raw(&mut self, req: &WireTradeRequest) -> Result<WireTradeResult, String> {
        let mut body = Vec::with_capacity(4 + TRADE_REQUEST_SIZE);
        body.extend_from_slice(&CMD_ORDER_SEND.to_le_bytes());
        body.extend_from_slice(&req.encode());
        let (rc, st, pl) = self.exchange(&body)?;
        if rc != CMD_ORDER_SEND {
            return Err(format!("order_send unexpected cmd {}", rc));
        }
        if st == STATUS_AUTO_TRADING_DISABLED {
            return Err("Auto-Trading using API is disabled in Terminal (Algo Trading button)".to_string());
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

        for attempt in 0..3 {
            if deal_ticket > 0 {
                if let Some(pid) = self.fetch_history_deal_position_id(deal_ticket) {
                    if pid > 0 {
                        if let Ok(Some(pos)) = self.fetch_position_by_ticket(pid) {
                            return (pid, pos.sl, pos.tp);
                        }
                        return (pid, 0.0, 0.0);
                    }
                }
            }

            if order_ticket > 0 {
                if let Some(pid) = self.fetch_history_order_position_id(order_ticket) {
                    if pid > 0 {
                        if let Ok(Some(pos)) = self.fetch_position_by_ticket(pid) {
                            return (pid, pos.sl, pos.tp);
                        }
                        return (pid, 0.0, 0.0);
                    }
                }
                if let Ok(Some(pos)) = self.fetch_position_by_ticket(order_ticket) {
                    return (pos.pos_id, pos.sl, pos.tp);
                }
            }

            if let Ok(positions) = self.fetch_positions_by_symbol(symbol) {
                for pos in positions.iter().rev() {
                    let comment_matches = pos.comment == comment
                        || (!comment_prefix.is_empty() && pos.comment.starts_with(&comment_prefix));
                    if pos.magic == magic && comment_matches {
                        return (pos.pos_id, pos.sl, pos.tp);
                    }
                }
            }

            if attempt < 2 {
                thread::sleep(Duration::from_millis(15));
            }
        }

        (0, 0.0, 0.0)
    }
}

impl Mt5Worker for DirectMt5Worker {
    fn snapshot(&mut self) -> Result<SnapshotResponse, String> {
        let account = self.fetch_account_info()?;
        let terminal = self.fetch_terminal_info()?;
        let positions = self.fetch_positions_all()?;
        let orders = self.fetch_orders_all()?;
        Ok(SnapshotResponse {
            account,
            terminal,
            positions,
            orders,
        })
    }

    fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        let (rc, st, pl) = self.exchange(&CMD_SYMBOLS_ALL.to_le_bytes())?;
        if rc != CMD_SYMBOLS_ALL {
            return Err(format!("symbols_get unexpected cmd {}", rc));
        }
        if st < 0 || pl.len() < 4 {
            return Ok(Vec::new());
        }
        let count = read_u32_le(&pl, 0) as usize;
        let records = &pl[4..];
        let avail = records.len() / SYMBOL_INFO_SIZE;
        let n = count.min(avail);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(decode_symbol_name_only(
                &records[i * SYMBOL_INFO_SIZE..(i + 1) * SYMBOL_INFO_SIZE],
            )?);
        }
        Ok(out)
    }

    fn symbol_info(&mut self, symbol: &str) -> Result<SymbolInfo, String> {
        self.symbol_select(symbol, true)?;
        self.raw_symbol_and_tick(symbol)
    }

    fn open_market(
        &mut self,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        sl: f64,
        tp: f64,
        deviation: i32,
        magic: i64,
        comment: &str,
    ) -> TradeResult {
        let _ = self.symbol_select(symbol, true);
        let info = match self.raw_symbol_and_tick(symbol) {
            Ok(i) => i,
            Err(e) => {
                return TradeResult {
                    error: e,
                    ..Default::default()
                };
            }
        };

        let order_type = if pos_type == POS_TYPE_BUY {
            ORDER_TYPE_BUY
        } else {
            ORDER_TYPE_SELL
        };
        let price = if order_type == ORDER_TYPE_BUY {
            info.ask
        } else {
            info.bid
        };
        if price <= 0.0 {
            return TradeResult {
                error: format!("Zero quote price for {}", symbol),
                ..Default::default()
            };
        }

        let req = WireTradeRequest {
            action: TRADE_ACTION_DEAL,
            magic: magic as u64,
            symbol: symbol.to_string(),
            volume,
            price,
            sl: if sl > 0.0 { sl } else { 0.0 },
            tp: if tp > 0.0 { tp } else { 0.0 },
            deviation: deviation.max(0) as u64,
            order_type,
            type_time: ORDER_TIME_GTC,
            comment: comment.to_string(),
            ..Default::default()
        };

        match self.send_with_filling_fallback(&req, info.filling_mode) {
            Ok(res) => {
                let success =
                    res.retcode == TRADE_RETCODE_DONE || res.retcode == TRADE_RETCODE_DONE_PARTIAL;
                let (pos_id, live_sl, live_tp) = if success {
                    self.resolve_position_id(res.deal, res.order, symbol, magic, comment)
                } else {
                    (0, 0.0, 0.0)
                };
                TradeResult {
                    ok: success,
                    retcode: res.retcode,
                    ret_comment: res.comment,
                    error: String::new(),
                    pos_id,
                    order: res.order,
                    sl: live_sl,
                    tp: live_tp,
                }
            }
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }

    fn close_position(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        deviation: i32,
        magic: i64,
    ) -> TradeResult {
        let info = match self.raw_symbol_and_tick(symbol) {
            Ok(i) => i,
            Err(e) => {
                return TradeResult {
                    error: e,
                    ..Default::default()
                };
            }
        };

        let close_type = if pos_type == POS_TYPE_BUY {
            ORDER_TYPE_SELL
        } else {
            ORDER_TYPE_BUY
        };
        let price = if close_type == ORDER_TYPE_SELL {
            info.bid
        } else {
            info.ask
        };

        let req = WireTradeRequest {
            action: TRADE_ACTION_DEAL,
            position: position_ticket as u64,
            symbol: symbol.to_string(),
            volume,
            price,
            deviation: deviation.max(0) as u64,
            magic: magic as u64,
            order_type: close_type,
            type_time: ORDER_TIME_GTC,
            ..Default::default()
        };

        match self.send_with_filling_fallback(&req, info.filling_mode) {
            Ok(res) => TradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE || res.retcode == TRADE_RETCODE_DONE_PARTIAL,
                retcode: res.retcode,
                ret_comment: res.comment,
                ..Default::default()
            },
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }

    fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> TradeResult {
        let req = WireTradeRequest {
            action: TRADE_ACTION_SLTP,
            position: position_ticket as u64,
            symbol: symbol.to_string(),
            sl,
            tp,
            ..Default::default()
        };
        match self.send_order_raw(&req) {
            Ok(res) => TradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE,
                retcode: res.retcode,
                ret_comment: res.comment,
                ..Default::default()
            },
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }

    fn place_pending(
        &mut self,
        symbol: &str,
        ord_type: i32,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        expiration: i64,
        magic: i64,
        comment: &str,
    ) -> TradeResult {
        let _ = self.symbol_select(symbol, true);
        let info = match self.raw_symbol_and_tick(symbol) {
            Ok(i) => i,
            Err(e) => {
                return TradeResult {
                    error: e,
                    ..Default::default()
                };
            }
        };

        let req = WireTradeRequest {
            action: TRADE_ACTION_PENDING,
            symbol: symbol.to_string(),
            volume,
            price,
            sl: if sl > 0.0 { sl } else { 0.0 },
            tp: if tp > 0.0 { tp } else { 0.0 },
            order_type: ord_type as u32,
            type_time: if expiration > 0 {
                ORDER_TIME_SPECIFIED
            } else {
                ORDER_TIME_GTC
            },
            expiration: if expiration > 0 { expiration } else { 0 },
            magic: magic as u64,
            comment: comment.to_string(),
            ..Default::default()
        };

        match self.send_with_filling_fallback(&req, info.filling_mode) {
            Ok(res) => TradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE || res.retcode == TRADE_RETCODE_PLACED,
                retcode: res.retcode,
                ret_comment: res.comment,
                order: res.order,
                ..Default::default()
            },
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }

    fn modify_pending(
        &mut self,
        order_ticket: i64,
        price: f64,
        sl: f64,
        tp: f64,
        expiration: i64,
    ) -> TradeResult {
        let req = WireTradeRequest {
            action: TRADE_ACTION_MODIFY,
            order: order_ticket as u64,
            price,
            sl,
            tp,
            type_time: if expiration > 0 {
                ORDER_TIME_SPECIFIED
            } else {
                ORDER_TIME_GTC
            },
            expiration: if expiration > 0 { expiration } else { 0 },
            ..Default::default()
        };
        match self.send_order_raw(&req) {
            Ok(res) => TradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE,
                retcode: res.retcode,
                ret_comment: res.comment,
                ..Default::default()
            },
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }

    fn cancel_pending(&mut self, order_ticket: i64) -> TradeResult {
        let req = WireTradeRequest {
            action: TRADE_ACTION_REMOVE,
            order: order_ticket as u64,
            ..Default::default()
        };
        match self.send_order_raw(&req) {
            Ok(res) => TradeResult {
                ok: res.retcode == TRADE_RETCODE_DONE,
                retcode: res.retcode,
                ret_comment: res.comment,
                ..Default::default()
            },
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }

    fn shutdown(&mut self) {
        self.pipe = None;
    }
}

impl DirectMt5Worker {
    /// Verifies that the Rust Named Pipe protocol can read snapshot + symbols cleanly.
    pub fn verify_health(&mut self) -> Result<(), String> {
        let snap = self.snapshot()?;
        if snap.account.login <= 0 {
            return Err(format!(
                "[{}] Rust bridge check failed: account login is 0",
                self.role
            ));
        }
        if snap.terminal.path.trim().is_empty() {
            return Err(format!(
                "[{}] Rust bridge check failed: empty terminal path",
                self.role
            ));
        }
        let syms = self.list_symbols()?;
        if syms.is_empty() {
            return Err(format!(
                "[{}] Rust bridge check failed: empty symbols list",
                self.role
            ));
        }
        let info = self.symbol_info(&syms[0])?;
        if info.digits < 0 || info.point <= 0.0 {
            return Err(format!(
                "[{}] Rust bridge check failed: invalid symbol metrics for {}",
                self.role, syms[0]
            ));
        }
        Ok(())
    }
}

pub enum AnyMt5Worker {
    Rust(DirectMt5Worker),
    Python(SubprocessMt5Worker),
}

impl Mt5Worker for AnyMt5Worker {
    fn snapshot(&mut self) -> Result<SnapshotResponse, String> {
        match self {
            Self::Rust(w) => w.snapshot(),
            Self::Python(w) => w.snapshot(),
        }
    }

    fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        match self {
            Self::Rust(w) => w.list_symbols(),
            Self::Python(w) => w.list_symbols(),
        }
    }

    fn symbol_info(&mut self, symbol: &str) -> Result<SymbolInfo, String> {
        match self {
            Self::Rust(w) => w.symbol_info(symbol),
            Self::Python(w) => w.symbol_info(symbol),
        }
    }

    fn open_market(
        &mut self,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        sl: f64,
        tp: f64,
        deviation: i32,
        magic: i64,
        comment: &str,
    ) -> TradeResult {
        match self {
            Self::Rust(w) => w.open_market(symbol, pos_type, volume, sl, tp, deviation, magic, comment),
            Self::Python(w) => w.open_market(symbol, pos_type, volume, sl, tp, deviation, magic, comment),
        }
    }

    fn close_position(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        deviation: i32,
        magic: i64,
    ) -> TradeResult {
        match self {
            Self::Rust(w) => w.close_position(position_ticket, symbol, pos_type, volume, deviation, magic),
            Self::Python(w) => w.close_position(position_ticket, symbol, pos_type, volume, deviation, magic),
        }
    }

    fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> TradeResult {
        match self {
            Self::Rust(w) => w.modify_sltp(position_ticket, symbol, sl, tp),
            Self::Python(w) => w.modify_sltp(position_ticket, symbol, sl, tp),
        }
    }

    fn place_pending(
        &mut self,
        symbol: &str,
        ord_type: i32,
        volume: f64,
        price: f64,
        sl: f64,
        tp: f64,
        expiration: i64,
        magic: i64,
        comment: &str,
    ) -> TradeResult {
        match self {
            Self::Rust(w) => w.place_pending(symbol, ord_type, volume, price, sl, tp, expiration, magic, comment),
            Self::Python(w) => w.place_pending(symbol, ord_type, volume, price, sl, tp, expiration, magic, comment),
        }
    }

    fn modify_pending(
        &mut self,
        order_ticket: i64,
        price: f64,
        sl: f64,
        tp: f64,
        expiration: i64,
    ) -> TradeResult {
        match self {
            Self::Rust(w) => w.modify_pending(order_ticket, price, sl, tp, expiration),
            Self::Python(w) => w.modify_pending(order_ticket, price, sl, tp, expiration),
        }
    }

    fn cancel_pending(&mut self, order_ticket: i64) -> TradeResult {
        match self {
            Self::Rust(w) => w.cancel_pending(order_ticket),
            Self::Python(w) => w.cancel_pending(order_ticket),
        }
    }

    fn reconnect(&mut self) -> Result<(), String> {
        match self {
            Self::Rust(w) => {
                w.pipe = None;
                let fresh = DirectMt5Worker::connect(&w.terminal_path, w.portable, &w.role, 30_000)?;
                *w = fresh;
                Ok(())
            }
            Self::Python(w) => w.reconnect(),
        }
    }

    fn shutdown(&mut self) {
        match self {
            Self::Rust(w) => w.shutdown(),
            Self::Python(w) => w.shutdown(),
        }
    }
}

pub fn select_bridge_pair<T, F1, F2, L>(
    mode: BridgeMode,
    mut try_rust: F1,
    mut try_python: F2,
    mut log: L,
) -> Result<(T, T, ActiveBridge), String>
where
    F1: FnMut() -> Result<(T, T), String>,
    F2: FnMut() -> Result<(T, T), String>,
    L: FnMut(String),
{
    match mode {
        BridgeMode::PythonOnly => {
            log("[UI] Connecting via Python bridge (configured)...".to_string());
            let (m, c) = try_python()?;
            Ok((m, c, ActiveBridge::Python))
        }
        BridgeMode::NativeBridge => {
            log("[UI] Checking & connecting via Rust Native bridge...".to_string());
            let (m, c) = try_rust()?;
            Ok((m, c, ActiveBridge::Rust))
        }
        BridgeMode::Auto => {
            log("[UI] Checking Rust Native bridge...".to_string());
            match try_rust() {
                Ok((m, c)) => {
                    log("[UI] Rust Native bridge verified and connected.".to_string());
                    Ok((m, c, ActiveBridge::Rust))
                }
                Err(rust_err) => {
                    log(format!(
                        "[WARN] Rust Native bridge check failed ({}). Falling back to Python bridge...",
                        rust_err
                    ));
                    match try_python() {
                        Ok((m, c)) => {
                            log("[UI] Python fallback bridge connected.".to_string());
                            Ok((m, c, ActiveBridge::PythonFallback))
                        }
                        Err(py_err) => Err(format!(
                            "Rust bridge failed: {} | Python fallback failed: {}",
                            rust_err, py_err
                        )),
                    }
                }
            }
        }
    }
}

pub fn connect_pair_with_fallback(
    cfg: &CopierConfig,
    log: impl FnMut(String),
) -> Result<(AnyMt5Worker, AnyMt5Worker, ActiveBridge), String> {
    let try_rust = || -> Result<(AnyMt5Worker, AnyMt5Worker), String> {
        crate::worker::launch_extra_terminals(
            crate::protocol::BridgeMode::NativeBridge,
            &[&cfg.master_terminal_path, &cfg.copier_terminal_path],
        );
        let mut master = DirectMt5Worker::connect(
            &cfg.master_terminal_path,
            cfg.master_portable,
            "Master",
            30_000,
        )?;
        master.verify_health()?;

        let mut copier = DirectMt5Worker::connect(
            &cfg.copier_terminal_path,
            cfg.copier_portable,
            "Copier",
            30_000,
        )?;
        copier.verify_health()?;

        Ok((AnyMt5Worker::Rust(master), AnyMt5Worker::Rust(copier)))
    };

    let try_python = || -> Result<(AnyMt5Worker, AnyMt5Worker), String> {
        let worker_script = resolve_worker_script(&cfg.worker_script_path);
        let master = SubprocessMt5Worker::spawn(
            &cfg.python_executable,
            &worker_script,
            &cfg.master_terminal_path,
            cfg.master_portable,
            "Master",
        )?;
        let copier = SubprocessMt5Worker::spawn(
            &cfg.python_executable,
            &worker_script,
            &cfg.copier_terminal_path,
            cfg.copier_portable,
            "Copier",
        )?;
        Ok((AnyMt5Worker::Python(master), AnyMt5Worker::Python(copier)))
    };

    select_bridge_pair(cfg.bridge_mode, try_rust, try_python, log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_known_vector() {
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_pipe_name_uppercase_hex() {
        let units: Vec<u16> = "c:\\program files\\metatrader 5\\terminal64.exe"
            .encode_utf16()
            .collect();
        let name = pipe_name_from_final_path_utf16(&units);
        assert!(name.starts_with("\\\\.\\pipe\\MT5.Terminal."));
        let hex_part = name.strip_prefix("\\\\.\\pipe\\MT5.Terminal.").unwrap();
        assert_eq!(hex_part.len(), 64);
        assert!(hex_part
            .chars()
            .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c)));
    }

    #[test]
    fn test_trade_request_encoding() {
        let req = WireTradeRequest {
            action: TRADE_ACTION_DEAL,
            magic: 20261202,
            symbol: "EURUSD".to_string(),
            volume: 0.15,
            price: 1.085,
            sl: 1.08,
            tp: 1.09,
            deviation: 30,
            order_type: ORDER_TYPE_BUY,
            type_filling: ORDER_FILLING_IOC,
            type_time: ORDER_TIME_GTC,
            comment: "cp_123".to_string(),
            position: 999,
            ..Default::default()
        };
        let bytes = req.encode();
        assert_eq!(bytes.len(), 232);
        assert_eq!(read_u32_le(&bytes, 0x00), 1);
        assert_eq!(read_u64_le(&bytes, 0x04), 20261202);
        assert_eq!(decode_utf16_fixed(&bytes[0x14..0x54]), "EURUSD");
        assert!((read_f64_le(&bytes, 0x54) - 0.15).abs() < 1e-12);
        assert_eq!(read_u64_le(&bytes, 0x7c), 30);
        assert_eq!(read_u32_le(&bytes, 0x84), 0);
        assert_eq!(read_u32_le(&bytes, 0x88), 1);
        assert_eq!(decode_utf16_fixed(&bytes[0x98..0xd8]), "cp_123");
        assert_eq!(read_u64_le(&bytes, 0xd8), 999);
    }

    #[test]
    fn test_decode_account_and_position() {
        let mut acc = vec![0u8; ACCOUNT_INFO_SIZE];
        acc[0x00..0x08].copy_from_slice(&12345678u64.to_le_bytes());
        acc[0x0c..0x10].copy_from_slice(&500u32.to_le_bytes());
        acc[0x18] = 1;
        acc[0x1a..0x1e].copy_from_slice(&2u32.to_le_bytes());
        acc[0x23..0x2b].copy_from_slice(&1000.5f64.to_le_bytes());
        acc[0x3b..0x43].copy_from_slice(&1020.75f64.to_le_bytes());
        acc[0x4b..0x53].copy_from_slice(&900.25f64.to_le_bytes());
        write_utf16_fixed(&mut acc[0x213..0x253], "USD");
        write_utf16_fixed(&mut acc[0x253..0x353], "Demo Broker");

        let decoded = decode_account_info(&acc).unwrap();
        assert_eq!(decoded.login, 12345678);
        assert_eq!(decoded.leverage, 500);
        assert!(decoded.trade_allowed);
        assert_eq!(decoded.margin_mode, 2);
        assert!((decoded.balance - 1000.5).abs() < 1e-12);
        assert!((decoded.equity - 1020.75).abs() < 1e-12);
        assert!((decoded.margin_free - 900.25).abs() < 1e-12);
        assert_eq!(decoded.currency, "USD");
        assert_eq!(decoded.company, "Demo Broker");

        let mut pos = vec![0u8; POSITION_SIZE];
        pos[0x00..0x08].copy_from_slice(&777u64.to_le_bytes());
        pos[0x28..0x2c].copy_from_slice(&1u32.to_le_bytes());
        pos[0x2c..0x34].copy_from_slice(&20261202u64.to_le_bytes());
        pos[0x34..0x3c].copy_from_slice(&888u64.to_le_bytes());
        pos[0x40..0x48].copy_from_slice(&0.25f64.to_le_bytes());
        pos[0x48..0x50].copy_from_slice(&2650.5f64.to_le_bytes());
        pos[0x50..0x58].copy_from_slice(&2640.0f64.to_le_bytes());
        pos[0x58..0x60].copy_from_slice(&2670.0f64.to_le_bytes());
        write_utf16_fixed(&mut pos[0x80..0xc0], "XAUUSD");
        write_utf16_fixed(&mut pos[0xc0..0x100], "cp_888");

        let p = decode_position(&pos).unwrap();
        assert_eq!(p.ticket, 777);
        assert_eq!(p.pos_id, 888);
        assert_eq!(p.pos_type, 1);
        assert_eq!(p.magic, 20261202);
        assert!((p.volume - 0.25).abs() < 1e-12);
        assert_eq!(p.symbol, "XAUUSD");
        assert_eq!(p.comment, "cp_888");
    }

    #[test]
    fn test_decode_symbol_and_tick_and_terminal() {
        let mut sym = vec![0u8; SYMBOL_INFO_SIZE];
        sym[0x3f..0x43].copy_from_slice(&2u32.to_le_bytes());
        sym[0x7d..0x81].copy_from_slice(&2i32.to_le_bytes());
        sym[0xf9..0x101].copy_from_slice(&0.01f64.to_le_bytes());
        sym[0x141..0x149].copy_from_slice(&0.01f64.to_le_bytes());
        sym[0x149..0x151].copy_from_slice(&100.0f64.to_le_bytes());
        sym[0x151..0x159].copy_from_slice(&0.01f64.to_le_bytes());
        write_utf16_fixed(&mut sym[0xb71..0xbb1], "XAUUSD");

        let mut tick = vec![0u8; TICK_SIZE];
        tick[0x00..0x08].copy_from_slice(&1765000000i64.to_le_bytes());
        tick[0x08..0x10].copy_from_slice(&2650.10f64.to_le_bytes());
        tick[0x10..0x18].copy_from_slice(&2650.45f64.to_le_bytes());

        let s = decode_symbol_and_tick(&sym, &tick).unwrap();
        assert_eq!(s.name, "XAUUSD");
        assert_eq!(s.digits, 2);
        assert_eq!(s.filling_mode, 2);
        assert!((s.point - 0.01).abs() < 1e-12);
        assert!((s.bid - 2650.10).abs() < 1e-12);
        assert!((s.ask - 2650.45).abs() < 1e-12);
        assert_eq!(s.tick_time, 1765000000);

        let mut term = vec![0u8; TERMINAL_INFO_SIZE];
        term[0x06] = 1;
        term[0x08] = 1;
        write_utf16_fixed(&mut term[0x641..0x849], "C:\\MT5");
        write_utf16_fixed(&mut term[0x849..0xa51], "C:\\Data");
        let t = decode_terminal_info(&term).unwrap();
        assert!(t.connected);
        assert!(t.trade_allowed);
        assert_eq!(t.path, "C:\\MT5");
        assert_eq!(t.data_path, "C:\\Data");
    }

    #[test]
    #[ignore]
    fn test_live_mt5_pipes_readonly() {
        let terminals = crate::multi_account::copier::worker::discover_terminals();
        println!("Discovered {} terminals", terminals.len());
        let mut workers = Vec::new();
        for t in &terminals {
            let pipe = resolve_mt5_pipe_name(&t.exe_path).expect("pipe resolve");
            if !std::path::Path::new(&pipe).exists() {
                println!("Skipping closed pipe exe={} ({})", t.exe_path, pipe);
                continue;
            }
            println!("Testing open pipe exe={} -> pipe={}", t.exe_path, pipe);
            match DirectMt5Worker::connect(&t.exe_path, false, "Smoke", 5_000) {
                Ok(mut w) => {
                    let snap = w.snapshot().expect("snapshot");
                    let syms = w.list_symbols().expect("list_symbols");
                    println!(
                        "  Connected! build={}, login={}, balance={}, equity={}, currency={}, company={}, connected={}, positions={}, orders={}, symbols={}",
                        w.terminal_build,
                        snap.account.login,
                        snap.account.balance,
                        snap.account.equity,
                        snap.account.currency,
                        snap.account.company,
                        snap.terminal.connected,
                        snap.positions.len(),
                        snap.orders.len(),
                        syms.len(),
                    );
                    for p in &snap.positions {
                        println!(
                            "    POS ticket={} pos_id={} symbol={} type={} vol={} open={} sl={} tp={} comment={}",
                            p.ticket, p.pos_id, p.symbol, p.pos_type, p.volume, p.open_price, p.sl, p.tp, p.comment
                        );
                    }
                    if let Some(first_sym) = syms.first() {
                        let sinfo = w.symbol_info(first_sym).expect("symbol_info");
                        println!(
                            "  First symbol {}: digits={}, point={}, bid={}, ask={}, fill={}",
                            sinfo.name, sinfo.digits, sinfo.point, sinfo.bid, sinfo.ask, sinfo.filling_mode
                        );
                    }
                    let mut samples_us = Vec::with_capacity(20);
                    for _ in 0..20 {
                        let t0 = std::time::Instant::now();
                        let _ = w.snapshot().expect("snapshot timing");
                        samples_us.push(t0.elapsed().as_micros());
                    }
                    samples_us.sort_unstable();
                    let avg_us: u128 = samples_us.iter().sum::<u128>() / samples_us.len() as u128;
                    println!(
                        "  Pipe snapshot RTT (20 runs): min={:.2} ms, median={:.2} ms, avg={:.2} ms, max={:.2} ms",
                        samples_us[0] as f64 / 1000.0,
                        samples_us[samples_us.len() / 2] as f64 / 1000.0,
                        avg_us as f64 / 1000.0,
                        *samples_us.last().unwrap() as f64 / 1000.0,
                    );
                    workers.push(w);
                }
                Err(e) => println!("  Connect ERROR: {}", e),
            }
        }
        assert!(!workers.is_empty(), "No running MT5 pipes answered cleanly");
    }

    #[test]
    fn test_bridge_fallback_logic() {
        let mut logs = Vec::new();
        let res = select_bridge_pair(
            BridgeMode::Auto,
            || Err("protocol mismatch".to_string()),
            || Ok((10, 20)),
            |m| logs.push(m),
        )
        .unwrap();
        assert_eq!(res, (10, 20, ActiveBridge::PythonFallback));
        assert!(logs.iter().any(|l| l.contains("Falling back to Python")));

        let mut logs_ok = Vec::new();
        let res_ok = select_bridge_pair(
            BridgeMode::Auto,
            || Ok((1, 2)),
            || Err("should not be called".to_string()),
            |m| logs_ok.push(m),
        )
        .unwrap();
        assert_eq!(res_ok, (1, 2, ActiveBridge::Rust));

        let res_native_bridge = select_bridge_pair::<i32, _, _, _>(
            BridgeMode::NativeBridge,
            || Err("no pipe".to_string()),
            || Ok((10, 20)),
            |_| {},
        );
        assert!(res_native_bridge.is_err());

        let res_py_only = select_bridge_pair(
            BridgeMode::PythonOnly,
            || Err("should not be called".to_string()),
            || Ok((3, 4)),
            |_| {},
        )
        .unwrap();
        assert_eq!(res_py_only, (3, 4, ActiveBridge::Python));
    }
}
