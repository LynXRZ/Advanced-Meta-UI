use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, Stroke};
use serde::{Deserialize, Serialize};

use crate::config::FontPreset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

impl AppTheme {
    #[cfg(test)]
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LineStyle {
    Solid,
    #[default]
    Dashed,
    Dotted,
}

impl LineStyle {
    pub const ALL: [LineStyle; 3] = [LineStyle::Solid, LineStyle::Dashed, LineStyle::Dotted];
}

pub(crate) fn rgba_to_c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn c32_to_rgba(c: Color32) -> [u8; 4] {
    c.to_srgba_unmultiplied()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomThemeConfig {
    pub enabled: bool,
    pub up_body: [u8; 4],
    pub down_body: [u8; 4],
    pub up_border: [u8; 4],
    pub down_border: [u8; 4],
    pub up_wick: [u8; 4],
    pub down_wick: [u8; 4],
    pub candle_border_width: f32,

    pub chart_bg: [u8; 4],
    pub chart_grid: [u8; 4],
    pub axis_text: [u8; 4],
    pub crosshair_stroke: [u8; 4],
    pub bid_line: [u8; 4],
    pub line_series: [u8; 4],
    pub ema20: [u8; 4],
    pub ema50: [u8; 4],

    pub tab_active_bg: [u8; 4],
    pub tab_inactive_bg: [u8; 4],
    pub tab_active_fg: [u8; 4],
    pub tab_accent: [u8; 4],

    pub alarm_color: [u8; 4],
    pub alarm_line_style: LineStyle,

    pub entry_buy_color: [u8; 4],
    pub entry_sell_color: [u8; 4],
    pub entry_line_style: LineStyle,
    pub sl_color: [u8; 4],
    pub sl_line_style: LineStyle,
    pub tp_color: [u8; 4],
    pub tp_line_style: LineStyle,
    pub pending_order_color: [u8; 4],
    pub pending_line_style: LineStyle,
}

impl Default for CustomThemeConfig {
    fn default() -> Self {
        Self::from_theme(AppTheme::Dark)
    }
}

impl CustomThemeConfig {
    pub fn from_theme(theme: AppTheme) -> Self {
        let p = ThemePalette::for_theme(theme);
        Self {
            enabled: false,
            up_body: c32_to_rgba(p.up_candle),
            down_body: c32_to_rgba(p.down_candle),
            up_border: c32_to_rgba(p.up_border),
            down_border: c32_to_rgba(p.down_border),
            up_wick: c32_to_rgba(p.up_wick),
            down_wick: c32_to_rgba(p.down_wick),
            candle_border_width: p.candle_border_width,
            chart_bg: c32_to_rgba(p.chart_bg),
            chart_grid: c32_to_rgba(p.chart_grid),
            axis_text: c32_to_rgba(p.axis_text),
            crosshair_stroke: c32_to_rgba(p.crosshair_stroke),
            bid_line: c32_to_rgba(p.bid_line),
            line_series: c32_to_rgba(p.line_series),
            ema20: c32_to_rgba(p.ema20),
            ema50: c32_to_rgba(p.ema50),
            tab_active_bg: c32_to_rgba(p.tab_active_bg),
            tab_inactive_bg: c32_to_rgba(p.tab_inactive_bg),
            tab_active_fg: c32_to_rgba(p.tab_active_fg),
            tab_accent: c32_to_rgba(p.tab_accent),
            alarm_color: c32_to_rgba(p.alarm_line),
            alarm_line_style: p.alarm_line_style,
            entry_buy_color: c32_to_rgba(p.entry_buy_line),
            entry_sell_color: c32_to_rgba(p.entry_sell_line),
            entry_line_style: p.entry_line_style,
            sl_color: c32_to_rgba(p.sl_line),
            sl_line_style: p.sl_line_style,
            tp_color: c32_to_rgba(p.tp_line),
            tp_line_style: p.tp_line_style,
            pending_order_color: c32_to_rgba(p.pending_order),
            pending_line_style: p.pending_line_style,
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

    pub chart_bg: Color32,
    pub chart_border: Color32,
    pub chart_grid: Color32,
    pub axis_text: Color32,
    pub empty_text: Color32,

    /// Pill/badge background for floating price labels (SL/TP/alarm tags over the
    /// chart). Deliberately distinct from `chart_bg` so these stay readable.
    pub hud_bg: Color32,

    pub crosshair_stroke: Color32,
    pub crosshair_badge_bg: Color32,
    pub crosshair_badge_fg: Color32,

    pub bid_line: Color32,
    pub bid_badge_bg: Color32,
    pub bid_badge_fg: Color32,

    pub up_candle: Color32,
    pub down_candle: Color32,
    pub up_border: Color32,
    pub down_border: Color32,
    pub up_wick: Color32,
    pub down_wick: Color32,
    pub candle_border_width: f32,
    pub line_series: Color32,
    pub ema20: Color32,
    pub ema50: Color32,
    pub pending_order: Color32,
    pub pending_line_style: LineStyle,
    pub entry_buy_line: Color32,
    pub entry_sell_line: Color32,
    pub entry_line_style: LineStyle,
    pub sl_line: Color32,
    pub sl_line_style: LineStyle,
    pub tp_line: Color32,
    pub tp_line_style: LineStyle,
    pub alarm_line: Color32,
    pub alarm_line_style: LineStyle,

    pub tab_active_bg: Color32,
    pub tab_inactive_bg: Color32,
    pub tab_active_fg: Color32,
    pub tab_accent: Color32,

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

    pub fn for_theme_with_custom(theme: AppTheme, custom: &CustomThemeConfig) -> Self {
        let mut pal = Self::for_theme(theme);
        if !custom.enabled {
            return pal;
        }
        pal.up_candle = rgba_to_c32(custom.up_body);
        pal.down_candle = rgba_to_c32(custom.down_body);
        pal.up_border = rgba_to_c32(custom.up_border);
        pal.down_border = rgba_to_c32(custom.down_border);
        pal.up_wick = rgba_to_c32(custom.up_wick);
        pal.down_wick = rgba_to_c32(custom.down_wick);
        pal.candle_border_width = custom.candle_border_width.clamp(0.0, 3.0);

        pal.chart_bg = rgba_to_c32(custom.chart_bg);
        pal.chart_grid = rgba_to_c32(custom.chart_grid);
        pal.axis_text = rgba_to_c32(custom.axis_text);
        pal.crosshair_stroke = rgba_to_c32(custom.crosshair_stroke);
        pal.bid_line = rgba_to_c32(custom.bid_line);
        pal.line_series = rgba_to_c32(custom.line_series);
        pal.ema20 = rgba_to_c32(custom.ema20);
        pal.ema50 = rgba_to_c32(custom.ema50);

        pal.tab_active_bg = rgba_to_c32(custom.tab_active_bg);
        pal.tab_inactive_bg = rgba_to_c32(custom.tab_inactive_bg);
        pal.tab_active_fg = rgba_to_c32(custom.tab_active_fg);
        pal.tab_accent = rgba_to_c32(custom.tab_accent);

        pal.alarm_line = rgba_to_c32(custom.alarm_color);
        pal.alarm_line_style = custom.alarm_line_style;

        pal.entry_buy_line = rgba_to_c32(custom.entry_buy_color);
        pal.entry_sell_line = rgba_to_c32(custom.entry_sell_color);
        pal.entry_line_style = custom.entry_line_style;
        pal.sl_line = rgba_to_c32(custom.sl_color);
        pal.sl_line_style = custom.sl_line_style;
        pal.tp_line = rgba_to_c32(custom.tp_color);
        pal.tp_line_style = custom.tp_line_style;
        pal.pending_order = rgba_to_c32(custom.pending_order_color);
        pal.pending_line_style = custom.pending_line_style;
        pal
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
            selection_bg: Color32::from_rgb(28, 72, 112),
            selection_stroke: Color32::from_rgb(236, 246, 255),

            accent: Color32::from_rgb(96, 205, 255),

            chart_bg: Color32::from_rgb(11, 14, 20),
            chart_border: Color32::from_rgba_unmultiplied(148, 163, 184, 36),
            chart_grid: Color32::from_rgba_unmultiplied(148, 163, 184, 16),
            axis_text: Color32::from_rgb(148, 163, 168),
            empty_text: Color32::from_rgb(139, 152, 171),

            // Deliberately distinct from chart_bg (11,14,20) so price-label pills
            // stay readable against the candles behind them.
            hud_bg: Color32::from_rgb(22, 28, 42),

            crosshair_stroke: Color32::from_rgba_unmultiplied(56, 189, 248, 120),
            crosshair_badge_bg: Color32::from_rgb(30, 41, 59),
            crosshair_badge_fg: Color32::WHITE,

            bid_line: Color32::from_rgba_unmultiplied(56, 189, 248, 160),
            bid_badge_bg: Color32::from_rgb(56, 189, 248),
            bid_badge_fg: Color32::from_rgb(6, 19, 31),

            up_candle: Color32::from_rgb(34, 197, 94),
            down_candle: Color32::from_rgb(239, 68, 68),
            up_border: Color32::from_rgb(34, 197, 94),
            down_border: Color32::from_rgb(239, 68, 68),
            up_wick: Color32::from_rgb(34, 197, 94),
            down_wick: Color32::from_rgb(239, 68, 68),
            candle_border_width: 1.0,
            line_series: Color32::from_rgb(56, 189, 248),
            ema20: Color32::from_rgb(56, 189, 248),
            ema50: Color32::from_rgb(245, 158, 11),
            pending_order: Color32::from_rgb(168, 85, 247),
            pending_line_style: LineStyle::Dashed,
            entry_buy_line: Color32::from_rgb(34, 197, 94),
            entry_sell_line: Color32::from_rgb(239, 68, 68),
            entry_line_style: LineStyle::Solid,
            sl_line: Color32::from_rgb(249, 115, 22),
            sl_line_style: LineStyle::Dashed,
            tp_line: Color32::from_rgb(56, 189, 248),
            tp_line_style: LineStyle::Dashed,
            alarm_line: Color32::from_rgb(245, 158, 11),
            alarm_line_style: LineStyle::Dashed,

            tab_active_bg: Color32::from_rgb(11, 14, 20),
            tab_inactive_bg: Color32::TRANSPARENT,
            tab_active_fg: Color32::WHITE,
            tab_accent: Color32::from_rgb(56, 189, 248),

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

            chart_bg: Color32::from_rgb(255, 255, 255),
            chart_border: Color32::from_rgba_unmultiplied(100, 116, 139, 64),
            chart_grid: Color32::from_rgba_unmultiplied(100, 116, 139, 28),
            axis_text: Color32::from_rgb(71, 85, 105),
            empty_text: Color32::from_rgb(100, 116, 139),

            // Deliberately distinct from chart_bg (pure white) -- see the dark-theme
            // comment above.
            hud_bg: Color32::from_rgb(230, 236, 245),

            crosshair_stroke: Color32::from_rgba_unmultiplied(2, 132, 199, 135),
            crosshair_badge_bg: Color32::from_rgb(30, 41, 59),
            crosshair_badge_fg: Color32::WHITE,

            bid_line: Color32::from_rgba_unmultiplied(2, 132, 199, 175),
            bid_badge_bg: Color32::from_rgb(2, 132, 199),
            bid_badge_fg: Color32::WHITE,

            up_candle: Color32::from_rgb(22, 163, 74),
            down_candle: Color32::from_rgb(220, 38, 38),
            up_border: Color32::from_rgb(22, 163, 74),
            down_border: Color32::from_rgb(220, 38, 38),
            up_wick: Color32::from_rgb(22, 163, 74),
            down_wick: Color32::from_rgb(220, 38, 38),
            candle_border_width: 1.0,
            line_series: Color32::from_rgb(2, 132, 199),
            ema20: Color32::from_rgb(2, 132, 199),
            ema50: Color32::from_rgb(217, 119, 6),
            pending_order: Color32::from_rgb(147, 51, 234),
            pending_line_style: LineStyle::Dashed,
            entry_buy_line: Color32::from_rgb(22, 163, 74),
            entry_sell_line: Color32::from_rgb(220, 38, 38),
            entry_line_style: LineStyle::Solid,
            sl_line: Color32::from_rgb(234, 88, 12),
            sl_line_style: LineStyle::Dashed,
            tp_line: Color32::from_rgb(2, 132, 199),
            tp_line_style: LineStyle::Dashed,
            alarm_line: Color32::from_rgb(217, 119, 6),
            alarm_line_style: LineStyle::Dashed,

            tab_active_bg: Color32::from_rgb(255, 255, 255),
            tab_inactive_bg: Color32::TRANSPARENT,
            tab_active_fg: Color32::from_rgb(15, 23, 42),
            tab_accent: Color32::from_rgb(2, 132, 199),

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

/// Puts the preset's font first in both Proportional and Monospace; egui's
/// built-ins stay behind it as glyph fallback.
pub fn apply_fonts(ctx: &egui::Context, preset: FontPreset, font_size: f32) {
    let mut fonts = egui::FontDefinitions::default();
    let mut insert_font = |name: String, data: egui::FontData| {
        fonts.font_data.insert(name.clone(), Arc::new(data));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.clone());
        }
    };
    if let Some((name, bytes)) = preset.bundled_bytes() {
        insert_font(name.to_owned(), egui::FontData::from_static(bytes));
    } else if let Some(file) = preset.file() {
        // An unreadable file just leaves egui's default in charge.
        if let Ok(bytes) = fs::read(PathBuf::from(r"C:\Windows\Fonts").join(file)) {
            insert_font(file.to_owned(), egui::FontData::from_owned(bytes));
        }
    }
    // Append system fallback fonts so multi-script glyphs (Cyrillic, Arabic/Urdu,
    // Devanagari/Hindi) remain covered even when a narrower primary font is active.
    for fb_file in ["segoeui.ttf", "Nirmala.ttc"] {
        if preset.file() != Some(fb_file) {
            if let Ok(bytes) = fs::read(PathBuf::from(r"C:\Windows\Fonts").join(fb_file)) {
                let fb_name = format!("fallback:{fb_file}");
                fonts
                    .font_data
                    .insert(fb_name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    fonts
                        .families
                        .entry(family)
                        .or_default()
                        .push(fb_name.clone());
                }
            }
        }
    }
    // Multiplied, not assigned: some egui fallback fonts carry their own scale tweak.
    for data in fonts.font_data.values_mut() {
        Arc::make_mut(data).tweak.scale *= font_size / 13.0;
    }
    ctx.all_styles_mut(|style| {
        if let Some(small) = style.text_styles.get_mut(&egui::TextStyle::Small) {
            small.size = 12.0;
        }
    });
    ctx.set_fonts(fonts);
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
        assert_ne!(dark.selection_bg, dark.accent);
        assert_ne!(dark.selection_bg, dark.selection_stroke);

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

    #[test]
    fn font_size_change_rescales_text_styles() {
        let ctx = egui::Context::default();
        let body_row = |size: f32| {
            apply_fonts(&ctx, FontPreset::Tahoma, size);
            // New fonts take effect at the start of the next pass.
            ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
            let id = egui::TextStyle::Body.resolve(&ctx.global_style());
            ctx.fonts_mut(|f| f.row_height(&id))
        };
        let (small, default, large) = (body_row(10.0), body_row(12.5), body_row(18.0));
        assert!(small < default && default < large, "{small} {default} {large}");
        assert_eq!(body_row(12.5), default);
        // apply_fonts divides by this so the setting equals the body size in points.
        assert_eq!(egui::TextStyle::Body.resolve(&ctx.global_style()).size, 13.0);
    }
}
