use std::fs;
use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

use crate::i18n::{add_symbol_btn, alarm_hits_line, remove_from_watchlist_hover, remove_symbol_item, watchlist_row_hover};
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
        let _ = fs::write(alerts_file_path(), json);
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
        let _ = fs::write(watchlist_file_path(), json);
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
}
