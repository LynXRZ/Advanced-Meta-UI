//! One-click market order widget: a toggle in the pane header, controls at the top-left of the plot.

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use super::geometry::fmt_price;
use crate::i18n::{self, Language};
use crate::mt5_pipe::normalize_lot;
use crate::theme::{contrast_text, ThemePalette};

/// Per-pane, transient -- not persisted.
#[derive(Debug)]
pub struct QuickOrderState {
    pub open: bool,
    pub lots: f64,
    /// Symbol `lots` was entered for; a size never carries over to another symbol.
    symbol: String,
    /// Center x of the header toggle; the controls open centered below it.
    anchor_x: Option<f32>,
    /// Last frame's footprint, used to shield the chart underneath.
    pub(super) rect: Option<Rect>,
}

/// Floor for any lot size, even when the broker reports no `volume_min`.
const MIN_LOTS: f64 = 0.01;

/// Fixed footprint of the lot field, so entering text-edit mode cannot resize the window.
const LOT_FIELD_SIZE: Vec2 = Vec2::new(56.0, 34.0);

impl Default for QuickOrderState {
    fn default() -> Self {
        Self { open: false, lots: MIN_LOTS, symbol: String::new(), anchor_x: None, rect: None }
    }
}

/// At least 2 decimals, more only for finer lots. A custom formatter because egui's own
/// raises the minimum from drag speed and screen scale, showing `0.010`.
fn fmt_lots(lots: f64) -> String {
    egui::emath::format_with_decimals_in_range(lots, 2..=8)
}

/// Symbol volume limits; zeroes mean "spec not fetched yet".
#[derive(Debug, Clone, Copy)]
pub(super) struct LotSpec {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl LotSpec {
    /// `(min, max, step)`, never below 0.01 lots.
    fn limits(self) -> (f64, f64, f64) {
        let min = self.min.max(MIN_LOTS);
        let max = if self.max >= min { self.max } else { f64::MAX };
        let step = if self.step > 0.0 { self.step } else { 0.01 };
        (min, max, step)
    }

    pub(super) fn clamp(self, lots: f64) -> f64 {
        let (min, max, step) = self.limits();
        let lots = if lots.is_finite() { lots } else { min };
        normalize_lot(lots, min, max, step)
    }

    pub(super) fn step_by(self, lots: f64, direction: f64) -> f64 {
        self.clamp(lots + direction * self.limits().2)
    }
}

pub(super) struct QuickOrderView<'a> {
    pub symbol: &'a str,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub digits: usize,
    pub spec: LotSpec,
    pub pal: &'a ThemePalette,
    pub lang: Language,
}

/// The always-visible header button that opens and collapses the controls.
pub fn toggle_button(ui: &mut egui::Ui, state: &mut QuickOrderState, lang: Language) -> egui::Response {
    let icon = egui::Image::new(egui::include_image!("../../assets/icons/quick_order.svg"))
        .fit_to_exact_size(Vec2::splat(14.0))
        .alt_text(i18n::quick_order_open_hover(lang));
    let response = ui.add(
        egui::Button::image(icon)
            .image_tint_follows_text_color(true)
            .selected(state.open)
            .min_size(Vec2::new(24.0, 18.0)),
    );
    if response.clicked() {
        state.open = !state.open;
    }
    state.anchor_x = Some(response.rect.center().x);
    response.on_hover_text(if state.open {
        i18n::quick_order_close_hover(lang)
    } else {
        i18n::quick_order_open_hover(lang)
    })
}

/// Draws the expanded controls and returns `(side, lots)` on the frame Buy or Sell is clicked.
pub(super) fn show(
    ui: &mut egui::Ui,
    plot_rect: Rect,
    state: &mut QuickOrderState,
    view: QuickOrderView<'_>,
) -> Option<(&'static str, f64)> {
    let QuickOrderView { symbol, bid, ask, digits, spec, pal, lang } = view;
    if state.symbol != symbol {
        state.symbol = symbol.to_string();
        state.lots = MIN_LOTS;
    }
    state.lots = spec.clamp(state.lots);

    if !state.open {
        state.rect = None;
        return None;
    }

    let id = ui.scope_id().with("quick_order");
    // Registered above the chart and below the buttons, so gaps in the panel
    // swallow clicks and drags instead of passing them to the chart.
    if let Some(rect) = state.rect {
        ui.interact(rect, id.with("shield"), Sense::click_and_drag());
    }

    // Centered below the header toggle, kept inside the plot's left and right edges.
    let width = state.rect.map_or(240.0, |r| r.width());
    let left = plot_rect.left() + 4.0;
    let x = state.anchor_x.map_or(left, |c| c - width / 2.0).min(plot_rect.right() - width - 4.0).max(left);
    let origin = Pos2::new(x, plot_rect.top() + 4.0);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(origin, Pos2::new(origin.x + 420.0, origin.y + 48.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Min))
            .id_salt(id),
    );
    let mut order = None;
    let frame = egui::Frame::NONE
        .fill(pal.hud_bg)
        .stroke(Stroke::new(1.0, pal.chart_border))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(3))
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.spacing_mut().interact_size.y = 34.0;
            let side_button = |ui: &mut egui::Ui, label: &str, price: Option<f64>, fill: Color32| {
                let text = match price.filter(|p| *p > 0.0) {
                    Some(p) => format!("{label}\n{}", fmt_price(p, digits)),
                    None => label.to_string(),
                };
                ui.add(
                    egui::Button::new(RichText::new(text).strong().size(11.5).color(contrast_text(fill)))
                        .fill(fill)
                        .min_size(Vec2::new(66.0, 34.0)),
                )
                .clicked()
            };
            if side_button(ui, i18n::quick_order_sell(lang), bid, pal.entry_sell_line) {
                order = Some("SELL");
            }
            if ui
                .add(egui::Button::image(crate::ui_icons::svg_image(
                    crate::ui_icons::UiIcon::Minus,
                    12.0,
                    ui.visuals().text_color(),
                )))
                .on_hover_text(i18n::quick_order_lots_hover(lang))
                .clicked()
            {
                state.lots = spec.step_by(state.lots, -1.0);
            }
            let (min, max, step) = spec.limits();
            // A child ui never grows its parent, whatever the DragValue's editor measures.
            let (field, _) = ui.allocate_exact_size(LOT_FIELD_SIZE, Sense::hover());
            let mut lot_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(field)
                    .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight))
                    .id_salt("lots"),
            );
            // The editor uses button_padding as its margin; this keeps the text vertically centered.
            let pad_y = (field.height() - lot_ui.text_style_height(&egui::TextStyle::Button)) / 2.0;
            lot_ui.spacing_mut().button_padding = Vec2::new(4.0, pad_y);
            lot_ui.spacing_mut().interact_size = LOT_FIELD_SIZE;
            let edit = crate::ui_icons::drag_with_thumbwheel(
                &mut lot_ui,
                "quick_lots",
                &pal,
                &mut state.lots,
                |v| {
                    egui::DragValue::new(v)
                        .range(min..=max)
                        .speed(step * 0.2)
                        .custom_formatter(|n, _| fmt_lots(n))
                        .custom_parser(|s| s.trim().replace(',', ".").parse().ok())
                },
                step,
                min,
                max,
            )
            .on_hover_text(i18n::quick_order_lots_hover(lang));
            if edit.changed() {
                state.lots = spec.clamp(state.lots);
            }
            if ui.button("+").on_hover_text(i18n::quick_order_lots_hover(lang)).clicked() {
                state.lots = spec.step_by(state.lots, 1.0);
            }
            if side_button(ui, i18n::quick_order_buy(lang), ask, pal.entry_buy_line) {
                order = Some("BUY");
            }
        });
    // The position used last frame's width; redraw at once if that guess was off.
    if (frame.response.rect.width() - width).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    state.rect = Some(frame.response.rect);
    order.map(|side| (side, state.lots))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: LotSpec = LotSpec { min: 0.1, max: 2.0, step: 0.1 };

    #[test]
    fn lots_show_two_decimals_unless_finer() {
        assert_eq!(fmt_lots(0.01), "0.01");
        assert_eq!(fmt_lots(1.0), "1.00");
        assert_eq!(fmt_lots(0.015), "0.015");
    }

    #[test]
    fn lots_clamp_and_step_within_symbol_limits() {
        assert_eq!(SPEC.clamp(0.0), 0.1);
        assert_eq!(SPEC.clamp(f64::NAN), 0.1);
        assert_eq!(SPEC.clamp(9.0), 2.0);
        assert_eq!(SPEC.clamp(0.34), 0.3);
        assert_eq!(SPEC.step_by(0.1, -1.0), 0.1);
        assert_eq!(SPEC.step_by(0.2, 1.0), 0.3);
        assert_eq!(SPEC.step_by(2.0, 1.0), 2.0);
        let unknown = LotSpec { min: 0.0, max: 0.0, step: 0.0 };
        assert_eq!(unknown.clamp(-1.0), 0.01);
        assert_eq!(unknown.step_by(0.01, 1.0), 0.02);
        let micro = LotSpec { min: 0.001, max: 5.0, step: 0.001 };
        assert_eq!(micro.clamp(0.002), 0.01);
    }

    fn frame(
        ctx: &egui::Context,
        state: &mut QuickOrderState,
        symbol: &str,
        events: Vec<egui::Event>,
    ) -> (Option<(&'static str, f64)>, Vec<(String, Pos2)>) {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let pal = ThemePalette::for_theme(crate::theme::AppTheme::Dark);
        let mut order = None;
        let mut toggle = Pos2::ZERO;
        let mut out = ctx.run_ui(input, |ui| {
            let view = QuickOrderView {
                symbol,
                bid: Some(1.1),
                ask: Some(1.2),
                digits: 5,
                spec: SPEC,
                pal: &pal,
                lang: Language::English,
            };
            toggle = toggle_button(ui, state, Language::English).rect.center();
            let plot = Rect::from_min_max(Pos2::new(0.0, 30.0), screen.max);
            order = order.or(show(ui, plot, state, view));
        });
        let mut texts: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2()))
                }
                _ => None,
            })
            .collect();
        // The toggle is icon-only, so expose its position under a label `click` can find.
        texts.push(("toggle".to_string(), toggle));
        out.textures_delta.clear();
        (order, texts)
    }

    fn click(ctx: &egui::Context, state: &mut QuickOrderState, label: &str) -> Option<(&'static str, f64)> {
        frame(ctx, state, "EURUSD", Vec::new());
        let (_, texts) = frame(ctx, state, "EURUSD", Vec::new());
        let pos = texts.iter().find(|(t, _)| t.starts_with(label)).expect(label).1;
        click_at(ctx, state, pos)
    }

    fn click_at(ctx: &egui::Context, state: &mut QuickOrderState, pos: Pos2) -> Option<(&'static str, f64)> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(ctx, state, "EURUSD", vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(ctx, state, "EURUSD", vec![button(false)]).0
    }

    #[test]
    fn toggle_icon_svg_rasterizes() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let source = egui::include_image!("../../assets/icons/quick_order.svg");
        let poll = source.load(&ctx, Default::default(), egui::SizeHint::Size { width: 28, height: 28, maintain_aspect_ratio: true });
        match poll {
            Ok(egui::load::TexturePoll::Ready { .. }) => {}
            Ok(egui::load::TexturePoll::Pending { .. }) => panic!("icon still pending"),
            Err(err) => panic!("{err}"),
        }
    }

    #[test]
    fn expanded_controls_center_under_toggle_and_stay_inside_plot() {
        let ctx = egui::Context::default();
        let pal = ThemePalette::for_theme(crate::theme::AppTheme::Dark);
        let plot = Rect::from_min_max(Pos2::new(100.0, 30.0), Pos2::new(700.0, 600.0));
        let place = |anchor: f32| {
            let mut state = QuickOrderState { open: true, anchor_x: Some(anchor), ..Default::default() };
            // Two frames: the first one only measures the width.
            for _ in 0..2 {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let view = QuickOrderView {
                        symbol: "EURUSD",
                        bid: Some(1.1),
                        ask: Some(1.2),
                        digits: 5,
                        spec: SPEC,
                        pal: &pal,
                        lang: Language::English,
                    };
                    show(ui, plot, &mut state, view);
                });
                out.textures_delta.clear();
            }
            state.rect.unwrap()
        };
        assert!((place(400.0).center().x - 400.0).abs() <= 1.0);
        assert!((place(110.0).left() - 104.0).abs() <= 1.0);
        assert!((place(690.0).right() - 696.0).abs() <= 1.0);
    }

    #[test]
    fn default_and_minimum_lot_size_is_one_hundredth() {
        assert_eq!(QuickOrderState::default().lots, 0.01);
        let unset = LotSpec { min: 0.0, max: 0.0, step: 0.0 };
        assert_eq!(unset.clamp(0.0), 0.01);
        assert_eq!(unset.step_by(0.01, -1.0), 0.01);
    }

    #[test]
    fn clicking_lot_field_keeps_window_size() {
        let ctx = egui::Context::default();
        let mut state = QuickOrderState { open: true, ..Default::default() };
        for _ in 0..2 {
            frame(&ctx, &mut state, "EURUSD", Vec::new());
        }
        let before = state.rect.unwrap();
        click(&ctx, &mut state, "0.10");
        for _ in 0..3 {
            frame(&ctx, &mut state, "EURUSD", Vec::new());
            assert!(ctx.memory(|m| m.focused()).is_some(), "lot field must be in text-edit mode");
            assert_eq!(state.rect.unwrap(), before);
        }
    }

    #[test]
    fn buy_and_sell_clicks_emit_side_and_lots() {
        let ctx = egui::Context::default();
        let mut state = QuickOrderState::default();
        assert_eq!(click(&ctx, &mut state, "toggle"), None);
        assert!(state.open);
        let (_, texts) = frame(&ctx, &mut state, "EURUSD", Vec::new());
        assert!(!texts.iter().any(|(t, _)| t == "×"), "no close button");
        assert_eq!(click(&ctx, &mut state, "+"), None);
        assert_eq!(click(&ctx, &mut state, "BUY"), Some(("BUY", 0.2)));
        assert_eq!(click(&ctx, &mut state, "SELL"), Some(("SELL", 0.2)));
        assert_eq!(click(&ctx, &mut state, "toggle"), None);
        assert!(!state.open, "same button collapses");
        assert!(state.rect.is_none(), "collapsed controls must not shield the chart");
        frame(&ctx, &mut state, "XAUUSD", Vec::new());
        assert_eq!(state.lots, 0.1, "lot size must not carry over to another symbol");
    }
}
