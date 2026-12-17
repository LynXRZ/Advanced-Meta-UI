//! System tray integration for Guardian's close-button escalation: while Guardian is
//! enabled, the window's close button (custom titlebar "X" / File > Exit) minimizes
//! to the tray instead of quitting, so breach monitoring and enforcement keep running
//! even if the user tries to close the window. The tray icon's own "Exit" menu item
//! is the only way to actually quit while Guardian is on. Mirrors the sibling
//! `copy_trader` process's tray behavior (same crate, same click/menu/minimize logic).

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use super::AdvancedMetaApp;

pub(super) fn is_click_through_hotkey_down() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_F12, VK_SHIFT,
        };
        unsafe {
            (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
                && (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0
                && (GetAsyncKeyState(VK_F12 as i32) as u16 & 0x8000) != 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub(super) fn apply_window_overlay_style(
    ctx: &egui::Context,
    hwnd: isize,
    always_on_top: bool,
    opacity: f32,
    click_through: bool,
    changed: bool,
) {
    if changed {
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
        // winit runs the command after this frame; the next one repairs the style it overwrote.
        ctx.request_repaint();
    }

    #[cfg(windows)]
    {
        if hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE, LWA_ALPHA,
            };
            unsafe {
                let current = GetWindowLongW(hwnd as _, GWL_EXSTYLE);
                if let Some(ex_style) = ex_style_to_write(current, opacity, click_through, changed) {
                    SetWindowLongW(hwnd as _, GWL_EXSTYLE, ex_style);
                    if needs_layered(opacity, click_through) {
                        let alpha = (opacity.clamp(0.20, 1.0) * 255.0).round() as u8;
                        SetLayeredWindowAttributes(hwnd as _, 0, alpha, LWA_ALPHA);
                    }
                }
            }
        }
    }
    let _ = (hwnd, opacity, click_through);
}

#[cfg(windows)]
fn needs_layered(opacity: f32, click_through: bool) -> bool {
    opacity < 0.999 || click_through
}

/// The extended style to write, if any. winit rewrites it from its own flags on window-level
/// and maximize changes, dropping our bits, so a mismatch must be repaired on any frame.
#[cfg(windows)]
fn ex_style_to_write(current: i32, opacity: f32, click_through: bool, changed: bool) -> Option<i32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WS_EX_LAYERED, WS_EX_TRANSPARENT};
    let layered = needs_layered(opacity, click_through);
    let mut want = current & !((WS_EX_LAYERED | WS_EX_TRANSPARENT) as i32);
    if layered {
        want |= WS_EX_LAYERED as i32;
    }
    if click_through {
        want |= WS_EX_TRANSPARENT as i32;
    }
    (changed || (layered && want != current)).then_some(want)
}

#[cfg(all(test, windows))]
mod ex_style_tests {
    use super::ex_style_to_write;

    #[test]
    fn style_stripped_after_the_first_apply_is_written_again() {
        let winit_style = 0x100; // WS_EX_WINDOWEDGE
        let ours = ex_style_to_write(winit_style, 0.30, true, true).unwrap();
        assert_eq!(ex_style_to_write(ours, 0.30, true, false), None);
        assert_eq!(ex_style_to_write(winit_style, 0.30, true, false), Some(ours));
        assert_eq!(ex_style_to_write(winit_style, 1.0, false, false), None);
    }
}

pub(super) fn extract_hwnd(cc: &eframe::CreationContext<'_>) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = cc.window_handle() {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                return win32.hwnd.get();
            }
        }
    }
    let _ = cc;
    0
}

fn is_window_minimized(hwnd: isize, hidden_to_tray: &AtomicBool) -> bool {
    if hidden_to_tray.load(Ordering::SeqCst) {
        return true;
    }
    #[cfg(windows)]
    {
        if hwnd != 0 {
            unsafe {
                if windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd as _) != 0 {
                    return true;
                }
            }
        }
    }
    let _ = hwnd;
    false
}

pub(super) fn start_single_instance_listener(
    ctx: egui::Context,
    hwnd: Arc<AtomicIsize>,
    hidden_to_tray: Arc<AtomicBool>,
    was_maximized: Arc<AtomicBool>,
) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
            use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

            let name: Vec<u16> = "Local\\AdvancedMetaUI_ShowWindowEvent"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
            if ev.is_null() {
                return;
            }
            loop {
                let wait = unsafe { WaitForSingleObject(ev, INFINITE) };
                if wait == WAIT_OBJECT_0 {
                    let h = hwnd.load(Ordering::SeqCst);
                    restore_window(&ctx, h, &hidden_to_tray, &was_maximized);
                } else {
                    break;
                }
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (ctx, hwnd, hidden_to_tray, was_maximized);
    }
}

fn restore_window(
    ctx: &egui::Context,
    hwnd: isize,
    hidden_to_tray: &AtomicBool,
    was_maximized: &AtomicBool,
) {
    hidden_to_tray.store(false, Ordering::SeqCst);
    let want_max = was_maximized.load(Ordering::SeqCst);

    #[cfg(windows)]
    {
        if hwnd != 0 {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED,
                };
                if want_max {
                    ShowWindow(hwnd as _, SW_SHOWMAXIMIZED);
                } else if IsIconic(hwnd as _) != 0 {
                    ShowWindow(hwnd as _, SW_RESTORE);
                } else {
                    ShowWindow(hwnd as _, SW_SHOW);
                }
                SetForegroundWindow(hwnd as _);
            }
        }
    }
    let _ = hwnd;

    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    if want_max {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

impl AdvancedMetaApp {
    /// Builds (or tears down) the system tray icon to track whether Guardian is
    /// currently enabled. The tray icon only exists while Guardian is on; this is
    /// also what `intercept_close_request` keys off to decide whether to redirect the
    /// close button.
    pub(super) fn sync_tray_icon(&mut self, ctx: &egui::Context) {
        let want_tray = self.guardian_config.enabled;
        if want_tray && self.tray_icon.is_none() {
            self.create_tray_icon(ctx);
        } else if !want_tray && self.tray_icon.is_some() {
            self.destroy_tray_icon(ctx);
        }
    }

    fn create_tray_icon(&mut self, ctx: &egui::Context) {
        let s = self.s().guardian;
        let tray_menu = Menu::new();
        let show_item = MenuItem::new(s.tray_show, true, None);
        let exit_item = MenuItem::new(s.tray_exit, true, None);
        let show_id = show_item.id().clone();
        let exit_id = exit_item.id().clone();
        let _ = tray_menu.append(&show_item);
        let _ = tray_menu.append(&PredefinedMenuItem::separator());
        let _ = tray_menu.append(&exit_item);

        let (rgba, w, h) = crate::icon::render_green_m_rgba(32);
        let built_icon = TrayIconImage::from_rgba(rgba, w, h).ok().and_then(|tray_img| {
            TrayIconBuilder::new()
                .with_menu(Box::new(tray_menu))
                .with_menu_on_left_click(true)
                .with_tooltip(s.tray_tooltip)
                .with_icon(tray_img)
                .build()
                .ok()
        });
        let Some(built_icon) = built_icon else {
            return;
        };

        let ctx_tray = ctx.clone();
        let hidden_tray = self.tray_hidden.clone();
        let max_tray = self.tray_was_maximized.clone();
        let hwnd_tray = self.tray_hwnd.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                let h = hwnd_tray.load(Ordering::SeqCst);
                if is_window_minimized(h, &hidden_tray) {
                    restore_window(&ctx_tray, h, &hidden_tray, &max_tray);
                }
            }
            _ => {}
        }));

        let ctx_menu = ctx.clone();
        let allow_exit_menu = self.tray_allow_exit.clone();
        let hidden_menu = self.tray_hidden.clone();
        let max_menu = self.tray_was_maximized.clone();
        let hwnd_menu = self.tray_hwnd.clone();
        MenuEvent::set_event_handler(Some(move |event: tray_icon::menu::MenuEvent| {
            if event.id == show_id {
                let h = hwnd_menu.load(Ordering::SeqCst);
                restore_window(&ctx_menu, h, &hidden_menu, &max_menu);
            } else if event.id == exit_id {
                allow_exit_menu.store(true, Ordering::SeqCst);
                let h = hwnd_menu.load(Ordering::SeqCst);
                restore_window(&ctx_menu, h, &hidden_menu, &max_menu);
                ctx_menu.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx_menu.request_repaint();
            }
        }));

        self.tray_icon = Some(built_icon);
        self.tray_show_item = Some(show_item);
        self.tray_exit_item = Some(exit_item);
    }

    fn destroy_tray_icon(&mut self, ctx: &egui::Context) {
        // Don't let the window vanish with no tray icon left to restore it from.
        if self.tray_hidden.load(Ordering::SeqCst) {
            let hwnd = self.tray_hwnd.load(Ordering::SeqCst);
            restore_window(ctx, hwnd, &self.tray_hidden, &self.tray_was_maximized);
        }
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
        MenuEvent::set_event_handler(None::<fn(tray_icon::menu::MenuEvent)>);
        self.tray_icon = None;
        self.tray_show_item = None;
        self.tray_exit_item = None;
    }

    /// Relabels the tray menu items after a live language switch (the rest of the UI
    /// also updates without a restart).
    pub(super) fn refresh_tray_language(&mut self) {
        let s = self.s().guardian;
        if let Some(item) = &self.tray_show_item {
            item.set_text(s.tray_show);
        }
        if let Some(item) = &self.tray_exit_item {
            item.set_text(s.tray_exit);
        }
    }

    /// While Guardian is on, redirect the close button (titlebar "X" / File > Exit,
    /// both of which just send `ViewportCommand::Close`) to minimize-to-tray instead
    /// of actually closing -- unless the tray's own "Exit" item already approved a
    /// real exit via `tray_allow_exit`.
    pub(super) fn intercept_close_request(&mut self, ctx: &egui::Context) {
        if self.guardian_config.enabled
            && self.tray_icon.is_some()
            && ctx.input(|i| i.viewport().close_requested())
            && !self.tray_allow_exit.load(Ordering::SeqCst)
        {
            self.tray_was_maximized.store(self.window_maximized, Ordering::SeqCst);
            self.tray_hidden.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            let tag = self.s().tags.system;
            let msg = self.s().guardian.minimized_to_tray_log;
            self.push_log(tag, msg, true, false);
        }
    }

    /// Matches `copy_trader`'s UX: once minimized to tray, a plain left-click restores
    /// the window directly instead of popping the menu; once visible again, left-click
    /// goes back to showing the menu like a normal tray icon.
    pub(super) fn sync_tray_click_mode(&mut self, ctx: &egui::Context) {
        let Some(tray) = &self.tray_icon else {
            return;
        };
        let h = self.tray_hwnd.load(Ordering::SeqCst);
        let minimized_now = is_window_minimized(h, &self.tray_hidden)
            || ctx.input(|i| i.viewport().minimized == Some(true));
        let want_menu_on_left = !minimized_now;
        if want_menu_on_left != self.tray_menu_on_left_click {
            tray.set_show_menu_on_left_click(want_menu_on_left);
            self.tray_menu_on_left_click = want_menu_on_left;
        }
    }
}
