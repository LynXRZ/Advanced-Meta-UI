# Advanced Meta UI

![version](https://img.shields.io/badge/version-v0.1.2.2--Alpha-orange)
![platform](https://img.shields.io/badge/platform-Windows-blue)
![rust](https://img.shields.io/badge/Rust-eframe%20%2F%20egui-b7410e)
![license](https://img.shields.io/badge/license-Apache--2.0-green)

A native Rust desktop charting and trading front end for MetaTrader 5, built with `eframe` / `egui`. No Node.js, no WebView and no Expert Advisors.

> **Alpha software that can place real orders.** Try it on a demo account first.

## Features

- GPU candlestick, bar and line charts with chart tabs, split layouts and a lower-timeframe Magnifier.
- Customizable timeframes, including `45m` and custom ones.
- Drawing tools with magnet and angle snapping, undo and redo.
- One-click Quick Order and a full order ticket (market, limit, stop, SL/TP).
- Agenda: monthly PnL calendar and performance metrics.
- Economic news from ForexFactory, TradingView or FXStreet, with chart markers and high-impact alerts.
- Price alarms with optional chart lines.
- Guardian risk rules, an integrated copy trader, and a transparency / click-through overlay.
- English and Turkish interface.

See the [CHANGELOG](CHANGELOG.md) for release details.

## Architecture

```text
MetaTrader 5 terminal (terminal64.exe)
   ▲                         ▲
   │ named pipe              │ official MetaTrader5 Python IPC
   │ (src/mt5_pipe.rs)       │ (python/mt5_worker.py, stdin/stdout JSON lines)
   ▲                         ▲
   └──── advanced-meta-ui (bridge: NativeBridge, Auto or Python) ────┘
              └── src/copy_trader (engine and panel, in the same process)
```

The default `NativeBridge` mode uses the native Rust pipe only; choose `Auto` to fall back to Python.

| Path | Contents |
|------|----------|
| `src/` | `advanced-meta-ui`, the main application |
| `src/copy_trader/` | Copy trader engine and panel, a module of the main crate |
| `python/mt5_worker.py` | Python MT5 worker, also embedded into the app at build time |

## Prerequisites

- Windows with MetaTrader 5 installed and logged in to an account.
- Rust, stable `x86_64-pc-windows-msvc` toolchain.
- Python 3.12+ with `pip install MetaTrader5` (for the Python bridge).

## Build and run

```powershell
cargo test
cargo build --release
.\target\release\advanced-meta-ui.exe
```

Python syntax check: `python -m py_compile python/mt5_worker.py`

## Keyboard shortcuts

| Shortcut | Action |
|----------|--------|
| `F9` | Order ticket |
| `F11` | Fullscreen |
| `F4` | Open MetaEditor |
| `F1` | MetaTrader 5 help |
| `Ctrl+M` | Watchlist |
| `Ctrl+T` | Toolbox |
| `Ctrl+G` | Grid |
| `Ctrl+L` | Volume |
| `Ctrl+U` | Focus symbols |
| `Alt+1` / `Alt+2` / `Alt+3` | Bars / Candlesticks / Line |
| `+` | Zoom in |
| `Ctrl+Z` | Undo drawing change |
| `Ctrl+Y` or `Ctrl+Shift+Z` | Redo drawing change |
| `Delete` / `Backspace` | Delete selected drawing |
| `Ctrl+Shift+F12` | Toggle transparency with click-through |

## Support / Donations

If you find Advanced Meta UI useful and would like to support its continued development and improvements, USDT donations are greatly appreciated:

| Network | Address |
|---------|---------|
| **USDT (TRC20)** | `TWehg8Mh4hKmJwJU53FkTrTvNBYwPG3Gwk` |
| **USDT (ERC20)** | `0x6fc332d79f17c326de43685945529afa0a6c544e` |
| **USDT (Solana)** | `J5tumpWpDszTZjp126nQr41ywiPDUJEvpCM2Rrpoyhue` |

## License

[Apache License 2.0](LICENSE)
