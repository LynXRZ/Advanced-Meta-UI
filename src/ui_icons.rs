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
