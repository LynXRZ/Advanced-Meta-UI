//! Top-bar timeframe selector and its right-click customize menu.

use eframe::egui::{self, Key, Popup, PopupCloseBehavior};

use super::timeframe_search::parse_typed;
use super::AdvancedMetaApp;
use crate::config::{toggle_timeframe, TimeframeBarMode};
use crate::protocol::Timeframe;

impl AdvancedMetaApp {
    /// `narrow` forces the compact button when the row of buttons would not fit.
    pub(super) fn render_timeframe_bar(
        &mut self,
        ui: &mut egui::Ui,
        narrow: bool,
        chosen_tf: &mut Option<Timeframe>,
    ) {
        let cur_tf = self.active_timeframe();
        let hover = self.s().shell.tf_bar_hover;
        let anchor = if narrow || self.timeframe_bar_mode == TimeframeBarMode::Small {
            let tint = ui.visuals().text_color();
            let button = crate::ui_icons::icon_text_button(
                ui,
                crate::ui_icons::UiIcon::ChevronDown,
                12.0,
                tint,
                cur_tf.short_label(),
            )
            .on_hover_text(hover);
            Popup::menu(&button).show(|ui| {
                for &tf in &self.top_bar_timeframes {
                    if ui.selectable_label(cur_tf == tf, tf.short_label()).clicked() {
                        *chosen_tf = Some(tf);
                    }
                }
            });
            Some(button)
        } else {
            // A typed-only timeframe gets its own button while it is active.
            let extra = (!self.top_bar_timeframes.contains(&cur_tf)).then_some(cur_tf);
            let mut all: Option<egui::Response> = None;
            for tf in self.top_bar_timeframes.iter().copied().chain(extra) {
                let button = ui.selectable_label(cur_tf == tf, tf.short_label()).on_hover_text(hover);
                if button.clicked() {
                    *chosen_tf = Some(tf);
                }
                all = Some(match all {
                    Some(all) => all | button,
                    None => button,
                });
            }
            all
        };
        // One popup with a fixed id, so it survives removing the button it was opened from.
        if let Some(anchor) = anchor {
            Popup::context_menu(&anchor)
                .id(ui.make_persistent_id("timeframe_bar_menu"))
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| self.render_timeframe_bar_menu(ui));
        }
    }

    fn render_timeframe_bar_menu(&mut self, ui: &mut egui::Ui) {
        let s = self.s().shell;
        ui.strong(s.tf_bar_title);
        let mut offered = Timeframe::ALL.to_vec();
        offered.extend(self.top_bar_timeframes.iter().filter(|t| !Timeframe::ALL.contains(t)));
        offered.sort_by_key(|t| (t.seconds(), t.months().is_some()));
        let only_one = self.top_bar_timeframes.len() == 1;
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for tf in offered {
                let mut listed = self.top_bar_timeframes.contains(&tf);
                let enabled = !(listed && only_one);
                if ui.add_enabled(enabled, egui::Checkbox::new(&mut listed, tf.short_label())).changed() {
                    toggle_timeframe(&mut self.top_bar_timeframes, tf);
                }
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.tf_add_input)
                    .hint_text(s.tf_bar_add_hint)
                    .char_limit(6)
                    .desired_width(90.0),
            );
            let tf = parse_typed(&self.tf_add_input);
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let add = ui.add_enabled(tf.is_some(), egui::Button::new(s.tf_bar_add)).clicked();
            if let Some(tf) = tf.filter(|_| add || enter) {
                if !self.top_bar_timeframes.contains(&tf) {
                    toggle_timeframe(&mut self.top_bar_timeframes, tf);
                }
                self.tf_add_input.clear();
            }
        });
        if !self.tf_add_input.is_empty() && parse_typed(&self.tf_add_input).is_none() {
            ui.small(self.s().timeframe_search.unsupported);
        }

        ui.separator();
        ui.radio_value(&mut self.timeframe_bar_mode, TimeframeBarMode::Normal, s.tf_bar_normal);
        ui.radio_value(&mut self.timeframe_bar_mode, TimeframeBarMode::Small, s.tf_bar_small);
    }
}
