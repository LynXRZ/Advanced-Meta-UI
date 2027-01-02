# Changelog

## [v0.2.2] - 2027-01-02

### Added
- **Setup Tool Extra Options (Multiple TPs & Cluster Entry)**: Added a tabbed **Extra Options** switch for **Multiple TPs** (including TP1–TP5 with adjustable per-target lot sizes, percentage readouts, and 3D thumbwheels) and **Cluster Entry** (multiple entry levels between Entry and SL sharing one TP), fully wired to Multi Accounts and Guardian.
- **Notification & Alarm Placement**: Added a 6-position placement picker (4 corners + 2 centers, defaulting to Top Center) with an interactive window diagram in both the Alarms drawer and **Settings -> General**.
- **Ctrl+Drag Multi-Drawing Selection & Alarm Notes**: Added `Ctrl + Drag` box selection to select, move, or delete multiple drawings at once (including Brush/Highlighter), plus inline editable notes on alarm cards.
- **Bottom-Bar Clock & DST Timezone**: Added a clickable clock and timezone selector on the bottom status bar with automatic DST-aware offset updates.
- **Windows Installers**: Added Inno Setup (`.exe`) and WiX (`.msi`) installer configurations with `build-setup.bat`.

### Changed
- **UI, Theme & Animations**: Set default font to `Segoe UI 13 px`; moved the Dark/Light mode switch to **Settings -> Themes** with smooth transitions; removed legacy EMA 20/50 color options; matched left/right rail sizes with larger icons; added smooth slide animations for the right drawer and Toolbox (instant manual resize); compacted Alarm cards to 2 lines with clickable `I`/`II`/`III` priority boxes synced to priority sounds.
- **Setup Tool R-Multiple & Controls**: Post-execution SL moves now update SL `R` relative to the initial setup reference without shifting TP `R` (also across Multi Accounts); added 3D thumbwheels and SVG close icons across adjustable inputs.
- **Tabs & Broker Switching**: Adding a tab via `+` opens symbol search and assigns the chosen symbol; multi-chart layouts duplicate the first chart's symbol; switching brokers automatically updates chart symbols to the matched broker symbol; per-chart `auto_price_scale` now persists across restarts.
- **FX Sessions & News**: Grayed out FX Sessions when the market is closed and added TradingView/FXStreet future-news support.

### Fixed
- **UX, Tray & Layout**: Removed raw MT5 retcode numbers from user notifications; system tray Exit confirmation now brings the window to the foreground; fixed Toolbox grid divider lines, right drawer animation/Alarms panel overflow, and removed hit-count lines from the right Alarms drawer (kept in Toolbox Alarms).

## [v0.2.1-Beta] - 2026-12-31

### Added
- **RSI & MACD Oscillators**: Added `RSI` and `MACD (12, 26, 9)` indicators rendered in resizable sub-panes above the bottom time bar, with customizable periods (`Period` / `Fast`, `Slow`, `Signal`), colors, and line widths.
- **Multi-Language Support & System Auto-Detection**: Added 8 new languages (`Deutsch`, `Español`, `Français`, `Hindi`, `Italiano`, `Português`, `Russian`, `Urdu`) in an alphabetically sorted Settings dropdown, automatic Windows UI language detection on first launch, and per-language supported font filtering/auto-switching (including `Nirmala UI` and system fallbacks).
- **Graphics Renderer Benchmark & Performance Tab**: Added `wgpu` (DirectX 12 / Vulkan) alongside `glow` (OpenGL) with a one-time startup benchmark that saves the faster backend, a new **Settings -> Performance** tab to switch backends or re-run the benchmark, and a **Dynamic Indicator Calculation** toggle to defer recalculation until parameter drag release.
- **Update Checker**: Added startup release-date update checking against GitHub Releases and a centered **Check for Updates** button in the Information drawer.
- **Timezone & FX Sessions**: Added Auto/manual UTC offset timezone selection in Settings and hourly markers on the FX Sessions timeline above News.
- **Chart Trade Actions & Partial Close**: Added SL/TP hover visibility and right-click/middle-click close/cancel on chart trade/order lines, plus **Partial Close** in Toolbox Trades with Multi-Account copy support.

### Changed
- **Split Config Files**: Split `workspace.json` into separate `workspace.json`, `drawings.json`, `accounts.json`, and `guardian.json` files.
- **Alarms, Toolbar & Right Rail**: Standardized alarms on `"Crosses"` with `Active` / `Passive` pill toggles, moved **Volume** into Indicators and **News** toggle onto the top bar, removed the Toolbox Calendar tab, and placed **Multi Accounts** and **Guardian** between **Information** and **Settings**.
- **Windowed Top Bar & Dragging**: Collapsed timeframes into a drop-down when windowed, prevented top-bar wrapping over window controls, and allowed dragging the unmaximized window from anywhere on the top bar.
- **Restricted Mode Defaults**: Multi Accounts and Guardian now default to off when Restricted Mode is disabled.

### Fixed
- **CPU & Rendering Performance**: Eliminated idle 450 ms `drawings.json` cloning/serialization, capped background tick/state repaints, added per-pane `IndicatorCache` with incremental live-bar updates and sub-pixel polyline decimation, and fixed the 2-second quiet/closed-market candle refetch loop.
- **Candle History Loading & Pipe Stability**: Switched MT5 named-pipe I/O to overlapped handles with per-call timeouts, added `bar_cache` and initial 2,000-candle backfill/preloading, and fixed bridge disconnects on tab switches and unavailable symbols.
- **Setup Tool, Toolbox & Oscillators**: Auto mode on the last candle now defaults to a market order, fixed Toolbox tab hover cursor, fixed Multi-Account partial-close sync, and bounded crosshair time badges strictly inside the bottom time bar.

## [v0.2.0-Beta] - 2026-12-29

### Added
- **Ask & Bid Price Lines**: Added live Ask and Bid horizontal price lines on the chart (enabled by default, toggleable in Settings).
- **Hide MT5 Taskbar Windows**: Added an option to hide connected MetaTrader 5 windows from the taskbar, with per-account `Show MT5` / `Hide MT5` overrides in Multi Accounts.
- **Account-Hashed Pair Matching & Auto-Scan**: Verified scanned symbols with `H4` candle similarity bound to `(master, slave)` account login hashes, automatic master-slave scanning on connection, and auto-unchecking sub-100% similarity pairs.
- **Native Windows Notifications**: Replaced PowerShell toast scripts with native Win32 `Shell_NotifyIconW` notifications owned by Advanced Meta UI, plus in-app Notification Center forwarding for Copy Trader.
- **Guardian Pre-Trade Risk Checks**: Added pre-trade per-trade risk validation and blocking before orders are sent, along with expanded edge-case protections.

### Changed
- **Removed Python Bridge Permanently**: Removed the legacy Python bridge and standardized on `NativeBridge`.
- **Viewed Account vs. Primary Account**: The top-bar account selector now switches only the viewed chart/account feed without changing the Primary Account used by Multi Accounts, Copy Trader, or Order Ticket.
- **News Drawer Overhaul**: Grouped events into day boxes with visible card borders, a red current-time separator line, today's past/revealed news kept visible even when `Show past news` is unchecked, automatic post-release `Actual` polling with cross-source enrichment (FXStreet/TradingView), and a per-event website reading icon.
- **Bottom Status Bar & Toolbox**: Moved the full account summary (`Balance`, `Equity`, `Margin`, `Free Margin`, `Margin Level`, and neutral/green/red `PnL`) into the bottom status bar, removed the duplicate Toolbox summary row, removed the Toolbox News tab and bottom-bar Toolbox button, and wired the notification icon (uniform size when active or inactive) to open the Toolbox Notifications tab.
- **Chart Symbol Search**: Clicking a chart pane's symbol button now opens the full `SymbolSearch` modal.
- **Alarm Priority Colors & Sounds**: Updated alarm notifications to use `I` (red), `II` (orange), `III` (yellow) without `[PX]` prefixes, and set default sounds to `I -> Pulse`, `II -> Chime`, `III -> Bell`.
- **SL/TP Snap-to-Box & Settings Cleanup**: Dragging an SL or TP handle onto another order's SL/TP box snaps both to the same price level; removed redundant window overlay options from Settings.

### Fixed
- **Guardian & Protect SL**: Fixed Protect SL enforcement, false daily-limit blocks, reverting SL loosened while Guardian was off upon re-enabling, and rejecting oversized initial SLs from being approved.
- **Pair Match & Multi-Account Stability**: Refactored Multi Accounts modules, fixed UI freezes during scanning/exit, fixed Algo Trading false-offline / high-CPU polling, and updated verified account counts (`N/N accounts verified`).

## [v0.1.2.3-Alpha] - 2026-12-24

### Added
- **First-Launch Changelog & USDT Donation Modal**: Automatically displays release notes on the first launch of a new version, followed by USDT donation addresses (`TRC20`, `ERC20`, `Solana`) with Copy and QR code buttons.
- **Notification Center & Sounds**:
  - Added a centralized Notification Center displaying toast notifications at the bottom-center of the screen, a **Notification History** tab in the Toolbox, and a notification count indicator on the bottom bar.
  - Added Guardian rejection notifications when attempting to place orders after hitting a daily limit.
  - Added distinct audio alerts for order execution (market/limit/stop) and TP/SL hits.
- **Pair Matching System (Multi Accounts)**: Added a Pair Matching System popup to scan symbols and live prices between two accounts, match pairs using price and historical similarity, confirm matches, and automatically save/load mappings.
- **Faster Meta-to-Meta Execution**: Added a high-speed MT5-to-MT5 polling option in Multi Accounts with a CPU-usage confirmation warning dialog.
- **Searchable Indicator Catalog**: Moved indicators into a searchable Indicators drawer starting empty, with per-indicator settings (including converted MT5 built-in indicators such as Bollinger Bands).
- **Enhanced Alarms**:
  - Added 3 priority levels, per-alarm custom sound selection, repeat modes (play `Nx` times or every `X` minutes adjustable via drag/mouse wheel, or constant), in-app notifications, and optional bring-to-foreground + auto-switch/open chart tab on trigger.
  - Alarms can now be dragged by their price label on the chart, use larger text, and remain on-chart at 50% transparency after triggering.
- **News Countdown Pulse**: Added an optional pulsing/fading News icon ahead of high-impact news (5h: 10s, 2h: 5s, 1h: 3s, 30m: 2s).
- **SVG UI Icons & Roboto Font**: Replaced font-dependent glyph icons with bundled SVG icons and bundled **Roboto** (now the default font at `13 px`).
- **Navigation & Chart Controls**: Added `Ctrl+Tab` / `Ctrl+Shift+Tab` tab switching, mouse-wheel zooming on the time axis and vertical scaling on the price axis, and made the All Drawings settings box draggable.

### Changed
- **History & Timestamps**: Synced chart timestamps to PC local time and merged MT5 History `IN`/`OUT` deals into one row per trade.
- **Trade Labels & Status Bar**:
  - Active trade/order labels now show `BUY`/`SELL` lot size with profit/loss color-coded green/red in parentheses, plus `R` multiples to the left of `TP` and `SL` labels.
  - Clicking anywhere on the bottom status bar now toggles the Toolbox; removed the pair/candles/countdown summary from the bottom status bar.
  - Enlarged chart bottom time-axis font size and kept the candle viewport anchored when switching timeframes.
- **Toolbox Table Grid**: Improved grid border contrast and fixed alternating row shading from hiding every second row's bottom grid line.
- **Multi Accounts Default**: Set Auto-Copy default lot mode to proportional to equity.
- **Guardian Display Sign**: Updated `Realized today` and `Daily floating drawdown` to show profit as positive and loss/limits as negative (`-$...`).
- **Windows File Version**: Updated embedded executable `FileVersion` / `ProductVersion` to `0.1.2.3`.

### Fixed
- **Alarms in Background**: Fixed alarms not playing audio when the app/chart is in the background.
- **Multi Accounts Cancel Sync**: Fixed cancelling a pending limit/stop order directly in MetaTrader not removing the copied order on linked accounts.
- **News Icon & Same-Time Stacking**: Fixed News icon remaining red after all high-impact events for the day have passed (now reflects upcoming Medium/Low news), and ensured the highest-impact badge/line always renders on top when multiple news events share the same timestamp.
- **Price Axis Jitter**: Stabilized right price-axis width across live ticks so switching to non-default fonts no longer shifts chart candles by 1 pixel while still updating the price label font.

## [v0.1.2.2-Alpha-Quick-fix] - 2026-12-22

### Fixed
- Multi Accounts not copied from metatrader trades.
- Multi Accounts close sync when closing trades externally (e.g. from mobile).

## [v0.1.2.2-Alpha] - 2026-12-22

### Added
- **Restricted Mode & Disclaimers**: Added charting-only **Restricted Mode** (enabled by default) that blocks placing, modifying, or closing orders until disabled via Settings with an acceptance disclaimer (also added for Guardian).
- **Trade Match System**: Added ticket-ID SHA-256 hashing and automatic order matching (market, limit, and stop) across Multi Accounts; SL/TP syncing only applies to matched trades.
- **Multi-Account MT5 Copy Creator**: Added support for creating isolated MT5 terminal copies (`terminal64.exe`, `MetaEditor64.exe`, `metatester64.exe`) under `%APPDATA%\AdvancedMetaUI\Terminals`.
- **Trade Setup Dollar Levels & Persistence**:
  - `SL` and `TP` (`TP1..TPn`) badges on the chart now display computed dollar risk/reward (`-$...` / `+$...`), centered on the setup box with an equal `14.0` font size (respecting `Hide Sensitive Info`).
  - Setup tool's left handle can now be dragged horizontally (`left`/`right`) as well as vertically.
  - Setup popup Risk section now shows `%`, `$`, and `Lot` in 3 columns with editable inputs under each option, velocity-sensitive mouse-wheel stepping on `%` (`0.01%` slow / `0.10%` fast, 2 decimal places), and persistent Risk & Order Type (`Auto`/`Market`/`Limit`/`Stop`) defaults.
- **Build Helper**: Added `build-release.bat` for one-click release builds.

### Changed
- **Unified Multi Accounts & Copy Trader**: Merged Copy Trader into **Multi Accounts** (`src/app/copy_trader.rs` removed), with draggable account cards (lock-order toggle, light-green active highlight) where the top account acts as Master.
- **NativeBridge Default**: Renamed `RustOnly` bridge mode to `NativeBridge` and made it the default.
- **Status-Tinted Right Rail**: Multi Accounts (green when active), Alarm (orange when active), Calendar (green/red for monthly profit/loss), and News (red on high-impact news days).
- **Readability & Polish**: Increased small UI font sizes (`TextStyle::Small` and Agenda labels), improved Dark Mode selection contrast, and added a red hover box to modal `X` close buttons.

### Fixed
- **Startup MT5 Launch & Chart Auto-Load**: Fixed automatic MT5 launching for enabled Multi Account terminals and automatic chart data loading once terminals are ready.
- **Copy Trading & Algo Trading**: Fixed duplicate order copying (`AMUI:B`), added an Algo Trading disabled warning popup/startup guard, and fixed Turkish/English localization in auto-trade submenus.
- **Guardian Daily Floating Drawdown**: Fixed phantom positive floating drawdown calculation.
- **Agenda Commissions**: Merged same-day entry (`IN`) commissions into closing trade rows in the day view.
- **UI & Popups**: Fixed modal `X` close button click handling, vertical Favorites toolbar width expansion, and right-rail border/resize behavior.

## [v0.1.2.1-Alpha] - 2026-12-18

### Fixed

#### Copy Trade bugfix (thanks to Duygu)
- `AMUI:`-tagged positions and orders no longer fuzzy-pair with unrelated same-symbol positions/orders across accounts when syncing SL/TP.
- Added a main Copy Trade switch at the top of the Multi Accounts panel (and in Copy Trader). Cross-account options, Start/broadcast actions and SL/TP/Close syncing are only active when the main switch is enabled.

#### Calendar timezone bugfix
- Fixed the Agenda day-hop bug: the broker's `server_offset` is now subtracted from the MT5 server-clock `deal.time` before converting to Windows' local calendar day, so late-evening and month-end trades stay on the right day.

### Changed

#### Guardian improvements
- The **Guarded Accounts** controls (`Monitor multi-account slots` and the per-account checkboxes) are disabled whenever Guardian is inactive, and multi-slot monitoring is strictly gated on Guardian being enabled.

## [v0.1.2-Alpha] - 2026-12-17

### Added

#### Agenda and performance
- **Agenda** drawer with a monthly PnL calendar to track profit or loss day by day and month by month.
- Monthly win/loss totals: gross profit and loss, winning and losing trade counts, and winning and losing days.
- Monthly performance metrics: Net PnL, Return %, Gross Profit/Loss, Profit Factor, Win Rate, Expectancy, Risk/Reward, Average Win/Loss, Best/Worst Trade, Max Drawdown (on the month's realized PnL) and annualized Sharpe Ratio (√252, risk-free rate 0).
- Live floating PnL is included in today's and the current month's PnL.

#### Economic news
- ForexFactory, TradingView and FXStreet feeds, cached on disk and in memory with a 15-minute refresh. HTTP 429 rate limiting is reported with a suggestion to use another source.
- Importance filters, "Show past news" and "Show news on the chart".
- Audio alert when a high-impact event is 5 minutes away.
- Impact-colored countdown under the next news marker at the bottom of the chart.

#### Quick Order
- Collapsible Quick Order toggle in the chart header. Its Sell/Buy market-order controls open centered below it.
- Lot-size input with a `0.01` minimum.

#### Timeframes
- Customizable top-bar timeframes (default `1m, 5m, 15m, 30m, 45m, 1h, 4h, D, W, M`); right-click to add, remove or type a custom timeframe.
- Normal and Small (vertical dropdown) selector modes.
- The Magnifier lower timeframe is remembered per chart timeframe.
- Hold the left button and right-click on the chart to toggle the Magnifier.

#### Alarms
- Optional horizontal alarm line on the chart with its own style (Solid/Dashed/Dotted), color and width.
- "Hide alarm from the chart if triggered".
- "Ask or Bid" triggering with automatic direction detection (`Rises to` / `Falls to`).

#### Drawings, reordering and layering
- Expanded drawing tools in six left-bar groups:
  - Lines: Trend Line, Ray, Extended Line, Horizontal Line, Horizontal Ray, Vertical Line, Cross Line, Channel, Arrow.
  - Fibonacci and range: Fib Retracement, Fib Extension, Price Range.
  - Shapes: Rectangle, Ellipse, Triangle.
  - Brushes: Brush, Highlighter.
  - Text: Text Note, Callout.
  - Trade and measure: Long Setup, Short Setup, Measure.
- Drag drawings in the drawing list to reorder them, which changes their layering on the chart, or to move them into and out of groups.

#### Favorites and mouse wheel
- Floating, draggable Favorites drawing toolbar, horizontal or vertical, shown or hidden with the star button on the left bar.
- Star icons in the tool popups add or remove individual favorites.
- Radial favorites wheel: hold the right mouse button on the chart, move to a tool around the cursor and release to select it.

#### UI
- `Ctrl+Z` / `Ctrl+Y` drawing undo and redo.
- Box drawings have 8 resize dots and separate line and fill colors.
- Indicators tab on the right bar (marked "Under construction").
- 2D `Size` setting that scales chart tabs proportionally.
- Titlebar Transparency button (left of Minimize): activates immediately; right-click for opacity and click-through.

### Changed
- The top menus are replaced by draggable chart tabs to the left of the timeframe selector. New tabs are named after their pair; middle-click closes a tab (there is no `×` button).
- Left-bar drawing tools are now compact group popups; each group button shows its last-used tool.
- Transparency turns off when the window regains focus from another app, and the app no longer starts in that state. `Ctrl+Shift+F12` toggles it with click-through.
- Per-tool drawing defaults, with a 1 px line width.
- Default font is Tahoma `12.5`; the font-size slider no longer jitters while dragging.
- Brush tool stays selected after a stroke.

### Removed
- `start-app.bat`, `start-dev.bat` and `start-dev.ps1`. Build and run with Cargo (see [README](README.md)).

## [0.1.1-alpha] - 2026-12-16

- Integrated copy trader.
- Lower-timeframe (LTF) Magnifier layer.
- Magnet and Shift angle snapping.
- Overlay mode.
- SVG icons.
- Guardian and zoom fixes.

The earlier tag `v0.1.0-alpha` is not covered here.
