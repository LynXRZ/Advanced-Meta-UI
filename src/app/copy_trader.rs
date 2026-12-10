//! Launches and monitors the detached `copy_trader` plugin process (ported from the
//! sibling Copy_Trader project). Advanced Meta UI never embeds copy-trading logic here —
//! it only spawns the independent binary and polls the small JSON status file it writes,
//! so the two processes stay fully decoupled and the copier keeps running even after this
//! app exits.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::AdvancedMetaApp;

/// Must match the `channel_name` the ported `copy_trader` crate defaults to
/// (`CopierConfig::default().channel_name`), since the status filename is derived from it.
const DEFAULT_CHANNEL_NAME: &str = "CopyTrader_Ch1";

#[derive(Debug, Clone, Deserialize)]
pub(super) struct CopyTraderStatusView {
    pub running: bool,
    pub status_text: String,
    pub bridge_type: String,
    pub master_login: i64,
    pub master_balance: f64,
    pub master_equity: f64,
    pub master_currency: String,
    pub copier_login: i64,
    pub copier_balance: f64,
    pub copier_equity: f64,
    pub copier_currency: String,
    pub master_positions_count: usize,
    pub master_orders_count: usize,
    pub active_copied_count: usize,
    #[allow(dead_code)]
    pub recent_logs: Vec<String>,
}

fn safe_channel_name(channel: &str) -> String {
    channel
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn copy_trader_state_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|appdata| PathBuf::from(appdata).join("AdvancedMetaUI").join("CopyTrader"))
}

fn status_file_path() -> Option<PathBuf> {
    copy_trader_state_dir()
        .map(|dir| dir.join(format!("copier_status_{}.json", safe_channel_name(DEFAULT_CHANNEL_NAME))))
}

fn stop_request_path() -> Option<PathBuf> {
    copy_trader_state_dir().map(|dir| dir.join("copier_stop_request.json"))
}

fn show_request_path() -> Option<PathBuf> {
    copy_trader_state_dir().map(|dir| dir.join("copier_show_request.json"))
}

/// `copy_trader.exe` lands in the same workspace `target/<profile>` directory as this
/// app's own exe (same Cargo workspace). Resolve relative to `current_exe()` only --
/// never the process's current working directory, which varies depending on how the
/// exe was launched (e.g. double-clicked from Explorer, where CWD is the exe's own
/// folder, not the repo root) and previously made this lookup unreliable.
fn resolve_copy_trader_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let profile_dir = exe.parent()?;
    let mut candidates = vec![profile_dir.join("copy_trader.exe")];
    // Also check the sibling profile directory (target/release <-> target/debug), so a
    // debug build of this app can still find a release-only build of copy_trader.exe
    // and vice versa.
    if let Some(target_dir) = profile_dir.parent() {
        candidates.push(target_dir.join("release").join("copy_trader.exe"));
        candidates.push(target_dir.join("debug").join("copy_trader.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn touch_sentinel(path: &std::path::Path) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, b"{}");
}

impl AdvancedMetaApp {
    /// Spawns (or respawns) the detached copy_trader process. Safe to call whether or
    /// not it's already marked activated -- used both for the initial "Activate"
    /// button and for relaunching after the user quit the process directly (its own
    /// tray Exit, task manager, etc.) while Advanced Meta UI stayed open.
    pub(super) fn activate_copy_trader(&mut self) {
        self.copy_trader_activated = true;
        // A previous Deactivate may have left a stop-request sentinel behind if the
        // process had already exited by the time it was written (nothing was left to
        // consume and delete it). A fresh launch would otherwise see it immediately on
        // startup and exit right away.
        if let Some(path) = stop_request_path() {
            let _ = std::fs::remove_file(path);
        }
        match resolve_copy_trader_exe() {
            Some(exe) => match Command::new(&exe).arg("--start-minimized").spawn() {
                Ok(_) => self.push_log(
                    "CopyTrader",
                    "Copy Trader activated — launched minimized to tray.",
                    true,
                    false,
                ),
                Err(err) => self.push_log(
                    "CopyTrader",
                    format!("Failed to launch copy_trader.exe: {err}"),
                    false,
                    true,
                ),
            },
            None => self.push_log(
                "CopyTrader",
                "copy_trader.exe not found. Build it once with `cargo build -p copy_trader --release`.",
                false,
                true,
            ),
        }
    }

    pub(super) fn deactivate_copy_trader(&mut self) {
        self.copy_trader_activated = false;
        self.copy_trader_status = None;
        if let Some(path) = stop_request_path() {
            touch_sentinel(&path);
        }
        self.push_log(
            "CopyTrader",
            "Copy Trader deactivated — asked the running instance to exit.",
            true,
            false,
        );
    }

    pub(super) fn show_copy_trader_window(&mut self) {
        if let Some(path) = show_request_path() {
            touch_sentinel(&path);
        }
    }

    /// Polls the status JSON file the detached process writes every ~1s; cheap to call
    /// every frame since it self-throttles and is a no-op when not activated.
    pub(super) fn poll_copy_trader_status(&mut self) {
        if !self.copy_trader_activated {
            return;
        }
        if self.last_copy_trader_poll_at.elapsed() < Duration::from_millis(1200) {
            return;
        }
        self.last_copy_trader_poll_at = Instant::now();
        let Some(path) = status_file_path() else {
            return;
        };
        self.copy_trader_status = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<CopyTraderStatusView>(&raw).ok());
    }
}
