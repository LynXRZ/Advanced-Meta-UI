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
mod news;
mod protocol;
mod renderer_bench;
mod sound;
mod theme;
mod toolbox;
mod ui_icons;
mod worker;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    if let Some(flag) = args.next() {
        if flag == "--bench-renderer" {
            let target = args.next().unwrap_or_else(|| "glow".to_string());
            return renderer_bench::run_bench_child(&target);
        }
    }

    #[cfg(windows)]
    let _instance_guard = match single_instance::acquire() {
        Some(guard) => guard,
        None => {
            single_instance::activate_existing();
            return Ok(());
        }
    };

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

    let (chosen_renderer, newly_cached) = renderer_bench::resolve_startup_renderer(&cfg);
    if let Some(cached_pref) = newly_cached {
        let mut updated = cfg.clone();
        updated.cached_best_renderer = Some(cached_pref);
        let split = updated.to_split_jsons_ex(false);
        config::WorkspaceConfig::save_json_to_path(&split.workspace, &config::workspace_file_path());
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: chosen_renderer,
        ..Default::default()
    };

    eframe::run_native(
        "Advanced Meta UI",
        options,
        Box::new(|cc| Ok(Box::new(app::AdvancedMetaApp::new(cc)))),
    )
}

#[cfg(windows)]
mod single_instance {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    pub const MUTEX_NAME: &str = "Local\\AdvancedMetaUI_SingleInstance";
    pub const SHOW_EVENT_NAME: &str = "Local\\AdvancedMetaUI_ShowWindowEvent";

    pub struct Guard(HANDLE);

    impl Drop for Guard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn acquire() -> Option<Guard> {
        let name = to_wide_null(MUTEX_NAME);
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if handle.is_null() {
                return Some(Guard(std::ptr::null_mut()));
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return None;
            }
            Some(Guard(handle))
        }
    }

    pub fn activate_existing() {
        let event_name = to_wide_null(SHOW_EVENT_NAME);
        unsafe {
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr());
            if !ev.is_null() {
                SetEvent(ev);
                CloseHandle(ev);
                return;
            }
            let title = to_wide_null("Advanced Meta UI");
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }
}
