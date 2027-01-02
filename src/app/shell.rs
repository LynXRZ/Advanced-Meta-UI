use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Stroke};

use crate::chart::{ChartLayout, ChartStyle};
use crate::config::{ChartHoverStyle, FontPreset, RightDrawerTab};
use crate::i18n::{status_balance_line, status_pl_line, Language};
use crate::theme::{
    apply_fonts, apply_native_window_theme, apply_theme, save_theme,AppTheme, CustomThemeConfig, LineStyle,
    ThemePalette,
};

use super::overlay::{floating_slide_panel, HoverBar, SlideFrom};
use super::{AdvancedMetaApp, SettingsTab};

impl AdvancedMetaApp {
    pub(super) fn set_theme(&mut self, theme: AppTheme, ctx: &egui::Context) {
        if self.theme != theme {
            self.theme = theme;
            let to = if theme.is_dark() { 0.0 } else { 1.0 };
            self.theme_anim = Some((Instant::now(), self.theme_blend, to));
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(2);
            save_theme(theme);
            ctx.request_repaint();
        }
    }

    pub(super) fn overlay_settings(&self) -> crate::config::OverlaySettings {
        crate::config::OverlaySettings {
            on: self.always_on_top,
            opacity: self.window_opacity,
            click_through: self.click_through,
        }
    }

    pub(super) fn set_overlay_settings(&mut self, o: crate::config::OverlaySettings) {
        self.always_on_top = o.on;
        self.window_opacity = o.opacity;
        self.click_through = o.click_through;
    }

    pub(super) fn sync_native_theme_and_viewport(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some((start, from, to)) = self.theme_anim {
            let u = (start.elapsed().as_secs_f32() / 0.28).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - u).powi(3);
            self.theme_blend = from + (to - from) * eased;
            if u >= 1.0 {
                self.theme_anim = None;
                self.theme_blend = to;
                apply_theme(ctx, self.theme);
            } else {
                crate::theme::apply_blended_theme(ctx, self.theme_blend);
                ctx.request_repaint();
            }
        } else {
            let expected_egui_theme = if self.theme.is_dark() {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            };
            if ctx.theme() != expected_egui_theme {
                apply_theme(ctx, self.theme);
                self.native_theme_sync_frames = self.native_theme_sync_frames.max(2);
            }
        }
        // Applying mid-drag rescales the size slider under the pointer, so wait for release.
        if (self.font_preset != self.last_applied_font_preset
            || self.font_size != self.last_applied_font_size)
            && !ctx.input(|i| i.pointer.any_down())
        {
            apply_fonts(ctx, self.font_preset, self.font_size);
            self.last_applied_font_preset = self.font_preset;
            self.last_applied_font_size = self.font_size;
            ctx.request_repaint();
        }
        if self.pending_maximize &&ctx.cumulative_pass_nr() >= 1 {
            self.pending_maximize = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            self.native_theme_sync_frames = self.native_theme_sync_frames.max(3);
            ctx.request_repaint();
        }
        let hotkey_down = super::tray::is_click_through_hotkey_down();
        if hotkey_down && !self.prev_click_through_hotkey {
            self.set_overlay_settings(self.overlay_settings().click_through_toggled());
        }
        self.prev_click_through_hotkey = hotkey_down;

        let hwnd = self.tray_hwnd.load(std::sync::atomic::Ordering::SeqCst);
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(false);
        let mut settings = self.overlay_settings();
        let mut apply = self.overlay_focus.update(&mut settings, focused);
        self.set_overlay_settings(settings);
        if self.mt5_startup_aot_active {
            let multi_ready = !self.multi_slots.is_empty()
                && self.multi_slots.iter().all(|slot| {
                    let enabled = self.multi_enabled.get(&slot.exe_path).copied().unwrap_or(true);
                    !enabled || slot.connected
                });
            let timed_out = Instant::now() >= self.mt5_startup_aot_deadline;
            if (self.mt5_connected && multi_ready) || timed_out {
                self.mt5_startup_aot_active = false;
            } else {
                apply.on = true;
            }
        }
        let changed = self.last_applied_overlay != Some(apply);
        super::tray::apply_window_overlay_style(ctx, hwnd, apply.on, apply.opacity, apply.click_through, changed);
        self.last_applied_overlay = Some(apply);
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
        #[cfg(not(target_os = "windows"))]
        let _ = frame;
    }

    /// By default the toolbar is permanently docked, taking real layout
    /// space and resizing the chart grid to fit around it -- same as any
    /// other panel. Only while Wide Mode is hiding the top bar does it
    /// switch to taking zero permanent space, revealed instead as a
    /// floating overlay on hover near the top edge.
    pub(super) fn render_top_toolbar(&mut self, ui: &mut egui::Ui) {
        if !self.show_toolbar {
            return;
        }
        if self.wide_mode && self.wide_mode_hide_top {
            self.render_top_toolbar_overlay(ui);
        } else {
            self.render_top_toolbar_docked(ui);
        }
    }

    /// Docked counterpart of `render_top_toolbar_overlay` below -- identical
    /// row of content (tabs, toolbar, window buttons), just inside a real
    /// `Panel::top` that takes permanent space instead of a floating
    /// non-resizing overlay.
    fn render_top_toolbar_docked(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin {
            left: 6,
            right: 0,
            top: 0,
            bottom: 0,
        });
        egui::Panel::top("topbar")
            .exact_size(self.top_bar_height())
            .frame(frame)
            .show(ui, |ui| {
                self.render_toolbar_row(ui, &ctx);
            });
    }

    /// Grows with the tab "Size" setting so large tabs are not clipped.
    fn top_bar_height(&self) -> f32 {
        (super::chart_grid::tab_dims(self.tab_size).height + 4.0).max(28.0)
    }

    /// The combined tabs/toolbar/window-controls row, shared by the docked
    /// panel above and the floating overlay below.
    ///
    /// Reserves `TITLEBAR_CONTROLS_WIDTH` up front so the window buttons always
    /// stay flush against the right edge and never get pushed off-screen on
    /// narrow windows.
    fn render_toolbar_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
        let mut chosen_tf = None;
        let mut chosen_layout = None;
        let row_h = ui.available_height().max(22.0);
        let left_w = (ui.available_width() - super::menu_commands::TITLEBAR_CONTROLS_WIDTH - 4.0).max(0.0);
        let is_maximized =
            ctx.input(|i| i.viewport().maximized == Some(true)) || self.window_maximized;
        let drag_zone = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(left_w, row_h));
        if !is_maximized && !egui::Popup::is_any_open(ctx) {
            let should_drag = ctx.input(|i| {
                i.pointer.primary_down()
                    && i.pointer
                        .press_origin()
                        .is_some_and(|o| drag_zone.contains(o))
                    && i.pointer
                        .latest_pos()
                        .zip(i.pointer.press_origin())
                        .is_some_and(|(p, o)| p.distance(o) >= 5.0)
            });
            if should_drag {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        }
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_max_width(left_w);
                    let clip = ui.clip_rect().intersect(ui.max_rect());
                    ui.set_clip_rect(clip);
                    // Tabs leave room for the full toolbar; on narrow windows they
                    // keep up to 30% while the timeframes collapse into a combo.
                    const FULL_BODY_W: f32 = 720.0;
                    const COMPACT_BODY_W: f32 = 420.0;
                    let icon = self.titlebar_icon_texture(ctx);
                    ui.add(egui::Image::new(&icon).fit_to_exact_size(egui::vec2(15.0, 15.0)));
                    let w = ui.available_width();
                    let tabs_max = (w - FULL_BODY_W)
                        .max((w * 0.3).min(w - COMPACT_BODY_W))
                        .max(80.0);
                    let pal = ThemePalette::for_theme(self.theme);
                    self.render_chart_tab_bar(ui, &pal, tabs_max);
                    ui.separator();
                    self.render_toolbar_body(ui, &mut chosen_tf, &mut chosen_layout);
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.render_window_controls(ui, ctx);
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

    /// The toolbar's actual controls (timeframe buttons, Vol/Orders toggles,
    /// chart-layout combo, account combo) -- factored out so both the normal
    /// docked toolbar and its hover-expanded floating overlay (below) render
    /// identical content.
    fn render_toolbar_body(
        &mut self,
        ui: &mut egui::Ui,
        chosen_tf: &mut Option<crate::protocol::Timeframe>,
        chosen_layout: &mut Option<ChartLayout>,
    ) {
        let s = self.s();
        let is_maximized =
            ui.ctx().input(|i| i.viewport().maximized == Some(true)) || self.window_maximized;
        ui.horizontal(|ui| {
            // Collapse the timeframe row into its single drop-down button when the
            // window is not maximized or when there isn't room for the full row +
            // following controls, keeping the top bar strictly single-line.
            const TF_BUTTON_W: f32 = 36.0;
            const REST_OF_ROW_MIN_W: f32 = 360.0;
            let tf_row_w = self.top_bar_timeframes.len() as f32 * TF_BUTTON_W;
            let narrow = !is_maximized || ui.available_width() < tf_row_w + REST_OF_ROW_MIN_W;
            self.render_timeframe_bar(ui, narrow, chosen_tf);

            ui.separator();
            ui.toggle_value(&mut self.news_state.show_on_chart, s.shell.toolbar_news)
                .on_hover_text(s.news.show_on_chart);
            ui.toggle_value(&mut self.show_trade_lines, s.shell.toolbar_orders);

            ui.separator();
            ui.small(s.shell.toolbar_charts_label);
            egui::ComboBox::from_id_salt("chart_layout_select")
                .selected_text(crate::i18n::chart_layout_short_label(self.language, self.chart_layout))
                .width(86.0)
                .show_ui(ui, |ui| {
                    for layout in ChartLayout::ALL {
                        let layout_lbl = crate::i18n::chart_layout_label(self.language, layout);
                        if ui
                            .selectable_label(self.chart_layout == layout, layout_lbl)
                            .clicked()
                        {
                            *chosen_layout = Some(layout);
                        }
                    }
                })
                .response
                .on_hover_text(s.shell.toolbar_layout_hover);

            if !self.terminals.is_empty() || !self.multi_slots.is_empty() {
                ui.separator();
                // Shrink to whatever's actually left instead of a fixed
                // 180px, for the same reason the timeframe row collapses
                // above: so it never gets pushed past the row's edge.
                let account_w = ui.available_width().clamp(70.0, 180.0);
                self.render_viewed_account_combo(ui, "term_select", account_w, false);
            }
        });
    }


    /// Hover-expanded floating preview of the toolbar, used in place of the
    /// docked panel above while Wide Mode is hiding the top bar: hovering a
    /// band just below the menu bar reveals the same toolbar content as a
    /// non-resizing overlay instead of it taking permanent space.
    fn render_top_toolbar_overlay(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let anim_id = egui::Id::unique("top_toolbar_overlay_anim");

        let full_rect = ui.available_rect_before_wrap();
        let overlay_h = self.top_bar_height();
        const EDGE_TRIGGER_PX: f32 = 3.0;
        let overlay_rect =
            egui::Rect::from_min_max(full_rect.min, egui::pos2(full_rect.max.x, full_rect.min.y + overlay_h));
        let trigger_rect = egui::Rect::from_min_max(
            full_rect.min,
            egui::pos2(full_rect.max.x, full_rect.min.y + EDGE_TRIGGER_PX),
        );

        let pointer_pos = ctx.pointer_latest_pos();
        let active_rect = if self.active_hover_bar == Some(HoverBar::Top) {
            overlay_rect
        } else {
            trigger_rect
        };
        let hovering_now = pointer_pos.is_some_and(|p| active_rect.contains(p))
            || super::native_titlebar::is_hovering_any_button();

        // A combo box's (chart layout, account, tab context menu)
        // open dropdown list can extend below this drawer's own thin rect,
        // so the pointer moving down into it reads as "left the drawer."
        // `self.top_overlay_locked` covers that: it mirrors
        // `ctx.any_popup_open()` as of the END of the PREVIOUS frame (see
        // the bottom of this function, where it's actually set) and forces
        // the drawer open here regardless of pointer position.
        //
        // That one-frame lag is deliberate, not an oversight: `any_popup_open`
        // reads this pass's in-progress popup registry
        // (`Context::pass_state_mut`), which is empty until the combo box
        // itself has run *later in this same frame* -- querying it here,
        // before that happens, would always read false (which is exactly
        // why the previous same-frame version of this check never actually
        // caught anything, despite looking right). Reading last frame's
        // settled result instead, and using it to decide *this* frame's
        // open/closed state, is what makes it accurate.
        const HOVER_GRACE_SECONDS: f64 = 0.6;
        let now = ctx.input(|i| i.time);
        if hovering_now || self.top_overlay_locked {
            self.top_overlay_grace_until = Some(now + HOVER_GRACE_SECONDS);
        }
        let in_grace = self.top_overlay_grace_until.is_some_and(|until| now < until);
        if in_grace {
            let remaining = (self.top_overlay_grace_until.unwrap() - now).max(0.0);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        }
        let hovering_overlay = hovering_now || in_grace || self.top_overlay_locked;
        let can_open = matches!(self.active_hover_bar, None | Some(HoverBar::Top));
        let target_open = can_open && hovering_overlay;
        let t = ctx.animate_bool_with_time(anim_id, target_open, 0.15);
        if t > 0.001 {
            self.active_hover_bar = Some(HoverBar::Top);
        } else if self.active_hover_bar == Some(HoverBar::Top) {
            self.active_hover_bar = None;
        }
        if t <= 0.001 {
            // Nothing is being rendered this frame, so nothing (e.g. a
            // combo box) can be re-registering a popup as open either --
            // don't let a stale `true` here keep this permanently locked.
            self.top_overlay_locked = false;
            return;
        }
        if t < 1.0 {
            ctx.request_repaint();
        }

        let pal = ThemePalette::for_theme(self.theme);
        floating_slide_panel(
            ui,
            egui::Id::unique("top_toolbar_overlay_panel"),
            overlay_rect,
            t,
            SlideFrom::Top,
            &pal,
            |ui| {
                self.render_toolbar_row(ui, &ctx);
            },
        );
        // Accurate now: the combo box above, if open, just registered
        // itself in this pass's popup registry. Captured for *next*
        // frame's check at the top of this function.
        self.top_overlay_locked = ctx.any_popup_open();
    }

    /// By default the right rail is permanently docked (icon rail always
    /// visible, drawer panel shown once a tab is pinned), same as any other
    /// panel. Only while Wide Mode is hiding the right bar does it take zero
    /// permanent space instead, revealed as a floating overlay on hover near
    /// the right edge -- pinning a tab open from that overlay still promotes
    /// it to this same permanently-docked path.
    pub(super) fn render_right_rail_and_drawer(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        all_symbols: &[String],
    ) {
        let hide_right = self.wide_mode && self.wide_mode_hide_right;
        if hide_right && self.right_drawer == RightDrawerTab::None {
            // Auto-hide: the rail only appears via hover; pinning a tab open
            // (a click inside the preview) promotes it to the permanently
            // docked path below, same as always.
            self.render_right_hover_region(ui, pal, all_symbols);
            return;
        }

        // Docked rail: either a tab is pinned open (possibly promoted from
        // the hover overlay above), or Wide Mode isn't hiding the right bar
        // at all, in which case the rail stays permanently visible -- and
        // the chart grid resized to fit around it -- with or without a pin.
        self.right_overlay_tab = None;
        self.right_overlay_locked = false;
        if self.active_hover_bar == Some(HoverBar::Right) {
            self.active_hover_bar = None;
        }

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
                self.render_right_rail_icons(ui, pal, true);
            });

        // 2b. Expandable Right Drawer (Watchlist or Alarms) -- smoothly animated open/close.
        let drawer_open = self.right_drawer != RightDrawerTab::None;
        let last_tab_id = egui::Id::unique("right_drawer_last_tab");
        if drawer_open {
            ui.ctx().data_mut(|d| d.insert_temp(last_tab_id, self.right_drawer));
        }
        let active_tab = if drawer_open {
            self.right_drawer
        } else {
            ui.ctx()
                .data(|d| d.get_temp::<RightDrawerTab>(last_tab_id))
                .unwrap_or(RightDrawerTab::None)
        };
        let drawer_t = ui.ctx().animate_bool_with_time(
            egui::Id::unique("right_drawer_open_anim"),
            drawer_open,
            0.18,
        );
        if drawer_t > 0.0 && drawer_t < 1.0 {
            ui.ctx().request_repaint();
        }
        if drawer_t > 0.01 && active_tab != RightDrawerTab::None {
            let s = self.s();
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
                    self.right_drawer_width = (right_edge_x - pos.x).clamp(220.0, max_drawer_w);
                }
                ui.ctx().request_repaint();
            } else {
                self.right_drawer_width = self.right_drawer_width.clamp(220.0, max_drawer_w);
            }

            let drawer_w = self.right_drawer_width;
            let anim_w = (drawer_w * drawer_t).max(1.0);
            let mut render_drawer_body = |ui: &mut egui::Ui| {
                ui.set_max_width(ui.available_width());
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                ui.horizontal(|ui| {
                    let title = match active_tab {
                        RightDrawerTab::Watchlist => s.shell.drawer_watchlist_title,
                        RightDrawerTab::Drawings => s.shell.drawer_drawings_title,
                        RightDrawerTab::Indicators => s.shell.drawer_indicators_title,
                        RightDrawerTab::Alarms => s.shell.drawer_alarms_title,
                        RightDrawerTab::Accounts => s.shell.drawer_accounts_title,
                        RightDrawerTab::Guardian => s.shell.drawer_guardian_title,
                        RightDrawerTab::Agenda => s.shell.drawer_agenda_title,
                        RightDrawerTab::News => s.shell.drawer_news_title,
                        RightDrawerTab::Info => self.language.pick([
                            "INFORMATION",
                            "BİLGİ",
                            "INFORMATION",
                            "INFORMATIONS",
                            "INFORMACIÓN",
                            "INFORMAZIONI",
                            "INFORMAÇÕES",
                            "जानकारी",
                            "ИНФОРМАЦИЯ",
                            "معلومات",
                        ]),
                        RightDrawerTab::Settings => s.settings.window_title,
                        RightDrawerTab::None => "",
                    };
                    ui.strong(title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::ui_icons::small_icon_button(
                            ui,
                            crate::ui_icons::UiIcon::ChevronsRight,
                            12.0,
                            ui.visuals().text_color(),
                        )
                        .on_hover_text(s.shell.drawer_collapse_hover)
                        .clicked()
                        {
                            collapse = true;
                        }
                    });
                });
                ui.separator();

                match active_tab {
                    RightDrawerTab::Watchlist => self.render_right_watchlist(ui),
                    RightDrawerTab::Drawings => self.render_right_drawings(ui),
                    RightDrawerTab::Indicators => self.render_right_indicators(ui),
                    RightDrawerTab::Alarms => {
                        alarm_actions = self.render_right_alarms(ui, all_symbols);
                    }
                    RightDrawerTab::Accounts => self.render_right_accounts(ui),
                    RightDrawerTab::Guardian => self.render_right_guardian(ui),
                    RightDrawerTab::Agenda => self.render_right_agenda(ui),
                    RightDrawerTab::News => self.render_right_news(ui),
                    RightDrawerTab::Info => self.render_right_info(ui),
                    RightDrawerTab::Settings => self.render_right_settings(ui),
                    RightDrawerTab::None => {}
                }
            };

            if drawer_t >= 0.99 && drawer_open {
                let panel_resp = egui::Panel::right("right_drawer")
                    .resizable(false)
                    .min_size(0.0)
                    .exact_size(drawer_w)
                    .show_separator_line(true)
                    .show(ui, |ui| {
                        render_drawer_body(ui);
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
                        self.right_drawer_width = (right_edge_x - pos.x).clamp(220.0, max_drawer_w);
                    }
                    ui.ctx().request_repaint();
                } else if split_resp.double_clicked() {
                    self.right_drawer_width = 340.0;
                }
            } else {
                // Reserve the animated width in `Panel::right("right_drawer")` and render
                // the full-width body in a clipped child UI on the same layer so the
                // chart resizes 1:1, `right_rail` is never covered or pushed, and `Area`
                // viewport-constraining never shifts or hides the drawer mid-slide.
                egui::Panel::right("right_drawer")
                    .resizable(false)
                    .min_size(0.0)
                    .exact_size(anim_w)
                    .frame(
                        egui::Frame::side_top_panel(ui.style())
                            .fill(pal.panel_fill)
                            .inner_margin(egui::Margin::ZERO),
                    )
                    .show_separator_line(anim_w >= 4.0)
                    .show(ui, |ui| {
                        let slide_rect = ui.max_rect();
                        let margin = ui.style().spacing.window_margin;
                        let content_rect = egui::Rect::from_min_size(
                            slide_rect.min + egui::vec2(margin.left as f32, margin.top as f32),
                            egui::vec2(
                                (drawer_w - margin.sum().x).max(120.0),
                                (slide_rect.height() - margin.sum().y).max(40.0),
                            ),
                        );
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(content_rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        child.set_clip_rect(slide_rect.intersect(ui.clip_rect()));
                        render_drawer_body(&mut child);
                    });
            }
            if collapse {
                self.right_drawer = RightDrawerTab::None;
            }
            for act in alarm_actions {
                self.handle_toolbox_action(act);
            }
        }
    }

    /// Renders the 4 rail icon buttons into whatever `ui` it's given (a
    /// docked `Panel`'s inner `Ui`, or a floating overlay's inner `Ui`) --
    /// the icons look identical either way; only their click behavior
    /// differs (`docked`), and only the surrounding chrome differs. Returns
    /// whichever tab (if any) is hovered this frame, for the hover-reveal
    /// path below to drive the content preview.
    fn render_right_rail_icons(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, docked: bool) -> Option<RightDrawerTab> {
        let s = self.s();
        let mut hovered_tab: Option<RightDrawerTab> = None;
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            let wl_active =
                self.right_drawer == RightDrawerTab::Watchlist || self.right_overlay_tab == Some(RightDrawerTab::Watchlist);
            let wl_resp = draw_right_rail_button(
                ui,
                wl_active,
                pal,
                egui::include_image!("../../assets/icons/watchlist.svg"),
                None,
            )
                .on_hover_text(s.shell.rail_watchlist_hover);
            if wl_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Watchlist);
            }
            if wl_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Watchlist, docked);
            }

            ui.add_space(4.0);

            let dr_active =
                self.right_drawer == RightDrawerTab::Drawings || self.right_overlay_tab == Some(RightDrawerTab::Drawings);
            let dr_resp = draw_right_rail_button(
                ui,
                dr_active,
                pal,
                egui::include_image!("../../assets/icons/drawings.svg"),
                None,
            )
                .on_hover_text(s.shell.rail_drawings_hover);
            if dr_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Drawings);
            }
            if dr_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Drawings, docked);
            }

            ui.add_space(4.0);

            let ind_active = self.right_drawer == RightDrawerTab::Indicators
                || self.right_overlay_tab == Some(RightDrawerTab::Indicators);
            let ind_resp = draw_right_rail_button(
                ui,
                ind_active,
                pal,
                egui::include_image!("../../assets/icons/indicators.svg"),
                None,
            )
            .on_hover_text(s.shell.rail_indicators_hover);
            if ind_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Indicators);
            }
            if ind_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Indicators, docked);
            }

            ui.add_space(4.0);

            let al_active =
                self.right_drawer == RightDrawerTab::Alarms || self.right_overlay_tab == Some(RightDrawerTab::Alarms);
            let has_active_alarm = self.alerts.iter().any(|a| a.enabled);
            let al_resp = draw_right_rail_button(
                ui,
                al_active,
                pal,
                egui::include_image!("../../assets/icons/alarms.svg"),
                has_active_alarm.then_some(Color32::from_rgb(249, 115, 22)),
            )
                .on_hover_text(s.shell.rail_alarms_hover);
            if al_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Alarms);
            }
            if al_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Alarms, docked);
            }

            ui.add_space(4.0);

            let agenda_active =
                self.right_drawer == RightDrawerTab::Agenda || self.right_overlay_tab == Some(RightDrawerTab::Agenda);
            let agenda_tint = self.current_month_live_net().and_then(|net| {
                if net > 0.0 {
                    Some(pal.ok_fg)
                } else if net < 0.0 {
                    Some(pal.err_fg)
                } else {
                    None
                }
            });
            let agenda_resp = draw_right_rail_button(
                ui,
                agenda_active,
                pal,
                egui::include_image!("../../assets/icons/agenda.svg"),
                agenda_tint,
            )
            .on_hover_text(s.shell.rail_agenda_hover);
            if agenda_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Agenda);
            }
            if agenda_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Agenda, docked);
            }

            ui.add_space(4.0);

            let news_active =
                self.right_drawer == RightDrawerTab::News || self.right_overlay_tab == Some(RightDrawerTab::News);
            let now_utc = chrono::Utc::now().timestamp();
            let today = chrono::Local::now().date_naive();
            let news_tint = if let Some((impact, secs_until)) = super::news::future_news_icon_state(
                &self.news_state.items,
                &self.news_state.filter,
                now_utc,
                today,
            ) {
                let base_col = super::news::impact_color(impact, pal);
                let pulse_half = if impact == crate::config::NewsImpact::High
                    && self.news_state.pulse_high_impact
                {
                    super::news::high_impact_pulse_half_period_secs(secs_until)
                } else {
                    None
                };
                if let Some(half_s) = pulse_half {
                    let t_sec = ui.input(|i| i.time) as f32;
                    let cycle = half_s * 2.0;
                    let phase = (t_sec % cycle) / cycle;
                    let wave = 0.5 + 0.5 * (phase * std::f32::consts::TAU).cos();
                    let alpha = 0.15 + 0.85 * wave;
                    let step_ms = if half_s <= 3.0 { 120 } else { 250 };
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(step_ms));
                    Some(base_col.linear_multiply(alpha))
                } else {
                    Some(base_col)
                }
            } else {
                None
            };
            let news_resp = draw_right_rail_button(
                ui,
                news_active,
                pal,
                egui::include_image!("../../assets/icons/news.svg"),
                news_tint,
            )
            .on_hover_text(s.shell.rail_news_hover);
            if news_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::News);
            }
            if news_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::News, docked);
            }
        });

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            let settings_active = self.right_drawer == RightDrawerTab::Settings
                || self.right_overlay_tab == Some(RightDrawerTab::Settings);
            let settings_resp = draw_right_rail_button(
                ui,
                settings_active,
                pal,
                egui::include_image!("../../assets/icons/settings.svg"),
                None,
            )
            .on_hover_text(s.settings.window_title);
            if settings_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Settings);
            }
            if settings_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Settings, docked);
            }

            ui.add_space(4.0);

            let guardian_active = self.right_drawer == RightDrawerTab::Guardian
                || self.right_overlay_tab == Some(RightDrawerTab::Guardian);
            let guardian_resp = draw_right_rail_button(
                ui,
                guardian_active,
                pal,
                egui::include_image!("../../assets/icons/guardian.svg"),
                self.guardian_config.enabled.then_some(pal.ok_fg),
            )
            .on_hover_text(s.shell.rail_guardian_hover);
            if guardian_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Guardian);
            }
            if guardian_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Guardian, docked);
            }

            ui.add_space(4.0);

            let acc_active = self.right_drawer == RightDrawerTab::Accounts
                || self.right_overlay_tab == Some(RightDrawerTab::Accounts);
            let acc_resp = draw_right_rail_button(
                ui,
                acc_active,
                pal,
                egui::include_image!("../../assets/icons/accounts.svg"),
                self.multi_copy_enabled.then_some(pal.ok_fg),
            )
            .on_hover_text(s.shell.rail_accounts_hover);
            if acc_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Accounts);
            }
            if acc_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Accounts, docked);
            }

            ui.add_space(4.0);

            let info_active = self.right_drawer == RightDrawerTab::Info
                || self.right_overlay_tab == Some(RightDrawerTab::Info);
            let info_tip = self.language.pick([
                "Information",
                "Bilgi",
                "Information",
                "Informations",
                "Información",
                "Informazioni",
                "Informações",
                "जानकारी",
                "Информация",
                "معلومات",
            ]);
            let info_resp = draw_right_rail_button(
                ui,
                info_active,
                pal,
                egui::include_image!("../../assets/icons/info.svg"),
                None,
            )
            .on_hover_text(info_tip);
            if info_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Info);
            }
            if info_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Info, docked);
            }
        });
        hovered_tab
    }

    pub(super) fn open_settings_drawer(&mut self) {
        if self.wide_mode && self.wide_mode_hide_right && self.right_drawer == RightDrawerTab::None {
            self.right_overlay_tab = Some(RightDrawerTab::Settings);
            self.right_overlay_locked = true;
        } else {
            self.right_drawer = RightDrawerTab::Settings;
        }
    }

    /// Click handling for a single rail icon. When `docked` (something is
    /// already permanently pinned open), behaves exactly as before: toggles
    /// `right_drawer` directly, resizing the chart -- that's an explicit,
    /// already-committed-to tradeoff. Otherwise (hover-only mode), a click
    /// never resizes anything by itself: the first click just locks the
    /// floating preview open on this tab (same as clicking inside its
    /// content would); only clicking the *same* icon again while it's
    /// already locked on that tab promotes it into the classic, resizing
    /// dock.
    fn handle_right_rail_click(&mut self, tab: RightDrawerTab, docked: bool) {
        if docked {
            self.right_drawer = if self.right_drawer == tab { RightDrawerTab::None } else { tab };
            return;
        }
        if self.right_overlay_locked && self.right_overlay_tab == Some(tab) {
            self.right_overlay_tab = None;
            self.right_overlay_locked = false;
            self.right_drawer = tab;
        } else {
            self.right_overlay_tab = Some(tab);
            self.right_overlay_locked = true;
        }
    }

    /// Nothing is pinned open (`right_drawer == None`): the rail itself takes
    /// zero space by default. Hovering near the right edge of the window
    /// reveals the rail icons as a floating overlay; hovering a specific icon
    /// within that further reveals its content next to it. Both slide in/out
    /// together, anchored to the same fixed geometry regardless of whether
    /// they're currently visible, so hovering either region is a pure
    /// geometry check that doesn't depend on render order. Only one of the
    /// top/left/right hover bars may be open at a time (`active_hover_bar`).
    fn render_right_hover_region(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, all_symbols: &[String]) {
        let ctx = ui.ctx().clone();
        let full_rect = ui.available_rect_before_wrap();
        const RAIL_W: f32 = 40.0;
        const EDGE_TRIGGER_PX: f32 = 3.0;
        let rail_rect =
            egui::Rect::from_min_max(egui::pos2(full_rect.max.x - RAIL_W, full_rect.min.y), full_rect.max);
        let trigger_rect = egui::Rect::from_min_max(
            egui::pos2(full_rect.max.x - EDGE_TRIGGER_PX, full_rect.min.y),
            full_rect.max,
        );

        let pointer_pos = ctx.pointer_latest_pos();
        let active_rect = if self.active_hover_bar == Some(HoverBar::Right) {
            rail_rect
        } else {
            trigger_rect
        };
        let hovering_rail = pointer_pos.is_some_and(|p| active_rect.contains(p));
        let can_open = matches!(self.active_hover_bar, None | Some(HoverBar::Right));

        let rail_anim_id = egui::Id::unique("right_rail_overlay_anim");
        let target_open_rail =
            can_open && (hovering_rail || self.right_overlay_locked || self.right_overlay_tab.is_some());
        let t_rail = ctx.animate_bool_with_time(rail_anim_id, target_open_rail, 0.15);

        let mut hovered_tab = None;
        if t_rail > 0.001 {
            if t_rail < 1.0 {
                ctx.request_repaint();
            }
            floating_slide_panel(
                ui,
                egui::Id::unique("right_rail_overlay_panel"),
                rail_rect,
                t_rail,
                SlideFrom::Right,
                pal,
                |ui| {
                    hovered_tab = self.render_right_rail_icons(ui, pal, false);
                },
            );
        }

        if let Some(tab) = hovered_tab {
            if !self.right_overlay_locked {
                self.right_overlay_tab = Some(tab);
            }
        }

        // A rail click above may have just pinned a tab open (`right_drawer`
        // is no longer `None`) -- step aside; the next frame takes the
        // permanently-docked path in `render_right_rail_and_drawer`.
        if self.right_drawer != RightDrawerTab::None {
            self.right_overlay_tab = None;
            self.right_overlay_locked = false;
            if self.active_hover_bar == Some(HoverBar::Right) {
                self.active_hover_bar = None;
            }
            return;
        }

        let t_content = self.render_right_overlay_preview(ui, pal, all_symbols, rail_rect, hovering_rail, can_open);

        if t_rail > 0.001 || t_content > 0.001 {
            self.active_hover_bar = Some(HoverBar::Right);
        } else if self.active_hover_bar == Some(HoverBar::Right) {
            self.active_hover_bar = None;
        }
    }

    /// Hover-triggered floating preview of the right rail's drawer content --
    /// never resizes the chart. Hovering the rail (or the preview itself)
    /// shows it; a click landing inside the preview's content "locks" it open
    /// regardless of hover; clicking the same rail icon again while locked
    /// promotes it to the classic docked drawer via the unchanged toggle in
    /// `render_right_rail_icons`, which `render_right_hover_region` then
    /// detects next frame and steps aside for.
    fn render_right_overlay_preview(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        all_symbols: &[String],
        rail_rect: egui::Rect,
        hovering_rail: bool,
        can_open: bool,
    ) -> f32 {
        let ctx = ui.ctx().clone();
        let anim_id = egui::Id::unique("right_overlay_anim");

        const OVERLAY_W: f32 = 260.0;
        let overlay_rect = egui::Rect::from_min_max(
            egui::pos2((rail_rect.min.x - OVERLAY_W).max(0.0), rail_rect.min.y),
            egui::pos2(rail_rect.min.x, rail_rect.max.y),
        );

        let pointer_pos = ctx.pointer_latest_pos();
        let hovering_overlay = pointer_pos.is_some_and(|p| overlay_rect.contains(p));

        let target_open = can_open
            && (self.right_overlay_locked || hovering_overlay || (hovering_rail && self.right_overlay_tab.is_some()));
        let t = ctx.animate_bool_with_time(anim_id, target_open, 0.15);

        if t <= 0.001 {
            if !target_open {
                self.right_overlay_tab = None;
                self.right_overlay_locked = false;
            }
            return t;
        }
        let Some(tab) = self.right_overlay_tab else {
            return t;
        };
        if t < 1.0 {
            ctx.request_repaint();
        }

        // A press landing inside the (not-yet-locked) preview locks it open,
        // independent of hover, so the user can keep interacting with it.
        if !self.right_overlay_locked && hovering_overlay && ctx.input(|i| i.pointer.any_pressed()) {
            self.right_overlay_locked = true;
        }

        let s = self.s();
        let title = match tab {
            RightDrawerTab::Watchlist => s.shell.drawer_watchlist_title,
            RightDrawerTab::Drawings => s.shell.drawer_drawings_title,
            RightDrawerTab::Indicators => s.shell.drawer_indicators_title,
            RightDrawerTab::Alarms => s.shell.drawer_alarms_title,
            RightDrawerTab::Accounts => s.shell.drawer_accounts_title,
            RightDrawerTab::Guardian => s.shell.drawer_guardian_title,
            RightDrawerTab::Agenda => s.shell.drawer_agenda_title,
            RightDrawerTab::News => s.shell.drawer_news_title,
            RightDrawerTab::Info => self.language.pick([
                "INFORMATION",
                "BİLGİ",
                "INFORMATION",
                "INFORMATIONS",
                "INFORMACIÓN",
                "INFORMAZIONI",
                "INFORMAÇÕES",
                "जानकारी",
                "ИНФОРМАЦИЯ",
                "معلومات",
            ]),
            RightDrawerTab::Settings => s.settings.window_title,
            RightDrawerTab::None => "",
        };
        let locked = self.right_overlay_locked;
        let mut dismiss = false;
        let mut alarm_actions = Vec::new();

        floating_slide_panel(
            ui,
            egui::Id::unique("right_overlay_panel"),
            overlay_rect,
            t,
            SlideFrom::Right,
            pal,
            |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                ui.horizontal(|ui| {
                    ui.strong(title);
                    if locked {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::ui_icons::small_icon_button(
                                ui,
                                crate::ui_icons::UiIcon::Close,
                                12.0,
                                ui.visuals().text_color(),
                            )
                            .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    }
                });
                ui.separator();
                match tab {
                    RightDrawerTab::Watchlist => self.render_right_watchlist(ui),
                    RightDrawerTab::Drawings => self.render_right_drawings(ui),
                    RightDrawerTab::Indicators => self.render_right_indicators(ui),
                    RightDrawerTab::Alarms => {
                        alarm_actions = self.render_right_alarms(ui, all_symbols);
                    }
                    RightDrawerTab::Accounts => self.render_right_accounts(ui),
                    RightDrawerTab::Guardian => self.render_right_guardian(ui),
                    RightDrawerTab::Agenda => self.render_right_agenda(ui),
                    RightDrawerTab::News => self.render_right_news(ui),
                    RightDrawerTab::Info => self.render_right_info(ui),
                    RightDrawerTab::Settings => self.render_right_settings(ui),
                    RightDrawerTab::None => {}
                }
            },
        );

        if dismiss {
            self.right_overlay_tab = None;
            self.right_overlay_locked = false;
        }
        for act in alarm_actions {
            self.handle_toolbox_action(act);
        }
        t
    }

    pub(super) fn render_status_bar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if !self.show_status_bar {
            return;
        }
        let s = self.s();
        let lang = self.language;
        egui::Panel::bottom("statusbar").show(ui, |ui| {
            ui.style_mut().interaction.selectable_labels = false;
            // Register the bar-wide click target first so right-aligned controls
            // (e.g. Notification Center) sit above it in egui hit-testing.
            let bar_resp = ui
                .interact(
                    ui.max_rect(),
                    ui.scope_id().with("statusbar_click"),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let mut nc_clicked = false;
            ui.horizontal(|ui| {
                let conn = if self.mt5_connected {
                    if self.hide_sensitive_info {
                        s.shell.status_mt5_connected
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
                            .unwrap_or(s.shell.status_mt5_connected)
                    }
                } else {
                    s.shell.status_waiting_for_mt5
                };
                ui.label(egui::RichText::new(conn).size(13.5));
                if let Some(acct) = &self.account {
                    ui.separator();
                    if self.hide_sensitive_info {
                        ui.label(
                            egui::RichText::new(s.shell.status_balance_masked)
                                .monospace()
                                .size(13.5),
                        );
                        ui.colored_label(
                            pal.muted_fg,
                            egui::RichText::new(s.shell.status_pl_masked).monospace().size(13.5),
                        );
                    } else {
                        let p_col = if acct.profit > 0.005 {
                            pal.ok_fg
                        } else if acct.profit < -0.005 {
                            pal.err_fg
                        } else {
                            ui.visuals().text_color()
                        };
                        let margin_level = if acct.margin > 0.0 {
                            format!("{:.2}%", (acct.equity / acct.margin) * 100.0)
                        } else {
                            "—".into()
                        };
                        ui.label(
                            egui::RichText::new(status_balance_line(
                                lang,
                                acct.balance,
                                &acct.currency,
                                acct.equity,
                                acct.margin,
                                acct.free_margin,
                                &margin_level,
                            ))
                            .monospace()
                            .size(13.5),
                        );
                        ui.colored_label(
                            p_col,
                            egui::RichText::new(status_pl_line(lang, acct.profit))
                                .monospace()
                                .size(13.5),
                        );
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let unread = self.notifications.unread_count();
                    let nc_tint = if unread > 0 {
                        pal.warn_fg
                    } else {
                        ui.visuals().text_color()
                    };
                    let nc_tip = lang.pick([
                        "Notification Center",
                        "Bildirim Merkezi",
                        "Benachrichtigungszentrale",
                        "Centre de notifications",
                        "Centro de notificaciones",
                        "Centro notifiche",
                        "Central de notificações",
                        "सूचना केंद्र",
                        "Центр уведомлений",
                        "اطلاعاتی مرکز",
                    ]);
                    let nc_resp = if unread > 0 {
                        crate::ui_icons::icon_text_button(
                            ui,
                            crate::ui_icons::UiIcon::Alarms,
                            14.0,
                            nc_tint,
                            egui::RichText::new(unread.to_string()).size(12.0).color(nc_tint),
                        )
                    } else {
                        ui.add(egui::Button::image(crate::ui_icons::svg_image(
                            crate::ui_icons::UiIcon::Alarms,
                            14.0,
                            nc_tint,
                        )))
                    };
                    if nc_resp.on_hover_text(nc_tip).clicked() {
                        nc_clicked = true;
                        let already_showing = self.show_toolbox
                            && !self.toolbox_minimized
                            && self.toolbox_state.active_tab
                                == crate::toolbox::ToolboxTab::Notifications;
                        if already_showing {
                            self.show_toolbox = false;
                        } else {
                            self.show_toolbox = true;
                            self.toolbox_minimized = false;
                            self.toolbox_state.active_tab =
                                crate::toolbox::ToolboxTab::Notifications;
                            self.notifications.mark_all_read();
                        }
                    }

                    ui.separator();
                    let tz_secs = crate::config::effective_tz_offset_secs();
                    let now_tz = chrono::Utc::now() + chrono::Duration::seconds(tz_secs as i64);
                    let abs_m = (tz_secs / 60).abs();
                    let sign = if tz_secs >= 0 { '+' } else { '-' };
                    let utc_tag = if abs_m % 60 == 0 {
                        format!("UTC{}{}", sign, abs_m / 60)
                    } else {
                        format!("UTC{}{}:{:02}", sign, abs_m / 60, abs_m % 60)
                    };
                    let clock_text = format!("{} ({})", now_tz.format("%H:%M:%S"), utc_tag);
                    let tz_btn = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(clock_text).monospace().size(13.5),
                            )
                            .frame(false),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(s.settings.timezone_heading);
                    if tz_btn.clicked() {
                        nc_clicked = true;
                    }
                    egui::Popup::menu(&tz_btn)
                        .align(egui::RectAlign::TOP_END)
                        .show(|ui| {
                        egui::ScrollArea::vertical()
                            .max_height(280.0)
                            .show(ui, |ui| {
                                let auto_lbl = if self.timezone_auto {
                                    format!("{} ({})", s.settings.timezone_auto, utc_tag)
                                } else {
                                    s.settings.timezone_auto.to_string()
                                };
                                if ui.selectable_label(self.timezone_auto, auto_lbl).clicked() {
                                    self.timezone_auto = true;
                                    crate::config::set_app_timezone(
                                        true,
                                        self.timezone_offset_minutes,
                                    );
                                }
                                ui.separator();
                                for &(mins, label) in crate::config::TIMEZONE_OFFSETS {
                                    let selected = !self.timezone_auto
                                        && self.timezone_offset_minutes == mins;
                                    if ui.selectable_label(selected, label).clicked() {
                                        self.timezone_auto = false;
                                        self.timezone_offset_minutes = mins;
                                        crate::config::set_app_timezone(false, mins);
                                    }
                                }
                            });
                    });
                });
            });
            if bar_resp.clicked() && !nc_clicked {
                let is_open = self.show_toolbox && !self.toolbox_minimized;
                self.show_toolbox = !is_open;
                self.toolbox_minimized = false;
            }
        });
    }

    pub(super) fn render_about_modal(&mut self, ctx: &egui::Context) {
        if !self.show_about_modal {
            return;
        }
        let mut open = true;
        let s = self.s();
        let lang = self.language;
        egui::Window::new(s.about.window_title)
            .id(egui::Id::NULL.with("about_modal"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                super::modal_title_bar(ui, s.about.window_title, &mut open);
                ui.heading(s.about.heading_version);
                ui.label(s.about.subtitle);
                ui.separator();
                ui.label(s.about.bullet_ipc);
                ui.label(s.about.bullet_m45);
                ui.label(s.about.bullet_sltp_drag);
                if let Some(h) = &self.hello {
                    ui.separator();
                    if self.hide_sensitive_info {
                        ui.small(s.about.broker_line_masked);
                    } else {
                        ui.small(crate::i18n::about_broker_line(lang, &h.broker, h.account, &h.server));
                        ui.small(crate::i18n::about_terminal_line(lang, &h.terminal_path));
                    }
                }
            });
        if !open {
            self.show_about_modal = false;
        }
    }

    pub(super) fn render_mt5_connecting_popup(
        &mut self,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        if self.mt5_connected || self.mt5_wait_dismissed || self.show_welcome_changelog {
            return;
        }
        let lang = self.language;
        let target_exe =crate::worker::resolve_rust_target_exe(&self.selected_terminal, &self.terminals);
        let pipe_open = !target_exe.is_empty() && crate::mt5_pipe::pipe_exists_in_namespace(&target_exe);
        let title = lang.pick([
            "MetaTrader 5 Status",
            "MetaTrader 5 Bağlantısı",
            "MetaTrader-5-Status",
            "État de MetaTrader 5",
            "Estado de MetaTrader 5",
            "Stato di MetaTrader 5",
            "Status do MetaTrader 5",
            "MetaTrader 5 स्थिति",
            "Состояние MetaTrader 5",
            "MetaTrader 5 کی حالت",
        ]);
        let (headline, detail) = if pipe_open || self.terminal_switching {
            lang.pick([
                ("Getting ready MetaTrader 5...", "Initializing terminal and preparing market data."),
                ("MetaTrader 5 hazırlanıyor...", "Terminal başlatılıyor ve piyasa verileri hazırlanıyor."),
                ("MetaTrader 5 wird vorbereitet...", "Terminal wird initialisiert und Marktdaten werden vorbereitet."),
                ("Préparation de MetaTrader 5...", "Initialisation du terminal et préparation des données de marché."),
                ("Preparando MetaTrader 5...", "Inicializando el terminal y preparando los datos de mercado."),
                ("Preparazione di MetaTrader 5...", "Inizializzazione del terminale e preparazione dei dati di mercato."),
                ("Preparando o MetaTrader 5...", "Inicializando o terminal e preparando os dados de mercado."),
                ("MetaTrader 5 तैयार हो रहा है...", "टर्मिनल शुरू हो रहा है और बाज़ार डेटा तैयार किया जा रहा है।"),
                ("Подготовка MetaTrader 5...", "Запуск терминала и подготовка рыночных данных."),
                ("MetaTrader 5 تیار ہو رہا ہے...", "ٹرمینل شروع ہو رہا ہے اور مارکیٹ ڈیٹا تیار کیا جا رہا ہے۔"),
            ])
        } else {
            lang.pick([
                ("MetaTrader 5 is not running — getting ready...", "MetaTrader 5 is not running yet or is still starting up."),
                ("MetaTrader 5 çalışmıyor — hazırlanıyor...", "MetaTrader 5 henüz çalışmıyor veya başlatılıyor."),
                ("MetaTrader 5 läuft nicht — wird vorbereitet...", "MetaTrader 5 läuft noch nicht oder wird gerade gestartet."),
                ("MetaTrader 5 n'est pas lancé — préparation...", "MetaTrader 5 n'est pas encore lancé ou est en cours de démarrage."),
                ("MetaTrader 5 no se está ejecutando — preparando...", "MetaTrader 5 aún no se está ejecutando o se está iniciando."),
                ("MetaTrader 5 non è in esecuzione — preparazione...", "MetaTrader 5 non è ancora in esecuzione o si sta avviando."),
                ("O MetaTrader 5 não está em execução — preparando...", "O MetaTrader 5 ainda não está em execução ou está iniciando."),
                ("MetaTrader 5 नहीं चल रहा — तैयार हो रहा है...", "MetaTrader 5 अभी नहीं चल रहा है या शुरू हो रहा है।"),
                ("MetaTrader 5 не запущен — подготовка...", "MetaTrader 5 ещё не запущен или запускается."),
                ("MetaTrader 5 نہیں چل رہا — تیار ہو رہا ہے...", "MetaTrader 5 ابھی نہیں چل رہا یا شروع ہو رہا ہے۔"),
            ])
        };

        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::NULL.with("mt5_connecting_popup"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .auto_sized()
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(340.0);
                super::modal_title_bar(ui, title, &mut open);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    // Rotating circle spinner.
                    let (spin_rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(28.0), egui::Sense::hover());
                    let center = spin_rect.center();
                    let radius = 11.0;
                    let t = ui.input(|i| i.time) as f32;
                    let start = t * 4.5;
                    let sweep = std::f32::consts::PI * 1.35;
                    let segs = 20;
                    let pts: Vec<egui::Pos2> = (0..=segs)
                        .map(|k| {
                            let a = start + sweep * (k as f32 / segs as f32);
                            egui::Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
                        })
                        .collect();
                    ui.painter().circle_stroke(
                        center,
                        radius,
                        Stroke::new(2.5, pal.muted_fg.gamma_multiply(0.25)),
                    );
                    ui.painter()
                        .add(egui::Shape::line(pts, Stroke::new(2.5, pal.accent)));
                    ctx.request_repaint_after(Duration::from_millis(33));

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(headline).strong());
                        ui.small(egui::RichText::new(detail).color(pal.muted_fg));
                    });
                });
                if !pipe_open && !target_exe.is_empty() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let btn_lbl = lang.pick([
                            "Launch MetaTrader 5",
                            "MetaTrader 5'i Başlat",
                            "MetaTrader 5 starten",
                            "Lancer MetaTrader 5",
                            "Iniciar MetaTrader 5",
                            "Avvia MetaTrader 5",
                            "Iniciar MetaTrader 5",
                            "MetaTrader 5 शुरू करें",
                            "Запустить MetaTrader 5",
                            "MetaTrader 5 شروع کریں",
                        ]);
                        if ui.button(btn_lbl).clicked() {
                            crate::worker::relaunch_mt5(&target_exe);
                        }
                    });
                }
                ui.add_space(2.0);
            });
        if !open {
            self.mt5_wait_dismissed = true;
        }
    }

    pub(super) fn dismiss_welcome_changelog(&mut self) {
        self.show_welcome_changelog = false;
        self.donation_qr_idx = None;
        self.donation_copied_until = None;
        if self.last_seen_version != crate::config::APP_VERSION {
            self.last_seen_version = crate::config::APP_VERSION.to_string();
            self.maybe_save_workspace_config(true);
        }
    }

    const DONATION_ADDRESSES: [(&'static str, &'static str); 3] = [
        ("USDT (TRC20)", "TWehg8Mh4hKmJwJU53FkTrTvNBYwPG3Gwk"),
        ("USDT (ERC20)", "0x6fc332d79f17c326de43685945529afa0a6c544e"),
        ("USDT (Solana)", "J5tumpWpDszTZjp126nQr41ywiPDUJEvpCM2Rrpoyhue"),
    ];

    fn render_donation_addresses(
        &mut self,
        ui: &mut egui::Ui,
        always_show_qr: bool,
        qr_size: f32,
    ) {
        let w = self.s().welcome;
        let now = Instant::now();
        if let Some((_, until)) = self.donation_copied_until {
            if now >= until {
                self.donation_copied_until = None;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(150));
            }
        }

        for (idx, (network, addr)) in Self::DONATION_ADDRESSES.iter().enumerate() {
            let is_qr = always_show_qr || self.donation_qr_idx == Some(idx);
            let is_copied = self
                .donation_copied_until
                .is_some_and(|(ci, until)| ci == idx && now < until);
            egui::Frame::group(ui.style())
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - if always_show_qr { 64.0 } else { 112.0 }).max(80.0));
                            ui.label(egui::RichText::new(*network).strong());
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(*addr)
                                        .monospace()
                                        .size(11.5),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        });
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if !always_show_qr {
                                    let qr_lbl = if is_qr { w.qr_hide_btn } else { w.qr_btn };
                                    if ui.selectable_label(is_qr, qr_lbl).clicked() {
                                        self.donation_qr_idx =
                                            if is_qr { None } else { Some(idx) };
                                    }
                                }
                                let copy_lbl = if is_copied {
                                    w.copied_btn
                                } else {
                                    w.copy_btn
                                };
                                if ui.button(copy_lbl).clicked() {
                                    ui.ctx().copy_text((*addr).to_string());
                                    self.donation_copied_until = Some((
                                        idx,
                                        Instant::now() + Duration::from_secs(2),
                                    ));
                                }
                            },
                        );
                    });
                    if is_qr {
                        ui.add_space(6.0);
                        ui.vertical_centered(|ui| {
                            Self::draw_qr_code(ui, addr, qr_size);
                        });
                    }
                });
            ui.add_space(4.0);
        }
    }

    pub(super) fn render_welcome_changelog_modal(
        &mut self,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        if !self.show_welcome_changelog {
            return;
        }

        let w = self.s().welcome;
        let title = match self.welcome_step {
            super::WelcomeStep::Changelog => {
                format!("{} — {}", w.changelog_title_prefix, crate::config::APP_VERSION)
            }
            super::WelcomeStep::Donation => w.donation_title.to_string(),
        };
        let mut open = true;
        let mut next_step: Option<super::WelcomeStep> = None;
        let mut finish = false;

        egui::Window::new(&title)
            .id(egui::Id::NULL.with("welcome_changelog_modal"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(540.0);
                super::modal_title_bar(ui, &title, &mut open);

                match self.welcome_step {
                    super::WelcomeStep::Changelog => {
                        egui::ScrollArea::vertical()
                            .id_salt("welcome_changelog_scroll")
                            .max_height(380.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                let sections = [
                                    (w.added_heading, pal.ok_fg, w.added_items),
                                    (w.changed_heading, pal.accent, w.changed_items),
                                    (w.fixed_heading, pal.warn_fg, w.fixed_items),
                                ];
                                for (heading, color, items) in sections {
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new(heading).strong().color(color));
                                    ui.add_space(2.0);
                                    for item in items {
                                        ui.horizontal_top(|ui| {
                                            ui.label(egui::RichText::new("•").strong().color(color));
                                            ui.add(egui::Label::new(*item).wrap());
                                        });
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.separator();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(egui::RichText::new(format!("{} >", w.continue_btn)).strong())
                                .clicked()
                            {
                                next_step = Some(super::WelcomeStep::Donation);
                            }
                        });
                    }
                    super::WelcomeStep::Donation => {
                        ui.add(egui::Label::new(w.donation_message).wrap());
                        ui.add_space(4.0);
                        ui.small(egui::RichText::new(w.donation_network_note).color(pal.muted_fg));
                        ui.add_space(8.0);

                        self.render_donation_addresses(ui, false, 152.0);

                        ui.add_space(4.0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button(format!("< {}", w.back_btn)).clicked() {
                                next_step = Some(super::WelcomeStep::Changelog);
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button(egui::RichText::new(w.close_btn).strong()).clicked() {
                                    finish = true;
                                }
                            });
                        });
                    }
                }
            });

        if let Some(step) = next_step {
            self.welcome_step = step;
        }
        if !open || finish {
            self.dismiss_welcome_changelog();
        }
    }

fn draw_qr_code(ui: &mut egui::Ui, data: &str, size_px: f32) {
    let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
        return;
    };
    let modules = code.width();
    let quiet = 2usize;
    let total = modules + quiet * 2;
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size_px), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, egui::Color32::WHITE);
    let cell = size_px / total as f32;
    for y in 0..modules {
        for x in 0..modules {
            if code[(x, y)] == qrcode::Color::Dark {
                let min = egui::Pos2::new(
                    rect.min.x + (x + quiet) as f32 * cell,
                    rect.min.y + (y + quiet) as f32 * cell,
                );
                let cell_rect = egui::Rect::from_min_size(min, egui::Vec2::splat(cell + 0.35));
                painter.rect_filled(cell_rect, 0.0, egui::Color32::BLACK);
            }
        }
    }
}

    pub(super) fn capture_window_geometry(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vp = i.viewport();
            if !self.pending_maximize && !self.tray_hidden.load(std::sync::atomic::Ordering::SeqCst) {
                if let Some(max) = vp.maximized {
                    self.window_maximized = max;
                    self.tray_was_maximized.store(max, std::sync::atomic::Ordering::SeqCst);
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

    pub(super) fn render_right_info(&mut self, ui: &mut egui::Ui) {
        let lang = self.language;
        let pal = self.palette();
        const GITHUB_URL: &str = "https://github.com/LynXRZ/Advanced-Meta-UI";
        const DISCORD_URL: &str = "https://discord.gg/DVaUtwcwG";
        const AVATAR_URL: &str = "https://github.com/LynXRZ.png?size=240";

        if let Some(rx) = &self.author_avatar_rx {
            match rx.try_recv() {
                Ok(Ok(bytes)) => {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let color_img =
                            egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                        self.author_avatar_tex = Some(ui.ctx().load_texture(
                            "author_xrz_avatar",
                            color_img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                    self.author_avatar_rx = None;
                }
                Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.author_avatar_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.author_avatar_tex.is_none() && !self.author_avatar_attempted {
            self.author_avatar_attempted = true;
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let mut cmd = std::process::Command::new(if cfg!(windows) {
                    "curl.exe"
                } else {
                    "curl"
                });
                cmd.args(["-sSL", "--max-time", "15", "-A", "Advanced-Meta-UI", AVATAR_URL]);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let res = cmd
                    .output()
                    .map_err(|e| e.to_string())
                    .and_then(|o| {
                        if o.status.success() && !o.stdout.is_empty() {
                            Ok(o.stdout)
                        } else {
                            Err("failed to download avatar".to_string())
                        }
                    });
                let _ = tx.send(res);
                ctx.request_repaint();
            });
            self.author_avatar_rx = Some(rx);
        }

        egui::ScrollArea::vertical().id_salt("right_info_scroll").show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                if let Some(tex) = &self.author_avatar_tex {
                    ui.add(
                        egui::Image::new((tex.id(), egui::Vec2::splat(112.0)))
                            .corner_radius(egui::CornerRadius::same(12)),
                    );
                } else {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(112.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(12),
                        pal.rail_fill,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "XRZ",
                        egui::FontId::proportional(22.0),
                        pal.muted_fg,
                    );
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("XRZ").size(16.0).strong());
                ui.label(
                    egui::RichText::new(format!(
                        "Advanced Meta UI v{}",
                        crate::config::APP_VERSION.trim_start_matches('v')
                    ))
                    .small()
                    .color(pal.muted_fg),
                );
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.vertical_centered(|ui| {
                let tint = ui.visuals().text_color();
                let icon_size = egui::Vec2::splat(26.0);
                ui.horizontal(|ui| {
                    let total_w = 26.0 * 2.0 + 24.0 + 16.0;
                    let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
                    ui.add_space(pad);

                    if ui
                        .add(
                            egui::Button::image(
                                egui::Image::new(egui::include_image!(
                                    "../../assets/icons/github.svg"
                                ))
                                .fit_to_exact_size(icon_size)
                                .tint(tint),
                            )
                            .frame(false),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(GITHUB_URL)
                        .clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(GITHUB_URL));
                    }

                    ui.add_space(24.0);

                    if ui
                        .add(
                            egui::Button::image(
                                egui::Image::new(egui::include_image!(
                                    "../../assets/icons/discord.svg"
                                ))
                                .fit_to_exact_size(icon_size)
                                .tint(tint),
                            )
                            .frame(false),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(DISCORD_URL)
                        .clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(DISCORD_URL));
                    }
                });

                ui.add_space(10.0);
                let changelog_lbl = lang.pick([
                    "Changelog",
                    "Değişiklik Geçmişi",
                    "Änderungsprotokoll",
                    "Journal des modifications",
                    "Registro de cambios",
                    "Registro modifiche",
                    "Registro de alterações",
                    "बदलाव सूची",
                    "История изменений",
                    "تبدیلیوں کی فہرست",
                ]);
                if ui.button(changelog_lbl).clicked() {
                    self.welcome_step = super::WelcomeStep::Changelog;
                    self.show_welcome_changelog = true;
                }

                ui.add_space(6.0);
                let check_lbl = if self.update_check_rx.is_some() && self.manual_update_check {
                    lang.pick([
                        "Checking for Updates...",
                        "Güncellemeler Kontrol Ediliyor...",
                        "Suche nach Updates...",
                        "Recherche de mises à jour...",
                        "Buscando actualizaciones...",
                        "Verifica aggiornamenti...",
                        "Verificando atualizações...",
                        "अपडेट की जाँच हो रही है...",
                        "Проверка обновлений...",
                        "اپ ڈیٹس چیک ہو رہی ہیں...",
                    ])
                } else {
                    lang.pick([
                        "Check for Updates",
                        "Güncellemeleri Kontrol Et",
                        "Nach Updates suchen",
                        "Vérifier les mises à jour",
                        "Buscar actualizaciones",
                        "Controlla aggiornamenti",
                        "Verificar atualizações",
                        "अपडेट जांचें",
                        "Проверить обновления",
                        "اپ ڈیٹس چیک کریں",
                    ])
                };
                let checking = self.update_check_rx.is_some();
                if ui
                    .add_enabled(!checking, egui::Button::new(check_lbl))
                    .clicked()
                {
                    self.up_to_date_notice = false;
                    self.manual_update_check = true;
                    self.update_check_rx = Some(spawn_update_check(ui.ctx().clone()));
                }
                if self.up_to_date_notice && self.update_available.is_none() {
                    ui.add_space(4.0);
                    let up_lbl = lang.pick([
                        "You are up to date.",
                        "Sürümünüz güncel.",
                        "Sie sind auf dem neuesten Stand.",
                        "Vous êtes à jour.",
                        "Estás actualizado.",
                        "Sei aggiornato.",
                        "Você está atualizado.",
                        "आपका संस्करण अद्यतित है।",
                        "У вас последняя версия.",
                        "آپ کا ورژن اپ ٹو ڈیٹ ہے۔",
                    ]);
                    ui.small(egui::RichText::new(up_lbl).color(pal.ok_fg));
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);
                let donate_lbl = lang.pick([
                    "Crypto Donation Addresses",
                    "Kripto Bağış Adresleri",
                    "Krypto-Spendenadressen",
                    "Adresses de don en crypto",
                    "Direcciones para donaciones en cripto",
                    "Indirizzi per donazioni in cripto",
                    "Endereços para doações em cripto",
                    "क्रिप्टो दान पते",
                    "Криптоадреса для пожертвований",
                    "کرپٹو عطیات کے پتے",
                ]);
                ui.label(egui::RichText::new(donate_lbl).strong());
                ui.add_space(6.0);
            });
            self.render_donation_addresses(ui, true, 112.0);
        });
    }

}

const RELEASES_API_URL: &str = "https://api.github.com/repos/LynXRZ/Advanced-Meta-UI/releases?per_page=20";
const RELEASES_PAGE_URL: &str = "https://github.com/LynXRZ/Advanced-Meta-UI/releases";
const APP_BUILD_UNIX_TS: &str = env!("APP_BUILD_UNIX_TS");

pub(super) fn spawn_update_check(
    ctx: egui::Context,
) -> std::sync::mpsc::Receiver<Option<super::UpdateAvailable>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
        cmd.args([
            "-sSL",
            "--max-time",
            "8",
            "-A",
            "Advanced-Meta-UI",
            "-H",
            "Accept: application/vnd.github+json",
            RELEASES_API_URL,
        ]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let build_ts = APP_BUILD_UNIX_TS.parse::<i64>().unwrap_or(0);
        let result = cmd.output().ok().and_then(|out| {
            if !out.status.success() {
                return None;
            }
            let body = std::str::from_utf8(&out.stdout).ok()?;
            let (tag, url) = parse_latest_release_by_date(body, crate::config::APP_VERSION, build_ts)?;
            Some(super::UpdateAvailable {
                latest_tag: tag,
                release_url: url,
            })
        });
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}

fn parse_release_ts(item: &serde_json::Value) -> Option<i64> {
    let date_str = item
        .get("published_at")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            item.get("created_at")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
        })?;
    chrono::DateTime::parse_from_rfc3339(date_str.trim())
        .ok()
        .map(|dt| dt.timestamp())
}

fn parse_latest_release_by_date(
    json_str: &str,
    current_ver: &str,
    build_ts: i64,
) -> Option<(String, String)> {
    let val: serde_json::Value = serde_json::from_str(json_str).ok()?;
    let items = val.as_array()?;

    // Prefer the published_at date of the matching current tag if present in GitHub's list;
    // otherwise fall back to the compiled binary's build timestamp.
    let current_release_ts = items
        .iter()
        .filter(|item| !item.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .find_map(|item| {
            let tag = item.get("tag_name").and_then(|t| t.as_str())?.trim();
            if tag.eq_ignore_ascii_case(current_ver.trim()) {
                parse_release_ts(item)
            } else {
                None
            }
        });
    let baseline_ts = current_release_ts.unwrap_or(build_ts);

    let mut best: Option<(i64, String, String)> = None;
    for item in items {
        if item.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(tag) = item.get("tag_name").and_then(|t| t.as_str()).map(str::trim) else {
            continue;
        };
        if tag.is_empty() || tag.eq_ignore_ascii_case(current_ver.trim()) {
            continue;
        }
        let Some(ts) = parse_release_ts(item) else {
            continue;
        };
        if ts <= baseline_ts {
            continue;
        }
        let url = item
            .get("html_url")
            .and_then(|u| u.as_str())
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .unwrap_or(RELEASES_PAGE_URL)
            .to_string();
        if best.as_ref().is_none_or(|(b_ts, _, _)| ts > *b_ts) {
            best = Some((ts, tag.to_string(), url));
        }
    }
    best.map(|(_, tag, url)| (tag, url))
}

impl AdvancedMetaApp {
    pub(super) fn render_update_modal(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if let Some(rx) = &self.update_check_rx {
            match rx.try_recv() {
                Ok(Some(info)) => {
                    self.update_available = Some(info);
                    self.show_update_modal = true;
                    self.manual_update_check = false;
                    self.up_to_date_notice = false;
                    self.update_check_rx = None;
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if self.manual_update_check {
                        self.up_to_date_notice = true;
                        self.manual_update_check = false;
                    }
                    self.update_check_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if !self.show_update_modal || self.show_welcome_changelog {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        let lang = self.language;
        let title = lang.pick([
            "Update Available",
            "Güncelleme Mevcut",
            "Update verfügbar",
            "Mise à jour disponible",
            "Actualización disponible",
            "Aggiornamento disponibile",
            "Atualização disponível",
            "अपडेट उपलब्ध",
            "Доступно обновление",
            "اپ ڈیٹ دستیاب ہے",
        ]);
        let mut open = true;
        let mut close_now = false;
        let mut open_releases = false;

        egui::Window::new(title)
            .id(egui::Id::NULL.with("update_available_modal"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                super::modal_title_bar(ui, title, &mut open);
                ui.add_space(4.0);
                ui.label(format!(
                    "{}: {}",
                    lang.pick([
                        "A new version of Advanced Meta UI is available",
                        "Advanced Meta UI için yeni bir sürüm yayınlandı",
                        "Eine neue Version von Advanced Meta UI ist verfügbar",
                        "Une nouvelle version d'Advanced Meta UI est disponible",
                        "Hay una nueva versión de Advanced Meta UI disponible",
                        "È disponibile una nuova versione di Advanced Meta UI",
                        "Uma nova versão do Advanced Meta UI está disponível",
                        "Advanced Meta UI का नया संस्करण उपलब्ध है",
                        "Доступна новая версия Advanced Meta UI",
                        "Advanced Meta UI کا نیا ورژن دستیاب ہے",
                    ]),
                    info.latest_tag
                ));
                ui.small(
                    egui::RichText::new(format!(
                        "{}: {}  →  {}",
                        lang.pick([
                            "Current",
                            "Mevcut",
                            "Aktuell",
                            "Actuelle",
                            "Actual",
                            "Attuale",
                            "Atual",
                            "वर्तमान",
                            "Текущая",
                            "موجودہ",
                        ]),
                        crate::config::APP_VERSION,
                        info.latest_tag
                    ))
                    .color(pal.muted_fg),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let btn_lbl = lang.pick([
                        "Open Releases Page",
                        "Sürümler Sayfasını Aç",
                        "Release-Seite öffnen",
                        "Ouvrir la page des versions",
                        "Abrir página de versiones",
                        "Apri la pagina delle release",
                        "Abrir página de versões",
                        "रिलीज़ पेज खोलें",
                        "Открыть страницу релизов",
                        "ریلیز کا صفحہ کھولیں",
                    ]);
                    if ui.button(egui::RichText::new(btn_lbl).strong()).clicked() {
                        open_releases = true;
                        close_now = true;
                    }
                    ui.hyperlink_to(RELEASES_PAGE_URL, &info.release_url);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(lang.pick([
                            "Later",
                            "Daha Sonra",
                            "Später",
                            "Plus tard",
                            "Más tarde",
                            "Più tardi",
                            "Mais tarde",
                            "बाद में",
                            "Позже",
                            "بعد میں",
                        ])).clicked() {
                            close_now = true;
                        }
                    });
                });
            });

        if open_releases {
            ctx.open_url(egui::OpenUrl::new_tab(info.release_url));
        }
        if close_now || !open {
            self.show_update_modal = false;
        }
    }

    pub(super) fn render_right_settings(&mut self, ui: &mut egui::Ui) {
        let mut chosen_theme: Option<AppTheme> = None;
        let mut chosen_language: Option<Language> = None;
        let s = self.s();
        ui.horizontal_wrapped(|ui| {
            for tab in SettingsTab::ALL {
                let lbl = match tab {
                    SettingsTab::General => s.settings.tab_general,
                    SettingsTab::Theme => s.settings.tab_theme,
                    SettingsTab::Chart => s.settings.tab_chart,
                    SettingsTab::Workspace => s.settings.tab_workspace,
                    SettingsTab::Performance => self.language.pick([
                        "Performance",
                        "Performans",
                        "Leistung",
                        "Performances",
                        "Rendimiento",
                        "Prestazioni",
                        "Desempenho",
                        "प्रदर्शन",
                        "Производительность",
                        "کارکردگی",
                    ]),
                    SettingsTab::Connection => s.settings.tab_connection,
                };
                if ui.selectable_label(self.settings_tab == tab, lbl).clicked() {
                    self.settings_tab = tab;
                }
            }
        });
        ui.separator();
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .id_salt("right_settings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                match self.settings_tab {
                    SettingsTab::General => {
                        ui.horizontal(|ui| {
                            let name = |preset: FontPreset| match preset {
                                FontPreset::Tahoma => "Tahoma",
                                FontPreset::SegoeUi => "Segoe UI",
                                FontPreset::Arial => "Arial",
                                FontPreset::Consolas => "Consolas",
                                FontPreset::LucidaConsole => "Lucida Console",
                                FontPreset::Roboto => "Roboto",
                                FontPreset::NirmalaUi => "Nirmala UI",
                                FontPreset::EguiDefault => s.settings.font_default,
                            };
                            ui.label(s.settings.font_label);
                            let supported_fonts = FontPreset::supported_for_language(self.language);
                            egui::ComboBox::from_id_salt("font_preset")
                                .width(200.0)
                                .selected_text(name(self.font_preset))
                                .show_ui(ui, |ui| {
                                    for &preset in supported_fonts {
                                        ui.selectable_value(&mut self.font_preset, preset, name(preset));
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label(s.settings.font_size_label);
                            ui.add(
                                egui::Slider::new(&mut self.font_size, 10.0..=18.0)
                                    .step_by(0.5)
                                    // Else typing "12" applies the clamped "1" first.
                                    .update_while_editing(false)
                                    .suffix(" px"),
                            );
                        });

                        ui.add_space(8.0);
                        ui.separator();
                        ui.strong(s.settings.language_heading);
                        ui.add_space(4.0);
                        egui::ComboBox::from_id_salt("settings_language_combo")
                            .width(200.0)
                            .selected_text(self.language.display_name())
                            .show_ui(ui, |ui| {
                                for lang_opt in Language::ALL {
                                    if ui
                                        .selectable_label(
                                            self.language == lang_opt,
                                            lang_opt.display_name(),
                                        )
                                        .clicked()
                                        && self.language != lang_opt
                                    {
                                        chosen_language = Some(lang_opt);
                                    }
                                }
                            });

                        ui.add_space(8.0);
                        ui.separator();
                        ui.strong(s.settings.timezone_heading);
                        ui.add_space(4.0);
                        if ui.checkbox(&mut self.timezone_auto, s.settings.timezone_auto).changed() {
                            if !self.timezone_auto && self.timezone_offset_minutes == 0 {
                                self.timezone_offset_minutes = crate::config::pc_local_offset_minutes();
                            }
                            crate::config::set_app_timezone(self.timezone_auto, self.timezone_offset_minutes);
                        }
                        let shown_offset = if self.timezone_auto {
                            crate::config::pc_local_offset_minutes()
                        } else {
                            self.timezone_offset_minutes
                        };
                        let tz_label = crate::config::format_utc_offset_label(shown_offset);
                        ui.add_enabled_ui(!self.timezone_auto, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(s.settings.timezone_select_label);
                                egui::ComboBox::from_id_salt("settings_timezone_combo")
                                    .width(230.0)
                                    .selected_text(tz_label)
                                    .show_ui(ui, |ui| {
                                        for &(mins, label) in crate::config::TIMEZONE_OFFSETS {
                                            if ui
                                                .selectable_value(
                                                    &mut self.timezone_offset_minutes,
                                                    mins,
                                                    label,
                                                )
                                                .changed()
                                            {
                                                crate::config::set_app_timezone(
                                                    self.timezone_auto,
                                                    self.timezone_offset_minutes,
                                                );
                                            }
                                        }
                                    });
                            });
                        });

                        ui.add_space(8.0);
                        ui.separator();
                        ui.strong(self.language.pick([
                            "Notifications",
                            "Bildirimler",
                            "Benachrichtigungen",
                            "Notifications",
                            "Notificaciones",
                            "Notifiche",
                            "Notificações",
                            "सूचनाएँ",
                            "Уведомления",
                            "اطلاعات",
                        ]));
                        ui.add_space(4.0);
                        let notif_pal = ThemePalette::for_theme(self.theme);
                        super::notifications::render_notification_placement_picker(
                            ui,
                            "settings_notif_placement",
                            &mut self.notification_position,
                            &notif_pal,
                            self.language,
                        );

                        ui.add_space(8.0);
                        ui.separator();
                        ui.strong(s.settings.privacy_heading);
                        ui.add_space(4.0);
                        ui.checkbox(&mut self.hide_sensitive_info, s.settings.hide_sensitive_info)
                            .on_hover_text(s.settings.hide_sensitive_info_hover);
                        let mut restricted = self.restricted_mode;
                        if ui
                            .checkbox(&mut restricted, s.settings.restricted_mode)
                            .on_hover_text(s.settings.restricted_mode_hover)
                            .changed()
                        {
                            if !restricted && self.restricted_mode {
                                self.show_restricted_disclaimer = true;
                            } else {
                                self.restricted_mode = restricted;
                                if restricted {
                                    self.show_restricted_disclaimer = false;
                                }
                            }
                        }
                    }
                    SettingsTab::Theme => {
                        ui.strong(s.settings.theme_heading);
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let is_light = self.theme == AppTheme::Light;
                            let pal = self.palette();
                            let dark_col = if !is_light {
                                ui.visuals().strong_text_color()
                            } else {
                                pal.muted_fg
                            };
                            let light_col = if is_light {
                                ui.visuals().strong_text_color()
                            } else {
                                pal.muted_fg
                            };
                            if ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(s.settings.theme_dark_label).color(dark_col),
                                    )
                                    .sense(egui::Sense::click()),
                                )
                                .clicked()
                                && is_light
                            {
                                chosen_theme = Some(AppTheme::Dark);
                            }

                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(54.0, 26.0),
                                egui::Sense::click(),
                            );
                            let t = ui.ctx().animate_bool_with_time(resp.id, is_light, 0.16);
                            let track_dark = egui::Color32::from_rgb(28, 36, 54);
                            let track_light = egui::Color32::from_rgb(218, 232, 248);
                            let lerp_u8 = |a: u8, b: u8| -> u8 {
                                (a as f32 + (b as f32 - a as f32) * t).round() as u8
                            };
                            let track_fill = egui::Color32::from_rgb(
                                lerp_u8(track_dark.r(), track_light.r()),
                                lerp_u8(track_dark.g(), track_light.g()),
                                lerp_u8(track_dark.b(), track_light.b()),
                            );
                            let border_col = if resp.hovered() {
                                pal.accent
                            } else {
                                pal.chart_border
                            };
                            let r_round = rect.height() * 0.5;
                            ui.painter().rect_filled(rect, r_round, track_fill);
                            ui.painter().rect_stroke(
                                rect,
                                r_round,
                                egui::Stroke::new(1.0, border_col),
                                egui::StrokeKind::Inside,
                            );

                            if t < 0.85 {
                                let star_c = egui::Color32::from_rgba_unmultiplied(
                                    210,
                                    224,
                                    255,
                                    ((1.0 - t) * 160.0) as u8,
                                );
                                ui.painter().circle_filled(
                                    egui::pos2(rect.right() - 12.0, rect.top() + 8.0),
                                    1.2,
                                    star_c,
                                );
                                ui.painter().circle_filled(
                                    egui::pos2(rect.right() - 17.0, rect.bottom() - 8.5),
                                    0.9,
                                    star_c,
                                );
                            }

                            let pad = 3.0;
                            let knob_r = (rect.height() - pad * 2.0) * 0.5;
                            let x_min = rect.left() + pad + knob_r;
                            let x_max = rect.right() - pad - knob_r;
                            let knob_c = egui::pos2(x_min + (x_max - x_min) * t, rect.center().y);
                            ui.painter().circle_filled(
                                knob_c + egui::vec2(0.0, 1.0),
                                knob_r,
                                egui::Color32::from_black_alpha(50),
                            );
                            let knob_fill = egui::Color32::from_rgb(
                                lerp_u8(52, 255),
                                lerp_u8(66, 206),
                                lerp_u8(96, 84),
                            );
                            ui.painter().circle_filled(knob_c, knob_r, knob_fill);
                            if t < 0.5 {
                                let moon_c = egui::Color32::from_rgb(235, 242, 255);
                                ui.painter().circle_filled(knob_c, knob_r * 0.52, moon_c);
                                ui.painter().circle_filled(
                                    knob_c + egui::vec2(knob_r * 0.28, -knob_r * 0.2),
                                    knob_r * 0.44,
                                    knob_fill,
                                );
                            } else {
                                let sun_c = egui::Color32::from_rgb(255, 248, 220);
                                ui.painter().circle_filled(knob_c, knob_r * 0.42, sun_c);
                                for k in 0..8 {
                                    let ang = k as f32 * std::f32::consts::FRAC_PI_4;
                                    let dir = egui::vec2(ang.cos(), ang.sin());
                                    ui.painter().line_segment(
                                        [
                                            knob_c + dir * (knob_r * 0.56),
                                            knob_c + dir * (knob_r * 0.78),
                                        ],
                                        egui::Stroke::new(1.2, sun_c),
                                    );
                                }
                            }

                            if resp.clicked() {
                                chosen_theme = Some(if is_light {
                                    AppTheme::Dark
                                } else {
                                    AppTheme::Light
                                });
                            }

                            if ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(s.settings.theme_light_label)
                                            .color(light_col),
                                    )
                                    .sense(egui::Sense::click()),
                                )
                                .clicked()
                                && !is_light
                            {
                                chosen_theme = Some(AppTheme::Light);
                            }
                        });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        let lang = self.language;
                        let t = |all: [&'static str; 10]| lang.pick(all);
                        ui.horizontal(|ui| {
                            ui.checkbox(
                                &mut self.custom_theme.enabled,
                                t([
                                    "Enable Custom Theme",
                                    "Özel Temayı Etkinleştir",
                                    "Eigenes Design aktivieren",
                                    "Activer le thème personnalisé",
                                    "Activar tema personalizado",
                                    "Attiva tema personalizzato",
                                    "Ativar tema personalizado",
                                    "कस्टम थीम सक्षम करें",
                                    "Включить свою тему",
                                    "کسٹم تھیم فعال کریں",
                                ]),
                            );
                            if ui
                                .small_button(t([
                                    "Dark Preset",
                                    "Koyu Varsayılan",
                                    "Dunkle Vorlage",
                                    "Préréglage sombre",
                                    "Ajuste oscuro",
                                    "Predefinito scuro",
                                    "Predefinição escura",
                                    "गहरा प्रीसेट",
                                    "Тёмный пресет",
                                    "گہرا پری سیٹ",
                                ]))
                                .clicked()
                            {
                                let was_enabled = self.custom_theme.enabled;
                                self.custom_theme = CustomThemeConfig::from_theme(AppTheme::Dark);
                                self.custom_theme.enabled = was_enabled;
                            }
                            if ui
                                .small_button(t([
                                    "Light Preset",
                                    "Açık Varsayılan",
                                    "Helle Vorlage",
                                    "Préréglage clair",
                                    "Ajuste claro",
                                    "Predefinito chiaro",
                                    "Predefinição clara",
                                    "हल्का प्रीसेट",
                                    "Светлый пресет",
                                    "ہلکا پری سیٹ",
                                ]))
                                .clicked()
                            {
                                let was_enabled = self.custom_theme.enabled;
                                self.custom_theme = CustomThemeConfig::from_theme(AppTheme::Light);
                                self.custom_theme.enabled = was_enabled;
                            }
                        });
                        ui.separator();

                        egui::ScrollArea::vertical()
                            .id_salt("custom_theme_scroll")
                            .max_height(360.0)
                            .show(ui, |ui| {
                                ui.add_enabled_ui(self.custom_theme.enabled, |ui| {
                                    ui.strong(t([
                                        "Candles",
                                        "Mumlar",
                                        "Kerzen",
                                        "Bougies",
                                        "Velas",
                                        "Candele",
                                        "Velas",
                                        "कैंडल",
                                        "Свечи",
                                        "کینڈلز",
                                    ]));
                                    edit_rgba_pair(
                                        ui,
                                        t([
                                            "Bullish / Bearish Body",
                                            "Yükseliş / Düşüş Gövde",
                                            "Körper steigend / fallend",
                                            "Corps haussier / baissier",
                                            "Cuerpo alcista / bajista",
                                            "Corpo rialzista / ribassista",
                                            "Corpo de alta / baixa",
                                            "तेज़ी / मंदी बॉडी",
                                            "Тело: рост / падение",
                                            "تیزی / مندی باڈی",
                                        ]),
                                        &mut self.custom_theme.up_body,
                                        &mut self.custom_theme.down_body,
                                    );
                                    edit_rgba_pair(
                                        ui,
                                        t([
                                            "Bullish / Bearish Wick",
                                            "Yükseliş / Düşüş Fitil",
                                            "Docht steigend / fallend",
                                            "Mèche haussière / baissière",
                                            "Mecha alcista / bajista",
                                            "Ombra rialzista / ribassista",
                                            "Pavio de alta / baixa",
                                            "तेज़ी / मंदी विक",
                                            "Тень: рост / падение",
                                            "تیزی / مندی وِک",
                                        ]),
                                        &mut self.custom_theme.up_wick,
                                        &mut self.custom_theme.down_wick,
                                    );
                                    edit_rgba_pair(
                                        ui,
                                        t([
                                            "Bullish / Bearish Border",
                                            "Yükseliş / Düşüş Kenarlık",
                                            "Rand steigend / fallend",
                                            "Bordure haussière / baissière",
                                            "Borde alcista / bajista",
                                            "Bordo rialzista / ribassista",
                                            "Borda de alta / baixa",
                                            "तेज़ी / मंदी बॉर्डर",
                                            "Контур: рост / падение",
                                            "تیزی / مندی بارڈر",
                                        ]),
                                        &mut self.custom_theme.up_border,
                                        &mut self.custom_theme.down_border,
                                    );

                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.strong(t([
                                        "Chart & Indicators",
                                        "Grafik & Göstergeler",
                                        "Chart & Indikatoren",
                                        "Graphique et indicateurs",
                                        "Gráfico e indicadores",
                                        "Grafico e indicatori",
                                        "Gráfico e indicadores",
                                        "चार्ट और इंडिकेटर",
                                        "График и индикаторы",
                                        "چارٹ اور انڈیکیٹرز",
                                    ]));
                                    edit_rgba_single(ui, t([
                                        "Chart Background",
                                        "Grafik Arka Planı",
                                        "Chart-Hintergrund",
                                        "Fond du graphique",
                                        "Fondo del gráfico",
                                        "Sfondo del grafico",
                                        "Fundo do gráfico",
                                        "चार्ट पृष्ठभूमि",
                                        "Фон графика",
                                        "چارٹ کا پس منظر",
                                    ]), &mut self.custom_theme.chart_bg);
                                    edit_rgba_single(ui, t([
                                        "Grid Lines",
                                        "Izgara",
                                        "Gitterlinien",
                                        "Lignes de grille",
                                        "Líneas de cuadrícula",
                                        "Linee della griglia",
                                        "Linhas de grade",
                                        "ग्रिड लाइनें",
                                        "Линии сетки",
                                        "گرڈ لائنیں",
                                    ]), &mut self.custom_theme.chart_grid);
                                    edit_rgba_single(ui, t([
                                        "Axis Text",
                                        "Eksen Yazısı",
                                        "Achsenbeschriftung",
                                        "Texte des axes",
                                        "Texto de los ejes",
                                        "Testo degli assi",
                                        "Texto dos eixos",
                                        "अक्ष टेक्स्ट",
                                        "Текст осей",
                                        "محور کا متن",
                                    ]), &mut self.custom_theme.axis_text);
                                    edit_rgba_single(ui, t([
                                        "Crosshair",
                                        "Artı İmleç",
                                        "Fadenkreuz",
                                        "Réticule",
                                        "Cruz del cursor",
                                        "Mirino",
                                        "Cruz do cursor",
                                        "क्रॉसहेयर",
                                        "Перекрестие",
                                        "کراس ہیئر",
                                    ]), &mut self.custom_theme.crosshair_stroke);
                                    edit_rgba_single(ui, t([
                                        "Bid Line",
                                        "Alış (Bid) Çizgisi",
                                        "Bid-Linie",
                                        "Ligne Bid",
                                        "Línea Bid",
                                        "Linea Bid",
                                        "Linha Bid",
                                        "Bid लाइन",
                                        "Линия Bid",
                                        "Bid لائن",
                                    ]), &mut self.custom_theme.bid_line);
                                    edit_rgba_single(ui, t([
                                        "Line Series",
                                        "Çizgi Grafik",
                                        "Liniendiagramm",
                                        "Courbe",
                                        "Gráfico de líneas",
                                        "Grafico a linee",
                                        "Gráfico de linha",
                                        "लाइन सीरीज़",
                                        "Линейный график",
                                        "لائن سیریز",
                                    ]), &mut self.custom_theme.line_series);

                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.strong(t([
                                        "Chart Tabs",
                                        "Grafik Sekmeleri",
                                        "Chart-Tabs",
                                        "Onglets de graphique",
                                        "Pestañas de gráficos",
                                        "Schede dei grafici",
                                        "Abas de gráficos",
                                        "चार्ट टैब",
                                        "Вкладки графиков",
                                        "چارٹ ٹیبز",
                                    ]));
                                    edit_rgba_pair(
                                        ui,
                                        t([
                                            "Active / Inactive BG",
                                            "Etkin / Pasif Arka Plan",
                                            "Hintergrund aktiv / inaktiv",
                                            "Fond actif / inactif",
                                            "Fondo activo / inactivo",
                                            "Sfondo attivo / inattivo",
                                            "Fundo ativo / inativo",
                                            "सक्रिय / निष्क्रिय पृष्ठभूमि",
                                            "Фон: активная / неактивная",
                                            "فعال / غیر فعال پس منظر",
                                        ]),
                                        &mut self.custom_theme.tab_active_bg,
                                        &mut self.custom_theme.tab_inactive_bg,
                                    );
                                    edit_rgba_pair(
                                        ui,
                                        t([
                                            "Active Text / Accent",
                                            "Etkin Yazı / Vurgu",
                                            "Aktiver Text / Akzent",
                                            "Texte actif / accent",
                                            "Texto activo / acento",
                                            "Testo attivo / accento",
                                            "Texto ativo / destaque",
                                            "सक्रिय टेक्स्ट / एक्सेंट",
                                            "Активный текст / акцент",
                                            "فعال متن / ایکسنٹ",
                                        ]),
                                        &mut self.custom_theme.tab_active_fg,
                                        &mut self.custom_theme.tab_accent,
                                    );

                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.strong(t([
                                        "Alarms & Trade Lines",
                                        "Alarmlar & İşlem Çizgileri",
                                        "Alarme & Handelslinien",
                                        "Alarmes et lignes de trading",
                                        "Alarmas y líneas de trading",
                                        "Allarmi e linee di trading",
                                        "Alarmes e linhas de negociação",
                                        "अलार्म और ट्रेड लाइनें",
                                        "Алармы и торговые линии",
                                        "الارمز اور ٹریڈ لائنیں",
                                    ]));
                                    edit_color_and_style(
                                        ui,
                                        "alarm_style",
                                        t([
                                            "Alarm",
                                            "Alarm",
                                            "Alarm",
                                            "Alarme",
                                            "Alarma",
                                            "Allarme",
                                            "Alarme",
                                            "अलार्म",
                                            "Аларм",
                                            "الارم",
                                        ]),
                                        &mut self.custom_theme.alarm_color,
                                        &mut self.custom_theme.alarm_line_style,
                                        lang,
                                    );
                                    edit_rgba_pair(
                                        ui,
                                        t([
                                            "Entry Buy / Sell",
                                            "Giriş Alış / Satış",
                                            "Einstieg Buy / Sell",
                                            "Entrée Buy / Sell",
                                            "Entrada Buy / Sell",
                                            "Ingresso Buy / Sell",
                                            "Entrada Buy / Sell",
                                            "एंट्री खरीद / बिक्री",
                                            "Вход: покупка / продажа",
                                            "انٹری خرید / فروخت",
                                        ]),
                                        &mut self.custom_theme.entry_buy_color,
                                        &mut self.custom_theme.entry_sell_color,
                                    );
                                    edit_line_style_only(
                                        ui,
                                        "entry_style",
                                        t([
                                            "Entry Line Type",
                                            "Giriş Çizgi Tipi",
                                            "Linientyp Einstieg",
                                            "Type de ligne d'entrée",
                                            "Tipo de línea de entrada",
                                            "Tipo di linea di ingresso",
                                            "Tipo de linha de entrada",
                                            "एंट्री लाइन प्रकार",
                                            "Тип линии входа",
                                            "انٹری لائن کی قسم",
                                        ]),
                                        &mut self.custom_theme.entry_line_style,
                                        lang,
                                    );
                                    edit_color_and_style(
                                        ui,
                                        "sl_style",
                                        "SL",
                                        &mut self.custom_theme.sl_color,
                                        &mut self.custom_theme.sl_line_style,
                                        lang,
                                    );
                                    edit_color_and_style(
                                        ui,
                                        "tp_style",
                                        "TP",
                                        &mut self.custom_theme.tp_color,
                                        &mut self.custom_theme.tp_line_style,
                                        lang,
                                    );
                                    edit_color_and_style(
                                        ui,
                                        "pending_style",
                                        t([
                                            "Pending Order",
                                            "Bekleyen Emir",
                                            "Pending Order",
                                            "Ordre en attente",
                                            "Orden pendiente",
                                            "Ordine pendente",
                                            "Ordem pendente",
                                            "पेंडिंग ऑर्डर",
                                            "Отложенный ордер",
                                            "زیر التوا آرڈر",
                                        ]),
                                        &mut self.custom_theme.pending_order_color,
                                        &mut self.custom_theme.pending_line_style,
                                        lang,
                                    );
                                });
                            });
                    }
                    SettingsTab::Chart => {
                        ui.strong(s.settings.chart_indicators_heading);
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(s.settings.style_label);
                            for (style, lbl) in [
                                (ChartStyle::Bars, s.settings.style_bars),
                                (ChartStyle::Candlesticks, s.settings.style_candles),
                                (ChartStyle::Line, s.settings.style_line),
                                (ChartStyle::Renko, s.settings.style_renko),
                            ] {
                                if ui.selectable_label(self.chart_style == style, lbl).clicked() {
                                    self.chart_style = style;
                                }
                            }
                        });
                        if self.chart_style == ChartStyle::Renko {
                            ui.indent("renko_brick_indent", |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(s.settings.renko_brick_size_label);
                                    let s_pal = self.palette();
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "renko_brick",
                                        &s_pal,
                                        &mut self.renko_brick_size,
                                        |v| {
                                            egui::DragValue::new(v)
                                                .range(0.0..=100_000.0)
                                                .speed(0.0005)
                                                .max_decimals(5)
                                        },
                                        0.001,
                                        0.0,
                                        100_000.0,
                                    );
                                    ui.small(s.settings.renko_auto_hint);
                                })
                                .response
                                .on_hover_text(s.settings.renko_brick_size_hover);
                            });
                        }
                        ui.checkbox(&mut self.show_grid, s.settings.show_grid);
                        ui.checkbox(&mut self.show_volume, s.settings.show_volume);
                        ui.checkbox(&mut self.show_trade_lines, s.settings.show_trade_lines);
                        ui.checkbox(&mut self.show_bid_ask_lines, s.settings.show_bid_ask_lines);
                        ui.checkbox(&mut self.show_chart_ohlc, s.settings.show_chart_ohlc);
                        ui.checkbox(&mut self.show_chart_bid_ask, s.settings.show_chart_bid_ask);
                        ui.checkbox(&mut self.chart_hover_mode, s.settings.chart_hover_mode)
                            .on_hover_text(s.settings.chart_hover_mode_hover);
                        ui.indent("chart_hover_style_indent", |ui| {
                            ui.add_enabled_ui(self.chart_hover_mode, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(s.settings.style_label);
                                    for style in ChartHoverStyle::ALL {
                                        let style_lbl = match style {
                                            ChartHoverStyle::Classic => s.settings.hover_style_classic,
                                            ChartHoverStyle::Popup => s.settings.hover_style_popup,
                                        };
                                        if ui
                                            .radio(self.chart_hover_style == style, style_lbl)
                                            .clicked()
                                        {
                                            self.chart_hover_style = style;
                                        }
                                    }
                                })
                                .response
                                .on_hover_text(s.settings.chart_hover_style_hover);
                                ui.horizontal(|ui| {
                                    ui.label(s.settings.chart_hover_deadzone_label);
                                    let s_pal = self.palette();
                                    crate::ui_icons::drag_with_thumbwheel(
                                        ui,
                                        "hover_deadzone",
                                        &s_pal,
                                        &mut self.chart_hover_deadzone_px,
                                        |v| {
                                            egui::DragValue::new(v)
                                                .range(0.0..=50.0)
                                                .speed(0.5)
                                                .fixed_decimals(0)
                                                .suffix(" px")
                                        },
                                        1.0,
                                        0.0,
                                        50.0,
                                    );
                                })
                                .response
                                .on_hover_text(s.settings.chart_hover_deadzone_hover);
                            });
                        });
                        let mut auto_scroll = self.active_pane().chart_state.auto_scroll;
                        let mut chart_shift = self.active_pane().chart_state.chart_shift;
                        if ui.checkbox(&mut auto_scroll, s.settings.auto_scroll).changed() {
                            self.active_pane_mut().chart_state.auto_scroll = auto_scroll;
                        }
                        if ui.checkbox(&mut chart_shift, s.settings.chart_shift).changed() {
                            let pane = self.active_pane_mut();
                            pane.chart_state.chart_shift = chart_shift;
                            pane.chart_state.right_offset_bars = if chart_shift { -10.0 } else { 0.0 };
                        }
                    }
                    SettingsTab::Workspace => {
                        if ui.checkbox(&mut self.hide_mt5_windows, s.settings.hide_mt5_windows).changed() {
                            self.last_mt5_hide_sweep = None;
                            self.sync_mt5_window_visibility();
                        }
                        ui.add_space(4.0);
                        ui.strong(s.settings.chart_tabs_heading);
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(s.settings.tab_size_label);
                            ui.add(
                                egui::Slider::new(&mut self.tab_size, 60.0..=240.0)
                                    .step_by(5.0)
                                    .suffix(" px"),
                            );
                        });
                        ui.add_space(8.0);
                        ui.strong(s.settings.workspace_panels_heading);
                        ui.add_space(4.0);
                        ui.checkbox(&mut self.show_toolbar, s.settings.top_toolbar);
                        ui.checkbox(&mut self.show_drawing_toolbar, s.settings.left_drawing_toolbar);
                        ui.checkbox(&mut self.show_status_bar, s.settings.bottom_status_bar);
                        ui.checkbox(&mut self.show_toolbox, s.settings.bottom_toolbox);
                        ui.checkbox(&mut self.wide_mode, s.settings.wide_mode)
                            .on_hover_text(s.settings.wide_mode_hover);
                        ui.indent("wide_mode_sides_indent", |ui| {
                            ui.add_enabled_ui(self.wide_mode, |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut self.wide_mode_hide_top, s.settings.wide_mode_hide_top);
                                    ui.checkbox(&mut self.wide_mode_hide_left, s.settings.wide_mode_hide_left);
                                    ui.checkbox(&mut self.wide_mode_hide_right, s.settings.wide_mode_hide_right);
                                });
                            });
                        });
                    }
                    SettingsTab::Performance => {
                        let lang = self.language;
                        let t = |all: [&'static str; 10]| lang.pick(all);
                        ui.strong(t([
                            "Indicator Calculation",
                            "Gösterge Hesaplama",
                            "Indikatorberechnung",
                            "Calcul des indicateurs",
                            "Cálculo de indicadores",
                            "Calcolo degli indicatori",
                            "Cálculo de indicadores",
                            "इंडिकेटर गणना",
                            "Расчёт индикаторов",
                            "انڈیکیٹر کا حساب",
                        ]));
                        ui.add_space(4.0);
                        ui.checkbox(
                            &mut self.dynamic_indicator_calculation,
                            t([
                                "Dynamic Indicator Calculation",
                                "Dinamik Gösterge Hesaplama",
                                "Dynamische Indikatorberechnung",
                                "Calcul dynamique des indicateurs",
                                "Cálculo dinámico de indicadores",
                                "Calcolo dinamico degli indicatori",
                                "Cálculo dinâmico de indicadores",
                                "डायनामिक इंडिकेटर गणना",
                                "Динамический расчёт индикаторов",
                                "متحرک انڈیکیٹر حساب",
                            ]),
                        );

                        ui.add_space(10.0);
                        ui.separator();
                        ui.strong(t([
                            "Graphics Renderer",
                            "Grafik Motoru (Renderer)",
                            "Grafik-Renderer",
                            "Moteur de rendu graphique",
                            "Motor de renderizado",
                            "Motore di rendering",
                            "Renderizador gráfico",
                            "ग्राफ़िक्स रेंडरर",
                            "Графический рендерер",
                            "گرافکس رینڈرر",
                        ]));
                        ui.add_space(4.0);
                        let pref_label = |p: crate::config::RendererPreference| -> &'static str {
                            match p {
                                crate::config::RendererPreference::Auto => {
                                    t([
                                        "Auto (Benchmark)",
                                        "Otomatik (Benchmark)",
                                        "Auto (Benchmark)",
                                        "Auto (benchmark)",
                                        "Auto (benchmark)",
                                        "Auto (benchmark)",
                                        "Auto (benchmark)",
                                        "स्वचालित (बेंचमार्क)",
                                        "Авто (бенчмарк)",
                                        "خودکار (بینچ مارک)",
                                    ])
                                }
                                crate::config::RendererPreference::Glow => "OpenGL (Glow)",
                                crate::config::RendererPreference::Wgpu => "DirectX 12 / Vulkan (WGPU)",
                            }
                        };
                        ui.horizontal(|ui| {
                            ui.label(t([
                                "Backend",
                                "Mod",
                                "Backend",
                                "Moteur",
                                "Motor",
                                "Motore",
                                "Motor",
                                "बैकएंड",
                                "Бэкенд",
                                "بیک اینڈ",
                            ]));
                            egui::ComboBox::from_id_salt("settings_renderer_combo")
                                .width(220.0)
                                .selected_text(pref_label(self.renderer_preference))
                                .show_ui(ui, |ui| {
                                    for opt in [
                                        crate::config::RendererPreference::Auto,
                                        crate::config::RendererPreference::Glow,
                                        crate::config::RendererPreference::Wgpu,
                                    ] {
                                        ui.selectable_value(
                                            &mut self.renderer_preference,
                                            opt,
                                            pref_label(opt),
                                        );
                                    }
                                });
                        });
                        if self.renderer_preference == crate::config::RendererPreference::Auto {
                            ui.horizontal(|ui| {
                                let cached_txt = match self.cached_best_renderer {
                                    Some(p) => pref_label(p),
                                    None => t([
                                        "Not benchmarked yet",
                                        "Henüz test edilmedi",
                                        "Noch nicht getestet",
                                        "Pas encore testé",
                                        "Aún sin probar",
                                        "Non ancora testato",
                                        "Ainda não testado",
                                        "अभी बेंचमार्क नहीं किया गया",
                                        "Бенчмарк ещё не выполнялся",
                                        "ابھی بینچ مارک نہیں کیا گیا",
                                    ]),
                                };
                                ui.small(format!(
                                    "{}: {cached_txt}",
                                    t([
                                        "Saved best",
                                        "Kayıtlı en iyi",
                                        "Gespeicherter Bestwert",
                                        "Meilleur enregistré",
                                        "Mejor guardado",
                                        "Migliore salvato",
                                        "Melhor salvo",
                                        "सहेजा गया सर्वश्रेष्ठ",
                                        "Сохранённый лучший",
                                        "محفوظ شدہ بہترین",
                                    ])
                                ));
                                if ui
                                    .small_button(t([
                                        "Re-run Benchmark",
                                        "Yeniden Test Et",
                                        "Benchmark wiederholen",
                                        "Relancer le benchmark",
                                        "Repetir benchmark",
                                        "Ripeti benchmark",
                                        "Repetir benchmark",
                                        "बेंचमार्क फिर चलाएँ",
                                        "Повторить бенчмарк",
                                        "بینچ مارک دوبارہ چلائیں",
                                    ]))
                                    .clicked()
                                {
                                    let best = crate::renderer_bench::select_best_renderer();
                                    self.cached_best_renderer =
                                        Some(crate::renderer_bench::to_pref(best));
                                }
                            });
                        }
                        let target_effective = match self.renderer_preference {
                            crate::config::RendererPreference::Auto => {
                                self.cached_best_renderer.unwrap_or(self.active_renderer)
                            }
                            other => other,
                        };
                        ui.small(if target_effective != self.active_renderer {
                            format!(
                                "{}: {} — {}",
                                t([
                                    "Active",
                                    "Aktif",
                                    "Aktiv",
                                    "Actif",
                                    "Activo",
                                    "Attivo",
                                    "Ativo",
                                    "सक्रिय",
                                    "Активен",
                                    "فعال",
                                ]),
                                pref_label(self.active_renderer),
                                t([
                                    "applies on restart",
                                    "değişiklik yeniden başlatmada uygulanır",
                                    "Änderung gilt nach Neustart",
                                    "appliqué au redémarrage",
                                    "se aplica al reiniciar",
                                    "si applica al riavvio",
                                    "aplicado ao reiniciar",
                                    "पुनः आरंभ पर लागू होगा",
                                    "применится после перезапуска",
                                    "دوبارہ شروع کرنے پر لاگو ہوگا",
                                ])
                            )
                        } else {
                            format!(
                                "{}: {}",
                                t([
                                    "Active",
                                    "Aktif",
                                    "Aktiv",
                                    "Actif",
                                    "Activo",
                                    "Attivo",
                                    "Ativo",
                                    "सक्रिय",
                                    "Активен",
                                    "فعال",
                                ]),
                                pref_label(self.active_renderer)
                            )
                        });
                    }
                    SettingsTab::Connection => {
                        let lang = self.language;
                        let pal = self.palette();
                        ui.horizontal(|ui| {
                            ui.strong(self.s().accounts.bridge_label);
                            let (col, txt) = if self.mt5_connected {
                                (pal.ok_fg, lang.pick([
                                    "Online",
                                    "Çevrimiçi",
                                    "Online",
                                    "En ligne",
                                    "En línea",
                                    "Online",
                                    "Online",
                                    "ऑनलाइन",
                                    "В сети",
                                    "آن لائن",
                                ]))
                            } else {
                                (pal.err_fg, lang.pick([
                                    "Offline",
                                    "Çevrimdışı",
                                    "Offline",
                                    "Hors ligne",
                                    "Sin conexión",
                                    "Offline",
                                    "Offline",
                                    "ऑफ़लाइन",
                                    "Не в сети",
                                    "آف لائن",
                                ]))
                            };
                            ui.colored_label(col, egui::RichText::new(txt).strong());
                        });
                        if let Some(h) = &self.hello {
                            if !self.hide_sensitive_info && !h.broker.is_empty() {
                                ui.small(format!("{} | {}", h.broker, h.server));
                            }
                        }
                    }
                }
            });

        if let Some(theme) = chosen_theme {
            self.set_theme(theme, ui.ctx());
        }
        if let Some(lang) = chosen_language {
            self.language = lang;
            if !self.font_preset.supports_language(lang) {
                self.font_preset = FontPreset::preferred_for_language(lang);
            }
            self.refresh_tray_language();
        }
    }
}

fn draw_right_rail_button(
    ui: &mut egui::Ui,
    active: bool,
    pal: &ThemePalette,
    icon: egui::ImageSource<'_>,
    tint_override: Option<Color32>,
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
    let fg = tint_override.unwrap_or(if active {
        pal.rail_btn_active_fg
    } else if hovered {
        pal.rail_btn_hover_fg
    } else {
        pal.rail_btn_idle_fg
    });
    ui.painter().rect_filled(rect, egui::CornerRadius::same(5), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(5),
            Stroke::new(1.0, pal.rail_btn_active_border),
            egui::StrokeKind::Inside,
        );
    }
    egui::Image::new(icon).tint(fg).paint_at(ui, rect.shrink(3.5));
    resp
}

pub(super) fn line_style_label(style: LineStyle, lang: Language) -> &'static str {
    lang.pick(match style {
        LineStyle::Solid => [
            "Solid",
            "Düz",
            "Durchgezogen",
            "Continue",
            "Continua",
            "Continua",
            "Contínua",
            "ठोस",
            "Сплошная",
            "ٹھوس",
        ],
        LineStyle::Dashed => [
            "Dashed",
            "Kesikli",
            "Gestrichelt",
            "Tirets",
            "Discontinua",
            "Tratteggiata",
            "Tracejada",
            "डैश",
            "Штриховая",
            "ڈیش دار",
        ],
        LineStyle::Dotted => [
            "Dotted",
            "Noktalı",
            "Gepunktet",
            "Pointillés",
            "Punteada",
            "Punteggiata",
            "Pontilhada",
            "बिंदीदार",
            "Пунктирная",
            "نقطے دار",
        ],
    })
}

fn edit_rgba_btn(ui: &mut egui::Ui, rgba: &mut [u8; 4]) {
    let mut c = Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
    if ui.color_edit_button_srgba(&mut c).changed() {
        *rgba = c.to_srgba_unmultiplied();
    }
}

fn edit_rgba_single(ui: &mut egui::Ui, label: &str, rgba: &mut [u8; 4]) {
    ui.horizontal(|ui| {
        edit_rgba_btn(ui, rgba);
        ui.label(label);
    });
}

fn edit_rgba_pair(ui: &mut egui::Ui, label: &str, a: &mut [u8; 4], b: &mut [u8; 4]) {
    ui.horizontal(|ui| {
        edit_rgba_btn(ui, a);
        edit_rgba_btn(ui, b);
        ui.label(label);
    });
}

fn edit_line_style_only(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    style: &mut LineStyle,
    lang: Language,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id_salt)
            .width(86.0)
            .selected_text(line_style_label(*style, lang))
            .show_ui(ui, |ui| {
                for opt in LineStyle::ALL {
                    ui.selectable_value(style, opt, line_style_label(opt, lang));
                }
            });
    });
}

fn edit_color_and_style(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    rgba: &mut [u8; 4],
    style: &mut LineStyle,
    lang: Language,
) {
    ui.horizontal(|ui| {
        edit_rgba_btn(ui, rgba);
        ui.label(label);
        egui::ComboBox::from_id_salt(id_salt)
            .width(86.0)
            .selected_text(line_style_label(*style, lang))
            .show_ui(ui, |ui| {
                for opt in LineStyle::ALL {
                    ui.selectable_value(style, opt, line_style_label(opt, lang));
                }
            });
    });
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn picks_newer_release_by_published_date_ignoring_tag_format() {
        let json = r#"[
            {"tag_name":"draft-future","draft":true,"published_at":"2027-01-05T00:00:00Z","html_url":"https://example.com/draft"},
            {"tag_name":"hotfix-dec31","draft":false,"published_at":"2026-12-31T10:00:00Z","html_url":"https://github.com/LynXRZ/Advanced-Meta-UI/releases/tag/hotfix-dec31"},
            {"tag_name":"v0.2.0-Beta","draft":false,"published_at":"2026-12-29T18:00:00Z","html_url":"https://github.com/LynXRZ/Advanced-Meta-UI/releases/tag/v0.2.0-Beta"},
            {"tag_name":"v0.1.9","draft":false,"published_at":"2026-12-20T12:00:00Z","html_url":"https://github.com/LynXRZ/Advanced-Meta-UI/releases/tag/v0.1.9"}
        ]"#;
        let (tag, url) = parse_latest_release_by_date(json, "v0.2.0-Beta", 0).unwrap();
        assert_eq!(tag, "hotfix-dec31");
        assert!(url.contains("/releases/tag/hotfix-dec31"));

        // Already on the newest release -> None.
        assert!(parse_latest_release_by_date(json, "hotfix-dec31", 0).is_none());

        // Fallback to build_ts when current_ver isn't in the list.
        let future_build_ts = chrono::DateTime::parse_from_rfc3339("2027-01-01T00:00:00Z")
            .unwrap()
            .timestamp();
        assert!(parse_latest_release_by_date(json, "local-dev", future_build_ts).is_none());
    }
}
