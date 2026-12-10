use std::fs;
use std::path::PathBuf;

use eframe::egui::{self, Color32, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

impl AppTheme {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub panel_fill: Color32,
    pub window_fill: Color32,
    pub extreme_bg: Color32,
    pub rail_fill: Color32,
    pub widget_inactive_bg: Color32,
    pub widget_hovered_bg: Color32,
    pub widget_active_bg: Color32,
    pub selection_bg: Color32,
    pub selection_stroke: Color32,

    pub accent: Color32,
    pub brand_title: Color32,

    pub chart_bg: Color32,
    pub chart_border: Color32,
    pub chart_grid: Color32,
    pub axis_text: Color32,
    pub empty_text: Color32,

    pub hud_bg: Color32,
    pub hud_border: Color32,
    pub hud_title: Color32,
    pub hud_subtitle: Color32,

    pub crosshair_stroke: Color32,
    pub crosshair_badge_bg: Color32,
    pub crosshair_badge_fg: Color32,

    pub bid_line: Color32,
    pub bid_badge_bg: Color32,
    pub bid_badge_fg: Color32,

    pub up_candle: Color32,
    pub down_candle: Color32,
    pub line_series: Color32,
    pub ema20: Color32,
    pub ema50: Color32,
    pub pending_order: Color32,
    pub sl_line: Color32,
    pub tp_line: Color32,

    pub auto_pill_bg_on: Color32,
    pub auto_pill_bg_off: Color32,
    pub auto_pill_fg_on: Color32,
    pub auto_pill_fg_off: Color32,

    pub rail_btn_active_bg: Color32,
    pub rail_btn_hover_bg: Color32,
    pub rail_btn_active_fg: Color32,
    pub rail_btn_hover_fg: Color32,
    pub rail_btn_idle_fg: Color32,
    pub rail_btn_disabled_fg: Color32,
    pub rail_btn_active_border: Color32,

    pub handle_fill: Color32,
    pub splitter_hover: Color32,
    pub splitter_drag: Color32,

    pub ok_fg: Color32,
    pub warn_fg: Color32,
    pub err_fg: Color32,
    pub muted_fg: Color32,
}

impl ThemePalette {
    pub fn for_theme(theme: AppTheme) -> Self {
        match theme {
            AppTheme::Dark => Self::dark(),
            AppTheme::Light => Self::light(),
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            panel_fill: Color32::from_rgb(17, 22, 34),
            window_fill: Color32::from_rgb(17, 22, 34),
            extreme_bg: Color32::from_rgb(11, 14, 20),
            rail_fill: Color32::from_rgb(13, 17, 26),
            widget_inactive_bg: Color32::from_rgb(23, 29, 44),
            widget_hovered_bg: Color32::from_rgb(30, 38, 56),
            widget_active_bg: Color32::from_rgb(38, 49, 72),
            selection_bg: Color32::from_rgb(56, 189, 248),
            selection_stroke: Color32::from_rgb(6, 19, 31),

            accent: Color32::from_rgb(56, 189, 248),
            brand_title: Color32::from_rgb(56, 189, 248),

            chart_bg: Color32::from_rgb(11, 14, 20),
            chart_border: Color32::from_rgba_unmultiplied(148, 163, 184, 36),
            chart_grid: Color32::from_rgba_unmultiplied(148, 163, 184, 16),
            axis_text: Color32::from_rgb(148, 163, 168),
            empty_text: Color32::from_rgb(139, 152, 171),

            hud_bg: Color32::from_rgba_unmultiplied(11, 14, 20, 220),
            hud_border: Color32::from_rgba_unmultiplied(148, 163, 184, 36),
            hud_title: Color32::from_rgb(230, 237, 243),
            hud_subtitle: Color32::from_rgb(148, 163, 184),

            crosshair_stroke: Color32::from_rgba_unmultiplied(56, 189, 248, 120),
            crosshair_badge_bg: Color32::from_rgb(30, 41, 59),
            crosshair_badge_fg: Color32::WHITE,

            bid_line: Color32::from_rgba_unmultiplied(56, 189, 248, 160),
            bid_badge_bg: Color32::from_rgb(56, 189, 248),
            bid_badge_fg: Color32::from_rgb(6, 19, 31),

            up_candle: Color32::from_rgb(34, 197, 94),
            down_candle: Color32::from_rgb(239, 68, 68),
            line_series: Color32::from_rgb(56, 189, 248),
            ema20: Color32::from_rgb(56, 189, 248),
            ema50: Color32::from_rgb(245, 158, 11),
            pending_order: Color32::from_rgb(168, 85, 247),
            sl_line: Color32::from_rgb(249, 115, 22),
            tp_line: Color32::from_rgb(56, 189, 248),

            auto_pill_bg_on: Color32::from_rgba_unmultiplied(56, 189, 248, 40),
            auto_pill_bg_off: Color32::from_rgb(30, 41, 59),
            auto_pill_fg_on: Color32::from_rgb(56, 189, 248),
            auto_pill_fg_off: Color32::from_rgb(148, 163, 184),

            rail_btn_active_bg: Color32::from_rgba_unmultiplied(56, 189, 248, 42),
            rail_btn_hover_bg: Color32::from_rgb(30, 38, 56),
            rail_btn_active_fg: Color32::from_rgb(56, 189, 248),
            rail_btn_hover_fg: Color32::WHITE,
            rail_btn_idle_fg: Color32::from_rgb(148, 163, 184),
            rail_btn_disabled_fg: Color32::from_rgb(71, 85, 105),
            rail_btn_active_border: Color32::from_rgba_unmultiplied(56, 189, 248, 120),

            handle_fill: Color32::from_rgb(11, 14, 20),
            splitter_hover: Color32::from_rgb(100, 116, 139),
            splitter_drag: Color32::from_rgb(59, 130, 246),

            ok_fg: Color32::from_rgb(34, 197, 94),
            warn_fg: Color32::from_rgb(245, 158, 11),
            err_fg: Color32::from_rgb(239, 68, 68),
            muted_fg: Color32::from_rgb(148, 163, 184),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            panel_fill: Color32::from_rgb(243, 246, 251),
            window_fill: Color32::from_rgb(255, 255, 255),
            extreme_bg: Color32::from_rgb(255, 255, 255),
            rail_fill: Color32::from_rgb(235, 240, 247),
            widget_inactive_bg: Color32::from_rgb(227, 233, 242),
            widget_hovered_bg: Color32::from_rgb(211, 221, 235),
            widget_active_bg: Color32::from_rgb(193, 207, 227),
            selection_bg: Color32::from_rgb(186, 230, 253),
            selection_stroke: Color32::from_rgb(12, 74, 110),

            accent: Color32::from_rgb(2, 132, 199),
            brand_title: Color32::from_rgb(3, 105, 161),

            chart_bg: Color32::from_rgb(255, 255, 255),
            chart_border: Color32::from_rgba_unmultiplied(100, 116, 139, 64),
            chart_grid: Color32::from_rgba_unmultiplied(100, 116, 139, 28),
            axis_text: Color32::from_rgb(71, 85, 105),
            empty_text: Color32::from_rgb(100, 116, 139),

            hud_bg: Color32::from_rgba_unmultiplied(248, 250, 252, 236),
            hud_border: Color32::from_rgba_unmultiplied(100, 116, 139, 64),
            hud_title: Color32::from_rgb(15, 23, 42),
            hud_subtitle: Color32::from_rgb(71, 85, 105),

            crosshair_stroke: Color32::from_rgba_unmultiplied(2, 132, 199, 135),
            crosshair_badge_bg: Color32::from_rgb(30, 41, 59),
            crosshair_badge_fg: Color32::WHITE,

            bid_line: Color32::from_rgba_unmultiplied(2, 132, 199, 175),
            bid_badge_bg: Color32::from_rgb(2, 132, 199),
            bid_badge_fg: Color32::WHITE,

            up_candle: Color32::from_rgb(22, 163, 74),
            down_candle: Color32::from_rgb(220, 38, 38),
            line_series: Color32::from_rgb(2, 132, 199),
            ema20: Color32::from_rgb(2, 132, 199),
            ema50: Color32::from_rgb(217, 119, 6),
            pending_order: Color32::from_rgb(147, 51, 234),
            sl_line: Color32::from_rgb(234, 88, 12),
            tp_line: Color32::from_rgb(2, 132, 199),

            auto_pill_bg_on: Color32::from_rgba_unmultiplied(2, 132, 199, 34),
            auto_pill_bg_off: Color32::from_rgb(226, 232, 240),
            auto_pill_fg_on: Color32::from_rgb(3, 105, 161),
            auto_pill_fg_off: Color32::from_rgb(71, 85, 105),

            rail_btn_active_bg: Color32::from_rgba_unmultiplied(2, 132, 199, 34),
            rail_btn_hover_bg: Color32::from_rgb(214, 223, 236),
            rail_btn_active_fg: Color32::from_rgb(2, 132, 199),
            rail_btn_hover_fg: Color32::from_rgb(15, 23, 42),
            rail_btn_idle_fg: Color32::from_rgb(71, 85, 105),
            rail_btn_disabled_fg: Color32::from_rgb(148, 163, 184),
            rail_btn_active_border: Color32::from_rgba_unmultiplied(2, 132, 199, 130),

            handle_fill: Color32::WHITE,
            splitter_hover: Color32::from_rgb(100, 116, 139),
            splitter_drag: Color32::from_rgb(37, 99, 235),

            ok_fg: Color32::from_rgb(22, 163, 74),
            warn_fg: Color32::from_rgb(217, 119, 6),
            err_fg: Color32::from_rgb(220, 38, 38),
            muted_fg: Color32::from_rgb(100, 116, 139),
        }
    }
}

/// Choose dark or light foreground text for crisp legibility on any filled badge.
pub fn contrast_text(bg: Color32) -> Color32 {
    let lum = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if lum > 150.0 {
        Color32::from_rgb(15, 23, 42)
    } else {
        Color32::WHITE
    }
}

pub fn build_visuals(theme: AppTheme) -> egui::Visuals {
    let p = ThemePalette::for_theme(theme);
    let mut visuals = if theme.is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.panel_fill;
    visuals.window_fill = p.window_fill;
    visuals.extreme_bg_color = p.extreme_bg;
    visuals.faint_bg_color = if p.is_dark {
        Color32::from_rgb(21, 27, 41)
    } else {
        Color32::from_rgb(238, 242, 248)
    };
    visuals.widgets.inactive.bg_fill = p.widget_inactive_bg;
    visuals.widgets.hovered.bg_fill = p.widget_hovered_bg;
    visuals.widgets.active.bg_fill = p.widget_active_bg;
    visuals.selection.bg_fill = p.selection_bg;
    visuals.selection.stroke = Stroke::new(1.0, p.selection_stroke);
    if !p.is_dark {
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0, Color32::from_rgb(203, 213, 225));
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(30, 41, 59));
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(30, 41, 59));
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::from_rgb(15, 23, 42));
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::from_rgb(15, 23, 42));
    }
    visuals
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let pref = if theme.is_dark() {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    };
    let sys_theme = if theme.is_dark() {
        egui::SystemTheme::Dark
    } else {
        egui::SystemTheme::Light
    };
    ctx.set_theme(pref);
    ctx.set_visuals_of(egui::Theme::Dark, build_visuals(AppTheme::Dark));
    ctx.set_visuals_of(egui::Theme::Light, build_visuals(AppTheme::Light));
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(sys_theme));
}

#[cfg(target_os = "windows")]
fn color32_to_colorref(c: Color32) -> u32 {
    u32::from(c.r()) | (u32::from(c.g()) << 8) | (u32::from(c.b()) << 16)
}

#[cfg(target_os = "windows")]
pub fn apply_native_window_theme(
    window_handle: Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError>,
    theme: AppTheme,
) {
    use core::ffi::c_void;
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SendMessageW, SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WM_NCACTIVATE,
    };

    let Ok(wh) = window_handle else {
        return;
    };
    let RawWindowHandle::Win32(h) = wh.as_raw() else {
        return;
    };
    let hwnd = h.hwnd.get() as HWND;
    let is_dark: i32 = i32::from(theme.is_dark());
    let pal = ThemePalette::for_theme(theme);
    let caption_ref = color32_to_colorref(pal.panel_fill);
    let text_ref = color32_to_colorref(if theme.is_dark() {
        Color32::from_rgb(241, 245, 249)
    } else {
        Color32::from_rgb(15, 23, 42)
    });

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const is_dark).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR as u32,
            (&raw const caption_ref).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR as u32,
            (&raw const text_ref).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            core::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let is_active = GetForegroundWindow() == hwnd;
        SendMessageW(hwnd, WM_NCACTIVATE, 0, 0);
        if is_active {
            SendMessageW(hwnd, WM_NCACTIVATE, 1, 0);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_native_window_theme(
    _window_handle: Result<(), ()>,
    _theme: AppTheme,
) {
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct UiSettings {
    theme: AppTheme,
}

fn settings_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("settings.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_settings.json")
}

pub fn load_theme() -> AppTheme {
    fs::read_to_string(settings_file_path())
        .ok()
        .and_then(|s| serde_json::from_str::<UiSettings>(&s).ok())
        .map(|s| s.theme)
        .unwrap_or_default()
}

pub fn save_theme(theme: AppTheme) {
    let settings = UiSettings { theme };
    if let Ok(json) = serde_json::to_string_pretty(&settings) {
        let _ = fs::write(settings_file_path(), json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_toggle_and_contrast_work() {
        assert_eq!(AppTheme::Dark.toggle(), AppTheme::Light);
        assert_eq!(AppTheme::Light.toggle(), AppTheme::Dark);
        assert_eq!(contrast_text(Color32::WHITE), Color32::from_rgb(15, 23, 42));
        assert_eq!(contrast_text(Color32::from_rgb(20, 30, 45)), Color32::WHITE);

        let dark = ThemePalette::for_theme(AppTheme::Dark);
        let light = ThemePalette::for_theme(AppTheme::Light);
        assert!(dark.is_dark);
        assert!(!light.is_dark);
        assert_ne!(dark.chart_bg, light.chart_bg);
        assert_ne!(dark.panel_fill, light.panel_fill);

        let ctx = egui::Context::default();
        apply_theme(&ctx, AppTheme::Dark);
        assert_eq!(
            ctx.options(|o| o.theme_preference),
            egui::ThemePreference::Dark
        );
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(ctx.style_of(egui::Theme::Dark).visuals.panel_fill, dark.panel_fill);
        assert_eq!(ctx.style_of(egui::Theme::Light).visuals.panel_fill, light.panel_fill);
        assert!(ctx.style_of(egui::Theme::Dark).visuals.dark_mode);

        apply_theme(&ctx, AppTheme::Light);
        assert_eq!(
            ctx.options(|o| o.theme_preference),
            egui::ThemePreference::Light
        );
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(ctx.style_of(egui::Theme::Light).visuals.panel_fill, light.panel_fill);
        assert!(!ctx.style_of(egui::Theme::Light).visuals.dark_mode);
    }
}
