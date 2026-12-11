//! System tray integration for Guardian's close-button escalation: while Guardian is
//! enabled, the window's close button (custom titlebar "X" / File > Exit) minimizes
//! to the tray instead of quitting, so breach monitoring and enforcement keep running
//! even if the user tries to close the window. The tray icon's own "Exit" menu item
//! is the only way to actually quit while Guardian is on. Mirrors the sibling
//! `copy_trader` process's tray behavior (same crate, same click/menu/minimize logic).

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use super::AdvancedMetaApp;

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

fn restore_window(ctx: &egui::Context, hwnd: isize, hidden_to_tray: &AtomicBool) {
    hidden_to_tray.store(false, Ordering::SeqCst);

    #[cfg(windows)]
    {
        if hwnd != 0 {
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
                };
                if IsIconic(hwnd as _) != 0 {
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
                    restore_window(&ctx_tray, h, &hidden_tray);
                }
            }
            _ => {}
        }));

        let ctx_menu = ctx.clone();
        let allow_exit_menu = self.tray_allow_exit.clone();
        let hidden_menu = self.tray_hidden.clone();
        let hwnd_menu = self.tray_hwnd.clone();
        MenuEvent::set_event_handler(Some(move |event: tray_icon::menu::MenuEvent| {
            if event.id == show_id {
                let h = hwnd_menu.load(Ordering::SeqCst);
                restore_window(&ctx_menu, h, &hidden_menu);
            } else if event.id == exit_id {
                allow_exit_menu.store(true, Ordering::SeqCst);
                let h = hwnd_menu.load(Ordering::SeqCst);
                restore_window(&ctx_menu, h, &hidden_menu);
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
            restore_window(ctx, hwnd, &self.tray_hidden);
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
