use eframe::egui::{self, Button, OpenUrl, Ui};

use crate::chart::{ChartLayout, ChartStyle};
use crate::drawings::DrawingTool;
use crate::multi_account::AccountSlotState;
use crate::protocol::Timeframe;
use crate::theme::AppTheme;
use crate::worker::Mt5TerminalInfo;

#[derive(Debug, Clone)]
pub enum MenuCommand {
    SwitchSymbol(String),
    SwitchTimeframe(Timeframe),
    SelectTerminal(String),
    OpenDataFolder,
    LaunchMetaEditor,
    ExitApp,
    ToggleToolbar,
    ToggleDrawingToolbar,
    ToggleStatusBar,
    ToggleWatchlist,
    ToggleAccounts,
    OpenOrderTicket,
    ToggleToolbox,
    FocusSymbols,
    SetTheme(AppTheme),
    OpenSettings,
    ToggleFullscreen,
    SetChartLayout(ChartLayout),
    SetChartStyle(ChartStyle),
    SelectDrawingTool(DrawingTool),
    ClearDrawings,
    ToggleGrid,
    ToggleAutoScroll,
    ToggleChartShift,
    ToggleVolume,
    ToggleEma20,
    ToggleEma50,
    ToggleTradeLines,
    ZoomIn,
    ZoomOut,
    ResetView,
    RefreshChart,
    ShowAllPanels,
    FocusChartOnly,
    OpenAbout,
}

pub struct MenuBarState<'a> {
    pub active_symbol: &'a str,
    pub timeframe: Timeframe,
    pub watchlist: &'a [String],
    pub all_symbols: &'a [String],
    pub terminals: &'a [Mt5TerminalInfo],
    pub selected_terminal: &'a str,
    pub primary_terminal: &'a str,
    pub multi_slots: &'a [AccountSlotState],
    pub show_toolbar: bool,
    pub show_drawing_toolbar: bool,
    pub show_status_bar: bool,
    pub show_watchlist: bool,
    pub show_accounts: bool,
    pub show_toolbox: bool,
    pub theme: AppTheme,
    pub fullscreen: bool,
    pub chart_layout: ChartLayout,
    pub panes_summary: &'a [(String, Timeframe)],
    pub active_pane: usize,
    pub chart_style: ChartStyle,
    pub show_grid: bool,
    pub auto_scroll: bool,
    pub chart_shift: bool,
    pub show_volume: bool,
    pub show_ema20: bool,
    pub show_ema50: bool,
    pub show_trade_lines: bool,
    pub hide_sensitive_info: bool,
}

fn action_btn(ui: &mut Ui, label: &str, shortcut: &str) -> bool {
    let mut btn = Button::new(label);
    if !shortcut.is_empty() {
        btn = btn.shortcut_text(shortcut);
    }
    if ui.add(btn).clicked() {
        ui.close();
        true
    } else {
        false
    }
}

fn check_btn(ui: &mut Ui, checked: bool, label: &str, shortcut: &str) -> bool {
    let prefix = if checked { "✓ " } else { "    " };
    let mut btn = Button::new(format!("{prefix}{label}"));
    if !shortcut.is_empty() {
        btn = btn.shortcut_text(shortcut);
    }
    if ui.add(btn).clicked() {
        ui.close();
        true
    } else {
        false
    }
}

fn disabled_item(ui: &mut Ui, label: &str, shortcut: &str) {
    let mut btn = Button::new(label);
    if !shortcut.is_empty() {
        btn = btn.shortcut_text(shortcut);
    }
    ui.add_enabled(false, btn);
}

/// Renders the MetaTrader 5 style top menu bar (`File`, `View`, `Insert`, `Charts`, `Tools`, `Window`, `Help`).
pub fn render_mt5_menubar(ui: &mut Ui, state: &MenuBarState<'_>) -> Option<MenuCommand> {
    let mut cmd: Option<MenuCommand> = None;

    egui::MenuBar::new().ui(ui, |ui| {
        // 1. File
        ui.menu_button("File", |ui| {
            ui.menu_button("New Chart", |ui| {
                for sym in state.watchlist {
                    if check_btn(ui, *sym == state.active_symbol, sym, "") {
                        cmd = Some(MenuCommand::SwitchSymbol(sym.clone()));
                    }
                }
                let extras: Vec<&String> = state
                    .all_symbols
                    .iter()
                    .filter(|s| !state.watchlist.contains(s))
                    .take(20)
                    .collect();
                if !extras.is_empty() {
                    ui.separator();
                    ui.menu_button("More Symbols", |ui| {
                        for sym in extras {
                            if action_btn(ui, sym, "") {
                                cmd = Some(MenuCommand::SwitchSymbol(sym.clone()));
                            }
                        }
                    });
                }
            });
            ui.menu_button("Open Deleted", |ui| {
                disabled_item(ui, "No closed charts", "");
            });
            ui.menu_button("Profiles", |ui| {
                check_btn(ui, true, "Default", "");
                ui.separator();
                disabled_item(ui, "Save As...", "");
                disabled_item(ui, "Remove", "");
            });
            ui.separator();
            disabled_item(ui, "Close", "Ctrl+F4");
            disabled_item(ui, "Save", "Ctrl+S");
            disabled_item(ui, "Save As Picture...", "");
            if action_btn(ui, "Open Data Folder", "") {
                cmd = Some(MenuCommand::OpenDataFolder);
            }
            ui.separator();
            disabled_item(ui, "Print Setup...", "");
            disabled_item(ui, "Print Preview", "");
            disabled_item(ui, "Print...", "Ctrl+P");
            ui.separator();
            ui.menu_button("Switch Primary Account", |ui| {
                let auto_lbl = if state.selected_terminal.is_empty()
                    && !state.primary_terminal.is_empty()
                {
                    let active_suffix = state
                        .multi_slots
                        .iter()
                        .find(|s| s.exe_path.eq_ignore_ascii_case(state.primary_terminal))
                        .map(|s| match &s.account {
                            Some(a) if !state.hide_sensitive_info => {
                                format!(" ({} #{})", s.label, a.login)
                            }
                            Some(_) => format!(" ({} #••••)", s.label),
                            None => format!(" ({})", s.label),
                        })
                        .unwrap_or_default();
                    format!("Auto MT5 Terminal{active_suffix}")
                } else {
                    "Auto MT5 Terminal".to_string()
                };
                if check_btn(
                    ui,
                    state.selected_terminal.is_empty(),
                    &auto_lbl,
                    "",
                ) {
                    cmd = Some(MenuCommand::SelectTerminal(String::new()));
                }
                for term in state.terminals {
                    let is_primary = !state.primary_terminal.is_empty()
                        && state.primary_terminal.eq_ignore_ascii_case(&term.exe_path);
                    let acct_suffix = state
                        .multi_slots
                        .iter()
                        .find(|s| s.exe_path.eq_ignore_ascii_case(&term.exe_path))
                        .and_then(|s| {
                            s.account.as_ref().map(|a| {
                                if state.hide_sensitive_info {
                                    " (#••••)".to_string()
                                } else {
                                    format!(" (#{})", a.login)
                                }
                            })
                        })
                        .unwrap_or_default();
                    let primary_tag = if is_primary { " [Primary]" } else { "" };
                    let item_lbl = format!("{}{}{}", term.label, acct_suffix, primary_tag);
                    if check_btn(
                        ui,
                        state.selected_terminal.eq_ignore_ascii_case(&term.exe_path),
                        &item_lbl,
                        "",
                    ) {
                        cmd = Some(MenuCommand::SelectTerminal(term.exe_path.clone()));
                    }
                }
            });
            disabled_item(ui, "Login to Trade Account...", "");
            ui.separator();
            if action_btn(ui, "Exit", "Alt+F4") {
                cmd = Some(MenuCommand::ExitApp);
            }
        });

        // 2. View
        ui.menu_button("View", |ui| {
            ui.menu_button("Theme", |ui| {
                if check_btn(ui, state.theme == AppTheme::Dark, "Dark Theme", "") {
                    cmd = Some(MenuCommand::SetTheme(AppTheme::Dark));
                }
                if check_btn(ui, state.theme == AppTheme::Light, "Light Theme", "") {
                    cmd = Some(MenuCommand::SetTheme(AppTheme::Light));
                }
            });
            ui.menu_button("Languages", |ui| {
                check_btn(ui, true, "English", "");
            });
            ui.menu_button("Toolbars", |ui| {
                if check_btn(ui, state.show_toolbar, "Standard / Timeframes", "") {
                    cmd = Some(MenuCommand::ToggleToolbar);
                }
                if check_btn(ui, state.show_drawing_toolbar, "Line Studies (Drawing Tools)", "") {
                    cmd = Some(MenuCommand::ToggleDrawingToolbar);
                }
            });
            if check_btn(ui, state.show_status_bar, "Status Bar", "") {
                cmd = Some(MenuCommand::ToggleStatusBar);
            }
            disabled_item(ui, "Charts Bar", "");
            ui.separator();
            if action_btn(ui, "Symbols", "Ctrl+U") {
                cmd = Some(MenuCommand::FocusSymbols);
            }
            disabled_item(ui, "Depth of Market", "Alt+B");
            ui.separator();
            if check_btn(ui, state.show_watchlist, "Market Watch", "Ctrl+M") {
                cmd = Some(MenuCommand::ToggleWatchlist);
            }
            if check_btn(ui, state.show_accounts, "Multi-Account Pipes", "") {
                cmd = Some(MenuCommand::ToggleAccounts);
            }
            disabled_item(ui, "Data Window", "Ctrl+D");
            disabled_item(ui, "Navigator", "Ctrl+N");
            if check_btn(ui, state.show_toolbox, "Toolbox", "Ctrl+T") {
                cmd = Some(MenuCommand::ToggleToolbox);
            }
            disabled_item(ui, "Strategy Tester", "Ctrl+R");
            ui.separator();
            if check_btn(ui, state.fullscreen, "Full Screen", "F11") {
                cmd = Some(MenuCommand::ToggleFullscreen);
            }
        });

        // 3. Insert
        ui.menu_button("Insert", |ui| {
            ui.menu_button("Indicators", |ui| {
                ui.menu_button("Trend", |ui| {
                    if check_btn(ui, state.show_ema20, "Moving Average (EMA 20)", "") {
                        cmd = Some(MenuCommand::ToggleEma20);
                    }
                    if check_btn(ui, state.show_ema50, "Moving Average (EMA 50)", "") {
                        cmd = Some(MenuCommand::ToggleEma50);
                    }
                    ui.separator();
                    disabled_item(ui, "Bollinger Bands", "");
                    disabled_item(ui, "Ichimoku Kinko Hyo", "");
                    disabled_item(ui, "Parabolic SAR", "");
                });
                ui.menu_button("Oscillators", |ui| {
                    disabled_item(ui, "Relative Strength Index (RSI)", "");
                    disabled_item(ui, "MACD", "");
                    disabled_item(ui, "Stochastic Oscillator", "");
                    disabled_item(ui, "Commodity Channel Index (CCI)", "");
                });
                ui.menu_button("Volumes", |ui| {
                    if check_btn(ui, state.show_volume, "Volumes (Histogram)", "") {
                        cmd = Some(MenuCommand::ToggleVolume);
                    }
                    disabled_item(ui, "Accumulation/Distribution", "");
                    disabled_item(ui, "Money Flow Index", "");
                });
                ui.menu_button("Bill Williams", |ui| {
                    disabled_item(ui, "Alligator", "");
                    disabled_item(ui, "Awesome Oscillator", "");
                    disabled_item(ui, "Fractals", "");
                });
                ui.menu_button("Custom", |ui| {
                    disabled_item(ui, "No custom indicators loaded", "");
                });
            });
            ui.menu_button("Objects", |ui| {
                ui.menu_button("Lines", |ui| {
                    if action_btn(ui, "Vertical Line", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::VerticalLine));
                    }
                    if action_btn(ui, "Horizontal Line", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::HorizontalLine));
                    }
                    if action_btn(ui, "Trendline", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::TrendLine));
                    }
                    if action_btn(ui, "Ray", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Ray));
                    }
                });
                ui.menu_button("Channels", |ui| {
                    if action_btn(ui, "Equidistant Channel", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Channel));
                    }
                    disabled_item(ui, "Linear Regression Channel", "");
                });
                ui.menu_button("Gann", |ui| {
                    disabled_item(ui, "Gann Line", "");
                    disabled_item(ui, "Gann Fan", "");
                    disabled_item(ui, "Gann Grid", "");
                });
                ui.menu_button("Fibonacci", |ui| {
                    if action_btn(ui, "Fibonacci Retracement", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::FibRetracement));
                    }
                    disabled_item(ui, "Fibonacci Expansion", "");
                });
                ui.menu_button("Shapes", |ui| {
                    if action_btn(ui, "Rectangle", "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Rectangle));
                    }
                    disabled_item(ui, "Triangle", "");
                    disabled_item(ui, "Ellipse", "");
                });
                ui.menu_button("Arrows", |ui| {
                    disabled_item(ui, "Arrow Up", "");
                    disabled_item(ui, "Arrow Down", "");
                    disabled_item(ui, "Check Sign", "");
                });
            });
            ui.menu_button("Experts", |ui| {
                disabled_item(ui, "Run inside MT5 terminal", "");
            });
            ui.menu_button("Scripts", |ui| {
                disabled_item(ui, "Run inside MT5 terminal", "");
            });
        });

        // 4. Charts
        ui.menu_button("Charts", |ui| {
            disabled_item(ui, "Depth of Market", "Alt+B");
            ui.menu_button("Indicator List", |ui| {
                if check_btn(ui, state.show_ema20, "EMA 20", "") {
                    cmd = Some(MenuCommand::ToggleEma20);
                }
                if check_btn(ui, state.show_ema50, "EMA 50", "") {
                    cmd = Some(MenuCommand::ToggleEma50);
                }
                if check_btn(ui, state.show_volume, "Volumes", "") {
                    cmd = Some(MenuCommand::ToggleVolume);
                }
            });
            ui.menu_button("Objects", |ui| {
                disabled_item(ui, "Object List", "Ctrl+B");
                if action_btn(ui, "Delete All Objects", "") {
                    cmd = Some(MenuCommand::ClearDrawings);
                }
            });
            ui.separator();
            if check_btn(ui, state.chart_style == ChartStyle::Bars, "Bar Chart", "Alt+1") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Bars));
            }
            if check_btn(ui, state.chart_style == ChartStyle::Candlesticks, "Candlesticks", "Alt+2") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Candlesticks));
            }
            if check_btn(ui, state.chart_style == ChartStyle::Line, "Line Chart", "Alt+3") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Line));
            }
            ui.separator();
            ui.menu_button("Timeframes", |ui| {
                for tf in Timeframe::ALL {
                    let label = if tf == Timeframe::M45 {
                        "M45 (Synthetic)"
                    } else {
                        tf.as_str()
                    };
                    if check_btn(ui, state.timeframe == tf, label, "") {
                        cmd = Some(MenuCommand::SwitchTimeframe(tf));
                    }
                }
            });
            ui.menu_button("Templates", |ui| {
                disabled_item(ui, "Save Template...", "");
                disabled_item(ui, "Load Template...", "");
                disabled_item(ui, "Remove Template", "");
            });
            ui.separator();
            if check_btn(ui, state.show_grid, "Grid", "Ctrl+G") {
                cmd = Some(MenuCommand::ToggleGrid);
            }
            if check_btn(ui, state.auto_scroll, "Auto Scroll", "") {
                cmd = Some(MenuCommand::ToggleAutoScroll);
            }
            if check_btn(ui, state.chart_shift, "Chart Shift", "") {
                cmd = Some(MenuCommand::ToggleChartShift);
            }
            if check_btn(ui, state.show_volume, "Volumes", "Ctrl+L") {
                cmd = Some(MenuCommand::ToggleVolume);
            }
            if check_btn(ui, state.show_trade_lines, "Trade Levels (Entry / SL / TP)", "") {
                cmd = Some(MenuCommand::ToggleTradeLines);
            }
            ui.separator();
            if action_btn(ui, "Zoom In", "+") {
                cmd = Some(MenuCommand::ZoomIn);
            }
            if action_btn(ui, "Zoom Out", "-") {
                cmd = Some(MenuCommand::ZoomOut);
            }
            if action_btn(ui, "Reset Scale / View", "") {
                cmd = Some(MenuCommand::ResetView);
            }
            disabled_item(ui, "Step by Step", "F12");
            if action_btn(ui, "Refresh", "") {
                cmd = Some(MenuCommand::RefreshChart);
            }
            disabled_item(ui, "Properties...", "F8");
        });

        // 5. Tools
        ui.menu_button("Tools", |ui| {
            if action_btn(ui, "New Order", "F9") {
                cmd = Some(MenuCommand::OpenOrderTicket);
            }
            disabled_item(ui, "Strategy Tester", "Ctrl+R");
            disabled_item(ui, "Global Variables", "F3");
            if action_btn(ui, "MetaQuotes Language Editor", "F4") {
                cmd = Some(MenuCommand::LaunchMetaEditor);
            }
            disabled_item(ui, "Task Manager", "F2");
            ui.separator();
            if action_btn(ui, "Settings...", "") {
                cmd = Some(MenuCommand::OpenSettings);
            }
        });

        // 6. Window
        ui.menu_button("Window", |ui| {
            ui.menu_button("Chart Layout (1-8)", |ui| {
                for layout in ChartLayout::ALL {
                    if check_btn(ui, state.chart_layout == layout, layout.label(), "") {
                        cmd = Some(MenuCommand::SetChartLayout(layout));
                    }
                }
            });
            ui.separator();
            if action_btn(ui, "Show All Panels", "") {
                cmd = Some(MenuCommand::ShowAllPanels);
            }
            if action_btn(ui, "Chart Focus Mode (Hide Sidebars)", "") {
                cmd = Some(MenuCommand::FocusChartOnly);
            }
            ui.separator();
            for (idx, (sym, tf)) in state.panes_summary.iter().enumerate() {
                check_btn(
                    ui,
                    idx == state.active_pane,
                    &format!("{}  {}, {}", idx + 1, sym, tf.as_str()),
                    "",
                );
            }
        });

        // 7. Help
        ui.menu_button("Help", |ui| {
            if action_btn(ui, "Help Topics", "F1") {
                ui.ctx().open_url(OpenUrl::new_tab(
                    "https://www.metatrader5.com/en/terminal/help",
                ));
            }
            disabled_item(ui, "Video Guides", "");
            if action_btn(ui, "MQL5 Documentation", "") {
                ui.ctx().open_url(OpenUrl::new_tab("https://www.mql5.com/en/docs"));
            }
            if action_btn(ui, "MQL5 Community", "") {
                ui.ctx().open_url(OpenUrl::new_tab("https://www.mql5.com"));
            }
            disabled_item(ui, "Check for Updates", "");
            ui.separator();
            if action_btn(ui, "About...", "") {
                cmd = Some(MenuCommand::OpenAbout);
            }
        });
    });

    cmd
}
