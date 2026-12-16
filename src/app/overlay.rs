//! Shared floating "slide out like a drawer" overlay used by the hover-expand
//! versions of the top toolbar, the left drawing-toolbar rail, and the right
//! icon rail: unlike the app's normal docked panels (`egui::Panel`), these
//! never resize or reflow the rest of the layout -- they paint on top of the
//! chart in the `Order::Middle` layer, same as the chart magnifier popup
//! (`src/app/chart_grid.rs`, the pattern this generalizes), which keeps them
//! below `Order::Foreground` menu/combo popups so an open File/View/Insert
//! dropdown never gets painted over by a sliding drawer underneath it.

use eframe::egui::{self, Color32};

use crate::theme::ThemePalette;

/// Which edge of `target_rect` the panel grows from as `reveal` goes from 0
/// (fully hidden) to 1 (fully shown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SlideFrom {
    Left,
    Right,
    Top,
}

/// Which of the three hover-reveal bars currently "owns" the screen -- only
/// one may be open at a time, so hovering a second bar while a first is
/// still showing does nothing until the first closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HoverBar {
    Top,
    Left,
    Right,
}

/// Draws `content` inside a floating, non-resizing area covering
/// `target_rect`, but only the portion `reveal` (0..1) of the way from
/// `from`'s anchor edge is visible -- the "slide out" look. `content` always
/// lays out at `target_rect`'s full size (so nothing inside it reflows as
/// `reveal` grows); only the paint/layout clip shrinks. No-op when `reveal`
/// is effectively zero. The caller drives `reveal` (typically via
/// `ctx.animate_bool_with_time`) and must keep requesting repaints while
/// `0.0 < reveal < 1.0` for the slide to actually animate.
pub(super) fn floating_slide_panel(
    ui: &mut egui::Ui,
    id: egui::Id,
    target_rect: egui::Rect,
    reveal: f32,
    from: SlideFrom,
    pal: &ThemePalette,
    content: impl FnOnce(&mut egui::Ui),
) {
    if reveal <= 0.001 {
        return;
    }
    let reveal = reveal.clamp(0.0, 1.0);
    let visible_rect = match from {
        SlideFrom::Left => {
            let w = target_rect.width() * reveal;
            egui::Rect::from_min_max(target_rect.min, egui::pos2(target_rect.min.x + w, target_rect.max.y))
        }
        SlideFrom::Right => {
            let w = target_rect.width() * reveal;
            egui::Rect::from_min_max(egui::pos2(target_rect.max.x - w, target_rect.min.y), target_rect.max)
        }
        SlideFrom::Top => {
            let h = target_rect.height() * reveal;
            egui::Rect::from_min_max(target_rect.min, egui::pos2(target_rect.max.x, target_rect.min.y + h))
        }
    };

    egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(target_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(visible_rect);
            let shadow = egui::Shadow {
                offset: [0, 6],
                blur: 18,
                spread: 2,
                color: Color32::from_black_alpha(if pal.is_dark { 145 } else { 75 }),
            };
            ui.painter().add(shadow.as_shape(target_rect, egui::CornerRadius::ZERO));
            ui.painter().rect_filled(target_rect, egui::CornerRadius::ZERO, pal.panel_fill);
            ui.painter().rect_stroke(
                target_rect,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, pal.chart_border),
                egui::StrokeKind::Outside,
            );

            let child_rect = match from {
                SlideFrom::Top => egui::Rect::from_min_max(
                    target_rect.min + egui::vec2(6.0, 0.0),
                    target_rect.max,
                ),
                SlideFrom::Left | SlideFrom::Right => target_rect.shrink(6.0),
            };
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(child_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(visible_rect);
            content(&mut child);
        });
}
