# Advanced Meta UI

Pure Rust native GPU charting & trading desktop application (`eframe` / `egui`) backed by MetaQuotes' official **Python `MetaTrader5` IPC** interface—**zero Node.js, zero npm/npx, zero WebView2, and zero Expert Advisors**.

## Architecture

```text
[MetaTrader 5 Terminal (terminal64.exe)]
   ▲
   │  (Official MetaTrader5 Python IPC)
   ▼
[Python IPC Worker (python/mt5_worker.py)]
   ▲
   │  (stdin/stdout JSON lines)
   ▼
[Pure Rust Native GUI (eframe / egui / glow)]
```

## Features
- Native GPU candlestick chart (`M1`..`W1`, including custom **`M45`** aggregated from `M15`), volume overlay, EMA 20 / EMA 50, crosshair OHLCV HUD, entry/SL/TP/pending price lines, smooth pan & cursor-anchored zoom, and automatic scroll-left history loading.
- Watchlist with live Bid/Ask quotes, symbol search, and Market Watch auto-complete.
- Order ticket (`MARKET`, `LIMIT`, `STOP`, lot presets, SL/TP).
- Full 11-tab Toolbox (`Trades`, `Exposure`, `History`, `News`, `Mailbox`, `Calendar`, `Alerts`, `Articles`, `Codebase`, `Experts`, `Journal`).
- Multi-terminal switcher and offline **Demo Feed**.

## Prerequisites
- **MetaTrader 5** installed on Windows and logged into an account.
- **Python 3.12+** with `pip install MetaTrader5`.
- **Rust (`stable-x86_64-pc-windows-msvc`)**.

## Quick Start
Double-click `start-app.bat` (or run `cargo build --release` and launch `target\release\advanced-meta-ui.exe`).

## Verification Commands
- Python syntax check: `python -m py_compile python/mt5_worker.py`
- Rust unit tests: `cargo test`
- Release build: `cargo build --release`
