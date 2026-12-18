# Changelog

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
