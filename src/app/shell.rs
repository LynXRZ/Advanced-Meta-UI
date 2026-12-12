use eframe::egui::{self, Color32, Stroke};

use crate::chart::{ChartLayout, ChartStyle};
use crate::config::{ChartHoverStyle, RightDrawerTab};
use crate::i18n::{status_balance_line, status_pane_summary, status_pl_line, Language};
use crate::protocol::{candle_countdown_seconds, format_candle_countdown, BridgeMode};
use crate::theme::{apply_native_window_theme, apply_theme, save_theme, AppTheme, ThemePalette};

use super::overlay::{floating_slide_panel, HoverBar, SlideFrom};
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

    /// By default the toolbar is permanently docked, taking real layout
    /// space and resizing the chart grid to fit around it -- same as any
    /// other panel. Only while Wide Mode is hiding the top bar does it
    /// switch to taking zero permanent space, revealed instead as a
    /// floating overlay on hover near the top edge.
    pub(super) fn render_top_toolbar(&mut self, ui: &mut egui::Ui, all_symbols: &[String]) {
        if !self.show_toolbar {
            return;
        }
        if self.wide_mode && self.wide_mode_hide_top {
            self.render_top_toolbar_overlay(ui, all_symbols);
        } else {
            self.render_top_toolbar_docked(ui, all_symbols);
        }
    }

    /// Docked counterpart of `render_top_toolbar_overlay` below -- identical
    /// row of content (menu, toolbar, window buttons), just inside a real
    /// `Panel::top` that takes permanent space instead of a floating
    /// non-resizing overlay.
    fn render_top_toolbar_docked(&mut self, ui: &mut egui::Ui, all_symbols: &[String]) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("topbar").show(ui, |ui| {
            self.render_toolbar_row(ui, &ctx, all_symbols);
        });
    }

    /// The combined menu/toolbar/window-controls row, shared by the docked
    /// panel above and the floating overlay below.
    ///
    /// The window control buttons are rendered right-aligned via
    /// `Layout::right_to_left`, which places them flush against the row's
    /// right edge regardless of how much width the content before them
    /// consumed -- so without reserving their width up front, a narrow
    /// window let the flexible content run right underneath them instead
    /// of stopping short, which is what actually produced the reported
    /// overlapping text. `render_toolbar_body` is given the true remaining
    /// width after that reservation so it can collapse (see there) instead.
    fn render_toolbar_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, all_symbols: &[String]) {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
        let mut chosen_tf = None;
        let mut chosen_layout = None;
        ui.horizontal(|ui| {
            self.render_menu_items(ui, ctx, all_symbols);
            ui.separator();

            const WINDOW_CONTROLS_RESERVED_W: f32 = 120.0;
            let body_w = (ui.available_width() - WINDOW_CONTROLS_RESERVED_W).max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(body_w, ui.available_height()),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    self.render_toolbar_body(ui, &mut chosen_tf, &mut chosen_layout);
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.render_window_controls(ui, ctx);
            });
        });
        self.apply_toolbar_choices(chosen_tf, chosen_layout);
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
        let cur_tf = self.active_timeframe();
        let s = self.s();
        ui.horizontal_wrapped(|ui| {
            // Collapse the full 9-button timeframe row into a single
            // expandable/selectable combo once there isn't room left for
            // it *and* everything that still has to follow in this row
            // (Vol/Orders toggles, the chart-layout combo, the account
            // combo) -- otherwise that full row either wrapped onto a
            // second line or ran out past the row's edge, landing right
            // under/through the other labels and the window buttons.
            const TF_FULL_ROW_W: f32 = 290.0;
            const REST_OF_ROW_MIN_W: f32 = 160.0;
            if ui.available_width() < TF_FULL_ROW_W + REST_OF_ROW_MIN_W {
                egui::ComboBox::from_id_salt("tf_select_compact")
                    .selected_text(cur_tf.as_str())
                    .width(56.0)
                    .show_ui(ui, |ui| {
                        for tf in crate::protocol::Timeframe::ALL {
                            if ui.selectable_label(cur_tf == tf, tf.as_str()).clicked() {
                                *chosen_tf = Some(tf);
                            }
                        }
                    });
            } else {
                for tf in crate::protocol::Timeframe::ALL {
                    if ui.selectable_label(cur_tf == tf, tf.as_str()).clicked() {
                        *chosen_tf = Some(tf);
                    }
                }
            }

            ui.separator();
            ui.toggle_value(&mut self.show_volume, s.shell.toolbar_vol);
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
                self.render_primary_account_combo(ui, "term_select", account_w, false);
            }
        });
    }

    fn apply_toolbar_choices(
        &mut self,
        chosen_tf: Option<crate::protocol::Timeframe>,
        chosen_layout: Option<ChartLayout>,
    ) {
        if let Some(tf) = chosen_tf {
            let sym = self.active_symbol().to_string();
            self.switch_symbol_or_tf(sym, tf);
        }
        if let Some(layout) = chosen_layout {
            self.set_chart_layout(layout);
        }
    }

    /// Hover-expanded floating preview of the toolbar, used in place of the
    /// docked panel above while Wide Mode is hiding the top bar: hovering a
    /// band just below the menu bar reveals the same toolbar content as a
    /// non-resizing overlay instead of it taking permanent space. Also includes
    /// the File/View/Insert/... menu (`render_menu_items`), which otherwise
    /// has no home now that it no longer lives in the always-visible
    /// titlebar strip (`render_menu_bar` in `menu_commands.rs`).
    fn render_top_toolbar_overlay(&mut self, ui: &mut egui::Ui, all_symbols: &[String]) {
        let ctx = ui.ctx().clone();
        let anim_id = egui::Id::unique("top_toolbar_overlay_anim");

        let full_rect = ui.available_rect_before_wrap();
        const OVERLAY_H: f32 = 34.0;
        let overlay_rect =
            egui::Rect::from_min_max(full_rect.min, egui::pos2(full_rect.max.x, full_rect.min.y + OVERLAY_H));

        let pointer_pos = ctx.pointer_latest_pos();
        // Hovering the native min/max/close buttons reports the cursor as
        // having left the client area to Windows (they hit-test as
        // HTMINBUTTON/HTMAXBUTTON/HTCLOSE -- see `native_titlebar.rs`), so
        // egui's own pointer position goes stale there; fall back to the
        // raw WM_NCHITTEST-driven flag so the drawer doesn't close under
        // the user's cursor while it sits on one of those buttons.
        let hovering_now = pointer_pos.is_some_and(|p| overlay_rect.contains(p))
            || super::native_titlebar::is_hovering_any_button();

        // A combo box's (chart layout, account, File/View/Insert submenus)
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
                self.render_toolbar_row(ui, &ctx, all_symbols);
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

        // 2b. Expandable Right Drawer (Watchlist or Alarms) -- only once a
        // tab is actually pinned open; otherwise just the bare rail above.
        if self.right_drawer != RightDrawerTab::None {
            let s = self.s();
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
                            RightDrawerTab::Watchlist => s.shell.drawer_watchlist_title,
                            RightDrawerTab::Alarms => s.shell.drawer_alarms_title,
                            RightDrawerTab::Accounts => s.shell.drawer_accounts_title,
                            RightDrawerTab::Guardian => s.shell.drawer_guardian_title,
                            RightDrawerTab::None => "",
                        };
                        ui.strong(title);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("»").on_hover_text(s.shell.drawer_collapse_hover).clicked() {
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
            let wl_resp = draw_right_rail_button(ui, wl_active, false, pal, paint_watchlist_icon)
                .on_hover_text(s.shell.rail_watchlist_hover);
            if wl_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Watchlist);
            }
            if wl_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Watchlist, docked);
            }

            ui.add_space(4.0);

            let al_active =
                self.right_drawer == RightDrawerTab::Alarms || self.right_overlay_tab == Some(RightDrawerTab::Alarms);
            let has_armed = self.alerts.iter().any(|a| a.enabled);
            let al_resp = draw_right_rail_button(ui, al_active, has_armed, pal, paint_alarm_icon)
                .on_hover_text(s.shell.rail_alarms_hover);
            if al_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Alarms);
            }
            if al_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Alarms, docked);
            }

            ui.add_space(4.0);

            let acc_active =
                self.right_drawer == RightDrawerTab::Accounts || self.right_overlay_tab == Some(RightDrawerTab::Accounts);
            let has_multi_pipe = self.multi_slots.iter().filter(|s| s.connected).count() > 1;
            let acc_resp = draw_right_rail_button(ui, acc_active, has_multi_pipe, pal, paint_accounts_icon)
                .on_hover_text(s.shell.rail_accounts_hover);
            if acc_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Accounts);
            }
            if acc_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Accounts, docked);
            }

            ui.add_space(4.0);

            let guardian_active =
                self.right_drawer == RightDrawerTab::Guardian || self.right_overlay_tab == Some(RightDrawerTab::Guardian);
            let has_guardian_breach = self.guardian_config.enabled && !self.guardian_state.breaches.is_empty();
            let guardian_resp =
                draw_right_rail_button(ui, guardian_active, has_guardian_breach, pal, paint_guardian_icon)
                    .on_hover_text(s.shell.rail_guardian_hover);
            if guardian_resp.hovered() {
                hovered_tab = Some(RightDrawerTab::Guardian);
            }
            if guardian_resp.clicked() {
                self.handle_right_rail_click(RightDrawerTab::Guardian, docked);
            }
        });
        hovered_tab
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
        let rail_rect =
            egui::Rect::from_min_max(egui::pos2(full_rect.max.x - RAIL_W, full_rect.min.y), full_rect.max);

        let pointer_pos = ctx.pointer_latest_pos();
        let hovering_rail = pointer_pos.is_some_and(|p| rail_rect.contains(p));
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
            RightDrawerTab::Alarms => s.shell.drawer_alarms_title,
            RightDrawerTab::Accounts => s.shell.drawer_accounts_title,
            RightDrawerTab::Guardian => s.shell.drawer_guardian_title,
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
                            if ui.small_button("✕").clicked() {
                                dismiss = true;
                            }
                        });
                    }
                });
                ui.separator();
                match tab {
                    RightDrawerTab::Watchlist => self.render_right_watchlist(ui),
                    RightDrawerTab::Alarms => {
                        alarm_actions = self.render_right_alarms(ui, all_symbols);
                    }
                    RightDrawerTab::Accounts => self.render_right_accounts(ui),
                    RightDrawerTab::Guardian => self.render_right_guardian(ui),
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
                ui.separator();
                let p = self.active_pane();
                let cd_rem = candle_countdown_seconds(
                    p.timeframe,
                    p.bars.last().map(|b| b.time),
                    self.current_server_now_sec(),
                );
                let cd_txt = format_candle_countdown(p.timeframe, cd_rem);
                ui.label(
                    egui::RichText::new(status_pane_summary(
                        lang,
                        &p.symbol,
                        p.timeframe.as_str(),
                        &cd_txt,
                        p.bars.len(),
                        self.panes.len(),
                    ))
                    .size(13.5),
                );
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
                        let p_col = if acct.profit >= 0.0 {
                            pal.ok_fg
                        } else {
                            pal.err_fg
                        };
                        ui.label(
                            egui::RichText::new(status_balance_line(
                                lang,
                                acct.balance,
                                &acct.currency,
                                acct.equity,
                                acct.free_margin,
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
                    let is_open = self.show_toolbox && !self.toolbox_minimized;
                    let (tb_lbl, tb_tip) = if is_open {
                        (s.shell.toolbox_btn_close_label, s.shell.toolbox_btn_close_hover)
                    } else {
                        (s.shell.toolbox_btn_open_label, s.shell.toolbox_btn_open_hover)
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
        let s = self.s();
        let lang = self.language;
        egui::Window::new(s.about.window_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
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
        let mut chosen_language: Option<Language> = None;
        let mut chosen_bridge_mode: Option<BridgeMode> = None;
        let s = self.s();
        egui::Window::new(s.settings.window_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.strong(s.settings.theme_heading);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for theme_opt in [AppTheme::Dark, AppTheme::Light] {
                        let selected = self.theme == theme_opt;
                        let theme_lbl = match theme_opt {
                            AppTheme::Dark => s.settings.theme_dark_label,
                            AppTheme::Light => s.settings.theme_light_label,
                        };
                        if ui.radio(selected, theme_lbl).clicked() && !selected {
                            chosen_theme = Some(theme_opt);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.strong(s.settings.language_heading);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for lang_opt in Language::ALL {
                        let selected = self.language == lang_opt;
                        if ui.radio(selected, lang_opt.display_name()).clicked() && !selected {
                            chosen_language = Some(lang_opt);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.strong(s.settings.chart_indicators_heading);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(s.settings.style_label);
                    for (style, lbl) in [
                        (ChartStyle::Bars, s.settings.style_bars),
                        (ChartStyle::Candlesticks, s.settings.style_candles),
                        (ChartStyle::Line, s.settings.style_line),
                    ] {
                        if ui.selectable_label(self.chart_style == style, lbl).clicked() {
                            self.chart_style = style;
                        }
                    }
                });
                ui.checkbox(&mut self.show_grid, s.settings.show_grid);
                ui.checkbox(&mut self.show_volume, s.settings.show_volume);
                ui.checkbox(&mut self.show_ema20, s.settings.show_ema20);
                ui.checkbox(&mut self.show_ema50, s.settings.show_ema50);
                ui.checkbox(&mut self.show_trade_lines, s.settings.show_trade_lines);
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

                ui.add_space(8.0);
                ui.separator();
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

                ui.add_space(8.0);
                ui.separator();
                ui.strong(s.settings.bridge_engine_heading);
                ui.add_space(4.0);
                for mode in BridgeMode::ALL {
                    if ui
                        .radio(self.bridge_mode == mode, mode.label())
                        .clicked()
                    {
                        chosen_bridge_mode = Some(mode);
                    }
                }
                ui.small(crate::i18n::settings_active_bridge_line(
                    self.language,
                    self.active_primary_bridge.label(),
                ));

                ui.add_space(8.0);
                ui.separator();
                ui.strong(s.settings.privacy_heading);
                ui.add_space(4.0);
                ui.checkbox(&mut self.hide_sensitive_info, s.settings.hide_sensitive_info)
                    .on_hover_text(s.settings.hide_sensitive_info_hover);
            });

        if let Some(theme) = chosen_theme {
            self.set_theme(theme, ctx);
        }
        if let Some(lang) = chosen_language {
            self.language = lang;
            self.refresh_tray_language();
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
