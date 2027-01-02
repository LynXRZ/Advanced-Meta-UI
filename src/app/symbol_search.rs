//! TradingView-style type-to-search symbol popup.

use eframe::egui::{
    self, text::LayoutJob, vec2, Align, Align2, CornerRadius, FontId, Key, Layout, Modifiers,
    RichText, Sense, Stroke, TextFormat,
};

use super::timeframe_search::TimeframeSearch;
use super::AdvancedMetaApp;
use crate::indicators::infer_digits;
use crate::theme::ThemePalette;

// shortcut: only the best 100 matches are listed; virtualize the list if users need to browse more.
const MAX_RESULTS: usize = 100;

#[derive(Default)]
pub(super) struct SymbolSearch {
    query: String,
    selected: usize,
    cursor_placed: bool,
    pub(super) add_to_watchlist: bool,
    pub(super) open_in_new_tab: bool,
}

impl SymbolSearch {
    pub(super) fn for_watchlist() -> Self {
        Self {
            add_to_watchlist: true,
            ..Default::default()
        }
    }

    pub(super) fn for_new_tab() -> Self {
        Self {
            open_in_new_tab: true,
            ..Default::default()
        }
    }
}

fn is_symbol_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '_' | '-')
}

/// Case-insensitive matches, ordered exact, then prefix, then substring.
fn filter_symbols<'a>(symbols: &'a [String], query: &str) -> Vec<&'a str> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<(u8, &str)> = symbols
        .iter()
        .filter_map(|s| {
            let l = s.to_lowercase();
            let rank = if l == q {
                0
            } else if l.starts_with(&q) {
                1
            } else if l.contains(&q) {
                2
            } else {
                return None;
            };
            Some((rank, s.as_str()))
        })
        .collect();
    hits.sort_by_key(|h| h.0); // stable: keeps the input order within a rank
    hits.into_iter().map(|h| h.1).collect()
}

fn pill(ui: &mut egui::Ui, pal: &ThemePalette, text: &str, color: egui::Color32) {
    egui::Frame::NONE
        .fill(pal.widget_inactive_bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| ui.label(RichText::new(text).size(11.5).color(color)));
}

/// Byte range of `query` inside `sym`. ASCII folding keeps the offsets valid for slicing.
fn match_range(sym: &str, query: &str) -> Option<std::ops::Range<usize>> {
    if query.is_empty() {
        return None;
    }
    let start = sym.to_ascii_lowercase().find(&query.to_ascii_lowercase())?;
    Some(start..start + query.len())
}

fn result_row(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    sym: &str,
    query: &str,
    selected: bool,
    current_badge: Option<&str>,
    bid: Option<String>,
) -> egui::Response {
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, sym));
    let painter = ui.painter();
    let radius = CornerRadius::same(6);
    if selected {
        painter.rect_filled(rect, radius, pal.selection_bg);
        let bar = egui::Rect::from_min_size(rect.min + vec2(2.0, 7.0), vec2(3.0, 20.0));
        painter.rect_filled(bar, CornerRadius::same(2), pal.accent);
    } else if row.hovered() {
        painter.rect_filled(rect, radius, pal.widget_hovered_bg);
    }

    let fg = ui.visuals().strong_text_color();
    let plain = TextFormat::simple(FontId::monospace(14.0), fg);
    let hit = TextFormat::simple(FontId::monospace(14.0), pal.accent);
    let mut job = LayoutJob::default();
    match match_range(sym, query) {
        Some(r) => {
            job.append(&sym[..r.start], 0.0, plain.clone());
            job.append(&sym[r.clone()], 0.0, hit);
            job.append(&sym[r.end..], 0.0, plain);
        }
        None => job.append(sym, 0.0, plain),
    }
    let name = painter.layout_job(job);
    let name_pos = egui::pos2(rect.left() + 14.0, rect.center().y - name.size().y / 2.0);
    let name_right = name_pos.x + name.size().x;
    painter.galley(name_pos, name, fg);

    if let Some(badge) = current_badge {
        let text =
            painter.layout_no_wrap(badge.to_string(), FontId::proportional(10.0), pal.accent);
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(name_right + 10.0, rect.center().y - 8.0),
            vec2(text.size().x + 10.0, 16.0),
        );
        painter.rect_stroke(
            badge_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, pal.accent),
            egui::StrokeKind::Inside,
        );
        painter.galley(badge_rect.center() - text.size() / 2.0, text, pal.accent);
    }

    let mut right = rect.right() - 12.0;
    if selected {
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(right - 6.0, rect.center().y),
            egui::vec2(11.0, 11.0),
        );
        crate::ui_icons::svg_image(crate::ui_icons::UiIcon::ArrowReturn, 11.0, pal.muted_fg)
            .paint_at(ui, icon_rect);
        let used = painter.text(
            egui::pos2(icon_rect.left() - 4.0, rect.center().y),
            Align2::RIGHT_CENTER,
            "Enter",
            FontId::monospace(11.0),
            pal.muted_fg,
        );
        right = used.left() - 12.0;
    }
    if let Some(bid) = bid {
        painter.text(
            egui::pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            bid,
            FontId::monospace(12.0),
            pal.muted_fg,
        );
    }
    row
}

impl AdvancedMetaApp {
    /// Opens the popup if the user started typing with nothing else taking input.
    /// The caller has already checked `egui_wants_keyboard_input`.
    pub(super) fn open_symbol_search_on_type(&mut self, ctx: &egui::Context) -> bool {
        if self.symbol_search.is_some()
            || self.timeframe_search.is_some()
            || self.show_about_modal
            || self.show_order_window
            || egui::Popup::is_any_open(ctx)
        {
            return self.symbol_search.is_some() || self.timeframe_search.is_some();
        }
        let mut query = String::new();
        ctx.input_mut(|i| {
            if i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command {
                return;
            }
            // Remove what we take, or the TextEdit would type it a second time this frame.
            i.events.retain(|e| match e {
                egui::Event::Text(t) if !t.is_empty() && t.chars().all(is_symbol_char) => {
                    query.push_str(t);
                    false
                }
                _ => true,
            });
        });
        if query.is_empty() {
            return false;
        }
        if query.starts_with(|c: char| c.is_ascii_digit()) {
            self.timeframe_search = Some(TimeframeSearch::new(&query));
        } else {
            self.symbol_search = Some(SymbolSearch {
                query,
                ..Default::default()
            });
        }
        true
    }

    pub(super) fn render_symbol_search(
        &mut self,
        ctx: &egui::Context,
        symbols: &[String],
        pal: &ThemePalette,
    ) {
        let Some(mut state) = self.symbol_search.take() else {
            return;
        };
        let s = self.s();
        let (up, down, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        let mut picked: Option<String> = None;

        let current = self
            .panes
            .get(self.active_pane)
            .map(|p| (p.symbol.clone(), p.timeframe));
        let ticks = &self.ticks;

        let frame = egui::Frame::popup(&ctx.global_style())
            .fill(pal.window_fill)
            .stroke(Stroke::new(1.0, pal.chart_border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(16.0);
        let modal = egui::Modal::new(egui::Id::unique("symbol_search"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(480.0);
                let total = filter_symbols(symbols, &state.query).len();
                ui.horizontal(|ui| {
                    let title = if state.add_to_watchlist {
                        self.language.pick([
                            "Add Symbol to Watchlist",
                            "İzleme Listesine Sembol Ekle",
                            "Symbol zur Watchlist hinzufügen",
                            "Ajouter un symbole à la liste",
                            "Añadir símbolo a la lista",
                            "Aggiungi simbolo alla watchlist",
                            "Adicionar símbolo à lista",
                            "वॉचलिस्ट में सिंबल जोड़ें",
                            "Добавить символ в список наблюдения",
                            "واچ لسٹ میں سمبل شامل کریں",
                        ])
                    } else {
                        s.symbol_search.title
                    };
                    ui.label(RichText::new(title).size(16.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        pill(ui, pal, &total.to_string(), pal.muted_fg);
                        if let Some((sym, tf)) = &current {
                            pill(ui, pal, &format!("{sym} · {}", tf.short_label()), pal.accent);
                        }
                    });
                });
                ui.add_space(8.0);

                let edit_id = egui::Id::unique("symbol_search_input");
                if !state.cursor_placed {
                    let mut te = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                    // With no stored cursor, egui places it at the end of the text.
                    te.cursor.set_char_range(None);
                    te.store(ui.ctx(), edit_id);
                    state.cursor_placed = true;
                }
                ui.memory_mut(|m| m.request_focus(edit_id));
                egui::Frame::NONE
                    .fill(pal.extreme_bg)
                    .stroke(Stroke::new(1.0, pal.chart_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(30.0);
                            let (icon, _) =
                                ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            let lens = icon.center() - vec2(2.0, 2.0);
                            let stroke = Stroke::new(1.6, pal.muted_fg);
                            ui.painter().circle_stroke(lens, 5.0, stroke);
                            ui.painter().line_segment(
                                [lens + vec2(3.6, 3.6), lens + vec2(8.0, 8.0)],
                                stroke,
                            );

                            let clear_w = if state.query.is_empty() { 0.0 } else { 30.0 };
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut state.query)
                                    .id(edit_id)
                                    .hint_text(s.symbol_search.hint)
                                    .font(FontId::proportional(15.0))
                                    .frame(egui::Frame::NONE)
                                    .desired_width(ui.available_width() - clear_w),
                            );
                            if edit.changed() {
                                state.selected = 0;
                            }
                            if clear_w > 0.0 {
                                let clear = egui::Button::image(crate::ui_icons::svg_image(
                                    crate::ui_icons::UiIcon::Close,
                                    13.0,
                                    pal.muted_fg,
                                ))
                                .frame(false);
                                if ui.add_sized([22.0, 22.0], clear).clicked() {
                                    state.query.clear();
                                    state.selected = 0;
                                }
                            }
                        });
                    });

                let mut hits = filter_symbols(symbols, &state.query);
                hits.truncate(MAX_RESULTS);
                let last = hits.len().saturating_sub(1);
                if up {
                    state.selected = state.selected.saturating_sub(1);
                }
                if down {
                    state.selected += 1;
                }
                state.selected = state.selected.min(last);

                ui.add_space(8.0);
                // Fixed height, so the modal does not jump around while filtering.
                egui::ScrollArea::vertical()
                    .min_scrolled_height(380.0)
                    .max_height(380.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if hits.is_empty() {
                            ui.colored_label(pal.muted_fg, s.symbol_search.no_matches);
                        }
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let query = state.query.trim();
                        for (idx, &sym) in hits.iter().enumerate() {
                            let selected = idx == state.selected;
                            let is_current = current.as_ref().is_some_and(|c| c.0 == sym);
                            let row = result_row(
                                ui,
                                pal,
                                sym,
                                query,
                                selected,
                                is_current.then_some(s.symbol_search.current),
                                ticks
                                    .get(sym)
                                    .map(|t| format!("{:.*}", infer_digits(sym, None), t.bid)),
                            );
                            if (up || down) && selected {
                                row.scroll_to_me(None);
                            }
                            if row.clicked() {
                                picked = Some(sym.to_string());
                            }
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    let fg = ui.visuals().text_color();
                    crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::ArrowUp, 11.0, fg);
                    crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::ArrowDown, 11.0, fg);
                    ui.label(RichText::new(s.symbol_search.navigate).size(11.0).color(pal.muted_fg));
                    ui.add_space(10.0);
                    for (key, label) in [
                        ("Enter", s.symbol_search.switch),
                        ("Esc", s.symbol_search.close),
                    ] {
                        ui.label(RichText::new(key).monospace().size(11.0).strong());
                        ui.label(RichText::new(label).size(11.0).color(pal.muted_fg));
                        ui.add_space(10.0);
                    }
                });
                if enter {
                    picked = hits.get(state.selected).map(|h| h.to_string());
                }
            });

        if let Some(symbol) = picked {
            if state.open_in_new_tab {
                self.add_chart_tab_with_symbol(&symbol);
            } else {
                if state.add_to_watchlist {
                    self.add_watchlist_symbol(symbol.clone());
                }
                if let Some(tf) = self.panes.get(self.active_pane).map(|p| p.timeframe) {
                    self.switch_symbol_or_tf(symbol, tf);
                }
            }
        } else if !modal.should_close() {
            self.symbol_search = Some(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_exact_then_prefix_then_substring() {
        let syms: Vec<String> = ["AUDUSD", "USD", "USDJPY", "XAUEUR", "usdchf"]
            .map(String::from)
            .to_vec();
        assert_eq!(filter_symbols(&syms, "usd"), ["USD", "USDJPY", "usdchf", "AUDUSD"]);
        assert!(filter_symbols(&syms, "zzz").is_empty());
        assert_eq!(filter_symbols(&syms, "").len(), syms.len());
    }

    #[test]
    fn match_range_slices_the_original_symbol() {
        assert_eq!(match_range("XAUUSDm", "usd"), Some(3..6));
        assert_eq!(match_range("€usd", "USD"), Some(3..6));
        assert_eq!(match_range("EURUSD", ""), None);
        assert_eq!(match_range("EURUSD", "zz"), None);
    }
}
