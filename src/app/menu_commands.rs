use eframe::egui;

use crate::chart::ChartLayout;
use crate::config::RightDrawerTab;
use crate::menubar::MenuCommand;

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

impl AdvancedMetaApp {
    /// Lazily uploads the app icon as an egui texture for the custom titlebar (there's
    /// no native OS titlebar to show it anymore).
    pub(super) fn titlebar_icon_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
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
    /// panel. The rest of the custom window chrome (app icon, chart tabs,
    /// drag-to-move region, minimize/maximize/close buttons) lives in the
    /// top bar (`shell.rs::render_toolbar_row`).
    pub(super) fn render_menu_bar(&mut self, ctx: &egui::Context) {
        self.handle_titlebar_edge_resize(ctx);
    }

    /// Minimize/maximize/close/transparency buttons + the drag-to-move region filling
    /// whatever space is left before them -- meant to be called last inside
    /// the same combined row as the chart tabs/toolbar body, via
    /// `ui.with_layout(Layout::right_to_left(...), ...)` so it's flush
    /// against the row's right edge regardless of how much the tabs +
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

        self.transparency_button(ui, btn_h, &pal);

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

    /// Left-click toggles transparency mode; right-click opens its controls.
    fn transparency_button(&mut self, ui: &mut egui::Ui, btn_h: f32, pal: &crate::theme::ThemePalette) {
        let lang = self.language;
        let mut overlay = self.overlay_settings();
        let on = overlay.on;
        let tip = crate::i18n::transparency_hover(lang, on);
        let fg = if on { egui::Color32::WHITE } else { ui.visuals().text_color() };
        let hover_bg = if on { pal.accent } else { pal.widget_hovered_bg };
        let resp = titlebar_button(ui, btn_h, hover_bg, fg, tip, on, |_, _, _, _| {});
        egui::Image::new(egui::include_image!("../../assets/icons/drawings/transparency.svg"))
            .tint(fg)
            .paint_at(ui, egui::Rect::from_center_size(resp.rect.center(), egui::vec2(19.0, 19.0)));
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
        if resp.clicked() {
            overlay = overlay.toggled();
        }
        // Stays open while the slider and checkboxes are used.
        egui::Popup::context_menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let [mode_lbl, opacity_lbl, ct_lbl] = crate::i18n::transparency_menu_labels(lang);
                let mut on = overlay.on;
                if ui.checkbox(&mut on, mode_lbl).changed() {
                    overlay = overlay.toggled();
                    // This menu has its own click-through box; passing clicks through here would lock it.
                    overlay.click_through = false;
                }
                ui.separator();
                let mut pct = (overlay.opacity * 100.0).round() as i32;
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label(opacity_lbl);
                    changed |= ui.add(egui::Slider::new(&mut pct, 20..=100).suffix("%")).changed();
                });
                ui.horizontal(|ui| {
                    for preset in [30, 50, 70, 85] {
                        if ui.selectable_label(pct == preset, format!("{preset}%")).clicked() {
                            pct = preset;
                            changed = true;
                        }
                    }
                });
                if changed {
                    overlay.opacity = pct as f32 / 100.0;
                    overlay.on |= pct < 100;
                }
                ui.separator();
                if ui.checkbox(&mut overlay.click_through, ct_lbl).changed() && overlay.click_through {
                    overlay.on = true;
                }
            });
        self.set_overlay_settings(overlay);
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
            MenuCommand::SelectTerminal(path) => self.set_primary_terminal(path),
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
                self.symbol_search = Some(super::symbol_search::SymbolSearch::for_watchlist());
            }
            MenuCommand::SetTheme(theme) => self.set_theme(theme, ctx),
            MenuCommand::OpenSettings => self.open_settings_drawer(),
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
                // Opacity only shows in transparency mode, so lowering it turns that on.
                if self.window_opacity < 0.999 {
                    self.always_on_top = true;
                }
            }
            MenuCommand::ToggleClickThrough => {
                self.set_overlay_settings(self.overlay_settings().click_through_toggled());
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
            MenuCommand::ToggleEma20 | MenuCommand::ToggleEma50 => {
                let period = if matches!(cmd, MenuCommand::ToggleEma20) { 20 } else { 50 };
                if let Some(ind) = self.indicators.iter_mut().find(|i| {
                    i.kind == crate::indicators::IndicatorKind::Ema && i.period == period
                }) {
                    ind.enabled = !ind.enabled;
                } else {
                    let color = if period == 20 {
                        egui::Color32::from_rgb(56, 189, 248)
                    } else {
                        egui::Color32::from_rgb(245, 158, 11)
                    };
                    let id = self.next_indicator_id;
                    self.next_indicator_id += 1;
                    self.indicators.push(crate::indicators::ChartIndicator {
                        id,
                        kind: crate::indicators::IndicatorKind::Ema,
                        enabled: true,
                        period,
                        color: color.to_array(),
                        line_width: 1.5,
                        deviations: 2.0,
                        slow_period: 26,
                        signal_period: 9,
                    });
                }
            }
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

    /// Undo/redo on the active pane's symbol, mirrored to panes showing it too.
    fn step_drawing_history(&mut self, redo: bool) {
        let pane = self.active_pane_mut();
        let symbol = pane.symbol.clone();
        let drawings = &mut pane.chart_state.drawings;
        let changed = if redo {
            drawings.redo(&symbol)
        } else {
            drawings.undo(&symbol)
        };
        if !changed {
            return;
        }
        let source = std::mem::take(drawings);
        for pane in &mut self.panes {
            if pane.symbol == symbol {
                pane.chart_state.drawings.mirror_symbol(&symbol, &source);
            }
        }
        // The active pane was left holding a default manager; put its own back.
        self.active_pane_mut().chart_state.drawings = source;
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if !egui::Popup::is_any_open(ctx)
            && self.symbol_search.is_none()
            && self.timeframe_search.is_none()
            && (self.show_restricted_disclaimer
                || self.show_algo_trading_warning
                || self.show_restricted_warning
                || self.show_order_window
                || self.show_about_modal
                || self.show_welcome_changelog)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if self.show_restricted_disclaimer {
                self.show_restricted_disclaimer = false;
                self.restricted_mode = true;
            } else if self.show_algo_trading_warning {
                self.show_algo_trading_warning = false;
            } else if self.show_restricted_warning {
                self.show_restricted_warning = false;
            } else if self.show_order_window {
                self.show_order_window = false;
            } else if self.show_about_modal {
                self.show_about_modal = false;
            } else if self.show_welcome_changelog {
                self.dismiss_welcome_changelog();
            }
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.open_symbol_search_on_type(ctx) {
            return;
        }
        let (undo, redo) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl && !i.modifiers.alt;
            let z = ctrl && i.key_pressed(egui::Key::Z);
            let y = ctrl && i.key_pressed(egui::Key::Y);
            (z && !i.modifiers.shift, y || (z && i.modifiers.shift))
        });
        if undo || redo {
            self.step_drawing_history(redo);
            return;
        }
        let mut cmd: Option<MenuCommand> = None;
        let mut chart_count: Option<usize> = None;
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
            } else if i.modifiers.alt && !i.modifiers.ctrl {
                const ALT_LAYOUT_KEYS: [(egui::Key, usize); 8] = [
                    (egui::Key::Num1, 1),
                    (egui::Key::Num2, 2),
                    (egui::Key::Num3, 3),
                    (egui::Key::Num4, 4),
                    (egui::Key::Num5, 5),
                    (egui::Key::Num6, 6),
                    (egui::Key::Num7, 7),
                    (egui::Key::Num8, 8),
                ];
                for (key, count) in ALT_LAYOUT_KEYS {
                    if i.key_pressed(key) {
                        chart_count = Some(count);
                        break;
                    }
                }
            } else if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                cmd = Some(MenuCommand::ZoomIn);
            }
        });
        if let Some(count) = chart_count {
            self.set_chart_layout(ChartLayout::for_count(count));
        }
        let tab_dir = ctx.input_mut(|i| {
            if i.consume_key(
                egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
                egui::Key::Tab,
            ) {
                Some(-1isize)
            } else if i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab) {
                Some(1isize)
            } else {
                None
            }
        });
        if let Some(dir) = tab_dir {
            let n = self.chart_tabs.len();
            if n > 1 {
                let next = (self.active_chart_tab as isize + dir).rem_euclid(n as isize) as usize;
                self.switch_chart_tab(next);
            }
        }
        if let Some(c) = cmd {
            self.handle_menu_command(c, ctx);
        }
    }
}
