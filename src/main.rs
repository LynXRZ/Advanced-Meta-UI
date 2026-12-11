#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chart;
mod config;
mod drawings;
mod i18n;
mod icon;
mod indicators;
mod menubar;
mod mt5_pipe;
mod multi_account;
mod protocol;
mod sound;
mod theme;
mod toolbox;
mod worker;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let (rgba, width, height) = icon::render_green_m_rgba(64);
    let app_icon = Arc::new(egui::IconData {
        rgba,
        width,
        height,
    });

    let cfg = config::WorkspaceConfig::load();
    let win_w = cfg
        .window_width
        .filter(|w| w.is_finite() && *w >= 800.0)
        .unwrap_or(1440.0);
    let win_h = cfg
        .window_height
        .filter(|h| h.is_finite() && *h >= 500.0)
        .unwrap_or(900.0);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Advanced Meta UI")
        .with_inner_size([win_w, win_h])
        .with_min_inner_size([1024.0, 680.0])
        .with_icon(app_icon)
        // No native OS titlebar -- the app draws its own (icon + File/View/Insert/...
        // menu + drag region + minimize/maximize/close) as part of the top menu bar.
        .with_decorations(false)
        .with_resizable(true);
    if !cfg.window_maximized {
        if let (Some(x), Some(y)) = (cfg.window_x, cfg.window_y) {
            if x.is_finite()
                && y.is_finite()
                && (-50.0..10000.0).contains(&x)
                && (-50.0..10000.0).contains(&y)
            {
                viewport = viewport.with_position([x, y]);
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Advanced Meta UI",
        options,
        Box::new(|cc| Ok(Box::new(app::AdvancedMetaApp::new(cc)))),
    )
}
