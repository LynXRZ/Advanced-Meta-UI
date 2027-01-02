# Advanced Meta UI

![version](https://img.shields.io/badge/version-v0.2.2-orange)
![platform](https://img.shields.io/badge/platform-Windows-blue)
![rust](https://img.shields.io/badge/Rust-eframe%20%2F%20egui-b7410e)
![license](https://img.shields.io/badge/license-Apache--2.0-green)

Advanced charting and trading front end for MetaTrader 5, built with rust.

> **Beta software that can place real orders.** Try it on a demo account first.

## Features

- Multicharts, supports up to 8 charts, chart hoover mode, fast rendering.
- Candlestick, bar and line charts with live Ask/Bid price lines, chart tabs, split layouts and a lower-timeframe Magnifier.
- Customizable timeframes, including `45m` and custom ones.
- Drawing tools with magnet and angle snapping, undo and redo.
- One-click Quick Order, Setup tool with SL/TP snap-to-box, and a full order ticket (market, limit, stop, SL/TP).
- Watchlist with collapsible symbol groups, card drag-and-drop, and unified `SymbolSearch` modal.
- Multi-Accounts & Copy Trader: account-hashed `H4` Symbol Matching, Trade Match System, proportional equity sizing, and isolated MT5 terminal copies.
- Guardian risk rules: pre-trade max-risk blocking, Protect SL, daily loss/drawdown limits, and cooldowns.
- Agenda: monthly PnL calendar and performance metrics.
- Economic news from ForexFactory, TradingView or FXStreet, with day boxes, red live-time line, automatic post-release `Actual` enrichment, chart markers, and high-impact alerts.
- Price alarms with priority colors, custom sounds, and chart lines.
- Native Windows notifications, Notification Center, Hide MT5 taskbar windows, and transparency / click-through overlay.
- 10 languages with automatic Windows UI language detection on first launch: English, Türkçe, Deutsch, Français, Español, Italiano, Português, Hindi, Russian, and Urdu.

Community: [Discord](https://discord.gg/DVaUtwcwG) · See [CHANGELOG.md](CHANGELOG.md) for release details.

## Architecture

```text
MetaTrader 5 terminal(s) (terminal64.exe)
   ▲
   │ native named-pipe IPC
   │ (src/mt5_pipe.rs & src/multi_account/)
   ▼
advanced-meta-ui (NativeBridge)
   └── src/multi_account/ (copy trader, pair matching & sync in the same process)
```

`NativeBridge` communicates directly with MetaTrader 5 over native Windows named pipes (no Python runtime required).

| Path | Contents |
|------|----------|
| `src/` | `advanced-meta-ui`, the main application |
| `src/multi_account/` | Multi-account manager, copy trader engine, pair matching, and pipe sync |

## Prerequisites to run

- Windows with MetaTrader 5 installed and logged in to an account.

## Prerequisites to build
- Rust, stable `x86_64-pc-windows-msvc` toolchain.

## Build and run

```powershell
cargo test
cargo build --release
.\target\release\advanced-meta-ui.exe
```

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
