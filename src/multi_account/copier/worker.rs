use crate::multi_account::copier::types::{AccountInfo, DiscoveredTerminal, Order, Position, SymbolInfo, TerminalInfo};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Deserialize)]
pub struct SnapshotResponse {
    pub account: AccountInfo,
    pub terminal: TerminalInfo,
    pub positions: Vec<Position>,
    pub orders: Vec<Order>,
}

#[derive(Debug, Clone, Default)]
pub struct TradeResult {
    pub ok: bool,
    pub retcode: i32,
    pub ret_comment: String,
    pub error: String,
    pub pos_id: i64,
    pub order: i64,
    pub sl: f64,
    pub tp: f64,
}

pub trait Mt5Worker {
    fn snapshot(&mut self) -> Result<SnapshotResponse, String>;
    fn list_symbols(&mut self) -> Result<Vec<String>, String>;
    fn symbol_info(&mut self, symbol: &str) -> Result<SymbolInfo, String>;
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
    ) -> TradeResult;
    fn close_position(
        &mut self,
        position_ticket: i64,
        symbol: &str,
        pos_type: i32,
        volume: f64,
        deviation: i32,
        magic: i64,
    ) -> TradeResult;
    fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> TradeResult;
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
    ) -> TradeResult;
    fn modify_pending(
        &mut self,
        order_ticket: i64,
        price: f64,
        sl: f64,
        tp: f64,
        expiration: i64,
    ) -> TradeResult;
    fn cancel_pending(&mut self, order_ticket: i64) -> TradeResult;
    fn reconnect(&mut self) -> Result<(), String> {
        Err("Reconnect unsupported".to_string())
    }
    fn shutdown(&mut self) {}
}

pub struct SubprocessMt5Worker {
    role: String,
    python_exe: String,
    worker_script: PathBuf,
    terminal_path: String,
    portable: bool,
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    #[allow(dead_code)]
    pub init_account: AccountInfo,
}

impl SubprocessMt5Worker {
    pub fn spawn(
        python_exe: &str,
        worker_script: &Path,
        terminal_path: &str,
        portable: bool,
        role: &str,
    ) -> Result<Self, String> {
        if !worker_script.exists() {
            return Err(format!(
                "[{}] mt5_worker.py not found at '{}'",
                role,
                worker_script.display()
            ));
        }

        let mut cmd = Command::new(python_exe);
        cmd.arg(worker_script).arg("--path").arg(terminal_path);
        if portable {
            cmd.arg("--portable");
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("[{}] Failed to launch Python worker ({}): {}", role, python_exe, e))?;

        let raw_stdin = child
            .stdin
            .take()
            .ok_or_else(|| format!("[{}] Missing child stdin", role))?;
        let raw_stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("[{}] Missing child stdout", role))?;

        let mut stdout = BufReader::new(raw_stdout);
        let stdin = BufWriter::new(raw_stdin);

        let mut init_line = String::new();
        stdout
            .read_line(&mut init_line)
            .map_err(|e| format!("[{}] Failed to read init response: {}", role, e))?;

        if init_line.trim().is_empty() {
            let mut err_buf = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                use std::io::Read;
                let _ = stderr.read_to_string(&mut err_buf);
            }
            let _ = child.kill();
            return Err(format!(
                "[{}] Worker exited during init. {}",
                role,
                err_buf.trim()
            ));
        }

        let v: Value = serde_json::from_str(&init_line)
            .map_err(|e| format!("[{}] Invalid JSON from worker init: {} ({})", role, e, init_line.trim()))?;
        if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
            let msg = v
                .get("error")
                .and_then(|x| x.as_str())
                .unwrap_or("Unknown init failure");
            let _ = child.kill();
            return Err(format!("[{}] {}", role, msg));
        }

        let init_account: AccountInfo = serde_json::from_value(
            v.get("account")
                .cloned()
                .ok_or_else(|| format!("[{}] Missing account info in init response", role))?,
        )
        .map_err(|e| format!("[{}] Invalid account JSON: {}", role, e))?;

        Ok(Self {
            role: role.to_string(),
            python_exe: python_exe.to_string(),
            worker_script: worker_script.to_path_buf(),
            terminal_path: terminal_path.to_string(),
            portable,
            child,
            stdin,
            stdout,
            init_account,
        })
    }

    fn request_raw(&mut self, payload: Value) -> Result<Value, String> {
        let line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.write_all(b"\n"))
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("[{}] Pipe write failed: {}", self.role, e))?;

        let mut resp_line = String::new();
        self.stdout
            .read_line(&mut resp_line)
            .map_err(|e| format!("[{}] Pipe read failed: {}", self.role, e))?;

        if resp_line.trim().is_empty() {
            return Err(format!("[{}] Worker closed stdout unexpectedly", self.role));
        }

        serde_json::from_str(&resp_line)
            .map_err(|e| format!("[{}] Invalid worker JSON: {}", self.role, e))
    }

    fn parse_trade_result(res: Result<Value, String>) -> TradeResult {
        match res {
            Ok(v) => TradeResult {
                ok: v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false),
                retcode: v.get("retcode").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                ret_comment: v
                    .get("ret_comment")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                error: v
                    .get("error")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                pos_id: v.get("pos_id").and_then(|x| x.as_i64()).unwrap_or(0),
                order: v.get("order").and_then(|x| x.as_i64()).unwrap_or(0),
                sl: v.get("sl").and_then(|x| x.as_f64()).unwrap_or(0.0),
                tp: v.get("tp").and_then(|x| x.as_f64()).unwrap_or(0.0),
            },
            Err(e) => TradeResult {
                error: e,
                ..Default::default()
            },
        }
    }
}

impl Drop for SubprocessMt5Worker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Mt5Worker for SubprocessMt5Worker {
    fn snapshot(&mut self) -> Result<SnapshotResponse, String> {
        let v = self.request_raw(json!({"op": "snapshot"}))?;
        if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
            return Err(v
                .get("error")
                .and_then(|x| x.as_str())
                .unwrap_or("snapshot failed")
                .to_string());
        }
        serde_json::from_value(v).map_err(|e| format!("Invalid snapshot JSON: {}", e))
    }

    fn list_symbols(&mut self) -> Result<Vec<String>, String> {
        let v = self.request_raw(json!({"op": "list_symbols"}))?;
        if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
            return Err(v
                .get("error")
                .and_then(|x| x.as_str())
                .unwrap_or("list_symbols failed")
                .to_string());
        }
        serde_json::from_value(v.get("symbols").cloned().unwrap_or(Value::Array(vec![])))
            .map_err(|e| e.to_string())
    }

    fn symbol_info(&mut self, symbol: &str) -> Result<SymbolInfo, String> {
        let v = self.request_raw(json!({"op": "symbol_info", "symbol": symbol}))?;
        if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
            return Err(v
                .get("error")
                .and_then(|x| x.as_str())
                .unwrap_or("symbol_info failed")
                .to_string());
        }
        serde_json::from_value(v.get("symbol").cloned().unwrap_or(Value::Null))
            .map_err(|e| e.to_string())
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
        let res = self.request_raw(json!({
            "op": "open_market",
            "symbol": symbol,
            "type": pos_type,
            "volume": volume,
            "sl": sl,
            "tp": tp,
            "deviation": deviation,
            "magic": magic,
            "comment": comment,
        }));
        Self::parse_trade_result(res)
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
        let res = self.request_raw(json!({
            "op": "close_position",
            "position_ticket": position_ticket,
            "symbol": symbol,
            "pos_type": pos_type,
            "volume": volume,
            "deviation": deviation,
            "magic": magic,
        }));
        Self::parse_trade_result(res)
    }

    fn modify_sltp(&mut self, position_ticket: i64, symbol: &str, sl: f64, tp: f64) -> TradeResult {
        let res = self.request_raw(json!({
            "op": "modify_sltp",
            "position_ticket": position_ticket,
            "symbol": symbol,
            "sl": sl,
            "tp": tp,
        }));
        Self::parse_trade_result(res)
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
        let res = self.request_raw(json!({
            "op": "place_pending",
            "symbol": symbol,
            "type": ord_type,
            "volume": volume,
            "price": price,
            "sl": sl,
            "tp": tp,
            "expiration": expiration,
            "magic": magic,
            "comment": comment,
        }));
        Self::parse_trade_result(res)
    }

    fn modify_pending(
        &mut self,
        order_ticket: i64,
        price: f64,
        sl: f64,
        tp: f64,
        expiration: i64,
    ) -> TradeResult {
        let res = self.request_raw(json!({
            "op": "modify_pending",
            "order_ticket": order_ticket,
            "price": price,
            "sl": sl,
            "tp": tp,
            "expiration": expiration,
        }));
        Self::parse_trade_result(res)
    }

    fn cancel_pending(&mut self, order_ticket: i64) -> TradeResult {
        let res = self.request_raw(json!({
            "op": "cancel_pending",
            "order_ticket": order_ticket,
        }));
        Self::parse_trade_result(res)
    }

    fn reconnect(&mut self) -> Result<(), String> {
        self.shutdown();
        let fresh = Self::spawn(
            &self.python_exe,
            &self.worker_script,
            &self.terminal_path,
            self.portable,
            &self.role,
        )?;
        *self = fresh;
        Ok(())
    }

    fn shutdown(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.request_raw(json!({"op": "shutdown"}));
            std::thread::sleep(std::time::Duration::from_millis(100));
            if let Ok(None) = self.child.try_wait() {
                let _ = self.child.kill();
            }
            let _ = self.child.wait();
        }
    }
}

pub fn resolve_worker_script(configured_path: &str) -> PathBuf {
    if !configured_path.trim().is_empty() {
        let p = PathBuf::from(configured_path.trim());
        if p.exists() {
            return p;
        }
    }

    let mut candidates = vec![
        PathBuf::from("python_copier/mt5_worker.py"),
        PathBuf::from("../python_copier/mt5_worker.py"),
    ];

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("mt5_worker.py"));
            candidates.push(dir.join("python_copier/mt5_worker.py"));
            candidates.push(dir.join("python_copier/mt5_worker.py"));
            candidates.push(dir.join("../../python_copier/mt5_worker.py"));
            candidates.push(dir.join("../../../python_copier/mt5_worker.py"));
        }
    }

    let manifest_candidate = Path::new(env!("CARGO_MANIFEST_DIR")).join("python_copier/mt5_worker.py");
    candidates.push(manifest_candidate);

    for c in candidates {
        if c.exists() {
            return c.canonicalize().unwrap_or(c);
        }
    }

    PathBuf::from("python_copier/mt5_worker.py")
}

fn decode_origin_bytes(bytes: &[u8]) -> String {
    if bytes.contains(&0) {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let s = String::from_utf16_lossy(&u16s);
        s.trim_start_matches('\u{feff}')
            .trim_matches(|c: char| c == '\0' || c.is_whitespace())
            .to_string()
    } else {
        String::from_utf8_lossy(bytes).trim().to_string()
    }
}

pub fn discover_terminals() -> Vec<DiscoveredTerminal> {
    let mut found: HashMap<String, DiscoveredTerminal> = HashMap::new();

    if let Ok(appdata) = std::env::var("APPDATA") {
        let term_root = Path::new(&appdata).join("MetaQuotes").join("Terminal");
        if let Ok(entries) = std::fs::read_dir(term_root) {
            for entry in entries.flatten() {
                let origin_file = entry.path().join("origin.txt");
                if let Ok(bytes) = std::fs::read(&origin_file) {
                    let origin = decode_origin_bytes(&bytes);
                    if !origin.is_empty() {
                        let exe = Path::new(&origin).join("terminal64.exe");
                        if exe.exists() {
                            let exe_str = exe.to_string_lossy().to_string();
                            found.insert(
                                exe_str.to_lowercase(),
                                DiscoveredTerminal {
                                    exe_path: exe_str,
                                    folder: origin,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let custom_root = Path::new(&appdata).join("AdvancedMetaUI").join("Terminals");
        if let Ok(entries) = std::fs::read_dir(custom_root) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if dir.is_dir() {
                    let exe = dir.join("terminal64.exe");
                    if exe.exists() {
                        let exe_str = exe.to_string_lossy().to_string();
                        found.entry(exe_str.to_lowercase()).or_insert(DiscoveredTerminal {
                            exe_path: exe_str,
                            folder: dir.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
    }

    for env_var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(env_var) {
            if let Ok(entries) = std::fs::read_dir(base) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("MetaTrader 5") {
                        let exe = entry.path().join("terminal64.exe");
                        if exe.exists() {
                            let exe_str = exe.to_string_lossy().to_string();
                            found.entry(exe_str.to_lowercase()).or_insert(DiscoveredTerminal {
                                exe_path: exe_str,
                                folder: entry.path().to_string_lossy().to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    let mut list: Vec<DiscoveredTerminal> = found.into_values().collect();
    list.sort_by(|a, b| a.exe_path.to_lowercase().cmp(&b.exe_path.to_lowercase()));
    list
}
