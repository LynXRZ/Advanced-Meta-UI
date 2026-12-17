//! TradingView-style timeframe switcher, opened by typing a digit.

use eframe::egui::{self, CornerRadius, FontId, Key, Modifiers, RichText, Stroke};

use super::AdvancedMetaApp;
use crate::i18n::TimeframeSearchStrings;
use crate::protocol::{CustomTfUnit, Timeframe};
use crate::theme::ThemePalette;

#[derive(Default)]
pub(super) struct TimeframeSearch {
    query: String,
    cursor_placed: bool,
}

impl TimeframeSearch {
    pub(super) fn new(typed: &str) -> Self {
        Self {
            query: normalize(typed),
            cursor_placed: false,
        }
    }
}

/// Keeps digits and the unit letters, uppercasing the latter (`4h` -> `4H`).
fn normalize(input: &str) -> String {
    input
        .chars()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.is_ascii_digit() || matches!(c, 'H' | 'D' | 'W' | 'M'))
        .collect()
}

/// `"15"` -> (15, None), `"4H"` -> (4, Some('H')). A bare number means minutes; `M` is months.
fn split(query: &str) -> Option<(u32, Option<char>)> {
    let unit = query.chars().last().filter(|c| c.is_ascii_alphabetic());
    let digits = &query[..query.len() - unit.map_or(0, char::len_utf8)];
    let n: u32 = digits.parse().ok().filter(|&n| n > 0)?;
    Some((n, unit))
}

fn parse(query: &str) -> Option<Timeframe> {
    let (n, unit) = split(query)?;
    let unit = match unit {
        None => CustomTfUnit::Minutes,
        Some('H') => CustomTfUnit::Hours,
        Some('D') => CustomTfUnit::Days,
        Some('W') => CustomTfUnit::Weeks,
        Some('M') => CustomTfUnit::Months,
        _ => return None,
    };
    Timeframe::new(unit, n)
}

/// Free-form entry for the top-bar menu. Unlike the digit switcher, case matters for `m`:
/// `3m` is minutes, `3M` is months.
pub(super) fn parse_typed(input: &str) -> Option<Timeframe> {
    let input = input.trim();
    let body = input.strip_suffix('m').unwrap_or(input);
    // `normalize` silently drops other characters; here they make the entry invalid.
    if !body.chars().all(|c| c.is_ascii_digit() || "hdwHDWM".contains(c)) {
        return None;
    }
    if body.len() < input.len() && !body.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    parse(&normalize(body))
}

/// `"4H"` -> `"4 hours"`.
fn describe(query: &str, s: &TimeframeSearchStrings) -> Option<String> {
    let (n, unit) = split(query)?;
    let (one, many) = match unit {
        None => s.minute,
        Some('H') => s.hour,
        Some('D') => s.day,
        Some('W') => s.week,
        Some('M') => s.month,
        _ => return None,
    };
    Some(format!("{n} {}", if n == 1 { one } else { many }))
}

impl AdvancedMetaApp {
    pub(super) fn render_timeframe_search(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let Some(mut state) = self.timeframe_search.take() else {
            return;
        };
        let s = self.s().timeframe_search;
        let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));

        let frame = egui::Frame::popup(&ctx.global_style())
            .fill(pal.window_fill)
            .stroke(Stroke::new(1.0, pal.chart_border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(16.0);
        let modal = egui::Modal::new(egui::Id::unique("timeframe_search"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(240.0);
                ui.label(RichText::new(s.title).size(16.0).strong());
                ui.add_space(8.0);

                let edit_id = egui::Id::unique("timeframe_search_input");
                if !state.cursor_placed {
                    let mut te = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                    // With no stored cursor, egui places it at the end of the text.
                    te.cursor.set_char_range(None);
                    te.store(ui.ctx(), edit_id);
                    state.cursor_placed = true;
                }
                ui.memory_mut(|m| m.request_focus(edit_id));
                // Normalize typed text before the TextEdit sees it, so lowercase never shows.
                ui.input_mut(|i| {
                    for e in &mut i.events {
                        if let egui::Event::Text(t) | egui::Event::Paste(t) = e {
                            *t = normalize(t);
                        }
                    }
                });
                egui::Frame::NONE
                    .fill(pal.extreme_bg)
                    .stroke(Stroke::new(1.0, pal.chart_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.query)
                                .id(edit_id)
                                .char_limit(6)
                                .font(FontId::monospace(24.0))
                                .align(egui::Align2::CENTER_TOP)
                                .frame(egui::Frame::NONE)
                                .desired_width(f32::INFINITY),
                        );
                    });

                ui.add_space(6.0);
                let tf = parse(&state.query);
                let label = match (describe(&state.query, &s), tf) {
                    (Some(text), Some(_)) => text,
                    (Some(text), None) => format!("{text} · {}", s.unsupported),
                    (None, _) => s.unsupported.to_string(),
                };
                let color = if tf.is_some() { pal.accent } else { pal.muted_fg };
                ui.vertical_centered(|ui| ui.label(RichText::new(label).color(color)));

                ui.separator();
                ui.horizontal(|ui| {
                    let common = self.s().symbol_search;
                    for (key, label) in [("Enter", common.switch), ("Esc", common.close)] {
                        ui.label(RichText::new(key).monospace().size(11.0).strong());
                        ui.label(RichText::new(label).size(11.0).color(pal.muted_fg));
                        ui.add_space(10.0);
                    }
                });
            });

        if let Some(tf) = parse(&state.query).filter(|_| enter) {
            if let Some(symbol) = self.panes.get(self.active_pane).map(|p| p.symbol.clone()) {
                self.switch_symbol_or_tf(symbol, tf);
            }
        } else if !modal.should_close() {
            self.timeframe_search = Some(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{ENGLISH, TURKISH};

    #[test]
    fn normalizes_units_to_uppercase() {
        for (input, want) in [("4h", "4H"), ("1d", "1D"), ("1w", "1W"), ("1m", "1M"), ("15", "15")] {
            assert_eq!(normalize(input), want);
        }
        assert_eq!(normalize("4x h."), "4H");
    }

    #[test]
    fn describes_in_both_languages() {
        let en = |q| describe(q, &ENGLISH.timeframe_search);
        for (q, want) in [
            ("1", "1 minute"),
            ("15", "15 minutes"),
            ("1H", "1 hour"),
            ("4H", "4 hours"),
            ("1D", "1 day"),
            ("1W", "1 week"),
            ("1M", "1 month"),
        ] {
            assert_eq!(en(q).as_deref(), Some(want));
        }
        assert_eq!(describe("4H", &TURKISH.timeframe_search).as_deref(), Some("4 saat"));
        assert_eq!(en("H"), None);
    }

    #[test]
    fn adds_custom_timeframes_by_text() {
        let mut list = Timeframe::ALL.to_vec();
        for typed in ["3m", "10m", "2h", " 6H ", "2d", "3M", "3m"] {
            let tf = parse_typed(typed).unwrap();
            if !list.contains(&tf) {
                crate::config::toggle_timeframe(&mut list, tf);
            }
        }
        let labels: Vec<_> = list.iter().map(|t| t.as_str()).collect();
        assert_eq!(
            labels,
            ["M1", "M3", "M5", "M10", "M15", "M30", "M45", "H1", "H2", "H4", "H6", "D1", "D2", "W1", "MN1", "MN3"]
        );
        for bad in ["", "m", "0m", "2x", "2.5h", "2hm", "-3m"] {
            assert_eq!(parse_typed(bad), None, "{bad}");
        }
    }

    #[test]
    fn parses_native_and_custom_timeframes() {
        for tf in Timeframe::EVERY {
            let name = tf.as_str();
            let typed = match name {
                "MN1" => "1M".to_string(),
                _ if name.starts_with('M') => name[1..].to_string(),
                _ => format!("{}{}", &name[1..], &name[..1]),
            };
            assert_eq!(parse(&typed), Some(tf), "{typed}");
        }
        assert_eq!(parse("60"), Some(Timeframe::H1));
        assert_eq!(parse("24H"), Some(Timeframe::D1));
        for (typed, label) in [("7", "M7"), ("5H", "H5"), ("2D", "D2"), ("3W", "W3"), ("3M", "MN3")] {
            assert_eq!(parse(&normalize(typed)).map(Timeframe::as_str), Some(label), "{typed}");
        }
        assert_eq!(parse(&normalize("5h")), parse("5H"));
        for bad in ["", "0", "10081", "721H", "366D", "521W", "121M", "H", "4H4", "999999999999"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
