use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

use crate::chart::{
    compute_split_sizes, drag_split_pair, normalize_split_weights, render_chart, ChartParams,
    ChartStyle, SharedCrosshair,
};
use crate::config::{magnifier_override, ChartHoverStyle};
use crate::drawings::{
    render_left_drawing_toolbar_expanded, ChartDrawing, DrawingTool, LeftToolbarAction, PlannedOrder,
};
use crate::protocol::{HistoryDealItem, OrderItem, PositionItem, TickItem, Timeframe};
use crate::theme::{AppTheme, ThemePalette};
use crate::toolbox::PriceAlert;

use super::overlay::{floating_slide_panel, HoverBar, SlideFrom};
use super::pane::ChartPane;
use super::AdvancedMetaApp;

pub(super) struct PaneRenderShared<'a> {
    pub(super) account_equity: f64,
    pub(super) symbol_specs: &'a HashMap<String, super::SymbolSpecCached>,
    pub(super) positions: &'a [PositionItem],
    pub(super) orders: &'a [OrderItem],
    pub(super) history_deals: &'a [HistoryDealItem],
    pub(super) alerts: &'a [PriceAlert],
    pub(super) alarm_display: crate::toolbox::AlarmDisplay,
    pub(super) synced_crosshair: Option<&'a SharedCrosshair>,
    pub(super) ticks: &'a HashMap<String, TickItem>,
    pub(super) server_now_sec: i64,
    pub(super) server_offset: i64,
    pub(super) watchlist: &'a [String],
    pub(super) all_symbols: &'a [String],
    pub(super) chart_style: ChartStyle,
    pub(super) renko_brick_size: f64,
    pub(super) show_grid: bool,
    pub(super) show_volume: bool,
    pub(super) indicators: &'a [crate::indicators::ChartIndicator],
    pub(super) show_trade_lines: bool,
    pub(super) show_chart_ohlc: bool,
    pub(super) show_chart_bid_ask: bool,
    pub(super) hide_sensitive_info: bool,
    pub(super) mt5_connected: bool,
    pub(super) theme: AppTheme,
    pub(super) pal: &'a ThemePalette,
    pub(super) lang: crate::i18n::Language,
    pub(super) magnifier_diameter: f32,
    pub(super) favorite_tools: &'a [DrawingTool],
    pub(super) news: Option<crate::chart::NewsOverlay<'a>>,
}

#[derive(Default)]
pub(super) struct PaneFrameActions {
    pub(super) clicked_pane: Option<usize>,
    pub(super) sym_change: Option<(usize, String)>,
    pub(super) tf_change: Option<(usize, Timeframe)>,
    pub(super) close_pane: Option<usize>,
    pub(super) mod_positions: Vec<(u64, f64, f64)>,
    pub(super) mod_orders: Vec<(u64, f64, f64, f64)>,
    pub(super) add_alerts: Vec<(String, f64)>,
    pub(super) move_alerts: Vec<(u64, f64)>,
    pub(super) toggle_alerts: Vec<u64>,
    pub(super) delete_alerts: Vec<u64>,
    pub(super) frame_crosshair: Option<SharedCrosshair>,
    pub(super) need_more_panes: Vec<usize>,
    pub(super) magnifier_older_reqs: Vec<(usize, i64)>,
    pub(super) magnifier_on_panes: Vec<usize>,
    pub(super) open_settings_pane: Option<usize>,
    pub(super) open_order_pane: Option<usize>,
    pub(super) refresh_pane: Option<usize>,
    pub(super) place_setup_orders: Vec<PlannedOrder>,
    /// `(symbol, side, lots)` market orders from panes' Quick Order widgets.
    pub(super) quick_orders: Vec<(String, &'static str, f64)>,
    pub(super) picked_fav_tool: Option<DrawingTool>,
}

impl AdvancedMetaApp {
    /// The left drawing-toolbar is never permanently docked -- it takes zero
    /// space by default so the chart gets the full window width. Hovering
    /// near the left edge reveals it as a floating, non-resizing overlay.
    /// By default the drawing toolbar is permanently docked, taking real
    /// layout space and resizing the chart grid to fit around it. Only
    /// while Wide Mode is hiding the left bar does it switch to taking zero
    /// permanent space, revealed instead as a floating overlay on hover.
    pub(super) fn render_drawing_toolbar_panel(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if !self.show_drawing_toolbar {
            return;
        }
        if self.wide_mode && self.wide_mode_hide_left {
            self.render_drawing_toolbar_overlay(ui, pal);
        } else {
            self.render_drawing_toolbar_docked(ui, pal);
        }
        if self.show_favorites_bar {
            let favs = self.favorite_tools.clone();
            let mut vertical = self.favorites_bar_vertical;
            let theme = self.theme;
            let lang = self.language;
            let picked = {
                let pane = self.active_pane_mut();
                crate::drawings::render_favorites_floating_bar(
                    ui.ctx(),
                    &mut pane.chart_state.drawings,
                    &favs,
                    &mut vertical,
                    theme,
                    lang,
                )
            };
            self.favorites_bar_vertical = vertical;
            if let Some(tool) = picked {
                for pane in &mut self.panes {
                    pane.chart_state.drawings.select_tool(tool);
                }
            }
        }
    }

    /// Docked counterpart of `render_drawing_toolbar_overlay` below -- same
    /// content (`render_left_drawing_toolbar_expanded`), just inside a real
    /// `Panel::left` that takes permanent space instead of a floating
    /// non-resizing overlay.
    fn render_drawing_toolbar_docked(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let active_sym = self.active_symbol().to_string();
        let theme = self.theme;
        let lang = self.language;
        let mut next_tool = None;
        let mut magnifier_turned_on = false;
        egui::Panel::left("left_drawing_toolbar")
            .resizable(false)
            .exact_size(48.0)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .fill(pal.rail_fill)
                    .inner_margin(egui::Margin::same(5)),
            )
            .show(ui, |ui| {
                let mut mag_diameter = self.magnifier_diameter;
                let mut fav_tools = std::mem::take(&mut self.favorite_tools);
                let mut show_favs = self.show_favorites_bar;
                let cur_ltf = magnifier_override(&self.magnifier_ltf_by_tf, self.active_timeframe());
                let mut ltf_choice = None;
                let pane = self.active_pane_mut();
                let prev_tool = pane.chart_state.drawings.active_tool;
                let prev_magnifier = pane.chart_state.magnifier_enabled;
                let prev_magnet = pane.chart_state.drawings.magnet_mode;
                if let Some(act) = render_left_drawing_toolbar_expanded(
                    ui,
                    &mut pane.chart_state.drawings,
                    &active_sym,
                    pane.timeframe,
                    theme,
                    &mut pane.chart_state.magnifier_enabled,
                    cur_ltf,
                    &mut mag_diameter,
                    &mut fav_tools,
                    &mut show_favs,
                    lang,
                ) {
                    match act {
                        LeftToolbarAction::DeleteSelectedOrClear => {
                            pane.chart_state.drawings.delete_selected_or_clear(&active_sym);
                            let updated = pane.chart_state.drawings.drawings_for(&active_sym).to_vec();
                            next_tool = next_tool.or(Some(pane.chart_state.drawings.active_tool));
                            let _ = updated;
                        }
                        LeftToolbarAction::SetMagnifierTimeframe(opt_tf) => {
                            ltf_choice = Some((pane.timeframe, opt_tf));
                            magnifier_turned_on = true;
                        }
                    }
                }
                if pane.chart_state.drawings.active_tool != prev_tool {
                    next_tool = Some(pane.chart_state.drawings.active_tool);
                }
                if pane.chart_state.magnifier_enabled && !prev_magnifier {
                    magnifier_turned_on = true;
                }
                let next_magnet = (pane.chart_state.drawings.magnet_mode != prev_magnet)
                    .then_some(pane.chart_state.drawings.magnet_mode);
                self.magnifier_diameter = mag_diameter;
                self.favorite_tools = fav_tools;
                self.show_favorites_bar = show_favs;
                if let Some((chart_tf, ltf)) = ltf_choice {
                    self.set_magnifier_override(chart_tf, ltf);
                }
                if let Some(mag) = next_magnet {
                    for p in &mut self.panes {
                        p.chart_state.drawings.magnet_mode = mag;
                    }
                }
            });
        {
            let updated = self.active_pane().chart_state.drawings.drawings_for(&active_sym).to_vec();
            for p in &mut self.panes {
                if p.symbol == active_sym && p.chart_state.drawings.drawings_for(&active_sym).len() != updated.len() {
                    p.chart_state
                        .drawings
                        .drawings_by_symbol
                        .insert(active_sym.clone(), updated.clone());
                    if let Some(sel) = p.chart_state.drawings.selected_id {
                        if !updated.iter().any(|d| d.id == sel) {
                            p.chart_state.drawings.selected_id = None;
                        }
                    }
                }
            }
        }
        if let Some(tool) = next_tool {
            for pane in &mut self.panes {
                pane.chart_state.drawings.select_tool(tool);
            }
        }
        if magnifier_turned_on {
            self.request_magnifier_bars(self.active_pane);
            self.refresh_stale_magnifiers();
        }
    }

    /// `None` is Auto. Saved by the next config snapshot.
    fn set_magnifier_override(&mut self, chart_tf: Timeframe, ltf: Option<Timeframe>) {
        match ltf {
            Some(ltf) => self.magnifier_ltf_by_tf.insert(chart_tf.as_str().into(), ltf),
            None => self.magnifier_ltf_by_tf.remove(chart_tf.as_str()),
        };
    }

    fn render_drawing_toolbar_overlay(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ctx = ui.ctx().clone();
        let anim_id = egui::Id::unique("left_drawing_overlay_anim");

        const OVERLAY_W: f32 = 48.0;
        const EDGE_TRIGGER_PX: f32 = 3.0;
        let full_rect = ui.available_rect_before_wrap();
        let overlay_rect = egui::Rect::from_min_max(
            full_rect.min,
            egui::pos2(full_rect.min.x + OVERLAY_W, full_rect.max.y),
        );
        let trigger_rect = egui::Rect::from_min_max(
            full_rect.min,
            egui::pos2(full_rect.min.x + EDGE_TRIGGER_PX, full_rect.max.y),
        );

        let pointer_pos = ctx.pointer_latest_pos();
        let active_rect = if self.active_hover_bar == Some(HoverBar::Left) {
            overlay_rect
        } else {
            trigger_rect
        };
        // A tool flyout hangs outside the rail; keep the rail up while one is open.
        let hovering_overlay = pointer_pos.is_some_and(|p| active_rect.contains(p))
            || (self.active_hover_bar == Some(HoverBar::Left) && egui::Popup::is_any_open(&ctx));
        let can_open = matches!(self.active_hover_bar, None | Some(HoverBar::Left));
        let target_open = can_open && hovering_overlay;
        let t = ctx.animate_bool_with_time(anim_id, target_open, 0.15);
        if t > 0.001 {
            self.active_hover_bar = Some(HoverBar::Left);
        } else if self.active_hover_bar == Some(HoverBar::Left) {
            self.active_hover_bar = None;
        }
        if t <= 0.001 {
            return;
        }
        if t < 1.0 {
            ctx.request_repaint();
        }

        let active_sym = self.active_symbol().to_string();
        let theme = self.theme;
        let lang = self.language;
        let mut cleared = false;
        let mut next_tool = None;
        let mut magnifier_turned_on = false;

        floating_slide_panel(
            ui,
            egui::Id::unique("left_drawing_overlay_panel"),
            overlay_rect,
            t,
            SlideFrom::Left,
            pal,
            |ui| {
                ui.style_mut().interaction.tooltip_delay = 1.5;
                let mut mag_diameter = self.magnifier_diameter;
                let mut fav_tools = std::mem::take(&mut self.favorite_tools);
                let mut show_favs = self.show_favorites_bar;
                let cur_ltf = magnifier_override(&self.magnifier_ltf_by_tf, self.active_timeframe());
                let mut ltf_choice = None;
                let pane = self.active_pane_mut();
                let prev_tool = pane.chart_state.drawings.active_tool;
                let prev_magnifier = pane.chart_state.magnifier_enabled;
                let prev_magnet = pane.chart_state.drawings.magnet_mode;
                if let Some(act) = render_left_drawing_toolbar_expanded(
                    ui,
                    &mut pane.chart_state.drawings,
                    &active_sym,
                    pane.timeframe,
                    theme,
                    &mut pane.chart_state.magnifier_enabled,
                    cur_ltf,
                    &mut mag_diameter,
                    &mut fav_tools,
                    &mut show_favs,
                    lang,
                ) {
                    match act {
                        LeftToolbarAction::DeleteSelectedOrClear => {
                            pane.chart_state.drawings.delete_selected_or_clear(&active_sym);
                            cleared = true;
                        }
                        LeftToolbarAction::SetMagnifierTimeframe(opt_tf) => {
                            ltf_choice = Some((pane.timeframe, opt_tf));
                            magnifier_turned_on = true;
                        }
                    }
                }
                if pane.chart_state.drawings.active_tool != prev_tool {
                    next_tool = Some(pane.chart_state.drawings.active_tool);
                }
                if pane.chart_state.magnifier_enabled && !prev_magnifier {
                    magnifier_turned_on = true;
                }
                let next_magnet = (pane.chart_state.drawings.magnet_mode != prev_magnet)
                    .then_some(pane.chart_state.drawings.magnet_mode);
                self.magnifier_diameter = mag_diameter;
                self.favorite_tools = fav_tools;
                self.show_favorites_bar = show_favs;
                if let Some((chart_tf, ltf)) = ltf_choice {
                    self.set_magnifier_override(chart_tf, ltf);
                }
                if let Some(mag) = next_magnet {
                    for p in &mut self.panes {
                        p.chart_state.drawings.magnet_mode = mag;
                    }
                }
            },
        );

        if cleared {
            let updated = self.active_pane().chart_state.drawings.drawings_for(&active_sym).to_vec();
            for p in &mut self.panes {
                if p.symbol == active_sym {
                    p.chart_state
                        .drawings
                        .drawings_by_symbol
                        .insert(active_sym.clone(), updated.clone());
                    if let Some(sel) = p.chart_state.drawings.selected_id {
                        if !updated.iter().any(|d| d.id == sel) {
                            p.chart_state.drawings.selected_id = None;
                        }
                    }
                }
            }
        }
        if let Some(tool) = next_tool {
            for pane in &mut self.panes {
                pane.chart_state.drawings.select_tool(tool);
            }
        }
        if magnifier_turned_on {
            self.request_magnifier_bars(self.active_pane);
            self.refresh_stale_magnifiers();
        }
    }

    /// Lives in the top bar; takes only what its tabs need, up to `max_w`.
    pub(super) fn render_chart_tab_bar(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, max_w: f32) {
        if self.chart_tabs.is_empty() {
            return;
        }
        let dims = tab_dims(self.tab_size);
        let tab_bar_h = dims.height + 4.0;
        // All tabs at full width, then "+" and the 4 px margin on each side.
        let tabs_w: f32 = self
            .chart_tabs
            .iter()
            .enumerate()
            .map(|(idx, tab)| {
                let editing = self.renaming_chart_tab.as_ref().is_some_and(|(ri, _)| *ri == idx);
                TAB_GAP
                    + if editing {
                        96.0 * dims.scale
                    } else {
                        let font = egui::FontId::proportional(dims.font);
                        let text_w = ui.fonts_mut(|f| {
                            f.layout_no_wrap(tab.name.clone(), font, egui::Color32::WHITE).size().x
                        });
                        tab_width(text_w, &dims)
                    }
            })
            .sum();
        let wanted_w = tabs_w + dims.height + 4.0 + 8.0;
        let bar_w = wanted_w.min(max_w).ceil();
        if bar_w < 40.0 {
            return;
        }
        let (bar_rect, _) =
            ui.allocate_exact_size(egui::vec2(bar_w, tab_bar_h), egui::Sense::hover());

        let mut switch_to: Option<usize> = None;
        let mut close_idx: Option<usize> = None;
        let mut add_new = false;
        let mut commit_rename: Option<(usize, String)> = None;
        let mut cancel_rename = false;
        let mut start_rename: Option<(usize, String)> = None;

        let tab_count = self.chart_tabs.len();
        let active_idx = self.active_chart_tab;
        let lang = self.language;

        let mut row_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar_rect.shrink2(egui::vec2(4.0, 2.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row_ui.set_clip_rect(bar_rect.intersect(row_ui.clip_rect()));
        row_ui.spacing_mut().item_spacing.x = TAB_GAP;
        row_ui.spacing_mut().interact_size.y = dims.height;
        // Tabs shrink once they no longer fit, so none (nor "+") is pushed off the bar.
        let fit_w = if wanted_w > max_w {
            ((row_ui.available_width() - dims.height - 4.0) / tab_count as f32 - TAB_GAP).max(12.0)
        } else {
            f32::INFINITY
        };

        let mut tab_rects: Vec<egui::Rect> = Vec::with_capacity(tab_count);
        // (dragged tab, released this frame)
        let mut drag: Option<(usize, bool)> = None;

        for (idx, tab) in self.chart_tabs.iter().enumerate() {
            let is_active = idx == active_idx;
            let editing_this = self
                .renaming_chart_tab
                .as_ref()
                .is_some_and(|(ri, _)| *ri == idx);

            if editing_this {
                if let Some((_, ref mut draft)) = self.renaming_chart_tab {
                    let ed = row_ui.add_sized(
                        [96.0 * dims.scale, dims.height],
                        egui::TextEdit::singleline(draft)
                            .align(egui::Align2::LEFT_CENTER)
                            .font(egui::FontId::proportional(dims.font)),
                    );
                    ed.request_focus();
                    tab_rects.push(ed.rect);
                    if row_ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        cancel_rename = true;
                    } else if ed.lost_focus() || row_ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        commit_rename = Some((idx, draft.clone()));
                    }
                }
                continue;
            }

            let text_w = row_ui.fonts_mut(|f| {
                f.layout_no_wrap(
                    tab.name.clone(),
                    egui::FontId::proportional(dims.font),
                    egui::Color32::WHITE,
                )
                .size()
                .x
            });
            let tab_w = tab_width(text_w, &dims).min(fit_w);
            let (tab_rect, _) = row_ui
                .allocate_exact_size(egui::vec2(tab_w, dims.height), egui::Sense::hover());
            tab_rects.push(tab_rect);

            let tab_resp = row_ui.interact(
                tab_rect,
                row_ui.scope_id().with(("chart_tab", idx)),
                egui::Sense::click_and_drag(),
            );
            let hovered = row_ui.rect_contains_pointer(tab_rect);
            let bg = if is_active {
                pal.tab_active_bg
            } else if hovered {
                pal.widget_hovered_bg
            } else {
                pal.tab_inactive_bg
            };
            row_ui.painter().rect_filled(tab_rect, 3.0, bg);
            if is_active {
                row_ui.painter().rect_stroke(
                    tab_rect,
                    3.0,
                    Stroke::new(1.0, pal.chart_border),
                    egui::StrokeKind::Inside,
                );
                row_ui.painter().line_segment(
                    [
                        egui::pos2(tab_rect.left() + 2.0, tab_rect.top() + 1.0),
                        egui::pos2(tab_rect.right() - 2.0, tab_rect.top() + 1.0),
                    ],
                    Stroke::new(2.0, pal.tab_accent),
                );
            }

            let text_col = if is_active {
                pal.tab_active_fg
            } else {
                pal.muted_fg
            };
            let text_clip = tab_rect.shrink2(egui::vec2(TAB_PAD_X * dims.scale, 0.0));
            let galley = row_ui.fonts_mut(|f| {
                f.layout_no_wrap(tab.name.clone(), egui::FontId::proportional(dims.font), text_col)
            });
            // Centered; a name too long for a shrunk tab keeps its start visible.
            let mut pos = tab_rect.center() - 0.5 * galley.size();
            pos.x = pos.x.max(text_clip.left());
            row_ui
                .painter()
                .with_clip_rect(text_clip)
                .galley(pos, galley, text_col);

            let tip = {
                let syms: Vec<&str> = if is_active {
                    self.panes.iter().map(|p| p.symbol.as_str()).collect()
                } else {
                    tab.panes.iter().map(|p| p.symbol.as_str()).collect()
                };
                let layout = if is_active {
                    self.chart_layout
                } else {
                    tab.chart_layout
                };
                let layout_lbl = crate::i18n::chart_layout_label(lang, layout);
                format!("{layout_lbl}: {}", syms.join(", "))
            };
            let tab_resp = tab_resp.on_hover_text(tip);
            tab_resp.context_menu(|ui| {
                let rename_lbl = match lang {
                    crate::i18n::Language::English => "Rename Tab",
                    crate::i18n::Language::Turkish => "Sekmeyi Yeniden Adlandır",
                };
                if ui.button(rename_lbl).clicked() {
                    start_rename = Some((idx, tab.name.clone()));
                    ui.close();
                }
                if tab_count > 1 {
                    let close_lbl = match lang {
                        crate::i18n::Language::English => "Close Tab",
                        crate::i18n::Language::Turkish => "Sekmeyi Kapat",
                    };
                    if ui.button(close_lbl).clicked() {
                        close_idx = Some(idx);
                        ui.close();
                    }
                }
            });
            let released = tab_resp.drag_stopped_by(egui::PointerButton::Primary);
            if released || tab_resp.dragged_by(egui::PointerButton::Primary) {
                drag = Some((idx, released));
            }
            if tab_resp.middle_clicked() {
                close_idx = Some(idx); // close_chart_tab keeps the last tab
            } else if tab_resp.double_clicked() {
                start_rename = Some((idx, tab.name.clone()));
            } else if tab_resp.clicked() {
                switch_to = Some(idx);
            }
        }

        // Insertion marker while dragging; the move happens on release.
        let mut move_to: Option<(usize, usize)> = None;
        if let Some((from, released)) = drag {
            let pointer = row_ui.input(|i| i.pointer.latest_pos());
            if let Some(pos) = pointer.filter(|p| bar_rect.expand(12.0).contains(*p)) {
                let slot = tab_rects.iter().filter(|r| r.center().x < pos.x).count();
                if released {
                    move_to = Some((from, slot));
                } else {
                    let x = match tab_rects.get(slot) {
                        Some(r) => r.left() - 0.5 * TAB_GAP,
                        None => tab_rects
                            .last()
                            .map_or(bar_rect.left(), |r| r.right() + 0.5 * TAB_GAP),
                    };
                    row_ui
                        .painter()
                        .vline(x, bar_rect.y_range(), Stroke::new(2.0, pal.tab_accent));
                    row_ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
            }
        }

        let add_tip = match lang {
            crate::i18n::Language::English => "New chart tab",
            crate::i18n::Language::Turkish => "Yeni grafik sekmesi",
        };
        row_ui.spacing_mut().button_padding = egui::Vec2::ZERO;
        let add_btn = egui::Button::new(egui::RichText::new("+").size(dims.font));
        if row_ui
            .add_sized([dims.height, dims.height], add_btn)
            .on_hover_text(add_tip)
            .clicked()
        {
            add_new = true;
        }

        if cancel_rename {
            self.renaming_chart_tab = None;
        } else if let Some((idx, new_name)) = commit_rename {
            self.rename_chart_tab(idx, &new_name);
            self.renaming_chart_tab = None;
        } else if let Some((idx, draft)) = start_rename {
            self.renaming_chart_tab = Some((idx, draft));
        }

        if let Some((from, slot)) = move_to {
            self.move_chart_tab(from, slot);
        } else if let Some(idx) = close_idx {
            self.close_chart_tab(idx);
        } else if let Some(idx) = switch_to {
            self.switch_chart_tab(idx);
        } else if add_new {
            self.add_chart_tab();
        }
    }

    pub(super) fn render_chart_grid_panel(
        &mut self,
        ui: &mut egui::Ui,
        all_symbols: &[String],
        pal: &ThemePalette,
    ) {
        let total_rect = ui.available_rect_before_wrap();
        if total_rect.width() < 20.0 || total_rect.height() < 20.0 || self.panes.is_empty() {
            return;
        }

        // Fetched once up front (needs `&mut self`) so the Setup tool's risk-sizing
        // context menu has tick_value/tick_size available even for symbols with no
        // open position/order to read it from otherwise.
        let account_equity = self.account.as_ref().map(|a| a.equity).unwrap_or(0.0);
        let pane_symbols: Vec<String> = self.panes.iter().map(|p| p.symbol.clone()).collect();
        let mut symbol_specs: HashMap<String, super::SymbolSpecCached> = HashMap::new();
        for sym in pane_symbols {
            if let Some(spec) = self.symbol_spec_or_fetch(&sym) {
                symbol_specs.insert(sym, spec);
            }
        }

        let rows = self.chart_layout.row_counts();
        let panes_len = self.panes.len();
        let gap = if panes_len > 1 { 5.0 } else { 0.0 };
        let row_count = rows.len().max(1);
        self.ensure_chart_grid_weights();

        // Update active row/column split drags before rendering panes for zero-latency 1:1 resizing.
        let pointer_pos = ui.ctx().pointer_latest_pos();
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let mut dragging_splitter = false;
        for row_i in 0..row_count.saturating_sub(1) {
            let sid = ui.scope_id().with(("grid_row_split", row_i));
            if ui.ctx().is_being_dragged(sid) && primary_down {
                dragging_splitter = true;
                if let Some(pos) = pointer_pos {
                    drag_split_pair(
                        &mut self.chart_row_weights,
                        row_i,
                        total_rect.height(),
                        gap,
                        total_rect.min.y,
                        pos.y,
                        90.0,
                    );
                }
                ui.ctx().request_repaint();
            }
        }
        for (row_i, &cols) in rows.iter().enumerate() {
            let col_count = cols.max(1);
            for col_i in 0..col_count.saturating_sub(1) {
                let sid = ui.scope_id().with(("grid_col_split", row_i, col_i));
                if ui.ctx().is_being_dragged(sid) && primary_down {
                    dragging_splitter = true;
                    if let Some(pos) = pointer_pos {
                        if let Some(col_w) = self.chart_col_weights.get_mut(row_i) {
                            drag_split_pair(
                                col_w,
                                col_i,
                                total_rect.width(),
                                gap,
                                total_rect.min.x,
                                pos.x,
                                130.0,
                            );
                        }
                    }
                    ui.ctx().request_repaint();
                }
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(self.last_hover_anim_at).as_secs_f32();
        self.last_hover_anim_at = now;
        let popup_area_id = ui.scope_id().with("chart_hover_popup_area");
        let over_other_window = pointer_pos.is_some_and(|p| {
            ui.ctx()
                .layer_id_at(p)
                .is_some_and(|lid| lid.order >= egui::Order::Middle && lid.id != popup_area_id)
        });
        let grid_pointer_pos = if over_other_window { None } else { pointer_pos };
        let modal_open = self.show_about_modal
            || self.show_welcome_changelog
            || self.show_settings_modal
            || self.show_order_window
            || self.show_restricted_warning
            || self.show_restricted_disclaimer
            || self.show_algo_trading_warning;
        let popup_open = egui::Popup::is_any_open(ui.ctx()) || modal_open;
        let dragging_any = ui.ctx().dragged_id().is_some();
        let hover_target_pane = resolve_hovered_pane(
            self.chart_hover_mode,
            &self.panes,
            panes_len,
            total_rect,
            grid_pointer_pos,
            self.last_hovered_pane,
            self.chart_hover_deadzone_px,
            dragging_splitter,
            popup_open,
            dragging_any,
        );
        self.last_hovered_pane = hover_target_pane;
        if self.chart_hover_mode && panes_len > 1 && !dragging_splitter && !popup_open && !dragging_any {
            if let Some(idx) = hover_target_pane {
                self.active_pane = idx;
            }
        }
        let classic_active = self.chart_hover_mode
            && panes_len > 1
            && self.chart_hover_style == ChartHoverStyle::Classic;
        let popup_active = self.chart_hover_mode
            && panes_len > 1
            && self.chart_hover_style == ChartHoverStyle::Popup;
        if dragging_splitter {
            self.hover_row_weights = self.chart_row_weights.clone();
            self.hover_col_weights = self.chart_col_weights.clone();
            self.hover_popup_pane = None;
            self.hover_popup_rect = None;
        } else if step_hover_weights(
            &mut self.hover_row_weights,
            &mut self.hover_col_weights,
            &self.chart_row_weights,
            &self.chart_col_weights,
            &rows,
            hover_target_pane,
            classic_active,
            dt,
        ) {
            ui.ctx().request_repaint();
        }

        let row_heights = compute_split_sizes(total_rect.height(), gap, &self.hover_row_weights);
        let mut row_bounds = Vec::with_capacity(row_count);
        let mut cur_y = total_rect.min.y;
        for (row_i, &rh) in row_heights.iter().enumerate() {
            let y1 = if row_i + 1 == row_count {
                total_rect.max.y
            } else {
                (cur_y + rh).min(total_rect.max.y)
            };
            row_bounds.push((cur_y, y1));
            cur_y = y1 + gap;
        }

        let mut row_col_bounds: Vec<Vec<(f32, f32)>> = Vec::with_capacity(row_count);
        for (row_i, &cols) in rows.iter().enumerate() {
            let col_count = cols.max(1);
            let col_widths = compute_split_sizes(
                total_rect.width(),
                gap,
                &self.hover_col_weights[row_i],
            );
            let mut cols_b = Vec::with_capacity(col_count);
            let mut cur_x = total_rect.min.x;
            for (col_i, &cw) in col_widths.iter().enumerate() {
                let x1 = if col_i + 1 == col_count {
                    total_rect.max.x
                } else {
                    (cur_x + cw).min(total_rect.max.x)
                };
                cols_b.push((cur_x, x1));
                cur_x = x1 + gap;
            }
            row_col_bounds.push(cols_b);
        }

        // Register splitter handles before rendering panes so dividers keep priority over chart plots.
        let mut hovering_splitter = false;
        let mut reset_rows = false;
        let mut reset_col_row: Option<usize> = None;
        let fg_painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            ui.scope_id().with("grid_split_overlay"),
        ));

        for row_i in 0..row_count.saturating_sub(1) {
            let split_center_y = row_bounds[row_i].1 + gap * 0.5;
            let split_rect = egui::Rect::from_min_max(
                egui::Pos2::new(total_rect.min.x, split_center_y - 4.5),
                egui::Pos2::new(total_rect.max.x, split_center_y + 4.5),
            );
            let sid = ui.scope_id().with(("grid_row_split", row_i));
            let sresp = ui.interact(split_rect, sid, egui::Sense::click_and_drag());
            if sresp.hovered() || sresp.dragged() {
                hovering_splitter = true;
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                let col = if sresp.dragged() {
                    pal.splitter_drag
                } else {
                    pal.splitter_hover
                };
                fg_painter.line_segment(
                    [
                        egui::Pos2::new(total_rect.min.x, split_center_y),
                        egui::Pos2::new(total_rect.max.x, split_center_y),
                    ],
                    Stroke::new(2.0, col),
                );
                if sresp.dragged() {
                    ui.ctx().request_repaint();
                }
            }
            if sresp.double_clicked() {
                reset_rows = true;
            }
        }

        for (row_i, cols_b) in row_col_bounds.iter().enumerate() {
            let (y0, y1) = row_bounds[row_i];
            let col_count = cols_b.len();
            for col_i in 0..col_count.saturating_sub(1) {
                let split_center_x = cols_b[col_i].1 + gap * 0.5;
                let split_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(split_center_x - 4.5, y0),
                    egui::Pos2::new(split_center_x + 4.5, y1),
                );
                let sid = ui.scope_id().with(("grid_col_split", row_i, col_i));
                let sresp = ui.interact(split_rect, sid, egui::Sense::click_and_drag());
                if sresp.hovered() || sresp.dragged() {
                    hovering_splitter = true;
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    let col = if sresp.dragged() {
                        pal.splitter_drag
                    } else {
                        pal.splitter_hover
                    };
                    fg_painter.line_segment(
                        [
                            egui::Pos2::new(split_center_x, y0),
                            egui::Pos2::new(split_center_x, y1),
                        ],
                        Stroke::new(2.0, col),
                    );
                    if sresp.dragged() {
                        ui.ctx().request_repaint();
                    }
                }
                if sresp.double_clicked() {
                    reset_col_row = Some(row_i);
                }
            }
        }

        let mut base_rects = Vec::with_capacity(panes_len);
        for (row_i, cols_b) in row_col_bounds.iter().enumerate() {
            let (y0, y1) = row_bounds[row_i];
            for &(x0, x1) in cols_b {
                if base_rects.len() >= panes_len {
                    break;
                }
                base_rects.push(egui::Rect::from_min_max(
                    egui::Pos2::new(x0, y0),
                    egui::Pos2::new(x1, y1),
                ));
            }
        }

        let (active_popup, popup_animating) = if dragging_splitter {
            (None, false)
        } else {
            step_hover_popup(
                &mut self.hover_popup_pane,
                &mut self.hover_popup_rect,
                &base_rects,
                total_rect,
                if popup_active { hover_target_pane } else { None },
                dt,
            )
        };
        if popup_animating {
            ui.ctx().request_repaint();
        }

        let active_idx = self.active_pane.min(panes_len - 1);
        let mt5_connected = self.mt5_connected;
        let server_now_sec = self.current_server_now_sec();
        let shared = PaneRenderShared {
            account_equity,
            symbol_specs: &symbol_specs,
            positions: &self.positions,
            orders: &self.orders,
            history_deals: &self.history_deals,
            alerts: &self.alerts,
            alarm_display: self.alarm_display,
            synced_crosshair: self.shared_crosshair.as_ref(),
            ticks: &self.ticks,
            server_now_sec,
            server_offset: self.news_state.server_offset,
            watchlist: &self.watchlist,
            all_symbols,
            chart_style: self.chart_style,
            renko_brick_size: self.renko_brick_size,
            show_grid: self.show_grid,
            show_volume: self.show_volume,
            indicators: &self.indicators,
            show_trade_lines: self.show_trade_lines,
            show_chart_ohlc: self.show_chart_ohlc,
            show_chart_bid_ask: self.show_chart_bid_ask,
            hide_sensitive_info: self.hide_sensitive_info,
            mt5_connected,
            theme: self.theme,
            pal,
            lang: self.language,
            magnifier_diameter: self.magnifier_diameter,
            favorite_tools: &self.favorite_tools,
            news: self.news_state.show_on_chart.then(|| crate::chart::NewsOverlay {
                items: &self.news_state.items,
                filter: self.news_state.filter,
                now: chrono::Utc::now().timestamp(),
                server_offset: self.news_state.server_offset,
            }),
        };
        for pane in &mut self.panes {
            pane.chart_state.magnifier_diameter = self.magnifier_diameter;
        }
        let mut acts = PaneFrameActions::default();
        // When a drawing tool finishes a shape (or is cancelled) on one pane, its own
        // DrawingManager reverts to Cursor, but every other pane still has the tool
        // armed from the last toolbar-driven propagation. Track that and re-propagate
        // below so clicking on a different chart doesn't immediately start a new
        // drawing with a tool the user already finished using.
        let mut tool_sync: Option<DrawingTool> = None;
        // Each pane keeps its own DrawingManager, so two panes showing the same symbol
        // don't automatically see each other's drawings. Detect when a pane's drawing
        // list for its own symbol changed this frame (add/delete/drag-edit) and mirror
        // that list into every other pane currently showing the same symbol.
        let mut drawing_sync: Option<(String, Vec<ChartDrawing>)> = None;
        let mut pending_sync: Option<(String, Option<crate::drawings::PendingDrawing>)> = None;

        for (pane_idx, &cell_rect) in base_rects.iter().enumerate() {
            if active_popup.is_some_and(|(pi, _)| pi == pane_idx) {
                // Keep a clean recessed slot in the underlying grid while the popup card floats above it.
                ui.painter().rect_filled(cell_rect, 0.0, pal.rail_fill);
                ui.painter().rect_stroke(
                    cell_rect,
                    0.0,
                    Stroke::new(1.0, pal.chart_border),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    cell_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{} • Expanded", self.panes[pane_idx].symbol),
                    egui::FontId::proportional(12.0),
                    pal.muted_fg,
                );
                continue;
            }

            self.panes[pane_idx].last_rect = Some(cell_rect);
            let blocked_by_popup = active_popup.is_some_and(|(_, pr)| {
                pointer_pos.is_some_and(|p| pr.contains(p))
            });
            if !blocked_by_popup
                && !hovering_splitter
                && ui.rect_contains_pointer(cell_rect)
                && ui.input(|i| i.pointer.any_pressed())
            {
                acts.clicked_pane = Some(pane_idx);
            }

            let prev_tool = self.panes[pane_idx].chart_state.drawings.active_tool;
            let prev_pending = self.panes[pane_idx].chart_state.drawings.pending.clone();
            let prev_drawings = self.panes[pane_idx]
                .chart_state
                .drawings
                .drawings_for(&self.panes[pane_idx].symbol)
                .to_vec();
            self.panes[pane_idx]
                .chart_state
                .drawings
                .tool_defaults
                .clone_from(&self.tool_defaults);
            render_chart_pane_cell(
                ui,
                cell_rect,
                pane_idx,
                panes_len,
                pane_idx == active_idx,
                &shared,
                &mut self.panes[pane_idx],
                &mut acts,
            );
            self.tool_defaults
                .clone_from(&self.panes[pane_idx].chart_state.drawings.tool_defaults);
            if self.panes[pane_idx].chart_state.drawings.active_tool != prev_tool {
                tool_sync = Some(self.panes[pane_idx].chart_state.drawings.active_tool);
            }
            if self.panes[pane_idx].chart_state.drawings.pending != prev_pending {
                pending_sync = Some((
                    self.panes[pane_idx].symbol.clone(),
                    self.panes[pane_idx].chart_state.drawings.pending.clone(),
                ));
            }
            let cur_drawings = self.panes[pane_idx]
                .chart_state
                .drawings
                .drawings_for(&self.panes[pane_idx].symbol);
            if cur_drawings != prev_drawings.as_slice() {
                drawing_sync = Some((self.panes[pane_idx].symbol.clone(), cur_drawings.to_vec()));
            }
            if panes_len > 1 {
                let (bw, bcol) = if pane_idx == active_idx {
                    (1.5, pal.accent)
                } else {
                    (1.0, pal.chart_border)
                };
                ui.painter().rect_stroke(
                    cell_rect,
                    0.0,
                    Stroke::new(bw, bcol),
                    egui::StrokeKind::Inside,
                );
            }
        }

        if let Some((pop_idx, pop_rect)) = active_popup {
            self.panes[pop_idx].last_rect = Some(pop_rect);
            let is_active = pop_idx == active_idx;
            let theme = self.theme;
            let prev_pop_tool = self.panes[pop_idx].chart_state.drawings.active_tool;
            let prev_pop_pending = self.panes[pop_idx].chart_state.drawings.pending.clone();
            let prev_pop_drawings = self.panes[pop_idx]
                .chart_state
                .drawings
                .drawings_for(&self.panes[pop_idx].symbol)
                .to_vec();
            let panes_ref = &mut self.panes[pop_idx];
            panes_ref
                .chart_state
                .drawings
                .tool_defaults
                .clone_from(&self.tool_defaults);
            egui::Area::new(popup_area_id)
                .order(egui::Order::Middle)
                .fixed_pos(pop_rect.min)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    ui.set_clip_rect(total_rect);
                    let shadow = egui::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 2,
                        color: Color32::from_black_alpha(if theme.is_dark() { 145 } else { 75 }),
                    };
                    ui.painter()
                        .add(shadow.as_shape(pop_rect, egui::CornerRadius::ZERO));
                    ui.painter().rect_filled(pop_rect, 0.0, pal.panel_fill);

                    if !hovering_splitter
                        && ui.rect_contains_pointer(pop_rect)
                        && ui.input(|i| i.pointer.any_pressed())
                    {
                        acts.clicked_pane = Some(pop_idx);
                    }

                    render_chart_pane_cell(
                        ui,
                        pop_rect,
                        pop_idx,
                        panes_len,
                        is_active,
                        &shared,
                        panes_ref,
                        &mut acts,
                    );

                    ui.painter().rect_stroke(
                        pop_rect,
                        0.0,
                        Stroke::new(2.0, pal.accent),
                        egui::StrokeKind::Inside,
                    );
                    ui.expand_to_include_rect(pop_rect);
                });
            self.tool_defaults
                .clone_from(&self.panes[pop_idx].chart_state.drawings.tool_defaults);
            if self.panes[pop_idx].chart_state.drawings.active_tool != prev_pop_tool {
                tool_sync = Some(self.panes[pop_idx].chart_state.drawings.active_tool);
            }
            if self.panes[pop_idx].chart_state.drawings.pending != prev_pop_pending {
                pending_sync = Some((
                    self.panes[pop_idx].symbol.clone(),
                    self.panes[pop_idx].chart_state.drawings.pending.clone(),
                ));
            }
            let cur_pop_drawings = self.panes[pop_idx]
                .chart_state
                .drawings
                .drawings_for(&self.panes[pop_idx].symbol);
            if cur_pop_drawings != prev_pop_drawings.as_slice() {
                drawing_sync = Some((
                    self.panes[pop_idx].symbol.clone(),
                    cur_pop_drawings.to_vec(),
                ));
            }
        }

        if let Some(tool) = tool_sync {
            for pane in &mut self.panes {
                pane.chart_state.drawings.select_tool(tool);
            }
        }
        if let Some((symbol, pending)) = pending_sync {
            for pane in &mut self.panes {
                if pane.symbol == symbol {
                    pane.chart_state.drawings.pending = pending.clone();
                }
            }
            ui.ctx().request_repaint();
        }
        if let Some((symbol, list)) = drawing_sync {
            let max_id = list.iter().map(|d| d.id).max();
            for pane in &mut self.panes {
                if pane.symbol == symbol {
                    pane.chart_state
                        .drawings
                        .drawings_by_symbol
                        .insert(symbol.clone(), list.clone());
                    if let Some(id) = max_id {
                        pane.chart_state.drawings.observe_external_id(id);
                    }
                    if let Some(sel) = pane.chart_state.drawings.selected_id {
                        if !list.iter().any(|d| d.id == sel) {
                            pane.chart_state.drawings.selected_id = None;
                        }
                    }
                }
            }
        }

        let clicked_pane = acts.clicked_pane;
        let open_settings_pane = acts.open_settings_pane;
        let open_order_pane = acts.open_order_pane;
        let refresh_pane = acts.refresh_pane;
        let frame_crosshair = acts.frame_crosshair;
        let mod_positions = acts.mod_positions;
        let mod_orders = acts.mod_orders;
        let add_alerts = acts.add_alerts;
        let move_alerts = acts.move_alerts;
        let toggle_alerts = acts.toggle_alerts;
        let delete_alerts = acts.delete_alerts;
        let need_more_panes = acts.need_more_panes;
        let magnifier_older_reqs = acts.magnifier_older_reqs;
        let place_setup_orders = acts.place_setup_orders;
        let picked_fav_tool = acts.picked_fav_tool;
        let sym_change = acts.sym_change;
        let tf_change = acts.tf_change;
        let close_pane = acts.close_pane;

        if reset_rows {
            self.chart_row_weights = normalize_split_weights(&[], row_count);
            if !self.chart_hover_mode {
                self.hover_row_weights = self.chart_row_weights.clone();
            }
        }
        if let Some(ri) = reset_col_row {
            if let Some(col_w) = self.chart_col_weights.get_mut(ri) {
                let cols = col_w.len();
                *col_w = normalize_split_weights(&[], cols);
                if !self.chart_hover_mode {
                    if let Some(hcol) = self.hover_col_weights.get_mut(ri) {
                        *hcol = col_w.clone();
                    }
                }
            }
        }
        if let Some(idx) = clicked_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
        }
        if let Some(idx) = open_settings_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
            self.show_settings_modal = true;
        }
        if let Some(idx) = open_order_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
            self.show_order_window = true;
        }
        if let Some(idx) = refresh_pane {
            self.active_pane = idx.min(self.panes.len().saturating_sub(1));
            if self.mt5_connected {
                if let Some(pane) = self.panes.get_mut(self.active_pane) {
                    pane.empty_retry = None;
                    pane.empty_retry_count = 0;
                }
                self.worker.send(&crate::protocol::DriverCommand::SyncState);
                self.multi_bridge.send(crate::multi_account::MultiCommand::RefreshNow);
                self.request_pane_bars(self.active_pane, 0);
            } else {
                if let Some(pane) = self.panes.get_mut(self.active_pane) {
                    pane.bars_error = Some("Restarting MT5 IPC connection...".into());
                    pane.pending_bars_req = None;
                }
                self.worker.request_restart();
            }
        }
        if frame_crosshair != self.shared_crosshair {
            self.shared_crosshair = frame_crosshair;
            ui.ctx().request_repaint();
        }
        for (ticket, sl, tp) in mod_positions {
            self.handle_toolbox_action(crate::toolbox::ToolboxAction::ModifyPosition { ticket, sl, tp });
        }
        for (ticket, price, sl, tp) in mod_orders {
            self.handle_toolbox_action(crate::toolbox::ToolboxAction::ModifyOrder {
                ticket,
                price,
                sl,
                tp,
            });
        }
        for (symbol, value) in add_alerts {
            self.handle_toolbox_action(crate::toolbox::ToolboxAction::AddAlert {
                symbol,
                value,
                note: String::new(),
            });
        }
        for (id, value) in move_alerts {
            self.handle_toolbox_action(crate::toolbox::ToolboxAction::MoveAlert { id, value });
        }
        for id in toggle_alerts {
            self.handle_toolbox_action(crate::toolbox::ToolboxAction::ToggleAlert(id));
        }
        for id in delete_alerts {
            self.handle_toolbox_action(crate::toolbox::ToolboxAction::DeleteAlert(id));
        }
        for (symbol, side, lots) in acts.quick_orders {
            let kind = crate::config::OrderKind::Market;
            self.route_order(symbol, side, kind, lots, 0.0, 0.0, 0.0);
        }
        for planned in place_setup_orders {
            let kind = match planned.order_kind.to_uppercase().as_str() {
                "LIMIT" => crate::config::OrderKind::Limit,
                "STOP" => crate::config::OrderKind::Stop,
                _ => crate::config::OrderKind::Market,
            };
            self.route_order(
                planned.symbol,
                planned.side,
                kind,
                planned.volume,
                planned.price,
                planned.sl,
                planned.tp,
            );
        }
        for idx in need_more_panes {
            if let Some(pane) = self.panes.get_mut(idx) {
                if !pane.loading_history
                    && pane.has_more_history
                    && pane.bars.len() > 10
                    && pane.last_history_req_at.elapsed() >= Duration::from_millis(350)
                {
                    pane.last_history_req_at = Instant::now();
                    pane.loading_history = true;
                    let start_pos = pane.bars.len().saturating_sub(10) as u32;
                    self.request_pane_bars(idx, start_pos);
                }
            }
        }
        if let Some(tool) = picked_fav_tool {
            for pane in &mut self.panes {
                pane.chart_state.drawings.select_tool(tool);
            }
        }
        for idx in acts.magnifier_on_panes {
            self.request_magnifier_bars(idx);
        }
        for (idx, ts) in magnifier_older_reqs {
            self.request_older_magnifier_bars(idx, ts);
        }
        if let Some(new_d) = self
            .panes
            .iter()
            .find_map(|p| {
                ((p.chart_state.magnifier_diameter - self.magnifier_diameter).abs() > 0.1)
                    .then_some(p.chart_state.magnifier_diameter)
            })
        {
            self.magnifier_diameter = new_d.clamp(140.0, 520.0);
            for pane in &mut self.panes {
                pane.chart_state.magnifier_diameter = self.magnifier_diameter;
            }
        }

        // Fire any pending gap-retry re-fetches (see DriverEvent::Bars in
        // events.rs) whose delay has elapsed. A historical retry recomputes
        // start_pos fresh from the pane's current bar count (mirroring the
        // need_more_panes request above) rather than reusing the original
        // request's value, since new live bars arriving in the meantime
        // shift what a given start_pos position actually refers to.
        let now = Instant::now();
        let gap_retries_due: Vec<(usize, u32)> = self
            .panes
            .iter()
            .enumerate()
            .filter_map(|(idx, pane)| {
                pane.gap_retry
                    .filter(|(deadline, _)| now >= *deadline)
                    .map(|(_, is_historical)| {
                        let start_pos = if is_historical {
                            pane.bars.len().saturating_sub(10) as u32
                        } else {
                            0
                        };
                        (idx, start_pos)
                    })
            })
            .collect();
        for (idx, start_pos) in gap_retries_due {
            if let Some(pane) = self.panes.get_mut(idx) {
                pane.gap_retry = None;
                pane.loading_history = true;
            }
            self.request_pane_bars(idx, start_pos);
        }

        // Auto-retry empty panes after MT5 startup until initial bars arrive.
        if self.mt5_connected {
            let mut empty_retries_due = Vec::new();
            let mut waiting_empty_retry = false;
            for (idx, pane) in self.panes.iter_mut().enumerate() {
                if !pane.bars.is_empty() {
                    pane.empty_retry = None;
                    pane.empty_retry_count = 0;
                    continue;
                }
                if let Some(deadline) = pane.empty_retry {
                    if now >= deadline {
                        pane.empty_retry = None;
                        empty_retries_due.push(idx);
                    } else {
                        waiting_empty_retry = true;
                    }
                } else if pane.pending_bars_req.is_none()
                    && pane.empty_retry_count < super::pane::MAX_EMPTY_RETRIES
                {
                    pane.empty_retry_count += 1;
                    empty_retries_due.push(idx);
                }
            }
            for idx in empty_retries_due {
                self.request_pane_bars(idx, 0);
            }
            if waiting_empty_retry {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        }

        if let Some((idx, sym)) = sym_change {
            let tf = self.panes.get(idx).map(|p| p.timeframe).unwrap_or(Timeframe::M15);
            self.set_pane_symbol_or_tf(idx, sym, tf);
        } else if let Some((idx, tf)) = tf_change {
            if let Some(sym) = self.panes.get(idx).map(|p| p.symbol.clone()) {
                self.set_pane_symbol_or_tf(idx, sym, tf);
            }
        } else if let Some(idx) = close_pane {
            self.close_chart_pane(idx);
        }
    }
}

fn resolve_hovered_pane(
    chart_hover_mode: bool,
    panes: &[ChartPane],
    panes_len: usize,
    total_rect: egui::Rect,
    pointer_pos: Option<egui::Pos2>,
    last_hovered: Option<usize>,
    deadzone_px: f32,
    dragging_splitter: bool,
    popup_open: bool,
    dragging_any: bool,
) -> Option<usize> {
    if !chart_hover_mode || panes_len <= 1 || dragging_splitter {
        return None;
    }
    if popup_open || dragging_any {
        return last_hovered.filter(|&i| i < panes_len);
    }
    let pos = pointer_pos?;
    if !total_rect.contains(pos) {
        return None;
    }
    let deadzone = deadzone_px.clamp(0.0, 50.0);
    let kept_prev = last_hovered.filter(|&i| {
        panes
            .get(i)
            .and_then(|p| p.last_rect)
            .is_some_and(|r| r.expand(deadzone).contains(pos))
    });
    kept_prev
        .or_else(|| {
            panes[..panes_len]
                .iter()
                .position(|p| p.last_rect.is_some_and(|r| r.contains(pos)))
        })
        .or_else(|| last_hovered.filter(|&i| i < panes_len))
}

fn pane_row_col(row_counts: &[usize], pane_idx: usize) -> Option<(usize, usize)> {
    let mut offset = 0usize;
    for (row_i, &cols) in row_counts.iter().enumerate() {
        let col_count = cols.max(1);
        if pane_idx < offset + col_count {
            return Some((row_i, pane_idx - offset));
        }
        offset += col_count;
    }
    None
}

fn build_hover_target_weights(
    base_rows: &[f32],
    base_cols: &[Vec<f32>],
    hovered_rc: Option<(usize, usize)>,
) -> (Vec<f32>, Vec<Vec<f32>>) {
    let mut target_rows = normalize_split_weights(base_rows, base_rows.len());
    let mut target_cols: Vec<Vec<f32>> = base_cols
        .iter()
        .map(|row| normalize_split_weights(row, row.len()))
        .collect();

    if let Some((hr, hc)) = hovered_rc {
        if target_rows.len() > 1 && hr < target_rows.len() {
            let row_boost = if target_rows.len() == 2 { 2.05 } else { 2.35 };
            target_rows[hr] *= row_boost;
            target_rows = normalize_split_weights(&target_rows, target_rows.len());
        }
        if let Some(row_c) = target_cols.get_mut(hr) {
            let col_count = row_c.len();
            if col_count > 1 && hc < col_count {
                let col_boost = 1.85 + 0.25 * (col_count.saturating_sub(2) as f32);
                row_c[hc] *= col_boost;
                *row_c = normalize_split_weights(row_c, col_count);
            }
        }
    }
    (target_rows, target_cols)
}

fn damp_weight_vec(cur: &mut Vec<f32>, target: &[f32], alpha: f32) -> bool {
    if cur.len() != target.len() {
        *cur = target.to_vec();
        return false;
    }
    let mut animating = false;
    for (c, &t) in cur.iter_mut().zip(target.iter()) {
        let diff = t - *c;
        if diff.abs() <= 0.002 {
            *c = t;
        } else {
            *c += diff * alpha;
            animating = true;
        }
    }
    animating
}

#[allow(clippy::too_many_arguments)]
fn step_hover_weights(
    cur_rows: &mut Vec<f32>,
    cur_cols: &mut Vec<Vec<f32>>,
    base_rows: &[f32],
    base_cols: &[Vec<f32>],
    row_counts: &[usize],
    hovered_pane: Option<usize>,
    enabled: bool,
    dt: f32,
) -> bool {
    let hovered_rc = if enabled {
        hovered_pane.and_then(|idx| pane_row_col(row_counts, idx))
    } else {
        None
    };
    let (target_rows, target_cols) =
        build_hover_target_weights(base_rows, base_cols, hovered_rc);

    // Fast, responsive exponential easing (~120-160ms full settle at 20/s).
    let speed = 20.0_f32;
    let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();

    let mut animating = damp_weight_vec(cur_rows, &target_rows, alpha);
    if cur_cols.len() != target_cols.len() {
        *cur_cols = target_cols;
    } else {
        for (c_row, t_row) in cur_cols.iter_mut().zip(target_cols.iter()) {
            if damp_weight_vec(c_row, t_row, alpha) {
                animating = true;
            }
        }
    }
    animating
}

#[allow(clippy::too_many_arguments)]
fn render_chart_pane_cell(
    ui: &mut egui::Ui,
    cell_rect: egui::Rect,
    pane_idx: usize,
    panes_len: usize,
    is_active: bool,
    shared: &PaneRenderShared<'_>,
    pane: &mut ChartPane,
    acts: &mut PaneFrameActions,
) {
    let pal = shared.pal;
    let pane_id = pane.id;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(cell_rect)
            .id_salt(("chart_pane", pane_id)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(cell_rect));
            ui.spacing_mut().item_spacing.y = 0.0;

            let header_w = cell_rect.width().max(1.0);
            let header_resp = egui::Frame::NONE
                .fill(pal.rail_fill)
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_min_size(
                        cell_rect.min,
                        Vec2::new(header_w, 28.0),
                    )));
                    ui.set_min_size(Vec2::new((header_w - 12.0).max(1.0), 22.0));
                    ui.set_max_width((header_w - 12.0).max(1.0));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if panes_len > 1 {
                            let badge = RichText::new(format!("#{}", pane_idx + 1))
                                .small()
                                .strong()
                                .color(if is_active { pal.accent } else { pal.muted_fg });
                            if ui.selectable_label(is_active, badge).clicked() {
                                acts.clicked_pane = Some(pane_idx);
                            }
                        }

                        let sym_combo = egui::ComboBox::from_id_salt(("pane_sym", pane_id))
                            .selected_text(RichText::new(&pane.symbol).strong())
                            .width(88.0)
                            .show_ui(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut pane.symbol_filter)
                                        .hint_text(crate::i18n::chart_search_ticker_hint(shared.lang))
                                        .desired_width(150.0),
                                );
                                let q = pane.symbol_filter.trim().to_lowercase();
                                ui.separator();
                                egui::ScrollArea::vertical()
                                    .id_salt(("pane_sym_scroll", pane_id))
                                    .max_height(230.0)
                                    .show(ui, |ui| {
                                        let mut had_wl = false;
                                        for s in shared.watchlist {
                                            if !q.is_empty() && !s.to_lowercase().contains(&q) {
                                                continue;
                                            }
                                            had_wl = true;
                                            if ui.selectable_label(pane.symbol == *s, s).clicked() {
                                                acts.sym_change = Some((pane_idx, s.clone()));
                                                pane.symbol_filter.clear();
                                                ui.close();
                                            }
                                        }
                                        let mut sep_drawn = false;
                                        for s in shared.all_symbols {
                                            if shared.watchlist.contains(s) {
                                                continue;
                                            }
                                            if !q.is_empty() && !s.to_lowercase().contains(&q) {
                                                continue;
                                            }
                                            if had_wl && !sep_drawn {
                                                ui.separator();
                                                sep_drawn = true;
                                            }
                                            if ui.selectable_label(pane.symbol == *s, s).clicked() {
                                                acts.sym_change = Some((pane_idx, s.clone()));
                                                pane.symbol_filter.clear();
                                                ui.close();
                                            }
                                        }
                                    });
                            });
                        if sym_combo.response.clicked() {
                            acts.clicked_pane = Some(pane_idx);
                        }

                        let tf_combo = egui::ComboBox::from_id_salt(("pane_tf", pane_id))
                            .selected_text(pane.timeframe.short_label())
                            .width(50.0)
                            .show_ui(ui, |ui| {
                                for tf in Timeframe::ALL {
                                    if ui
                                        .selectable_label(pane.timeframe == tf, tf.short_label())
                                        .clicked()
                                    {
                                        acts.tf_change = Some((pane_idx, tf));
                                        ui.close();
                                    }
                                }
                            });
                        if tf_combo.response.clicked() {
                            acts.clicked_pane = Some(pane_idx);
                        }

                        let quick = &mut pane.chart_state.quick_order;
                        if crate::chart::quick_order_toggle(ui, quick, shared.lang).clicked() {
                            acts.clicked_pane = Some(pane_idx);
                        }

                        // OHLCV + bid/ask/spread, right next to the ticker/timeframe
                        // selectors (same row) instead of floating separately over
                        // the candles.
                        let d = pane.digits;
                        let mut info = String::new();
                        if shared.show_chart_ohlc {
                            if let Some(b) = pane.bars.last() {
                                info.push_str(&format!(
                                    "O {:.d$}  H {:.d$}  L {:.d$}  C {:.d$}  V {}",
                                    b.open, b.high, b.low, b.close, b.volume
                                ));
                            }
                        }
                        if shared.show_chart_bid_ask {
                            if let Some(t) = shared.ticks.get(&pane.symbol).filter(|t| t.ask > 0.0 && t.bid > 0.0) {
                                let pts = ((t.ask - t.bid) * 10.0_f64.powi(d as i32)).round() as i64;
                                if !info.is_empty() {
                                    info.push_str("   ");
                                }
                                info.push_str(&format!("Bid {:.d$}  Ask {:.d$}  Spread {pts} pts", t.bid, t.ask));
                            }
                        }
                        if pane.loading_history {
                            if !info.is_empty() {
                                info.push_str("   ");
                            }
                            info.push_str(crate::i18n::chart_loading_history_badge(shared.lang));
                        }
                        if !info.is_empty() {
                            let reserve_close = if panes_len > 1 { 24.0 } else { 0.0 };
                            let info_w = (ui.available_width() - reserve_close).max(0.0);
                            if info_w > 12.0 {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(info_w, 18.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(info)
                                                    .monospace()
                                                    .size(12.5)
                                                    .color(pal.muted_fg),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                            }
                        }

                        if panes_len > 1 {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if crate::ui_icons::small_icon_button(
                                        ui,
                                        crate::ui_icons::UiIcon::Close,
                                        11.0,
                                        ui.visuals().text_color(),
                                    )
                                    .on_hover_text(crate::i18n::chart_close_section_hover(shared.lang))
                                    .clicked()
                                    {
                                        acts.close_pane = Some(pane_idx);
                                    }
                                },
                            );
                        }
                    });
                })
                .response;

            ui.painter().line_segment(
                [
                    egui::Pos2::new(cell_rect.min.x, header_resp.rect.max.y),
                    egui::Pos2::new(cell_rect.max.x, header_resp.rect.max.y),
                ],
                Stroke::new(1.0, pal.chart_border),
            );

            let timed_out_empty = pane.bars.is_empty()
                && pane
                    .pending_bars_req
                    .as_ref()
                    .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(6));
            let timeout_msg;
            let empty_status = if let Some(err) = pane.bars_error.as_deref() {
                Some(err)
            } else if timed_out_empty {
                timeout_msg = crate::i18n::chart_timed_out_loading(
                    shared.lang,
                    &pane.symbol,
                    &pane.timeframe.short_label(),
                );
                Some(timeout_msg.as_str())
            } else {
                None
            };
            let can_retry = pane.bars_error.is_some() || timed_out_empty || !shared.mt5_connected;
            let setup_spec = shared.symbol_specs.get(&pane.symbol).copied().unwrap_or_default();

            let chart_rect = egui::Rect::from_min_max(
                egui::Pos2::new(cell_rect.min.x, header_resp.rect.max.y),
                egui::Pos2::new(cell_rect.max.x, cell_rect.max.y.max(header_resp.rect.max.y + 1.0)),
            );
            let chart_out = ui
                .scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(chart_rect)
                        .id_salt(("chart_body", pane_id)),
                    |ui| {
                        render_chart(
                            ui,
                            &mut pane.chart_state,
                            ChartParams {
                                pane_id,
                                is_active,
                                symbol: &pane.symbol,
                                timeframe: pane.timeframe,
                                digits: pane.digits,
                                bars: &pane.bars,
                                latest_tick: shared.ticks.get(&pane.symbol),
                                server_now_sec: shared.server_now_sec,
                                server_offset: shared.server_offset,
                                positions: shared.positions,
                                orders: shared.orders,
                                history_deals: shared.history_deals,
                                alerts: shared.alerts,
                                alarm_display: shared.alarm_display,
                                synced_crosshair: shared.synced_crosshair,
                                chart_style: shared.chart_style,
                                renko_brick_size: shared.renko_brick_size,
                                show_grid: shared.show_grid,
                                show_volume: shared.show_volume,
                                indicators: shared.indicators,
                                show_trade_lines: shared.show_trade_lines,
                                hide_sensitive_info: shared.hide_sensitive_info,
                                empty_status,
                                can_retry,
                                theme: shared.theme,
                                palette: *shared.pal,
                                magnifier_bars: &pane.magnifier_bars,
                                magnifier_timeframe: pane.magnifier_timeframe,
                                magnifier_loading: pane.magnifier_loading,
                                magnifier_diameter: shared.magnifier_diameter,
                                favorite_tools: shared.favorite_tools,
                                account_equity: shared.account_equity,
                                setup_tick_value: setup_spec.tick_value,
                                setup_tick_size: setup_spec.tick_size,
                                setup_volume_min: setup_spec.volume_min,
                                setup_volume_max: setup_spec.volume_max,
                                setup_volume_step: setup_spec.volume_step,
                                lang: shared.lang,
                                news: shared.news,
                            },
                        )
                    },
                )
                .inner;

            if let Some((ticket, sl, tp)) = chart_out.modify_position {
                acts.mod_positions.push((ticket, sl, tp));
            }
            if let Some((ticket, price, sl, tp)) = chart_out.modify_order {
                acts.mod_orders.push((ticket, price, sl, tp));
            }
            if let Some(ch) = chart_out.hovered_crosshair {
                acts.frame_crosshair = Some(ch);
            }
            if let Some(price) = chart_out.add_alert {
                acts.add_alerts.push((pane.symbol.clone(), price));
            }
            if let Some((id, value)) = chart_out.move_alert {
                acts.move_alerts.push((id, value));
            }
            if let Some(id) = chart_out.toggle_alert {
                acts.toggle_alerts.push(id);
            }
            if let Some(id) = chart_out.delete_alert {
                acts.delete_alerts.push(id);
            }
            if chart_out.open_settings {
                acts.open_settings_pane = Some(pane_idx);
            }
            if chart_out.open_order_ticket {
                acts.open_order_pane = Some(pane_idx);
            }
            if let Some((side, lots)) = chart_out.quick_order {
                acts.quick_orders.push((pane.symbol.clone(), side, lots));
            }
            if chart_out.refresh_chart {
                acts.refresh_pane = Some(pane_idx);
            }
            if chart_out.need_more {
                acts.need_more_panes.push(pane_idx);
            }
            if chart_out.magnifier_turned_on {
                acts.magnifier_on_panes.push(pane_idx);
            }
            if let Some(ts) = chart_out.magnifier_need_older_ts {
                acts.magnifier_older_reqs.push((pane_idx, ts));
            }
            if !chart_out.place_setup_orders.is_empty() {
                acts.place_setup_orders.extend(chart_out.place_setup_orders);
            }
            if let Some(tool) = chart_out.selected_favorite_tool {
                acts.picked_fav_tool = Some(tool);
            }
        },
    );
}

fn target_popup_rect(base_rect: egui::Rect, total_rect: egui::Rect) -> egui::Rect {
    let bounds = if total_rect.width() > 16.0 && total_rect.height() > 16.0 {
        total_rect.shrink(4.0)
    } else {
        total_rect
    };
    let bw = bounds.width().max(40.0);
    let bh = bounds.height().max(40.0);

    let target_w = (base_rect.width() * 1.70)
        .clamp((bw * 0.62).min(bw), (bw * 0.80).max(base_rect.width()))
        .min(bw);
    let target_h = (base_rect.height() * 1.55)
        .clamp((bh * 0.72).min(bh), (bh * 0.86).max(base_rect.height()))
        .min(bh);

    let cx = base_rect.center().x;
    let cy = base_rect.center().y;
    let min_x = (cx - target_w * 0.5).clamp(bounds.min.x, (bounds.max.x - target_w).max(bounds.min.x));
    let min_y = (cy - target_h * 0.5).clamp(bounds.min.y, (bounds.max.y - target_h).max(bounds.min.y));

    egui::Rect::from_min_size(
        egui::Pos2::new(min_x, min_y),
        egui::Vec2::new(target_w, target_h),
    )
}

fn damp_rect_toward(cur: &mut egui::Rect, target: egui::Rect, alpha: f32) -> bool {
    let edges = [
        (&mut cur.min.x, target.min.x),
        (&mut cur.min.y, target.min.y),
        (&mut cur.max.x, target.max.x),
        (&mut cur.max.y, target.max.y),
    ];
    let mut animating = false;
    for (c, t) in edges {
        let diff = t - *c;
        if diff.abs() <= 0.75 {
            *c = t;
        } else {
            *c += diff * alpha;
            animating = true;
        }
    }
    animating
}

fn step_hover_popup(
    popup_pane: &mut Option<usize>,
    popup_rect: &mut Option<egui::Rect>,
    base_rects: &[egui::Rect],
    total_rect: egui::Rect,
    target_pane: Option<usize>,
    dt: f32,
) -> (Option<(usize, egui::Rect)>, bool) {
    let speed = 22.0_f32;
    let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();

    if let Some(target_idx) = target_pane.filter(|&i| i < base_rects.len()) {
        let base_r = base_rects[target_idx];
        let target_r = target_popup_rect(base_r, total_rect);
        let mut cur_r = if *popup_pane == Some(target_idx) {
            popup_rect.unwrap_or(base_r)
        } else {
            base_r
        };
        let animating = damp_rect_toward(&mut cur_r, target_r, alpha);
        *popup_pane = Some(target_idx);
        *popup_rect = Some(cur_r);
        return (Some((target_idx, cur_r)), animating);
    }

    if let Some(prev_idx) = *popup_pane {
        if prev_idx < base_rects.len() {
            if let Some(mut cur_r) = *popup_rect {
                let base_r = base_rects[prev_idx];
                if damp_rect_toward(&mut cur_r, base_r, alpha) {
                    *popup_rect = Some(cur_r);
                    return (Some((prev_idx, cur_r)), true);
                }
            }
        }
    }

    *popup_pane = None;
    *popup_rect = None;
    (None, false)
}

const TAB_GAP: f32 = 1.0;
/// Horizontal text padding per side at scale 1.0.
const TAB_PAD_X: f32 = 6.0;

pub(super) struct TabDims {
    pub(super) height: f32,
    font: f32,
    /// Relative to the default 20 pt tab; scales horizontal padding and caps.
    scale: f32,
}

/// Chart tab metrics for the "Size" setting.
/// Height grows slower than width so the smallest size stays readable.
pub(super) fn tab_dims(tab_size: f32) -> TabDims {
    let height = (12.0 + tab_size / 15.0).round();
    TabDims {
        height,
        font: (height * 1.15).round() / 2.0,
        scale: height / 20.0,
    }
}

/// Hugs the name, capped so one long name cannot take over the bar.
fn tab_width(text_w: f32, dims: &TabDims) -> f32 {
    text_w.min(220.0 * dims.scale) + 2.0 * TAB_PAD_X * dims.scale
}

#[cfg(test)]
mod tab_dims_tests {
    use super::{tab_dims, tab_width};

    #[test]
    fn width_hugs_text_and_caps_long_names() {
        let m = tab_dims(120.0);
        assert_eq!(tab_width(40.0, &m), 52.0);
        assert_eq!(tab_width(999.0, &m), 232.0);
    }

    #[test]
    fn height_and_font_scale_with_tab_size() {
        let [s, m, l] = [60.0, 120.0, 240.0].map(tab_dims);
        assert_eq!((s.height, m.height, l.height), (16.0, 20.0, 28.0));
        assert_eq!((s.font, m.font, l.font), (9.0, 11.5, 16.0));
        assert_eq!(m.scale, 1.0);
    }
}

#[cfg(test)]
mod hover_tests {
    use super::*;
    use crate::drawings::DrawingGeometry;

    #[test]
    fn drawing_added_on_one_pane_propagates_to_other_pane_same_symbol() {
        let mut pane_a = ChartPane::new(1, "EURUSD".to_string(), Timeframe::M15);
        let pane_b = ChartPane::new(2, "EURUSD".to_string(), Timeframe::H1);

        // Nothing drawn yet on either pane.
        assert!(pane_a.chart_state.drawings.drawings_for("EURUSD").is_empty());
        assert!(pane_b.chart_state.drawings.drawings_for("EURUSD").is_empty());

        // Simulate what render_chart's click-handling does when a horizontal line is placed.
        let prev = pane_a.chart_state.drawings.drawings_for(&pane_a.symbol).to_vec();
        let id = pane_a.chart_state.drawings.alloc_id();
        pane_a.chart_state.drawings.add_drawing(
            "EURUSD",
            ChartDrawing::new(
                id,
                DrawingTool::HorizontalLine.color(),
                DrawingGeometry::HorizontalLine { price: 1.2345 },
            ),
        );
        let cur = pane_a.chart_state.drawings.drawings_for(&pane_a.symbol);
        assert_ne!(cur, prev.as_slice(), "drawing list must change after add_drawing");

        // Mirror render_chart_grid_panel's post-loop propagation exactly.
        let symbol = pane_a.symbol.clone();
        let list = cur.to_vec();
        let mut panes = vec![pane_a, pane_b];
        for pane in &mut panes {
            if pane.symbol == symbol {
                pane.chart_state
                    .drawings
                    .drawings_by_symbol
                    .insert(symbol.clone(), list.clone());
            }
        }

        let synced = panes[1].chart_state.drawings.drawings_for("EURUSD");
        assert_eq!(synced.len(), 1, "pane B should now see pane A's drawing");
        assert!(matches!(
            synced[0].geometry,
            DrawingGeometry::HorizontalLine { price } if (price - 1.2345).abs() < 1e-9
        ));
    }

    #[test]
    fn pane_row_col_maps_asymmetrical_layouts() {
        let rows = [1, 2]; // ThreeLeftTwo / ThreeTopTwo style
        assert_eq!(pane_row_col(&rows, 0), Some((0, 0)));
        assert_eq!(pane_row_col(&rows, 1), Some((1, 0)));
        assert_eq!(pane_row_col(&rows, 2), Some((1, 1)));
        assert_eq!(pane_row_col(&rows, 3), None);
    }

    #[test]
    fn hover_weights_expand_active_pane_quickly_and_restore_when_unhovered() {
        let base_rows = vec![0.5, 0.5];
        let base_cols = vec![vec![0.5, 0.5], vec![0.5, 0.5]];
        let row_counts = [2, 2];

        let mut cur_rows = base_rows.clone();
        let mut cur_cols = base_cols.clone();

        // Step a few 16ms frames hovering pane 2 (row 1, col 0)
        let mut still_moving = false;
        for _ in 0..8 {
            still_moving = step_hover_weights(
                &mut cur_rows,
                &mut cur_cols,
                &base_rows,
                &base_cols,
                &row_counts,
                Some(2),
                true,
                0.016,
            );
        }
        assert!(still_moving || cur_rows[1] > 0.6);
        assert!(cur_rows[1] > cur_rows[0] * 1.6);
        assert!(cur_cols[1][0] > cur_cols[1][1] * 1.5);
        // Unhovered row keeps balanced column proportions
        assert!((cur_cols[0][0] - cur_cols[0][1]).abs() < 1e-4);

        // Settle completely inside ~250ms
        for _ in 0..15 {
            still_moving = step_hover_weights(
                &mut cur_rows,
                &mut cur_cols,
                &base_rows,
                &base_cols,
                &row_counts,
                Some(2),
                true,
                0.016,
            );
        }
        assert!(!still_moving);

        // Moving mouse off charts smoothly restores base equal weights
        for _ in 0..25 {
            still_moving = step_hover_weights(
                &mut cur_rows,
                &mut cur_cols,
                &base_rows,
                &base_cols,
                &row_counts,
                None,
                true,
                0.016,
            );
        }
        assert!(!still_moving);
        assert!((cur_rows[0] - 0.5).abs() < 1e-4);
        assert!((cur_rows[1] - 0.5).abs() < 1e-4);
        assert!((cur_cols[1][0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn popup_hover_mode_grows_card_without_modifying_grid_and_clamps_in_bounds() {
        let total = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1200.0, 600.0));
        let base_rects = vec![
            egui::Rect::from_min_max(egui::Pos2::new(0.0, 0.0), egui::Pos2::new(296.0, 297.0)),
            egui::Rect::from_min_max(egui::Pos2::new(301.0, 0.0), egui::Pos2::new(597.0, 297.0)),
        ];

        let mut popup_pane = None;
        let mut popup_rect = None;

        for _ in 0..8 {
            let (active, _) = step_hover_popup(
                &mut popup_pane,
                &mut popup_rect,
                &base_rects,
                total,
                Some(0),
                0.016,
            );
            let (idx, r) = active.expect("popup pane should be active");
            assert_eq!(idx, 0);
            assert!(r.width() > base_rects[0].width());
            assert!(r.height() > base_rects[0].height());
            assert!(r.min.x >= total.min.x && r.max.x <= total.max.x);
            assert!(r.min.y >= total.min.y && r.max.y <= total.max.y);
        }

        for _ in 0..20 {
            step_hover_popup(&mut popup_pane, &mut popup_rect, &base_rects, total, Some(0), 0.016);
        }
        let settled = popup_rect.expect("settled popup rect");
        assert!(settled.min.x >= total.min.x + 3.9 && settled.max.x <= total.max.x - 3.9);
        assert!(settled.min.y >= total.min.y + 3.9 && settled.max.y <= total.max.y - 3.9);

        // Moving cursor off returns smoothly back to grid slot and clears overlay
        for _ in 0..25 {
            step_hover_popup(&mut popup_pane, &mut popup_rect, &base_rects, total, None, 0.016);
        }
        assert!(popup_pane.is_none());
        assert!(popup_rect.is_none());
    }
}
