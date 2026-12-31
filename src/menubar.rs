// The top menu bar is no longer shown; only `MenuCommand` is still used (hotkeys).
#![allow(dead_code)]

use eframe::egui::{self, Button, OpenUrl, Ui};

use crate::chart::{ChartLayout, ChartStyle};
use crate::drawings::DrawingTool;
use crate::i18n::{Language, MenuStrings};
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
    ToggleAlwaysOnTop,
    SetWindowOpacity(f32),
    ToggleClickThrough,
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
    pub language: Language,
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
    pub always_on_top: bool,
    pub window_opacity: f32,
    pub click_through: bool,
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
    let mut btn = if checked {
        Button::image_and_text(
            crate::ui_icons::svg_image(
                crate::ui_icons::UiIcon::Check,
                12.0,
                ui.visuals().text_color(),
            ),
            label,
        )
    } else {
        Button::new(format!("    {label}"))
    };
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
    let m: &MenuStrings = &state.language.strings().menu;

    egui::MenuBar::new().ui(ui, |ui| {
        // 1. File
        ui.menu_button(m.file, |ui| {
            ui.menu_button(m.file_new_chart, |ui| {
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
                    ui.menu_button(m.file_more_symbols, |ui| {
                        for sym in extras {
                            if action_btn(ui, sym, "") {
                                cmd = Some(MenuCommand::SwitchSymbol(sym.clone()));
                            }
                        }
                    });
                }
            });
            ui.menu_button(m.file_open_deleted, |ui| {
                disabled_item(ui, m.file_no_closed_charts, "");
            });
            ui.menu_button(m.file_profiles, |ui| {
                check_btn(ui, true, m.file_default, "");
                ui.separator();
                disabled_item(ui, m.file_save_as, "");
                disabled_item(ui, m.file_remove, "");
            });
            ui.separator();
            disabled_item(ui, m.file_close, "Ctrl+F4");
            disabled_item(ui, m.file_save, "Ctrl+S");
            disabled_item(ui, m.file_save_as_picture, "");
            if action_btn(ui, m.file_open_data_folder, "") {
                cmd = Some(MenuCommand::OpenDataFolder);
            }
            ui.separator();
            disabled_item(ui, m.file_print_setup, "");
            disabled_item(ui, m.file_print_preview, "");
            disabled_item(ui, m.file_print, "Ctrl+P");
            ui.separator();
            ui.menu_button(m.file_switch_primary_account, |ui| {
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
                    format!("{}{active_suffix}", m.file_auto_mt5_terminal)
                } else {
                    m.file_auto_mt5_terminal.to_string()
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
            disabled_item(ui, m.file_login_to_trade_account, "");
            ui.separator();
            if action_btn(ui, m.file_exit, "Alt+F4") {
                cmd = Some(MenuCommand::ExitApp);
            }
        });

        // 2. View
        ui.menu_button(m.view, |ui| {
            ui.menu_button(m.view_theme, |ui| {
                if check_btn(ui, state.theme == AppTheme::Dark, m.view_dark_theme, "") {
                    cmd = Some(MenuCommand::SetTheme(AppTheme::Dark));
                }
                if check_btn(ui, state.theme == AppTheme::Light, m.view_light_theme, "") {
                    cmd = Some(MenuCommand::SetTheme(AppTheme::Light));
                }
            });
            ui.menu_button(m.view_languages, |ui| {
                check_btn(ui, true, state.language.display_name(), "");
            });
            ui.menu_button(m.view_toolbars, |ui| {
                if check_btn(ui, state.show_toolbar, m.view_standard_timeframes, "") {
                    cmd = Some(MenuCommand::ToggleToolbar);
                }
                if check_btn(ui, state.show_drawing_toolbar, m.view_line_studies, "") {
                    cmd = Some(MenuCommand::ToggleDrawingToolbar);
                }
            });
            if check_btn(ui, state.show_status_bar, m.view_status_bar, "") {
                cmd = Some(MenuCommand::ToggleStatusBar);
            }
            disabled_item(ui, m.view_charts_bar, "");
            ui.separator();
            if action_btn(ui, m.view_symbols, "Ctrl+U") {
                cmd = Some(MenuCommand::FocusSymbols);
            }
            disabled_item(ui, m.view_depth_of_market, "Alt+B");
            ui.separator();
            if check_btn(ui, state.show_watchlist, m.view_market_watch, "Ctrl+M") {
                cmd = Some(MenuCommand::ToggleWatchlist);
            }
            if check_btn(ui, state.show_accounts, m.view_multi_account_pipes, "") {
                cmd = Some(MenuCommand::ToggleAccounts);
            }
            disabled_item(ui, m.view_data_window, "Ctrl+D");
            disabled_item(ui, m.view_navigator, "Ctrl+N");
            if check_btn(ui, state.show_toolbox, m.view_toolbox, "Ctrl+T") {
                cmd = Some(MenuCommand::ToggleToolbox);
            }
            disabled_item(ui, m.view_strategy_tester, "Ctrl+R");
            ui.separator();
            if check_btn(ui, state.fullscreen, m.view_full_screen, "F11") {
                cmd = Some(MenuCommand::ToggleFullscreen);
            }
            ui.separator();
            let (aot_lbl, op_lbl, ct_lbl) = state.language.pick([
                ("Always on Top", "Opacity", "Click-Through"),
                ("Her Zaman Üstte", "Saydamlık", "Tıklama Geçişi"),
                ("Immer im Vordergrund", "Deckkraft", "Klickdurchlass"),
                ("Toujours au premier plan", "Opacité", "Clic traversant"),
                ("Siempre visible", "Opacidad", "Clic a través"),
                ("Sempre in primo piano", "Opacità", "Click passante"),
                ("Sempre visível", "Opacidade", "Clique através"),
                ("हमेशा सबसे ऊपर", "अपारदर्शिता", "क्लिक-थ्रू"),
                ("Поверх всех окон", "Непрозрачность", "Клик насквозь"),
                ("ہمیشہ سب سے اوپر", "غیر شفافیت", "کلک تھرو"),
            ]);
            if check_btn(ui, state.always_on_top, aot_lbl, "") {
                cmd = Some(MenuCommand::ToggleAlwaysOnTop);
            }
            if check_btn(ui, state.click_through, ct_lbl, "Ctrl+Shift+F12") {
                cmd = Some(MenuCommand::ToggleClickThrough);
            }
            let mut op_pct = (state.window_opacity * 100.0).round() as i32;
            ui.horizontal(|ui| {
                ui.label(op_lbl);
                if ui
                    .add(egui::Slider::new(&mut op_pct, 20..=100).suffix("%"))
                    .changed()
                {
                    cmd = Some(MenuCommand::SetWindowOpacity(op_pct as f32 / 100.0));
                }
            });
        });

        // 3. Insert
        ui.menu_button(m.insert, |ui| {
            ui.menu_button(m.insert_indicators, |ui| {
                ui.menu_button(m.insert_trend, |ui| {
                    if check_btn(ui, state.show_ema20, m.insert_ma_ema20, "") {
                        cmd = Some(MenuCommand::ToggleEma20);
                    }
                    if check_btn(ui, state.show_ema50, m.insert_ma_ema50, "") {
                        cmd = Some(MenuCommand::ToggleEma50);
                    }
                    ui.separator();
                    disabled_item(ui, m.insert_bollinger_bands, "");
                    disabled_item(ui, m.insert_ichimoku, "");
                    disabled_item(ui, m.insert_parabolic_sar, "");
                });
                ui.menu_button(m.insert_oscillators, |ui| {
                    disabled_item(ui, m.insert_rsi, "");
                    disabled_item(ui, m.insert_macd, "");
                    disabled_item(ui, m.insert_stochastic, "");
                    disabled_item(ui, m.insert_cci, "");
                });
                ui.menu_button(m.insert_volumes, |ui| {
                    if check_btn(ui, state.show_volume, m.insert_volumes_histogram, "") {
                        cmd = Some(MenuCommand::ToggleVolume);
                    }
                    disabled_item(ui, m.insert_accum_dist, "");
                    disabled_item(ui, m.insert_money_flow_index, "");
                });
                ui.menu_button(m.insert_bill_williams, |ui| {
                    disabled_item(ui, m.insert_alligator, "");
                    disabled_item(ui, m.insert_awesome_oscillator, "");
                    disabled_item(ui, m.insert_fractals, "");
                });
                ui.menu_button(m.insert_custom, |ui| {
                    disabled_item(ui, m.insert_no_custom_indicators, "");
                });
            });
            ui.menu_button(m.insert_objects, |ui| {
                ui.menu_button(m.insert_lines, |ui| {
                    if action_btn(ui, m.insert_vertical_line, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::VerticalLine));
                    }
                    if action_btn(ui, m.insert_horizontal_line, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::HorizontalLine));
                    }
                    if action_btn(ui, m.insert_trendline, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::TrendLine));
                    }
                    if action_btn(ui, m.insert_ray, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Ray));
                    }
                });
                ui.menu_button(m.insert_channels, |ui| {
                    if action_btn(ui, m.insert_equidistant_channel, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Channel));
                    }
                    disabled_item(ui, m.insert_linear_regression_channel, "");
                });
                ui.menu_button(m.insert_gann, |ui| {
                    disabled_item(ui, m.insert_gann_line, "");
                    disabled_item(ui, m.insert_gann_fan, "");
                    disabled_item(ui, m.insert_gann_grid, "");
                });
                ui.menu_button(m.insert_fibonacci, |ui| {
                    if action_btn(ui, m.insert_fib_retracement, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::FibRetracement));
                    }
                    if action_btn(ui, m.insert_fib_expansion, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::FibExtension));
                    }
                });
                ui.menu_button(m.insert_shapes, |ui| {
                    if action_btn(ui, m.insert_rectangle, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Rectangle));
                    }
                    if action_btn(ui, m.insert_triangle, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Triangle));
                    }
                    if action_btn(ui, m.insert_ellipse, "") {
                        cmd = Some(MenuCommand::SelectDrawingTool(DrawingTool::Ellipse));
                    }
                });
                ui.menu_button(m.insert_arrows, |ui| {
                    disabled_item(ui, m.insert_arrow_up, "");
                    disabled_item(ui, m.insert_arrow_down, "");
                    disabled_item(ui, m.insert_check_sign, "");
                });
            });
            ui.menu_button(m.insert_experts, |ui| {
                disabled_item(ui, m.insert_run_inside_mt5, "");
            });
            ui.menu_button(m.insert_scripts, |ui| {
                disabled_item(ui, m.insert_run_inside_mt5, "");
            });
        });

        // 4. Charts
        ui.menu_button(m.charts, |ui| {
            disabled_item(ui, m.view_depth_of_market, "Alt+B");
            ui.menu_button(m.charts_indicator_list, |ui| {
                if check_btn(ui, state.show_ema20, m.charts_ema20, "") {
                    cmd = Some(MenuCommand::ToggleEma20);
                }
                if check_btn(ui, state.show_ema50, m.charts_ema50, "") {
                    cmd = Some(MenuCommand::ToggleEma50);
                }
                if check_btn(ui, state.show_volume, m.charts_volumes, "") {
                    cmd = Some(MenuCommand::ToggleVolume);
                }
            });
            ui.menu_button(m.insert_objects, |ui| {
                disabled_item(ui, m.charts_object_list, "Ctrl+B");
                if action_btn(ui, m.charts_delete_all_objects, "") {
                    cmd = Some(MenuCommand::ClearDrawings);
                }
            });
            ui.separator();
            if check_btn(ui, state.chart_style == ChartStyle::Bars, m.charts_bar_chart, "") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Bars));
            }
            if check_btn(ui, state.chart_style == ChartStyle::Candlesticks, m.charts_candlesticks, "") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Candlesticks));
            }
            if check_btn(ui, state.chart_style == ChartStyle::Line, m.charts_line_chart, "") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Line));
            }
            if check_btn(ui, state.chart_style == ChartStyle::Renko, m.charts_renko_chart, "") {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Renko));
            }
            ui.separator();
            ui.menu_button(m.charts_timeframes, |ui| {
                for tf in Timeframe::ALL {
                    let short = tf.short_label();
                    let label = if tf == Timeframe::M45 {
                        m.charts_m45_synthetic
                    } else {
                        &short
                    };
                    if check_btn(ui, state.timeframe == tf, label, "") {
                        cmd = Some(MenuCommand::SwitchTimeframe(tf));
                    }
                }
            });
            ui.menu_button(m.charts_templates, |ui| {
                disabled_item(ui, m.charts_save_template, "");
                disabled_item(ui, m.charts_load_template, "");
                disabled_item(ui, m.charts_remove_template, "");
            });
            ui.separator();
            if check_btn(ui, state.show_grid, m.charts_grid, "Ctrl+G") {
                cmd = Some(MenuCommand::ToggleGrid);
            }
            if check_btn(ui, state.auto_scroll, m.charts_auto_scroll, "") {
                cmd = Some(MenuCommand::ToggleAutoScroll);
            }
            if check_btn(ui, state.chart_shift, m.charts_chart_shift, "") {
                cmd = Some(MenuCommand::ToggleChartShift);
            }
            if check_btn(ui, state.show_volume, m.charts_volumes, "Ctrl+L") {
                cmd = Some(MenuCommand::ToggleVolume);
            }
            if check_btn(ui, state.show_trade_lines, m.charts_trade_levels, "") {
                cmd = Some(MenuCommand::ToggleTradeLines);
            }
            ui.separator();
            if action_btn(ui, m.charts_zoom_in, "+") {
                cmd = Some(MenuCommand::ZoomIn);
            }
            if action_btn(ui, m.charts_zoom_out, "") {
                cmd = Some(MenuCommand::ZoomOut);
            }
            if action_btn(ui, m.charts_reset_view, "") {
                cmd = Some(MenuCommand::ResetView);
            }
            disabled_item(ui, m.charts_step_by_step, "F12");
            if action_btn(ui, m.charts_refresh, "") {
                cmd = Some(MenuCommand::RefreshChart);
            }
            disabled_item(ui, m.charts_properties, "F8");
        });

        // 5. Tools
        ui.menu_button(m.tools, |ui| {
            if action_btn(ui, m.tools_new_order, "F9") {
                cmd = Some(MenuCommand::OpenOrderTicket);
            }
            disabled_item(ui, m.view_strategy_tester, "Ctrl+R");
            disabled_item(ui, m.tools_global_variables, "F3");
            if action_btn(ui, m.tools_metaquotes_editor, "F4") {
                cmd = Some(MenuCommand::LaunchMetaEditor);
            }
            disabled_item(ui, m.tools_task_manager, "F2");
            ui.separator();
            if action_btn(ui, m.tools_settings, "") {
                cmd = Some(MenuCommand::OpenSettings);
            }
        });

        // 6. Window
        ui.menu_button(m.window, |ui| {
            ui.menu_button(m.window_chart_layout, |ui| {
                for layout in ChartLayout::ALL {
                    let layout_lbl = crate::i18n::chart_layout_label(state.language, layout);
                    if check_btn(ui, state.chart_layout == layout, layout_lbl, "") {
                        cmd = Some(MenuCommand::SetChartLayout(layout));
                    }
                }
            });
            ui.separator();
            if action_btn(ui, m.window_show_all_panels, "") {
                cmd = Some(MenuCommand::ShowAllPanels);
            }
            if action_btn(ui, m.window_focus_chart_only, "") {
                cmd = Some(MenuCommand::FocusChartOnly);
            }
            ui.separator();
            for (idx, (sym, tf)) in state.panes_summary.iter().enumerate() {
                check_btn(
                    ui,
                    idx == state.active_pane,
                    &format!("{}  {}, {}", idx + 1, sym, tf.short_label()),
                    "",
                );
            }
        });

        // 7. Help
        ui.menu_button(m.help, |ui| {
            if action_btn(ui, m.help_topics, "F1") {
                ui.ctx().open_url(OpenUrl::new_tab(
                    "https://www.metatrader5.com/en/terminal/help",
                ));
            }
            disabled_item(ui, m.help_video_guides, "");
            if action_btn(ui, m.help_mql5_docs, "") {
                ui.ctx().open_url(OpenUrl::new_tab("https://www.mql5.com/en/docs"));
            }
            if action_btn(ui, m.help_mql5_community, "") {
                ui.ctx().open_url(OpenUrl::new_tab("https://www.mql5.com"));
            }
            disabled_item(ui, m.help_check_updates, "");
            ui.separator();
            if action_btn(ui, m.help_about, "") {
                cmd = Some(MenuCommand::OpenAbout);
            }
        });
    });

    cmd
}
