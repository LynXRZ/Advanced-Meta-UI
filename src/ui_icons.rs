use eframe::egui::{self, Color32, Vec2};

/// Crisp vector SVG icons bundled into the binary so UI glyphs never depend on
/// system fallback fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiIcon {
    Alarms,
    ArrowDown,
    ArrowReturn,
    ArrowRight,
    ArrowUp,
    ArrowUpRight,
    ArrowsHorizontal,
    ArrowsVertical,
    BookOpen,
    Check,
    ChevronDown,
    ChevronRight,
    ChevronsRight,
    Close,
    DotEmpty,
    DotFilled,
    Edit,
    Eye,
    EyeOff,
    Minus,
    Play,
    Refresh,
    Settings,
    StarFilled,
    Stop,
    Trash,
    Warning,
}

impl UiIcon {
    pub const fn source(self) -> egui::ImageSource<'static> {
        match self {
            Self::Alarms => egui::include_image!("../assets/icons/alarms.svg"),
            Self::ArrowDown => egui::include_image!("../assets/icons/ui/arrow_down.svg"),
            Self::ArrowReturn => egui::include_image!("../assets/icons/ui/arrow_return.svg"),
            Self::ArrowRight => egui::include_image!("../assets/icons/ui/arrow_right.svg"),
            Self::ArrowUp => egui::include_image!("../assets/icons/ui/arrow_up.svg"),
            Self::ArrowUpRight => egui::include_image!("../assets/icons/ui/arrow_up_right.svg"),
            Self::ArrowsHorizontal => {
                egui::include_image!("../assets/icons/ui/arrows_horizontal.svg")
            }
            Self::ArrowsVertical => egui::include_image!("../assets/icons/ui/arrows_vertical.svg"),
            Self::BookOpen => egui::include_image!("../assets/icons/ui/book_open.svg"),
            Self::Check => egui::include_image!("../assets/icons/ui/check.svg"),
            Self::ChevronDown => egui::include_image!("../assets/icons/ui/chevron_down.svg"),
            Self::ChevronRight => egui::include_image!("../assets/icons/ui/chevron_right.svg"),
            Self::ChevronsRight => egui::include_image!("../assets/icons/ui/chevrons_right.svg"),
            Self::Close => egui::include_image!("../assets/icons/ui/close.svg"),
            Self::DotEmpty => egui::include_image!("../assets/icons/ui/dot_empty.svg"),
            Self::DotFilled => egui::include_image!("../assets/icons/ui/dot_filled.svg"),
            Self::Edit => egui::include_image!("../assets/icons/ui/edit.svg"),
            Self::Eye => egui::include_image!("../assets/icons/drawings/eye.svg"),
            Self::EyeOff => egui::include_image!("../assets/icons/drawings/eye_off.svg"),
            Self::Minus => egui::include_image!("../assets/icons/ui/minus.svg"),
            Self::Play => egui::include_image!("../assets/icons/ui/play.svg"),
            Self::Refresh => egui::include_image!("../assets/icons/ui/refresh.svg"),
            Self::Settings => egui::include_image!("../assets/icons/settings.svg"),
            Self::StarFilled => egui::include_image!("../assets/icons/drawings/star_filled.svg"),
            Self::Stop => egui::include_image!("../assets/icons/ui/stop.svg"),
            Self::Trash => egui::include_image!("../assets/icons/drawings/trash.svg"),
            Self::Warning => egui::include_image!("../assets/icons/ui/warning.svg"),
        }
    }
}

/// Builds a tinted `egui::Image` at a square logical size.
pub fn svg_image(icon: UiIcon, size: f32, tint: Color32) -> egui::Image<'static> {
    egui::Image::new(icon.source())
        .fit_to_exact_size(Vec2::splat(size))
        .tint(tint)
}

/// Draws a standalone tinted SVG icon in the current UI layout.
pub fn icon(ui: &mut egui::Ui, icon: UiIcon, size: f32, tint: Color32) -> egui::Response {
    ui.add(svg_image(icon, size, tint))
}

/// Small framed button containing only a tinted SVG icon.
pub fn small_icon_button(
    ui: &mut egui::Ui,
    icon: UiIcon,
    size: f32,
    tint: Color32,
) -> egui::Response {
    ui.add(egui::Button::image(svg_image(icon, size, tint)).small())
}

/// Framed button with a leading SVG icon and text label.
pub fn icon_text_button(
    ui: &mut egui::Ui,
    icon: UiIcon,
    size: f32,
    tint: Color32,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    ui.add(egui::Button::image_and_text(svg_image(icon, size, tint), text))
}

/// Small framed button with a leading SVG icon and text label.
pub fn small_icon_text_button(
    ui: &mut egui::Ui,
    icon: UiIcon,
    size: f32,
    tint: Color32,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    ui.add(egui::Button::image_and_text(svg_image(icon, size, tint), text).small())
}

/// Renders a 3D cylindrical side-view thumbwheel of `width` beneath a numeric box.
pub fn draw_thumbwheel(
    ui: &mut egui::Ui,
    id: egui::Id,
    pal: &crate::theme::ThemePalette,
    width: f32,
    val: &mut f64,
    step_sz: f64,
    min_v: f64,
    max_v: f64,
) -> bool {
    let w = width.max(36.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 12.0), egui::Sense::click_and_drag());
    let enabled = ui.is_enabled();
    let active = enabled && (resp.hovered() || resp.dragged());
    let border = if active { pal.accent } else { pal.chart_border };

    ui.painter().rect_filled(rect, 3.5, pal.extreme_bg);
    let inner = rect.shrink(1.0);
    let center_x = inner.center().x;
    let half_w = (inner.width() * 0.5).max(1.0);
    let slices = 9usize;
    let slice_w = inner.width() / slices as f32;
    for s in 0..slices {
        let sx = inner.left() + s as f32 * slice_w;
        let norm = (((sx + slice_w * 0.5) - center_x) / half_w).clamp(-1.0, 1.0);
        let curve = (1.0 - norm * norm).max(0.0).sqrt();
        let shade = if active {
            Color32::from_white_alpha((8.0 + 26.0 * curve) as u8)
        } else {
            Color32::from_white_alpha((4.0 + 16.0 * curve) as u8)
        };
        let sr = egui::Rect::from_min_max(
            egui::pos2(sx, inner.top()),
            egui::pos2((sx + slice_w + 0.5).min(inner.right()), inner.bottom()),
        );
        ui.painter().rect_filled(sr, 0.0, shade);
    }
    ui.painter().line_segment(
        [
            egui::pos2(inner.left() + 2.0, inner.top() + 0.5),
            egui::pos2(inner.right() - 2.0, inner.top() + 0.5),
        ],
        egui::Stroke::new(1.0, Color32::from_white_alpha(if active { 48 } else { 28 })),
    );
    ui.painter().line_segment(
        [
            egui::pos2(inner.left() + 2.0, inner.bottom() - 0.5),
            egui::pos2(inner.right() - 2.0, inner.bottom() - 0.5),
        ],
        egui::Stroke::new(1.0, Color32::from_black_alpha(95)),
    );

    let step_rad = 0.28_f32;
    let ticks = if step_sz > 0.0 { (*val / step_sz) as f32 } else { 0.0 };
    let phase = (ticks * 0.14).rem_euclid(step_rad);
    let half_pi = std::f32::consts::FRAC_PI_2 - 0.12;
    let mut theta = -half_pi + phase;
    while theta <= half_pi {
        let x = center_x + (half_w - 2.0) * theta.sin();
        let depth = theta.cos().max(0.0);
        let tick_c = if active { pal.accent } else { pal.muted_fg };
        let crest_alpha = (0.12 + 0.58 * depth) * if active { 1.15 } else { 1.0 };
        let groove_alpha = (0.25 + 0.55 * depth).min(1.0);
        let top_y = inner.top() + 1.5;
        let bot_y = inner.bottom() - 1.5;
        ui.painter().line_segment(
            [egui::pos2(x - 0.8, top_y), egui::pos2(x - 0.8, bot_y)],
            egui::Stroke::new(1.0, Color32::from_black_alpha((140.0 * groove_alpha) as u8)),
        );
        ui.painter().line_segment(
            [egui::pos2(x + 0.3, top_y), egui::pos2(x + 0.3, bot_y)],
            egui::Stroke::new(1.0, tick_c.gamma_multiply(crest_alpha.min(1.0))),
        );
        theta += step_rad;
    }
    ui.painter().line_segment(
        [egui::pos2(center_x, inner.top()), egui::pos2(center_x, inner.bottom())],
        egui::Stroke::new(1.5, if active { pal.accent } else { pal.muted_fg }),
    );
    ui.painter().rect_stroke(
        rect,
        3.5,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    if !enabled {
        return false;
    }
    let acc_id = resp.id.with(id);
    let mut changed = false;
    if resp.dragged() {
        let dx = resp.drag_delta().x as f64;
        if dx.abs() > 0.0 && step_sz > 0.0 {
            let acc: f64 = ui.ctx().data(|d| d.get_temp(acc_id).unwrap_or(0.0)) + dx / 6.0;
            let n = acc.trunc();
            let rem = acc - n;
            ui.ctx().data_mut(|d| d.insert_temp(acc_id, rem));
            if n != 0.0 {
                *val = (*val + n * step_sz).clamp(min_v, max_v);
                changed = true;
            }
        }
    } else {
        ui.ctx().data_mut(|d| d.remove::<f64>(acc_id));
    }
    if resp.hovered() && step_sz > 0.0 {
        let wy: f32 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum()
        });
        let dir = if wy > 0.1 { 1.0 } else if wy < -0.1 { -1.0 } else { 0.0 };
        if dir != 0.0 {
            *val = (*val + dir * step_sz).clamp(min_v, max_v);
            changed = true;
        }
    }
    changed
}

/// Renders a `DragValue` stacked directly above a matching-width 3D thumbwheel.
pub fn drag_with_thumbwheel<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pal: &crate::theme::ThemePalette,
    val: &mut T,
    build_dv: impl FnOnce(&mut T) -> egui::DragValue<'_>,
    step_sz: f64,
    min_v: f64,
    max_v: f64,
) -> egui::Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut resp = ui.add(build_dv(val));
        let mut v = val.to_f64();
        if draw_thumbwheel(ui, resp.id.with(id), pal, resp.rect.width(), &mut v, step_sz, min_v, max_v) {
            *val = T::from_f64(v);
            resp.mark_changed();
        }
        resp
    })
    .inner
}
