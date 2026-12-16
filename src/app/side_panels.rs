use std::fs;
use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

use crate::drawings::{DrawingGeometry, DrawingTool};
use crate::i18n::{
    add_symbol_btn, alarm_hits_line, drawing_tool_label, remove_from_watchlist_hover,
    remove_symbol_item, watchlist_row_hover, Language,
};
use crate::indicators::infer_digits;
use crate::theme::ThemePalette;
use crate::toolbox::{AlertCondition, PriceAlert, ToolboxAction};

use super::AdvancedMetaApp;

pub(super) const DEFAULT_WATCHLIST: [&str; 5] = ["EURUSD", "GBPUSD", "USDJPY", "XAUUSD", "BTCUSD"];

fn alerts_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("alerts.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_alerts.json")
}

pub(super) fn load_alerts() -> Vec<PriceAlert> {
    let path = alerts_file_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub(super) fn save_alerts(alerts: &[PriceAlert]) {
    if let Ok(json) = serde_json::to_string_pretty(alerts) {
        crate::config::WorkspaceConfig::save_json_to_path(&json, &alerts_file_path());
    }
}

fn watchlist_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("watchlist.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_watchlist.json")
}

pub(super) fn load_watchlist() -> Vec<String> {
    let path = watchlist_file_path();
    if let Ok(s) = fs::read_to_string(path) {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&s) {
            return list;
        }
    }
    DEFAULT_WATCHLIST.iter().map(|s| (*s).to_string()).collect()
}

fn save_watchlist(watchlist: &[String]) {
    if let Ok(json) = serde_json::to_string_pretty(watchlist) {
        crate::config::WorkspaceConfig::save_json_to_path(&json, &watchlist_file_path());
    }
}

impl AdvancedMetaApp {
    pub(super) fn add_watchlist_symbol(&mut self, sym: String) {
        if !sym.is_empty() && !self.watchlist.contains(&sym) {
            self.watchlist.push(sym);
            save_watchlist(&self.watchlist);
            self.sync_subscriptions();
        }
    }

    pub(super) fn remove_watchlist_symbol(&mut self, sym: &str) {
        let before = self.watchlist.len();
        self.watchlist.retain(|s| s != sym);
        if self.watchlist.len() != before {
            save_watchlist(&self.watchlist);
            self.sync_subscriptions();
            if self.active_symbol() == sym {
                if let Some(next_sym) = self.watchlist.first().cloned() {
                    let tf = self.active_timeframe();
                    self.switch_symbol_or_tf(next_sym, tf);
                }
            }
        }
    }

    pub(super) fn render_right_watchlist(&mut self, ui: &mut egui::Ui) {
        let lang = self.language;
        let s = self.s();
        let filter_resp = ui.add(
            egui::TextEdit::singleline(&mut self.watchlist_filter)
                .hint_text(s.watchlist.filter_hint)
                .desired_width(f32::INFINITY),
        );
        if self.focus_watchlist_filter {
            filter_resp.request_focus();
            self.focus_watchlist_filter = false;
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 28.0).max(20.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.custom_symbol_input)
                    .hint_text(s.watchlist.add_hint)
                    .desired_width(w),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("+").clicked() || enter {
                let sym = self.custom_symbol_input.trim().to_uppercase();
                if !sym.is_empty() {
                    self.add_watchlist_symbol(sym.clone());
                    self.custom_symbol_input.clear();
                    let tf = self.active_timeframe();
                    self.switch_symbol_or_tf(sym, tf);
                }
            }
        });
        ui.separator();

        let pal = ThemePalette::for_theme(self.theme);
        let q = self.watchlist_filter.trim().to_lowercase();
        let mut select_sym: Option<String> = None;
        let mut remove_sym: Option<String> = None;
        let mut add_and_select: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("right_watchlist_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                if self.watchlist.is_empty() {
                    ui.weak(s.watchlist.empty_hint);
                }
                for sym in &self.watchlist {
                    if !q.is_empty() && !sym.to_lowercase().contains(&q) {
                        continue;
                    }
                    let d = infer_digits(sym, None);
                    let tk = self.ticks.get(sym);
                    let bid = tk
                        .map(|t| format!("{:.d$}", t.bid))
                        .unwrap_or_else(|| "—".into());
                    let ask = tk
                        .map(|t| format!("{:.d$}", t.ask))
                        .unwrap_or_else(|| "—".into());
                    let is_active = *sym == self.active_symbol();

                    let row_w = ui.available_width().max(1.0);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::hover());
                    let row_hovered = ui.rect_contains_pointer(rect);
                    let show_del = row_hovered && row_w > 54.0;
                    let del_rect = egui::Rect::from_center_size(
                        egui::Pos2::new(rect.right() - 12.0, rect.center().y),
                        Vec2::splat(16.0),
                    );
                    let main_rect = if show_del {
                        egui::Rect::from_min_max(
                            rect.min,
                            egui::Pos2::new(del_rect.left() - 2.0, rect.max.y),
                        )
                    } else {
                        rect
                    };
                    let row_resp = ui.interact(
                        main_rect,
                        ui.scope_id().with(("wl_row", sym.as_str())),
                        egui::Sense::click(),
                    );

                    if is_active {
                        ui.painter()
                            .rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                    } else if row_hovered {
                        ui.painter()
                            .rect_filled(rect, 3.0, ui.visuals().widgets.hovered.bg_fill);
                    }

                    let inner = if show_del {
                        egui::Rect::from_min_max(
                            egui::Pos2::new(rect.left() + 6.0, rect.top()),
                            egui::Pos2::new((del_rect.left() - 4.0).max(rect.left() + 6.0), rect.bottom()),
                        )
                    } else {
                        rect.shrink2(Vec2::new(6.0, 0.0))
                    };
                    if inner.width() > 2.0 {
                        let sym_font = egui::FontId::monospace(11.5);
                        let quote_font = egui::FontId::monospace(11.0);
                        let sym_col = if is_active {
                            ui.visuals().strong_text_color()
                        } else {
                            ui.visuals().text_color()
                        };
                        let quote_col = if is_active {
                            ui.visuals().strong_text_color()
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        let quote_str = format!("{bid} / {ask}");

                        let (sym_galley, quote_galley) = ui.fonts_mut(|f| {
                            (
                                f.layout_no_wrap(sym.clone(), sym_font, sym_col),
                                f.layout_no_wrap(quote_str, quote_font, quote_col),
                            )
                        });
                        let sym_w = sym_galley.size().x;
                        let quote_w = quote_galley.size().x;
                        let cy = inner.center().y;

                        let sym_pos = egui::Pos2::new(inner.left(), cy - 0.5 * sym_galley.size().y);
                        ui.painter()
                            .with_clip_rect(inner)
                            .galley(sym_pos, sym_galley, sym_col);

                        let quote_min_x = inner.left() + sym_w + 8.0;
                        if quote_min_x < inner.right() {
                            let quote_clip = egui::Rect::from_min_max(
                                egui::Pos2::new(quote_min_x, inner.top()),
                                inner.right_bottom(),
                            );
                            let qx = if quote_min_x + quote_w <= inner.right() {
                                inner.right() - quote_w
                            } else {
                                quote_min_x
                            };
                            let q_pos = egui::Pos2::new(qx, cy - 0.5 * quote_galley.size().y);
                            ui.painter()
                                .with_clip_rect(quote_clip)
                                .galley(q_pos, quote_galley, quote_col);
                        }
                    }

                    if show_del {
                        let del_resp = ui.interact(
                            del_rect,
                            ui.scope_id().with(("wl_del", sym.as_str())),
                            egui::Sense::click(),
                        );
                        let del_hov = del_resp.hovered();
                        if del_hov {
                            ui.painter().rect_filled(
                                del_rect,
                                3.0,
                                Color32::from_rgba_unmultiplied(pal.err_fg.r(), pal.err_fg.g(), pal.err_fg.b(), 36),
                            );
                        }
                        let x_col = if del_hov { pal.err_fg } else { pal.muted_fg };
                        let xr = del_rect.shrink(4.5);
                        ui.painter().line_segment([xr.left_top(), xr.right_bottom()], Stroke::new(1.4, x_col));
                        ui.painter().line_segment([xr.right_top(), xr.left_bottom()], Stroke::new(1.4, x_col));
                        if del_resp
                            .on_hover_text(remove_from_watchlist_hover(lang, sym))
                            .clicked()
                        {
                            remove_sym = Some(sym.clone());
                        }
                    }

                    row_resp.context_menu(|ui| {
                        if ui.button(remove_symbol_item(lang, sym)).clicked() {
                            remove_sym = Some(sym.clone());
                            ui.close();
                        }
                    });
                    if row_resp
                        .on_hover_text(watchlist_row_hover(lang, sym, &bid, &ask))
                        .clicked()
                    {
                        select_sym = Some(sym.clone());
                    }
                }

                if !q.is_empty() {
                    if let Some(h) = &self.hello {
                        let matches: Vec<String> = h
                            .symbols
                            .iter()
                            .filter(|s| !self.watchlist.contains(s) && s.to_lowercase().contains(&q))
                            .take(8)
                            .cloned()
                            .collect();
                        if !matches.is_empty() {
                            ui.separator();
                            ui.small(s.watchlist.market_watch_matches);
                            for sym in matches {
                                if ui.button(add_symbol_btn(lang, &sym)).clicked() {
                                    add_and_select = Some(sym);
                                }
                            }
                        }
                    }
                }
            });

        if let Some(sym) = remove_sym {
            self.remove_watchlist_symbol(&sym);
        } else if let Some(sym) = add_and_select {
            self.add_watchlist_symbol(sym.clone());
            self.watchlist_filter.clear();
            let tf = self.active_timeframe();
            self.switch_symbol_or_tf(sym, tf);
        } else if let Some(sym) = select_sym {
            let tf = self.active_timeframe();
            self.switch_symbol_or_tf(sym, tf);
        }
    }

    pub(super) fn render_right_alarms(&mut self, ui: &mut egui::Ui, all_symbols: &[String]) -> Vec<ToolboxAction> {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let s = self.s();
        let mut actions = Vec::new();
        if self.toolbox_state.alert_symbol.is_empty() {
            self.toolbox_state.alert_symbol = self.active_symbol().to_string();
        }

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                let half_w = ((ui.available_width() - 8.0) * 0.5).max(36.0);
                egui::ComboBox::from_id_salt("right_alert_sym")
                    .selected_text(&self.toolbox_state.alert_symbol)
                    .width(half_w)
                    .show_ui(ui, |ui| {
                        for s in all_symbols {
                            ui.selectable_value(&mut self.toolbox_state.alert_symbol, s.clone(), s);
                        }
                    });
                egui::ComboBox::from_id_salt("right_alert_cond")
                    .selected_text(self.toolbox_state.alert_condition.label())
                    .width(half_w)
                    .show_ui(ui, |ui| {
                        for c in AlertCondition::ALL {
                            ui.selectable_value(&mut self.toolbox_state.alert_condition, c, c.label());
                        }
                    });
            });

            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 48.0).max(20.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.toolbox_state.alert_value)
                        .hint_text(s.alarms.price_value_hint)
                        .desired_width(input_w),
                );
                if ui
                    .small_button(s.alarms.now_btn)
                    .on_hover_text(s.alarms.now_hover)
                    .clicked()
                {
                    if let Some(tk) = self.ticks.get(&self.toolbox_state.alert_symbol) {
                        let d = infer_digits(&self.toolbox_state.alert_symbol, None);
                        let val = match self.toolbox_state.alert_condition {
                            AlertCondition::AskGte | AlertCondition::AskLte => tk.ask,
                            AlertCondition::SpreadGte => (tk.ask - tk.bid).max(0.0),
                            _ => tk.bid,
                        };
                        self.toolbox_state.alert_value = format!("{val:.d$}");
                    }
                }
            });

            ui.add(
                egui::TextEdit::singleline(&mut self.toolbox_state.alert_note)
                    .hint_text(s.alarms.note_hint)
                    .desired_width(f32::INFINITY),
            );

            if ui
                .add(egui::Button::new(s.alarms.create_alarm_btn).min_size(Vec2::new(ui.available_width(), 24.0)))
                .clicked()
            {
                if let Ok(val) = self.toolbox_state.alert_value.trim().parse::<f64>() {
                    if val > 0.0 {
                        actions.push(ToolboxAction::AddAlert {
                            symbol: self.toolbox_state.alert_symbol.clone(),
                            condition: self.toolbox_state.alert_condition,
                            value: val,
                            note: self.toolbox_state.alert_note.trim().to_string(),
                        });
                        self.toolbox_state.alert_value.clear();
                        self.toolbox_state.alert_note.clear();
                    }
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let lbl = if self.alarm_sound { s.alarms.sound_on } else { s.alarms.sound_muted };
                let col = if self.alarm_sound { pal.ok_fg } else { pal.muted_fg };
                if ui
                    .small_button(RichText::new(lbl).color(col))
                    .on_hover_text(s.alarms.sound_toggle_hover)
                    .clicked()
                {
                    self.alarm_sound = !self.alarm_sound;
                }
                if ui
                    .small_button(s.alarms.test_sound_btn)
                    .on_hover_text(s.alarms.test_sound_hover)
                    .clicked()
                {
                    crate::sound::play_alarm_sound();
                }
            });
        });

        ui.add_space(6.0);
        if self.alerts.is_empty() {
            ui.weak(s.alarms.no_alarms_hint);
            return actions;
        }

        egui::ScrollArea::vertical()
            .id_salt("right_alarms_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for a in &self.alerts {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&a.symbol);
                            ui.monospace(format!("{} {}", a.condition.label(), a.value));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").on_hover_text(s.alarms.delete_alarm_hover).clicked() {
                                    actions.push(ToolboxAction::DeleteAlert(a.id));
                                }
                                let state_lbl = if a.enabled { s.alarms.armed_label } else { s.alarms.paused_label };
                                let state_col = if a.enabled {
                                    pal.ok_fg
                                } else {
                                    pal.muted_fg
                                };
                                if ui
                                    .small_button(RichText::new(state_lbl).color(state_col))
                                    .clicked()
                                {
                                    actions.push(ToolboxAction::ToggleAlert(a.id));
                                }
                            });
                        });
                        if !a.note.is_empty() || a.hits > 0 {
                            ui.horizontal(|ui| {
                                if a.hits > 0 {
                                    ui.small(alarm_hits_line(
                                        lang,
                                        a.hits,
                                        if a.last_triggered.is_empty() { "—" } else { &a.last_triggered },
                                    ));
                                }
                                if !a.note.is_empty() {
                                    ui.small(&a.note);
                                }
                            });
                        }
                    });
                    ui.add_space(3.0);
                }
            });

        actions
    }

    pub(super) fn render_right_drawings(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let active_sym = self.active_symbol().to_string();
        let digits = self.active_pane().digits.clamp(0, 8);
        let show_drawings = self.active_pane().chart_state.drawings.show_drawings;
        let selected_id = self.active_pane().chart_state.drawings.selected_id;
        let drawings = self
            .active_pane()
            .chart_state
            .drawings
            .drawings_for(&active_sym)
            .to_vec();
        let groups = self
            .active_pane()
            .chart_state
            .drawings
            .groups_for(&active_sym);

        let mut toggle_show: Option<bool> = None;
        let mut clear_active = false;
        let mut create_group = false;
        let mut select_id: Option<u64> = None;
        let mut delete_id: Option<u64> = None;
        let mut toggle_group_collapse: Option<String> = None;
        let mut toggle_group_hidden: Option<String> = None;
        let mut delete_group: Option<String> = None;
        let mut rename_group: Option<(String, String)> = None;
        let mut move_to_group: Option<(u64, Option<String>)> = None;
        let mut reorder_to: Option<(u64, u64, bool, Option<String>)> = None;

        ui.horizontal(|ui| {
            ui.strong(format!("{active_sym} ({})", drawings.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !drawings.is_empty() {
                    let clear_lbl = match lang {
                        Language::English => "Clear",
                        Language::Turkish => "Temizle",
                    };
                    if ui.small_button(clear_lbl).clicked() {
                        clear_active = true;
                    }
                }
                let grp_lbl = match lang {
                    Language::English => "+ Group",
                    Language::Turkish => "+ Grup",
                };
                if ui.small_button(grp_lbl).clicked() {
                    create_group = true;
                }
                let mut visible = show_drawings;
                let show_lbl = match lang {
                    Language::English => "Show",
                    Language::Turkish => "Göster",
                };
                if ui.checkbox(&mut visible, show_lbl).changed() {
                    toggle_show = Some(visible);
                }
            });
        });
        ui.separator();

        let rename_state_id = ui.scope_id().with(("dr_grp_rename", active_sym.as_str()));
        let mut renaming: Option<(String, String)> =
            ui.ctx().data_mut(|d| d.get_temp(rename_state_id));

        let dragging_id = egui::DragAndDrop::payload::<u64>(ui.ctx()).map(|p| *p);
        let pointer_released = ui.input(|i| i.pointer.any_released());

        egui::ScrollArea::vertical()
            .id_salt("right_drawings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if drawings.is_empty() && groups.is_empty() {
                    let empty_msg = match lang {
                        Language::English => format!("No drawings on {active_sym}."),
                        Language::Turkish => format!("{active_sym} üzerinde çizim yok."),
                    };
                    ui.colored_label(pal.muted_fg, empty_msg);
                    return;
                }

                ui.spacing_mut().item_spacing.y = 2.0;

                for group_name in &groups {
                    let is_collapsed = self
                        .active_pane()
                        .chart_state
                        .drawings
                        .is_group_collapsed(&active_sym, group_name);
                    let is_hidden = self
                        .active_pane()
                        .chart_state
                        .drawings
                        .is_group_hidden(&active_sym, group_name);
                    let group_items: Vec<_> = drawings
                        .iter()
                        .filter(|d| d.group.as_deref() == Some(group_name.as_str()))
                        .collect();

                    let row_w = ui.available_width();
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::hover());
                    let drop_hover =
                        dragging_id.is_some() && ui.rect_contains_pointer(hdr_rect);

                    ui.painter().rect_filled(hdr_rect, 3.0, pal.rail_fill);
                    if drop_hover {
                        ui.painter().rect_stroke(
                            hdr_rect,
                            3.0,
                            Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                        if pointer_released {
                            if let Some(pid) = egui::DragAndDrop::take_payload::<u64>(ui.ctx()) {
                                move_to_group = Some((*pid, Some(group_name.clone())));
                            }
                        }
                    }

                    let mut hdr_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(hdr_rect.shrink2(Vec2::new(4.0, 1.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    hdr_ui.spacing_mut().item_spacing.x = 4.0;
                    let arrow = if is_collapsed { "▸" } else { "▾" };
                    if hdr_ui.small_button(arrow).clicked() {
                        toggle_group_collapse = Some(group_name.clone());
                    }

                    let editing_this = renaming
                        .as_ref()
                        .is_some_and(|(old, _)| old == group_name);
                    if editing_this {
                        let mut commit_rename = false;
                        if let Some((ref old, ref mut draft)) = renaming {
                            let ed = hdr_ui.add(
                                egui::TextEdit::singleline(draft)
                                    .desired_width((hdr_rect.width() - 95.0).max(50.0)),
                            );
                            if ed.lost_focus() || hdr_ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                rename_group = Some((old.clone(), draft.clone()));
                                commit_rename = true;
                            }
                        }
                        if commit_rename {
                            renaming = None;
                        }
                    } else {
                        let title_col = if is_hidden {
                            pal.muted_fg
                        } else {
                            ui.visuals().strong_text_color()
                        };
                        let title_lbl = hdr_ui.add(
                            egui::Label::new(
                                RichText::new(format!("{group_name} ({})", group_items.len()))
                                    .size(11.5)
                                    .strong()
                                    .color(title_col),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if title_lbl.double_clicked() {
                            renaming = Some((group_name.clone(), group_name.clone()));
                        } else if title_lbl.clicked() {
                            toggle_group_collapse = Some(group_name.clone());
                        }
                    }

                    hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ungroup_tip = match lang {
                            Language::English => "Remove group (keeps drawings)",
                            Language::Turkish => "Grubu kaldır (çizimler korunur)",
                        };
                        if ui.small_button("×").on_hover_text(ungroup_tip).clicked() {
                            delete_group = Some(group_name.clone());
                        }
                        if ui.small_button("✎").clicked() {
                            renaming = Some((group_name.clone(), group_name.clone()));
                        }
                        let eye_lbl = if is_hidden { "○" } else { "●" };
                        let eye_col = if is_hidden { pal.muted_fg } else { pal.ok_fg };
                        if ui
                            .small_button(RichText::new(eye_lbl).color(eye_col))
                            .clicked()
                        {
                            toggle_group_hidden = Some(group_name.clone());
                        }
                    });

                    if !is_collapsed {
                        for d in group_items {
                            let row_act = render_compact_drawing_row(
                                ui,
                                d,
                                selected_id == Some(d.id),
                                dragging_id,
                                pointer_released,
                                digits,
                                10.0,
                                lang,
                                &pal,
                            );
                            if row_act.deleted {
                                delete_id = Some(d.id);
                            } else if row_act.clicked {
                                select_id = Some(d.id);
                            }
                            if let Some((src, dst, after)) = row_act.dropped_on {
                                reorder_to = Some((src, dst, after, d.group.clone()));
                            }
                        }
                    }
                }

                let ungrouped: Vec<_> = drawings
                    .iter()
                    .filter(|d| d.group.is_none())
                    .collect();

                if !groups.is_empty() {
                    let row_w = ui.available_width();
                    let (ung_rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 20.0), egui::Sense::hover());
                    let drop_hover =
                        dragging_id.is_some() && ui.rect_contains_pointer(ung_rect);
                    if drop_hover {
                        ui.painter().rect_filled(ung_rect, 3.0, pal.rail_fill);
                        ui.painter().rect_stroke(
                            ung_rect,
                            3.0,
                            Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                        if pointer_released {
                            if let Some(pid) = egui::DragAndDrop::take_payload::<u64>(ui.ctx()) {
                                move_to_group = Some((*pid, None));
                            }
                        }
                    }
                    let ung_lbl = match lang {
                        Language::English => format!("Ungrouped ({})", ungrouped.len()),
                        Language::Turkish => format!("Grupsuz ({})", ungrouped.len()),
                    };
                    ui.painter().text(
                        egui::Pos2::new(ung_rect.left() + 4.0, ung_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        ung_lbl,
                        egui::FontId::proportional(10.5),
                        pal.muted_fg,
                    );
                }

                for d in ungrouped {
                    let row_act = render_compact_drawing_row(
                        ui,
                        d,
                        selected_id == Some(d.id),
                        dragging_id,
                        pointer_released,
                        digits,
                        0.0,
                        lang,
                        &pal,
                    );
                    if row_act.deleted {
                        delete_id = Some(d.id);
                    } else if row_act.clicked {
                        select_id = Some(d.id);
                    }
                    if let Some((src, dst, after)) = row_act.dropped_on {
                        reorder_to = Some((src, dst, after, None));
                    }
                }
            });

        if let Some(drag_id) = dragging_id {
            if let (Some(d), Some(pos)) = (
                drawings.iter().find(|d| d.id == drag_id),
                ui.ctx().pointer_latest_pos(),
            ) {
                let title = drawing_tool_label(lang, geometry_tool(&d.geometry));
                egui::Area::new(ui.scope_id().with("dr_drag_preview"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(pos + Vec2::new(12.0, 12.0))
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.small(title);
                        });
                    });
            }
        }

        ui.ctx().data_mut(|d| {
            if let Some(r) = renaming {
                d.insert_temp(rename_state_id, r);
            } else {
                d.remove::<(String, String)>(rename_state_id);
            }
        });

        if let Some(vis) = toggle_show {
            for pane in &mut self.panes {
                pane.chart_state.drawings.show_drawings = vis;
            }
        }
        if create_group {
            let new_name = self.active_pane_mut().chart_state.drawings.create_group(&active_sym);
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    let groups = pane
                        .chart_state
                        .drawings
                        .groups_by_symbol
                        .entry(active_sym.clone())
                        .or_default();
                    if !groups.iter().any(|g| g == &new_name) {
                        groups.push(new_name.clone());
                    }
                }
            }
        }
        if let Some(g) = toggle_group_collapse {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.toggle_group_collapsed(&active_sym, &g);
                }
            }
        }
        if let Some(g) = toggle_group_hidden {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.toggle_group_hidden(&active_sym, &g);
                }
            }
        }
        if let Some(g) = delete_group {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.delete_group(&active_sym, &g);
                }
            }
        }
        if let Some((old, new_name)) = rename_group {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.rename_group(&active_sym, &old, &new_name);
                }
            }
        }
        if let Some((id, target_group)) = move_to_group {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state
                        .drawings
                        .set_drawing_group(&active_sym, id, target_group.clone());
                }
            }
        }
        if let Some((src_id, dst_id, insert_after, target_group)) = reorder_to {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.reorder_drawing(
                        &active_sym,
                        src_id,
                        dst_id,
                        insert_after,
                        target_group.clone(),
                    );
                }
            }
        }
        if let Some(id) = select_id {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.selected_id = Some(id);
                }
            }
        }
        if let Some(id) = delete_id {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    if let Some(list) = pane.chart_state.drawings.drawings_by_symbol.get_mut(&active_sym) {
                        list.retain(|d| d.id != id);
                    }
                    if pane.chart_state.drawings.selected_id == Some(id) {
                        pane.chart_state.drawings.selected_id = None;
                    }
                    pane.chart_state.drawings.active_drag = None;
                }
            }
        }
        if clear_active {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.clear_symbol(&active_sym);
                }
            }
        }
    }
}

struct DrawingRowAction {
    clicked: bool,
    deleted: bool,
    dropped_on: Option<(u64, u64, bool)>,
}

fn render_compact_drawing_row(
    ui: &mut egui::Ui,
    d: &crate::drawings::ChartDrawing,
    is_selected: bool,
    dragging_id: Option<u64>,
    pointer_released: bool,
    digits: usize,
    indent: f32,
    lang: Language,
    pal: &ThemePalette,
) -> DrawingRowAction {
    let title = drawing_tool_label(lang, geometry_tool(&d.geometry));
    let detail = format_drawing_summary(&d.geometry, digits);
    let row_w = ui.available_width();
    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::hover());
    let row_rect = egui::Rect::from_min_max(
        egui::Pos2::new((full_rect.left() + indent).min(full_rect.right()), full_rect.top()),
        full_rect.right_bottom(),
    );
    let hovered = ui.rect_contains_pointer(row_rect);

    if is_selected {
        ui.painter()
            .rect_filled(row_rect, 3.0, ui.visuals().selection.bg_fill);
    } else if hovered {
        ui.painter()
            .rect_filled(row_rect, 3.0, ui.visuals().widgets.hovered.bg_fill);
    }

    let mut dropped_on = None;
    if let Some(drag_id) = dragging_id.filter(|&id| id != d.id) {
        if let Some(pos) = ui.ctx().pointer_latest_pos().filter(|p| row_rect.contains(*p)) {
            let insert_after = pos.y >= row_rect.center().y;
            let line_y = if insert_after { row_rect.bottom() } else { row_rect.top() };
            ui.painter().line_segment(
                [
                    egui::Pos2::new(row_rect.left(), line_y),
                    egui::Pos2::new(row_rect.right(), line_y),
                ],
                Stroke::new(2.0, pal.accent),
            );
            ui.painter().circle_filled(
                egui::Pos2::new(row_rect.left() + 2.0, line_y),
                2.5,
                pal.accent,
            );
            if pointer_released {
                if let Some(pid) = egui::DragAndDrop::take_payload::<u64>(ui.ctx()) {
                    dropped_on = Some((*pid, d.id, insert_after));
                } else {
                    dropped_on = Some((drag_id, d.id, insert_after));
                }
            }
        }
    }

    let del_rect = egui::Rect::from_min_size(
        egui::Pos2::new(row_rect.right() - 20.0, row_rect.top() + 2.0),
        Vec2::splat(18.0),
    );
    let main_rect = egui::Rect::from_min_max(
        row_rect.min,
        egui::Pos2::new(del_rect.left() - 2.0, row_rect.bottom()),
    );
    let row_resp = ui.interact(
        main_rect,
        ui.scope_id().with(("dr_row", d.id)),
        egui::Sense::click_and_drag(),
    );
    if row_resp.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), d.id);
    }

    ui.painter().circle_filled(
        egui::Pos2::new(main_rect.left() + 8.0, main_rect.center().y),
        3.5,
        d.color,
    );

    let label_text = if detail.is_empty() {
        title.to_string()
    } else {
        format!("{title}  {detail}")
    };
    let text_rect = egui::Rect::from_min_max(
        egui::Pos2::new(main_rect.left() + 16.0, main_rect.top()),
        main_rect.right_bottom(),
    );
    let text_col = if is_selected {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    let galley = ui.fonts_mut(|f| {
        f.layout_no_wrap(label_text.clone(), egui::FontId::proportional(11.5), text_col)
    });
    let pos = egui::Pos2::new(text_rect.left(), text_rect.center().y - 0.5 * galley.size().y);
    ui.painter().with_clip_rect(text_rect).galley(pos, galley, text_col);

    let del_resp = ui.interact(
        del_rect,
        ui.scope_id().with(("dr_del", d.id)),
        egui::Sense::click(),
    );
    let del_hov = del_resp.hovered();
    if del_hov {
        ui.painter().rect_filled(
            del_rect,
            3.0,
            Color32::from_rgba_unmultiplied(pal.err_fg.r(), pal.err_fg.g(), pal.err_fg.b(), 36),
        );
    }
    let x_col = if del_hov { pal.err_fg } else { pal.muted_fg };
    let xr = del_rect.shrink(4.5);
    ui.painter().line_segment([xr.left_top(), xr.right_bottom()], Stroke::new(1.3, x_col));
    ui.painter().line_segment([xr.right_top(), xr.left_bottom()], Stroke::new(1.3, x_col));

    let deleted = del_resp.clicked();
    let clicked = !deleted && row_resp.on_hover_text(label_text).clicked();
    DrawingRowAction {
        clicked,
        deleted,
        dropped_on,
    }
}

fn geometry_tool(geom: &DrawingGeometry) -> DrawingTool {
    match geom {
        DrawingGeometry::TrendLine { .. } => DrawingTool::TrendLine,
        DrawingGeometry::Ray { .. } => DrawingTool::Ray,
        DrawingGeometry::HorizontalLine { .. } => DrawingTool::HorizontalLine,
        DrawingGeometry::VerticalLine { .. } => DrawingTool::VerticalLine,
        DrawingGeometry::Channel { .. } => DrawingTool::Channel,
        DrawingGeometry::FibRetracement { .. } => DrawingTool::FibRetracement,
        DrawingGeometry::Rectangle { .. } => DrawingTool::Rectangle,
        DrawingGeometry::Brush { .. } => DrawingTool::Brush,
        DrawingGeometry::TradeSetup { is_long: true, .. } => DrawingTool::LongSetup,
        DrawingGeometry::TradeSetup { is_long: false, .. } => DrawingTool::ShortSetup,
    }
}

fn format_drawing_summary(geom: &DrawingGeometry, digits: usize) -> String {
    let d = digits.min(8);
    match geom {
        DrawingGeometry::TrendLine { p1, p2 }
        | DrawingGeometry::Ray { p1, p2 }
        | DrawingGeometry::FibRetracement { p1, p2 }
        | DrawingGeometry::Rectangle { p1, p2 } => {
            format!("{:.d$} -> {:.d$}", p1.price, p2.price)
        }
        DrawingGeometry::HorizontalLine { price } => format!("{price:.d$}"),
        DrawingGeometry::VerticalLine { time } => {
            chrono::DateTime::from_timestamp(*time, 0)
                .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_else(|| time.to_string())
        }
        DrawingGeometry::Channel { p1, p2, .. } => format!("{:.d$} -> {:.d$}", p1.price, p2.price),
        DrawingGeometry::Brush { points } => format!("{} pts", points.len()),
        DrawingGeometry::TradeSetup {
            entry_price,
            sl_price,
            tp_price,
            ..
        } => format!("E {entry_price:.d$} | SL {sl_price:.d$} | TP {tp_price:.d$}"),
    }
}
