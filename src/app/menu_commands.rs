use eframe::egui;

use crate::chart::ChartStyle;
use crate::config::RightDrawerTab;
use crate::menubar::{render_mt5_menubar, MenuBarState, MenuCommand};
use crate::protocol::Timeframe;

use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn render_menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, all_symbols: &[String]) {
        let primary_terminal_exe = self.active_terminal_exe();
        let panes_summary: Vec<(String, Timeframe)> = self
            .panes
            .iter()
            .map(|p| (p.symbol.clone(), p.timeframe))
            .collect();
        let active_pane_idx = self.active_pane.min(self.panes.len().saturating_sub(1));
        let active_sym = self.active_symbol().to_string();
        let active_tf = self.active_timeframe();
        let active_auto_scroll = self.active_pane().chart_state.auto_scroll;
        let active_chart_shift = self.active_pane().chart_state.chart_shift;
        let mut pending_menu_cmd: Option<MenuCommand> = None;
        egui::Panel::top("menubar").show(ui, |ui| {
            let menu_state = MenuBarState {
                active_symbol: &active_sym,
                timeframe: active_tf,
                watchlist: &self.watchlist,
                all_symbols,
                terminals: &self.terminals,
                selected_terminal: &self.selected_terminal,
                primary_terminal: &primary_terminal_exe,
                multi_slots: &self.multi_slots,
                show_toolbar: self.show_toolbar,
                show_drawing_toolbar: self.show_drawing_toolbar,
                show_status_bar: self.show_status_bar,
                show_watchlist: self.right_drawer == RightDrawerTab::Watchlist,
                show_accounts: self.right_drawer == RightDrawerTab::Accounts,
                show_toolbox: self.show_toolbox,
                theme: self.theme,
                fullscreen: self.fullscreen,
                chart_layout: self.chart_layout,
                panes_summary: &panes_summary,
                active_pane: active_pane_idx,
                chart_style: self.chart_style,
                show_grid: self.show_grid,
                auto_scroll: active_auto_scroll,
                chart_shift: active_chart_shift,
                show_volume: self.show_volume,
                show_ema20: self.show_ema20,
                show_ema50: self.show_ema50,
                show_trade_lines: self.show_trade_lines,
                hide_sensitive_info: self.hide_sensitive_info,
            };
            pending_menu_cmd = render_mt5_menubar(ui, &menu_state);
        });
        if let Some(cmd) = pending_menu_cmd {
            self.handle_menu_command(cmd, ctx);
        }
    }

    pub(super) fn handle_menu_command(&mut self, cmd: MenuCommand, ctx: &egui::Context) {
        match cmd {
            MenuCommand::SwitchSymbol(sym) => {
                self.add_watchlist_symbol(sym.clone());
                let tf = self.active_timeframe();
                self.switch_symbol_or_tf(sym, tf);
            }
            MenuCommand::SwitchTimeframe(tf) => {
                let sym = self.active_symbol().to_string();
                self.switch_symbol_or_tf(sym, tf);
            }
            MenuCommand::SelectTerminal(path) => self.select_terminal(path),
            MenuCommand::OpenDataFolder => self.open_data_folder(),
            MenuCommand::LaunchMetaEditor => self.launch_meta_editor(),
            MenuCommand::ExitApp => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            MenuCommand::ToggleToolbar => self.show_toolbar = !self.show_toolbar,
            MenuCommand::ToggleDrawingToolbar => self.show_drawing_toolbar = !self.show_drawing_toolbar,
            MenuCommand::ToggleStatusBar => self.show_status_bar = !self.show_status_bar,
            MenuCommand::ToggleWatchlist => {
                self.right_drawer = if self.right_drawer == RightDrawerTab::Watchlist {
                    RightDrawerTab::None
                } else {
                    RightDrawerTab::Watchlist
                };
            }
            MenuCommand::ToggleAccounts => {
                self.right_drawer = if self.right_drawer == RightDrawerTab::Accounts {
                    RightDrawerTab::None
                } else {
                    RightDrawerTab::Accounts
                };
            }
            MenuCommand::OpenOrderTicket => self.show_order_window = true,
            MenuCommand::ToggleToolbox => {
                if self.show_toolbox && self.toolbox_minimized {
                    self.toolbox_minimized = false;
                } else {
                    self.show_toolbox = !self.show_toolbox;
                    if self.show_toolbox {
                        self.toolbox_minimized = false;
                    }
                }
            }
            MenuCommand::FocusSymbols => {
                self.right_drawer = RightDrawerTab::Watchlist;
                self.focus_watchlist_filter = true;
            }
            MenuCommand::SetTheme(theme) => self.set_theme(theme, ctx),
            MenuCommand::OpenSettings => self.show_settings_modal = true,
            MenuCommand::ToggleFullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            MenuCommand::SetChartLayout(layout) => self.set_chart_layout(layout),
            MenuCommand::SetChartStyle(style) => self.chart_style = style,
            MenuCommand::SelectDrawingTool(tool) => {
                self.show_drawing_toolbar = true;
                for pane in &mut self.panes {
                    pane.chart_state.drawings.select_tool(tool);
                }
            }
            MenuCommand::ClearDrawings => {
                let sym = self.active_symbol().to_string();
                self.active_pane_mut().chart_state.drawings.clear_symbol(&sym);
            }
            MenuCommand::ToggleGrid => self.show_grid = !self.show_grid,
            MenuCommand::ToggleAutoScroll => {
                let pane = self.active_pane_mut();
                pane.chart_state.auto_scroll = !pane.chart_state.auto_scroll;
                if pane.chart_state.auto_scroll {
                    pane.chart_state.right_offset_bars = if pane.chart_state.chart_shift {
                        -4.0
                    } else {
                        0.0
                    };
                }
            }
            MenuCommand::ToggleChartShift => {
                let pane = self.active_pane_mut();
                pane.chart_state.chart_shift = !pane.chart_state.chart_shift;
                pane.chart_state.right_offset_bars = if pane.chart_state.chart_shift {
                    -10.0
                } else {
                    0.0
                };
            }
            MenuCommand::ToggleVolume => self.show_volume = !self.show_volume,
            MenuCommand::ToggleEma20 => self.show_ema20 = !self.show_ema20,
            MenuCommand::ToggleEma50 => self.show_ema50 = !self.show_ema50,
            MenuCommand::ToggleTradeLines => self.show_trade_lines = !self.show_trade_lines,
            MenuCommand::ZoomIn => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = (pane.chart_state.bar_spacing * 1.25).clamp(2.5, 42.0);
            }
            MenuCommand::ZoomOut => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = (pane.chart_state.bar_spacing / 1.25).clamp(2.5, 42.0);
            }
            MenuCommand::ResetView => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = 9.0;
                pane.chart_state.right_offset_bars = if pane.chart_state.chart_shift {
                    -4.0
                } else {
                    0.0
                };
                pane.chart_state.auto_price_scale = true;
            }
            MenuCommand::RefreshChart => {
                if self.mt5_connected {
                    self.worker.send(&crate::protocol::DriverCommand::SyncState);
                    self.request_all_pane_bars();
                }
            }
            MenuCommand::ShowAllPanels => {
                self.show_toolbar = true;
                self.show_drawing_toolbar = true;
                self.show_status_bar = true;
                if self.right_drawer == RightDrawerTab::None {
                    self.right_drawer = RightDrawerTab::Watchlist;
                }
                self.show_toolbox = true;
                self.toolbox_minimized = false;
            }
            MenuCommand::FocusChartOnly => {
                self.right_drawer = RightDrawerTab::None;
                self.show_toolbox = false;
            }
            MenuCommand::OpenAbout => self.show_about_modal = true,
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let mut cmd: Option<MenuCommand> = None;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::F11) {
                cmd = Some(MenuCommand::ToggleFullscreen);
            } else if i.key_pressed(egui::Key::F9) {
                cmd = Some(MenuCommand::OpenOrderTicket);
            } else if i.key_pressed(egui::Key::F4) {
                cmd = Some(MenuCommand::LaunchMetaEditor);
            } else if i.key_pressed(egui::Key::F1) {
                ctx.open_url(egui::OpenUrl::new_tab(
                    "https://www.metatrader5.com/en/terminal/help",
                ));
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::M) {
                cmd = Some(MenuCommand::ToggleWatchlist);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::T) {
                cmd = Some(MenuCommand::ToggleToolbox);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::G) {
                cmd = Some(MenuCommand::ToggleGrid);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::U) {
                cmd = Some(MenuCommand::FocusSymbols);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::L) {
                cmd = Some(MenuCommand::ToggleVolume);
            } else if i.modifiers.alt && i.key_pressed(egui::Key::Num1) {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Bars));
            } else if i.modifiers.alt && i.key_pressed(egui::Key::Num2) {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Candlesticks));
            } else if i.modifiers.alt && i.key_pressed(egui::Key::Num3) {
                cmd = Some(MenuCommand::SetChartStyle(ChartStyle::Line));
            } else if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                cmd = Some(MenuCommand::ZoomIn);
            } else if i.key_pressed(egui::Key::Minus) {
                cmd = Some(MenuCommand::ZoomOut);
            }
        });
        if let Some(c) = cmd {
            self.handle_menu_command(c, ctx);
        }
    }
}
