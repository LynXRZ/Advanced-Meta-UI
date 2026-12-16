use eframe::egui;

use crate::chart::ChartStyle;
use crate::config::RightDrawerTab;
use crate::menubar::{render_mt5_menubar, MenuBarState, MenuCommand};
use crate::protocol::Timeframe;

use super::AdvancedMetaApp;

const TITLEBAR_RESIZE_BORDER_PX: f32 = 6.0;
pub(super) const TITLEBAR_BTN_WIDTH: f32 = 36.0;
pub(super) const TITLEBAR_CONTROLS_WIDTH: f32 = TITLEBAR_BTN_WIDTH * 4.0;

fn titlebar_icon_box(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_center_size(rect.center(), egui::vec2(10.0, 10.0))
}

/// One native-Windows-style titlebar button: a fixed-size rectangular hit area with a
/// solid hover highlight behind a small 1px vector icon. Replaces the previous emoji
/// glyphs ("✕"/"🗕"/"🗖"/"🗗"), which rendered as blocky fallback boxes rather than
/// real icons since this app's bundled fonts have no pretty glyph for them.
///
/// `force_hover` overrides `response.hovered()` for the paint decision only.
/// It exists because this button's hit area is reported to Windows as a
/// non-client button (see `native_titlebar.rs`), which makes egui's own
/// pointer tracking go stale the moment the cursor enters it -- without
/// this, the highlight flashed on for the one frame before that happened
/// and then vanished even though the cursor was still sitting right there.
fn titlebar_button(
    ui: &mut egui::Ui,
    btn_height: f32,
    hover_bg: egui::Color32,
    hover_fg: egui::Color32,
    hover_text: &str,
    force_hover: bool,
    draw_icon: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32, bool),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(TITLEBAR_BTN_WIDTH, btn_height),
        egui::Sense::click(),
    );
    let hovered = response.hovered() || force_hover;
    let fg = if hovered { hover_fg } else { ui.visuals().text_color() };
    if hovered {
        ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, hover_bg);
    }
    draw_icon(ui.painter(), titlebar_icon_box(rect), fg, hovered);
    response.on_hover_text(hover_text)
}

fn draw_minimize_icon(painter: &egui::Painter, box_rect: egui::Rect, color: egui::Color32) {
    let y = box_rect.center().y;
    painter.line_segment(
        [egui::pos2(box_rect.left(), y), egui::pos2(box_rect.right(), y)],
        egui::Stroke::new(1.0, color),
    );
}

fn draw_maximize_icon(painter: &egui::Painter, box_rect: egui::Rect, color: egui::Color32) {
    painter.rect_stroke(box_rect, egui::CornerRadius::ZERO, egui::Stroke::new(1.0, color), egui::StrokeKind::Outside);
}

/// Two overlapping square outlines, matching the native "restore down" glyph.
/// `erase_bg` blanks out the corner where the front square occludes the back
/// one -- it must match whatever's currently painted behind the icon (the
/// button's hover highlight, or the titlebar's own background otherwise).
fn draw_restore_icon(painter: &egui::Painter, box_rect: egui::Rect, color: egui::Color32, erase_bg: egui::Color32) {
    let offset = 3.0;
    let size = box_rect.size() - egui::vec2(offset, offset);
    let stroke = egui::Stroke::new(1.0, color);
    let back = egui::Rect::from_min_size(box_rect.min + egui::vec2(offset, 0.0), size);
    let front = egui::Rect::from_min_size(box_rect.min + egui::vec2(0.0, offset), size);
    painter.rect_stroke(back, egui::CornerRadius::ZERO, stroke, egui::StrokeKind::Outside);
    painter.rect_filled(front, egui::CornerRadius::ZERO, erase_bg);
    painter.rect_stroke(front, egui::CornerRadius::ZERO, stroke, egui::StrokeKind::Outside);
}

fn draw_close_icon(painter: &egui::Painter, box_rect: egui::Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.0, color);
    painter.line_segment([box_rect.left_top(), box_rect.right_bottom()], stroke);
    painter.line_segment([box_rect.right_top(), box_rect.left_bottom()], stroke);
}

fn draw_pin_icon(painter: &egui::Painter, box_rect: egui::Rect, color: egui::Color32, pinned: bool) {
    let stroke = egui::Stroke::new(if pinned { 1.4 } else { 1.1 }, color);
    let cx = box_rect.center().x;
    let top_y = box_rect.top() + 1.0;
    let head_bot = box_rect.center().y + 1.0;
    let hw = box_rect.width() * 0.35;
    // Pin head + needle
    painter.line_segment([egui::pos2(cx - hw * 0.7, top_y), egui::pos2(cx + hw * 0.7, top_y)], stroke);
    painter.line_segment([egui::pos2(cx - hw * 0.5, top_y), egui::pos2(cx - hw, head_bot)], stroke);
    painter.line_segment([egui::pos2(cx + hw * 0.5, top_y), egui::pos2(cx + hw, head_bot)], stroke);
    painter.line_segment([egui::pos2(cx - hw, head_bot), egui::pos2(cx + hw, head_bot)], stroke);
    painter.line_segment([egui::pos2(cx, head_bot), egui::pos2(cx, box_rect.bottom())], stroke);
    if pinned {
        painter.circle_filled(egui::pos2(cx, (top_y + head_bot) * 0.5), 1.6, color);
    }
}

impl AdvancedMetaApp {
    /// Lazily uploads the app icon as an egui texture for the custom titlebar (there's
    /// no native OS titlebar to show it anymore).
    fn titlebar_icon_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if let Some(tex) = &self.titlebar_icon {
            return tex.clone();
        }
        let (rgba, w, h) = crate::icon::render_green_m_rgba(32);
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let tex = ctx.load_texture("titlebar_icon", image, egui::TextureOptions::LINEAR);
        self.titlebar_icon = Some(tex.clone());
        tex
    }

    /// Window-edge resize handles need to keep working every frame
    /// regardless of hover-drawer state, since they're not tied to any
    /// panel. The rest of the custom window chrome (app icon,
    /// File/View/Insert/... menu, drag-to-move region, minimize/maximize/
    /// close buttons) lives entirely inside the hover-reveal top drawer now
    /// (see `render_menu_items`, `shell.rs::render_top_toolbar_overlay`), so
    /// none of it takes up permanent space.
    pub(super) fn render_menu_bar(&mut self, ctx: &egui::Context) {
        self.handle_titlebar_edge_resize(ctx);
    }

    /// The app icon + File/View/Insert/.../Help menu -- meant to be called
    /// first inside the single combined row rendered by the hover-reveal top
    /// drawer (`shell.rs::render_top_toolbar_overlay`), with the timeframe
    /// toolbar continuing immediately to the right of "Help" and
    /// `render_window_controls` flush against the row's right edge.
    pub(super) fn render_menu_items(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, all_symbols: &[String]) {
        let icon_tex = self.titlebar_icon_texture(ctx);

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

        ui.add_space(3.0);
        ui.add(egui::Image::new(&icon_tex).fit_to_exact_size(egui::vec2(15.0, 15.0)));
        ui.add_space(3.0);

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
            language: self.language,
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
            always_on_top: self.always_on_top,
            window_opacity: self.window_opacity,
            click_through: self.click_through,
        };
        // `egui::MenuBar` greedily claims its entire given `ui`'s available
        // width, so cap its width to what the menu items actually need (or less
        // on very narrow windows) so the toolbar and window buttons still fit.
        let menu_w = ui.available_width().clamp(80.0, 320.0);
        let pending_menu_cmd = ui
            .allocate_ui(egui::vec2(menu_w, 20.0), |ui| render_mt5_menubar(ui, &menu_state))
            .inner;
        if let Some(cmd) = pending_menu_cmd {
            self.handle_menu_command(cmd, ctx);
        }
    }

    /// Minimize/maximize/close buttons + the drag-to-move region filling
    /// whatever space is left before them -- meant to be called last inside
    /// the same combined row as `render_menu_items`/the toolbar body, via
    /// `ui.with_layout(Layout::right_to_left(...), ...)` so it's flush
    /// against the row's right edge regardless of how much the menu +
    /// toolbar take up.
    pub(super) fn render_window_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let btn_h = ui.available_height().max(22.0);
        ui.spacing_mut().item_spacing.x = 0.0;
        let m = &self.s().menu;
        let pal = crate::theme::ThemePalette::for_theme(self.theme);
        let panel_bg = ui.visuals().panel_fill;
        let hover_fg = ui.visuals().text_color();

        // Queried before painting (one frame behind the rects it's based on,
        // which never move frame-to-frame -- see titlebar_button's doc).
        let native_hovered = super::native_titlebar::hovered_button_index();

        let close_resp = titlebar_button(
            ui,
            btn_h,
            pal.err_fg,
            egui::Color32::WHITE,
            m.titlebar_close,
            native_hovered == Some(2),
            |p, r, c, _| draw_close_icon(p, r, c),
        );
        if close_resp.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let max_tip = if is_maximized { m.titlebar_restore } else { m.titlebar_maximize };
        let max_resp = titlebar_button(
            ui,
            btn_h,
            pal.widget_hovered_bg,
            hover_fg,
            max_tip,
            native_hovered == Some(1),
            |p, r, c, hovered| {
                if is_maximized {
                    draw_restore_icon(p, r, c, if hovered { pal.widget_hovered_bg } else { panel_bg });
                } else {
                    draw_maximize_icon(p, r, c);
                }
            },
        );
        if max_resp.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
        }

        let min_resp = titlebar_button(
            ui,
            btn_h,
            pal.widget_hovered_bg,
            hover_fg,
            m.titlebar_minimize,
            native_hovered == Some(0),
            |p, r, c, _| draw_minimize_icon(p, r, c),
        );
        if min_resp.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }

        let pin_tip = match self.language {
            crate::i18n::Language::English => "Always on Top",
            crate::i18n::Language::Turkish => "Her Zaman Üstte",
        };
        let pin_active = self.always_on_top;
        let pin_hover_bg = if pin_active { pal.accent } else { pal.widget_hovered_bg };
        let pin_fg = if pin_active { pal.accent } else { hover_fg };
        let pin_resp = titlebar_button(
            ui,
            btn_h,
            pin_hover_bg,
            if pin_active { egui::Color32::WHITE } else { pin_fg },
            pin_tip,
            pin_active,
            |p, r, c, _| draw_pin_icon(p, r, c, pin_active),
        );
        if pin_resp.clicked() {
            self.always_on_top = !self.always_on_top;
        }

        let drag_rect = ui.available_rect_before_wrap();
        let drag_resp = ui.interact(
            drag_rect,
            ui.scope_id().with("titlebar_drag_region"),
            egui::Sense::click_and_drag(),
        );
        if drag_resp.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
        } else if drag_resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        // Windows-only: tell the OS these exact screen pixels ARE the system
        // min/max/close buttons (via WM_NCHITTEST), so hovering the maximize
        // button shows the native Snap Layout flyout and clicks are handled
        // natively -- see `native_titlebar.rs`. The egui click handlers above
        // stay as a fallback for whenever that hook isn't engaged (including
        // non-Windows builds, where these calls are no-ops).
        let hwnd = self.tray_hwnd.load(std::sync::atomic::Ordering::SeqCst);
        super::native_titlebar::install(hwnd);
        super::native_titlebar::update_button_rects(
            hwnd,
            [min_resp.rect, max_resp.rect, close_resp.rect],
            ctx.pixels_per_point(),
        );
    }

    /// Since the native OS titlebar/decorations are off, winit no longer gives us
    /// window-edge resize handles for free. Re-implement them with a thin invisible
    /// border around the whole viewport that starts an OS-driven resize
    /// (`ViewportCommand::BeginResize`) when pressed near an edge or corner -- the
    /// same technique egui's own `custom_window_frame` example uses.
    fn handle_titlebar_edge_resize(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let rect = ctx.viewport_rect();
        let b = TITLEBAR_RESIZE_BORDER_PX;
        let north = pos.y <= rect.min.y + b;
        let south = pos.y >= rect.max.y - b;
        let west = pos.x <= rect.min.x + b;
        let east = pos.x >= rect.max.x - b;

        let direction = match (north, south, west, east) {
            (true, _, true, _) => Some(egui::ResizeDirection::NorthWest),
            (true, _, _, true) => Some(egui::ResizeDirection::NorthEast),
            (_, true, true, _) => Some(egui::ResizeDirection::SouthWest),
            (_, true, _, true) => Some(egui::ResizeDirection::SouthEast),
            (true, _, _, _) => Some(egui::ResizeDirection::North),
            (_, true, _, _) => Some(egui::ResizeDirection::South),
            (_, _, true, _) => Some(egui::ResizeDirection::West),
            (_, _, _, true) => Some(egui::ResizeDirection::East),
            _ => None,
        };
        let Some(direction) = direction else {
            return;
        };

        let cursor = match direction {
            egui::ResizeDirection::North | egui::ResizeDirection::South => {
                egui::CursorIcon::ResizeVertical
            }
            egui::ResizeDirection::East | egui::ResizeDirection::West => {
                egui::CursorIcon::ResizeHorizontal
            }
            egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => {
                egui::CursorIcon::ResizeNeSw
            }
            egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                egui::CursorIcon::ResizeNwSe
            }
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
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
            MenuCommand::ToggleAlwaysOnTop => {
                self.always_on_top = !self.always_on_top;
                if !self.always_on_top {
                    self.click_through = false;
                }
            }
            MenuCommand::SetWindowOpacity(v) => {
                self.window_opacity = v.clamp(0.20, 1.0);
            }
            MenuCommand::ToggleClickThrough => {
                self.click_through = !self.click_through;
                if self.click_through {
                    self.always_on_top = true;
                }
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
                pane.chart_state.bar_spacing = (pane.chart_state.bar_spacing * 1.25)
                    .clamp(crate::chart::MIN_BAR_SPACING, crate::chart::MAX_BAR_SPACING);
            }
            MenuCommand::ZoomOut => {
                let pane = self.active_pane_mut();
                pane.chart_state.bar_spacing = (pane.chart_state.bar_spacing / 1.25)
                    .clamp(crate::chart::MIN_BAR_SPACING, crate::chart::MAX_BAR_SPACING);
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
