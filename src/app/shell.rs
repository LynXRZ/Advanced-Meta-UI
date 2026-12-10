use eframe::egui::{self, Color32, Stroke};

use crate::chart::{ChartLayout, ChartStyle};
use crate::config::{ChartHoverStyle, RightDrawerTab};
use crate::protocol::{candle_countdown_seconds, format_candle_countdown, BridgeMode};
use crate::theme::{apply_native_window_theme, apply_theme, save_theme, AppTheme, ThemePalette};

use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn set_theme(&mut self, theme: AppTheme, ctx: &egui::Context) {
        if self.theme != theme {
            self.theme = theme;
            apply_theme(ctx, theme);
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(2);
            save_theme(theme);
        }
    }

    pub(super) fn sync_native_theme_and_viewport(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let expected_egui_theme = if self.theme.is_dark() {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != expected_egui_theme {
            apply_theme(ctx, self.theme);
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(2);
        }
        if self.pending_maximize && ctx.cumulative_pass_nr() >= 1 {
            self.pending_maximize = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(3);
            ctx.request_repaint();
        }
        if self.native_theme_sync_frames > 0 {
            self.native_theme_sync_frames -= 1;
            #[cfg(target_os = "windows")]
            {
                use raw_window_handle::HasWindowHandle as _;
                apply_native_window_theme(frame.window_handle(), self.theme);
            }
            if self.native_theme_sync_frames > 0 {
                ctx.request_repaint();
            }
        }
        let _ = frame;
    }

    pub(super) fn render_top_toolbar(&mut self, ui: &mut egui::Ui) {
        if !self.show_toolbar {
            return;
        }
        let mut chosen_layout: Option<ChartLayout> = None;
        let mut chosen_tf: Option<crate::protocol::Timeframe> = None;
        let cur_tf = self.active_timeframe();
        egui::Panel::top("topbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for tf in crate::protocol::Timeframe::ALL {
                    if ui
                        .selectable_label(cur_tf == tf, tf.as_str())
                        .clicked()
                    {
                        chosen_tf = Some(tf);
                    }
                }

                ui.separator();
                ui.toggle_value(&mut self.show_volume, "Vol");
                ui.toggle_value(&mut self.show_trade_lines, "Orders");

                ui.separator();
                ui.small("Charts:");
                egui::ComboBox::from_id_salt("chart_layout_select")
                    .selected_text(self.chart_layout.short_label())
                    .width(86.0)
                    .show_ui(ui, |ui| {
                        for layout in ChartLayout::ALL {
                            if ui
                                .selectable_label(self.chart_layout == layout, layout.label())
                                .clicked()
                            {
                                chosen_layout = Some(layout);
                            }
                        }
                    })
                    .response
                    .on_hover_text("Split chart screen into 1-8 independent sections");

                if !self.terminals.is_empty() || !self.multi_slots.is_empty() {
                    ui.separator();
                    self.render_primary_account_combo(ui, "term_select", 180.0, false);
                }
            });
        });
        if let Some(tf) = chosen_tf {
            let sym = self.active_symbol().to_string();
            self.switch_symbol_or_tf(sym, tf);
        }
        if let Some(layout) = chosen_layout {
            self.set_chart_layout(layout);
        }
    }

    pub(super) fn render_right_rail_and_drawer(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        all_symbols: &[String],
    ) {
        // 2a. Right Edge Icon Rail (Watchlist + Alarms under Watchlist)
        egui::Panel::right("right_rail")
            .resizable(false)
            .exact_size(40.0)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .fill(pal.rail_fill)
                    .inner_margin(egui::Margin::same(5)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    let wl_active = self.right_drawer == RightDrawerTab::Watchlist;
                    if draw_right_rail_button(ui, wl_active, false, pal, paint_watchlist_icon)
                        .on_hover_text("Watchlist (Ctrl+M)")
                        .clicked()
                    {
                        self.right_drawer = if wl_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Watchlist
                        };
                    }

                    ui.add_space(4.0);

                    let al_active = self.right_drawer == RightDrawerTab::Alarms;
                    let has_armed = self.alerts.iter().any(|a| a.enabled);
                    if draw_right_rail_button(ui, al_active, has_armed, pal, paint_alarm_icon)
                        .on_hover_text("Alarms / Price Alerts")
                        .clicked()
                    {
                        self.right_drawer = if al_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Alarms
                        };
                    }

                    ui.add_space(4.0);

                    let acc_active = self.right_drawer == RightDrawerTab::Accounts;
                    let has_multi_pipe = self.multi_slots.iter().filter(|s| s.connected).count() > 1;
                    if draw_right_rail_button(ui, acc_active, has_multi_pipe, pal, paint_accounts_icon)
                        .on_hover_text("Multi-Account MT5 Pipes (Simultaneous Trading)")
                        .clicked()
                    {
                        self.right_drawer = if acc_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Accounts
                        };
                    }

                    ui.add_space(4.0);

                    let guardian_active = self.right_drawer == RightDrawerTab::Guardian;
                    let has_guardian_breach =
                        self.guardian_config.enabled && !self.guardian_state.breaches.is_empty();
                    if draw_right_rail_button(ui, guardian_active, has_guardian_breach, pal, paint_guardian_icon)
                        .on_hover_text("Guardian (Account Loss Protection)")
                        .clicked()
                    {
                        self.right_drawer = if guardian_active {
                            RightDrawerTab::None
                        } else {
                            RightDrawerTab::Guardian
                        };
                    }
                });
            });

        // 2b. Expandable Right Drawer (Watchlist or Alarms)
        if self.right_drawer != RightDrawerTab::None {
            let active_tab = self.right_drawer;
            let mut collapse = false;
            let mut alarm_actions = Vec::new();
            let avail_rect = ui.available_rect_before_wrap();
            let right_edge_x = avail_rect.max.x;
            let max_drawer_w = (avail_rect.width() - 180.0).max(160.0);
            let splitter_id = ui.scope_id().with("right_drawer_splitter");

            // Update width before rendering the panel so dragging tracks 1:1 with zero frame lag.
            if ui.ctx().is_being_dragged(splitter_id)
                && ui.input(|i| i.pointer.primary_down())
            {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    self.right_drawer_width = (right_edge_x - pos.x).clamp(110.0, max_drawer_w);
                }
                ui.ctx().request_repaint();
            } else {
                self.right_drawer_width = self.right_drawer_width.clamp(110.0, max_drawer_w);
            }

            let panel_resp = egui::Panel::right("right_drawer")
                .resizable(false)
                .exact_size(self.right_drawer_width)
                .show_separator_line(true)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.horizontal(|ui| {
                        let title = match active_tab {
                            RightDrawerTab::Watchlist => "WATCHLIST",
                            RightDrawerTab::Alarms => "ALARMS",
                            RightDrawerTab::Accounts => "MULTI-ACCOUNTS",
                            RightDrawerTab::Guardian => "GUARDIAN",
                            RightDrawerTab::None => "",
                        };
                        ui.strong(title);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("»").on_hover_text("Collapse panel").clicked() {
                                collapse = true;
                            }
                        });
                    });
                    ui.separator();

                    match active_tab {
                        RightDrawerTab::Watchlist => self.render_right_watchlist(ui),
                        RightDrawerTab::Alarms => {
                            alarm_actions = self.render_right_alarms(ui, all_symbols);
                        }
                        RightDrawerTab::Accounts => self.render_right_accounts(ui),
                        RightDrawerTab::Guardian => self.render_right_guardian(ui),
                        RightDrawerTab::None => {}
                    }
                });

            let panel_rect = panel_resp.response.rect;
            let split_rect = egui::Rect::from_min_max(
                egui::Pos2::new(panel_rect.min.x - 5.0, panel_rect.min.y),
                egui::Pos2::new(panel_rect.min.x + 5.0, panel_rect.max.y),
            );
            let split_resp = ui.interact(split_rect, splitter_id, egui::Sense::click_and_drag());
            if split_resp.hovered() || split_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let col = if split_resp.dragged() {
                    pal.splitter_drag
                } else {
                    pal.splitter_hover
                };
                ui.ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        ui.scope_id().with("right_drawer_splitter_line"),
                    ))
                    .line_segment(
                        [
                            egui::Pos2::new(panel_rect.min.x, panel_rect.min.y),
                            egui::Pos2::new(panel_rect.min.x, panel_rect.max.y),
                        ],
                        Stroke::new(2.0, col),
                    );
            }
            if split_resp.dragged() {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    self.right_drawer_width = (right_edge_x - pos.x).clamp(110.0, max_drawer_w);
                }
                ui.ctx().request_repaint();
            } else if split_resp.double_clicked() {
                self.right_drawer_width = 250.0;
            }
            if collapse {
                self.right_drawer = RightDrawerTab::None;
            }
            for act in alarm_actions {
                self.handle_toolbox_action(act);
            }
        }
    }

    pub(super) fn render_status_bar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if !self.show_status_bar {
            return;
        }
        egui::Panel::bottom("statusbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let conn = if self.mt5_connected {
                    if self.hide_sensitive_info {
                        "MT5 Connected"
                    } else {
                        self.hello
                            .as_ref()
                            .and_then(|h| {
                                if !h.server.is_empty() {
                                    Some(h.server.as_str())
                                } else if !h.broker.is_empty() {
                                    Some(h.broker.as_str())
                                } else {
                                    None
                                }
                            })
                            .unwrap_or("MT5 Connected")
                    }
                } else {
                    "Waiting for MetaTrader 5 IPC..."
                };
                ui.label(egui::RichText::new(conn).size(13.5));
                ui.separator();
                let p = self.active_pane();
                let cd_rem = candle_countdown_seconds(
                    p.timeframe,
                    p.bars.last().map(|b| b.time),
                    self.current_server_now_sec(),
                );
                let cd_txt = format_candle_countdown(p.timeframe, cd_rem);
                ui.label(
                    egui::RichText::new(format!(
                        "{} ({} • {}) • {} bars • {} chart(s)",
                        p.symbol,
                        p.timeframe.as_str(),
                        cd_txt,
                        p.bars.len(),
                        self.panes.len()
                    ))
                    .size(13.5),
                );
                if let Some(acct) = &self.account {
                    ui.separator();
                    if self.hide_sensitive_info {
                        ui.label(
                            egui::RichText::new("Bal ••••   Eq ••••   Free ••••")
                                .monospace()
                                .size(13.5),
                        );
                        ui.colored_label(
                            pal.muted_fg,
                            egui::RichText::new("P/L ••••").monospace().size(13.5),
                        );
                    } else {
                        let p_col = if acct.profit >= 0.0 {
                            pal.ok_fg
                        } else {
                            pal.err_fg
                        };
                        ui.label(
                            egui::RichText::new(format!(
                                "Bal {:.2} {}   Eq {:.2}   Free {:.2}",
                                acct.balance, acct.currency, acct.equity, acct.free_margin
                            ))
                            .monospace()
                            .size(13.5),
                        );
                        ui.colored_label(
                            p_col,
                            egui::RichText::new(format!("P/L {:+.2}", acct.profit))
                                .monospace()
                                .size(13.5),
                        );
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let is_open = self.show_toolbox && !self.toolbox_minimized;
                    let (tb_lbl, tb_tip) = if is_open {
                        ("Toolbox ↓", "Close Toolbox (Ctrl+T)")
                    } else {
                        ("Toolbox ↑", "Open Toolbox (Ctrl+T)")
                    };
                    if ui
                        .button(egui::RichText::new(tb_lbl).size(13.0))
                        .on_hover_text(tb_tip)
                        .clicked()
                    {
                        if is_open {
                            self.show_toolbox = false;
                            self.toolbox_minimized = false;
                        } else {
                            self.show_toolbox = true;
                            self.toolbox_minimized = false;
                        }
                    }
                });
            });
        });
    }

    pub(super) fn render_about_modal(&mut self, ctx: &egui::Context) {
        if !self.show_about_modal {
            return;
        }
        let mut open = true;
        egui::Window::new("About Advanced Meta UI")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("Advanced Meta UI v0.1.0");
                ui.label("Native Rust (eframe/egui) MetaTrader 5 Desktop Workspace");
                ui.separator();
                ui.label("• Native Rust Named Pipe IPC to MetaTrader 5 with automatic Python fallback");
                ui.label("• Synthetic M45 timeframe aggregated cleanly from M15 bars");
                ui.label("• Interactive SL / TP line dragging & entry-to-stop creation");
                if let Some(h) = &self.hello {
                    ui.separator();
                    if self.hide_sensitive_info {
                        ui.small("Broker: ••••• | Account #•••• | •••••");
                    } else {
                        ui.small(format!("Broker: {} | Account #{} | {}", h.broker, h.account, h.server));
                        ui.small(format!("Terminal: {}", h.terminal_path));
                    }
                }
            });
        if !open {
            self.show_about_modal = false;
        }
    }

    pub(super) fn capture_window_geometry(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vp = i.viewport();
            if !self.pending_maximize {
                if let Some(max) = vp.maximized {
                    self.window_maximized = max;
                }
            }
            if !self.window_maximized {
                if let Some(inner) = vp.inner_rect {
                    if inner.width() >= 800.0 && inner.height() >= 500.0 {
                        self.window_width = Some(inner.width());
                        self.window_height = Some(inner.height());
                    }
                }
                if let Some(outer) = vp.outer_rect {
                    if outer.min.x >= -50.0 && outer.min.y >= -50.0 {
                        self.window_x = Some(outer.min.x);
                        self.window_y = Some(outer.min.y);
                    }
                }
            }
        });
    }

    pub(super) fn render_settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings_modal {
            return;
        }
        let mut open = true;
        let mut chosen_theme: Option<AppTheme> = None;
        let mut chosen_bridge_mode: Option<BridgeMode> = None;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.strong("Theme");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for theme_opt in [AppTheme::Dark, AppTheme::Light] {
                        let selected = self.theme == theme_opt;
                        if ui.radio(selected, theme_opt.label()).clicked() && !selected {
                            chosen_theme = Some(theme_opt);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Chart & Indicators");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Style:");
                    for (style, lbl) in [
                        (ChartStyle::Bars, "Bars"),
                        (ChartStyle::Candlesticks, "Candles"),
                        (ChartStyle::Line, "Line"),
                    ] {
                        if ui.selectable_label(self.chart_style == style, lbl).clicked() {
                            self.chart_style = style;
                        }
                    }
                });
                ui.checkbox(&mut self.show_grid, "Show Grid");
                ui.checkbox(&mut self.show_volume, "Show Volume");
                ui.checkbox(&mut self.show_ema20, "Show EMA 20");
                ui.checkbox(&mut self.show_ema50, "Show EMA 50");
                ui.checkbox(&mut self.show_trade_lines, "Show Order / Position Lines");
                ui.checkbox(&mut self.show_chart_ohlc, "Show OHLCV in Chart Header");
                ui.checkbox(&mut self.show_chart_bid_ask, "Show Bid/Ask/Spread in Chart Header");
                ui.checkbox(&mut self.chart_hover_mode, "Chart Hover Mode (Expand on Hover)")
                    .on_hover_text(
                        "In multi-chart layouts, hovering across charts highlights and expands the active chart.",
                    );
                ui.indent("chart_hover_style_indent", |ui| {
                    ui.add_enabled_ui(self.chart_hover_mode, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Style:");
                            for style in ChartHoverStyle::ALL {
                                if ui
                                    .radio(self.chart_hover_style == style, style.label())
                                    .clicked()
                                {
                                    self.chart_hover_style = style;
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            "Classic: expands hovered chart while neighbors adjust. Popup: floats the hovered chart larger without shrinking other charts.",
                        );
                    });
                });
                let mut auto_scroll = self.active_pane().chart_state.auto_scroll;
                let mut chart_shift = self.active_pane().chart_state.chart_shift;
                if ui.checkbox(&mut auto_scroll, "Auto Scroll").changed() {
                    self.active_pane_mut().chart_state.auto_scroll = auto_scroll;
                }
                if ui.checkbox(&mut chart_shift, "Chart Shift").changed() {
                    let pane = self.active_pane_mut();
                    pane.chart_state.chart_shift = chart_shift;
                    pane.chart_state.right_offset_bars = if chart_shift { -10.0 } else { 0.0 };
                }

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Workspace Panels");
                ui.add_space(4.0);
                ui.checkbox(&mut self.show_toolbar, "Top Toolbar");
                ui.checkbox(&mut self.show_drawing_toolbar, "Left Drawing Toolbar");
                ui.checkbox(&mut self.show_status_bar, "Bottom Status Bar");
                ui.checkbox(&mut self.show_toolbox, "Bottom Toolbox");

                ui.add_space(8.0);
                ui.separator();
                ui.strong("MT5 Bridge Engine");
                ui.add_space(4.0);
                for mode in BridgeMode::ALL {
                    if ui
                        .radio(self.bridge_mode == mode, mode.label())
                        .clicked()
                    {
                        chosen_bridge_mode = Some(mode);
                    }
                }
                ui.small(format!(
                    "Active Primary Bridge: {}",
                    self.active_primary_bridge.label()
                ));

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Privacy");
                ui.add_space(4.0);
                ui.checkbox(&mut self.hide_sensitive_info, "Hide Sensitive Information")
                    .on_hover_text(
                        "Hides account balances, equity, margin, account IDs/servers, profits, and order/position lot sizes across menus, toolbox, and charts.",
                    );
            });

        if let Some(theme) = chosen_theme {
            self.set_theme(theme, ctx);
        }
        if let Some(mode) = chosen_bridge_mode {
            self.apply_bridge_mode(mode);
        }
        if !open {
            self.show_settings_modal = false;
        }
    }
}

fn draw_right_rail_button(
    ui: &mut egui::Ui,
    active: bool,
    has_badge: bool,
    pal: &ThemePalette,
    paint_icon: fn(&egui::Painter, egui::Rect, Color32),
) -> egui::Response {
    let size = egui::Vec2::splat(28.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let bg = if active {
        pal.rail_btn_active_bg
    } else if hovered {
        pal.rail_btn_hover_bg
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        pal.rail_btn_active_fg
    } else if hovered {
        pal.rail_btn_hover_fg
    } else {
        pal.rail_btn_idle_fg
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(5), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(5),
            Stroke::new(1.0, pal.rail_btn_active_border),
            egui::StrokeKind::Inside,
        );
    }
    paint_icon(ui.painter(), rect.shrink(6.0), fg);
    if has_badge {
        let dot_pos = egui::Pos2::new(rect.max.x - 4.5, rect.min.y + 4.5);
        ui.painter()
            .circle_filled(dot_pos, 2.8, pal.warn_fg);
    }
    resp
}

fn paint_watchlist_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.5, col);
    for row in 0..3 {
        let t = row as f32 / 2.0;
        let y = r.min.y + 2.0 + t * (r.height() - 4.0);
        painter.circle_filled(egui::Pos2::new(r.min.x + 1.5, y), 1.2, col);
        painter.line_segment(
            [
                egui::Pos2::new(r.min.x + 4.8, y),
                egui::Pos2::new(r.max.x - 0.5, y),
            ],
            stroke,
        );
    }
}

fn paint_alarm_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.4, col);
    let cx = r.center().x;
    let top_y = r.min.y + 1.5;
    let base_y = r.max.y - 3.5;
    let mid_y = (top_y + base_y) * 0.55;
    let half_top = r.width() * 0.28;
    let half_bot = r.width() * 0.44;

    // Clapper knob on top & bottom skirt
    painter.circle_filled(egui::Pos2::new(cx, top_y), 1.1, col);
    let pts = [
        egui::Pos2::new(cx - half_bot, base_y),
        egui::Pos2::new(cx - half_top, mid_y),
        egui::Pos2::new(cx - half_top * 0.65, top_y + 2.0),
        egui::Pos2::new(cx + half_top * 0.65, top_y + 2.0),
        egui::Pos2::new(cx + half_top, mid_y),
        egui::Pos2::new(cx + half_bot, base_y),
    ];
    painter.line_segment([pts[0], pts[1]], stroke);
    painter.line_segment([pts[1], pts[2]], stroke);
    painter.line_segment([pts[2], pts[3]], stroke);
    painter.line_segment([pts[3], pts[4]], stroke);
    painter.line_segment([pts[4], pts[5]], stroke);
    painter.line_segment([pts[5], pts[0]], stroke);
    painter.circle_filled(egui::Pos2::new(cx, r.max.y - 1.2), 1.3, col);
}

fn paint_accounts_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.3, col);
    let c = r.center();
    let top = egui::Pos2::new(c.x, r.min.y + 2.5);
    let bot_l = egui::Pos2::new(r.min.x + 2.5, r.max.y - 2.5);
    let bot_r = egui::Pos2::new(r.max.x - 2.5, r.max.y - 2.5);
    painter.line_segment([top, bot_l], stroke);
    painter.line_segment([top, bot_r], stroke);
    painter.line_segment([bot_l, bot_r], stroke);
    painter.circle_filled(top, 2.2, col);
    painter.circle_filled(bot_l, 2.2, col);
    painter.circle_filled(bot_r, 2.2, col);
}

fn paint_guardian_icon(painter: &egui::Painter, r: egui::Rect, col: Color32) {
    let stroke = Stroke::new(1.4, col);
    let cx = r.center().x;
    let top_y = r.min.y + 1.0;
    let mid_y = r.min.y + r.height() * 0.55;
    let bot_y = r.max.y - 1.0;
    let half_w = r.width() * 0.46;
    // Simple shield outline: shoulders at top, tapering to a point at the bottom.
    let pts = [
        egui::Pos2::new(cx - half_w, top_y + 1.0),
        egui::Pos2::new(cx, top_y),
        egui::Pos2::new(cx + half_w, top_y + 1.0),
        egui::Pos2::new(cx + half_w, mid_y),
        egui::Pos2::new(cx, bot_y),
        egui::Pos2::new(cx - half_w, mid_y),
    ];
    for i in 0..pts.len() {
        painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], stroke);
    }
    // Checkmark in the middle.
    let check = [
        egui::Pos2::new(cx - half_w * 0.45, mid_y - 0.5),
        egui::Pos2::new(cx - half_w * 0.05, mid_y + 2.0),
        egui::Pos2::new(cx + half_w * 0.5, mid_y - 2.0),
    ];
    painter.line_segment([check[0], check[1]], stroke);
    painter.line_segment([check[1], check[2]], stroke);
}
