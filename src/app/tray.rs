//! System tray integration for Guardian's close-button escalation: while Guardian is
//! enabled, the window's close button (custom titlebar "X" / File > Exit) minimizes
//! to the tray instead of quitting, so breach monitoring and enforcement keep running
//! even if the user tries to close the window. The tray icon's own "Exit" menu item
//! is the only way to actually quit while Guardian is on. Mirrors the sibling
//! `copy_trader` process's tray behavior (same crate, same click/menu/minimize logic).

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;

use eframe::egui::{self, RichText};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::theme::ThemePalette;

use super::AdvancedMetaApp;

#[derive(Debug, Clone, Copy)]
pub(super) enum TrayMenuAction {
    Show,
    SetMultiCopy(bool),
    SetGuardian(bool),
    RequestExit,
}

pub(super) struct TrayMenuHandles {
    show_item: MenuItem,
    multi_submenu: Submenu,
    multi_on: CheckMenuItem,
    multi_off: CheckMenuItem,
    guardian_submenu: Submenu,
    guardian_on: CheckMenuItem,
    guardian_off: CheckMenuItem,
    exit_item: MenuItem,
    last_lang: crate::i18n::Language,
    last_multi: bool,
    last_guardian: bool,
}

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
                use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    BringWindowToTop, GetForegroundWindow, GetWindowLongW, GetWindowThreadProcessId,
                    IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow, GWL_EXSTYLE,
                    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
                    SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED, WS_EX_TOPMOST,
                };
                if want_max {
                    ShowWindow(hwnd as _, SW_SHOWMAXIMIZED);
                } else if IsIconic(hwnd as _) != 0 {
                    ShowWindow(hwnd as _, SW_RESTORE);
                } else {
                    ShowWindow(hwnd as _, SW_SHOW);
                }
                BringWindowToTop(hwnd as _);
                if SetForegroundWindow(hwnd as _) == 0 {
                    let fg = GetForegroundWindow();
                    let fg_tid = if !fg.is_null() {
                        GetWindowThreadProcessId(fg, std::ptr::null_mut())
                    } else {
                        0
                    };
                    let cur_tid = GetCurrentThreadId();
                    if fg_tid != 0 && fg_tid != cur_tid {
                        AttachThreadInput(cur_tid, fg_tid, 1);
                        BringWindowToTop(hwnd as _);
                        SetForegroundWindow(hwnd as _);
                        AttachThreadInput(cur_tid, fg_tid, 0);
                    }
                    if SetForegroundWindow(hwnd as _) == 0 {
                        let was_topmost = (GetWindowLongW(hwnd as _, GWL_EXSTYLE) & WS_EX_TOPMOST as i32) != 0;
                        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
                        SetWindowPos(hwnd as _, HWND_TOPMOST, 0, 0, 0, 0, flags);
                        if !was_topmost {
                            SetWindowPos(hwnd as _, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                        }
                        SetForegroundWindow(hwnd as _);
                    }
                }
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
    fn background_protection_active(&self) -> bool {
        self.guardian_config.enabled || self.multi_copy_enabled
    }

    fn tray_labels(lang: crate::i18n::Language, multi_on: bool, guardian_on: bool) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
        let multi_sub = lang.pick(if multi_on {
            [
                "Multi Accounts: On",
                "Çoklu Hesap: Açık",
                "Mehrere Konten: Ein",
                "Multi-comptes : activé",
                "Multicuenta: activada",
                "Multi-conto: attivo",
                "Multicontas: ativado",
                "मल्टी-अकाउंट: चालू",
                "Мультисчета: вкл.",
                "ملٹی اکاؤنٹس: آن",
            ]
        } else {
            [
                "Multi Accounts: Off",
                "Çoklu Hesap: Kapalı",
                "Mehrere Konten: Aus",
                "Multi-comptes : désactivé",
                "Multicuenta: desactivada",
                "Multi-conto: disattivo",
                "Multicontas: desativado",
                "मल्टी-अकाउंट: बंद",
                "Мультисчета: выкл.",
                "ملٹی اکاؤنٹس: آف",
            ]
        });
        let guard_sub = lang.pick(if guardian_on {
            [
                "Guardian: On",
                "Guardian: Açık",
                "Guardian: Ein",
                "Guardian : activé",
                "Guardian: activado",
                "Guardian: attivo",
                "Guardian: ativado",
                "Guardian: चालू",
                "Guardian: вкл.",
                "Guardian: آن",
            ]
        } else {
            [
                "Guardian: Off",
                "Guardian: Kapalı",
                "Guardian: Aus",
                "Guardian : désactivé",
                "Guardian: desactivado",
                "Guardian: disattivo",
                "Guardian: desativado",
                "Guardian: बंद",
                "Guardian: выкл.",
                "Guardian: آف",
            ]
        });
        let on_lbl = lang.pick([
            "On",
            "Açık",
            "Ein",
            "Activé",
            "Activado",
            "Attivo",
            "Ativado",
            "चालू",
            "Вкл.",
            "آن",
        ]);
        let off_lbl = lang.pick([
            "Off",
            "Kapalı",
            "Aus",
            "Désactivé",
            "Desactivado",
            "Disattivo",
            "Desativado",
            "बंद",
            "Выкл.",
            "آف",
        ]);
        let tooltip = lang.pick([
            "Advanced Meta UI (Background Protection Active)",
            "Advanced Meta UI (Arka Plan Koruması Aktif)",
            "Advanced Meta UI (Hintergrundschutz aktiv)",
            "Advanced Meta UI (protection en arrière-plan active)",
            "Advanced Meta UI (protección en segundo plano activa)",
            "Advanced Meta UI (protezione in background attiva)",
            "Advanced Meta UI (proteção em segundo plano ativa)",
            "Advanced Meta UI (बैकग्राउंड सुरक्षा सक्रिय)",
            "Advanced Meta UI (фоновая защита активна)",
            "Advanced Meta UI (بیک گراؤنڈ تحفظ فعال)",
        ]);
        (multi_sub, guard_sub, on_lbl, off_lbl, tooltip)
    }

    /// Builds (or tears down) the system tray icon while Guardian or Multi Accounts copy
    /// is enabled, drains tray menu actions, and keeps submenu status labels synced.
    pub(super) fn sync_tray_icon(&mut self, ctx: &egui::Context) {
        self.drain_tray_actions(ctx);
        let want_tray = self.background_protection_active();
        if want_tray && self.tray_icon.is_none() {
            self.create_tray_icon(ctx);
        } else if !want_tray && self.tray_icon.is_some() {
            self.destroy_tray_icon(ctx);
        } else if self.tray_icon.is_some() {
            self.sync_tray_menu_status();
        }
    }

    fn drain_tray_actions(&mut self, ctx: &egui::Context) {
        let actions: Vec<TrayMenuAction> = {
            let Ok(mut guard) = self.tray_actions.lock() else {
                return;
            };
            std::mem::take(&mut *guard)
        };
        for act in actions {
            match act {
                TrayMenuAction::Show => {
                    let h = self.tray_hwnd.load(Ordering::SeqCst);
                    restore_window(ctx, h, &self.tray_hidden, &self.tray_was_maximized);
                }
                TrayMenuAction::SetMultiCopy(on) => {
                    self.multi_copy_enabled = on;
                    self.auto_copy_enabled = on;
                }
                TrayMenuAction::SetGuardian(on) => {
                    self.guardian_config.enabled = on;
                }
                TrayMenuAction::RequestExit => {
                    let h = self.tray_hwnd.load(Ordering::SeqCst);
                    restore_window(ctx, h, &self.tray_hidden, &self.tray_was_maximized);
                    if self.background_protection_active() {
                        self.show_tray_exit_warning = true;
                    } else {
                        self.tray_allow_exit.store(true, Ordering::SeqCst);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx.request_repaint();
                    }
                }
            }
        }
    }

    fn sync_tray_menu_status(&mut self) {
        let lang = self.language;
        let multi_on = self.multi_copy_enabled;
        let guard_on = self.guardian_config.enabled;
        let Some(h) = &mut self.tray_menu_handles else {
            return;
        };
        if h.last_lang == lang && h.last_multi == multi_on && h.last_guardian == guard_on {
            return;
        }
        let (multi_sub, guard_sub, on_lbl, off_lbl, tooltip) =
            Self::tray_labels(lang, multi_on, guard_on);
        h.multi_submenu.set_text(multi_sub);
        h.guardian_submenu.set_text(guard_sub);
        h.multi_on.set_text(on_lbl);
        h.multi_off.set_text(off_lbl);
        h.guardian_on.set_text(on_lbl);
        h.guardian_off.set_text(off_lbl);
        h.multi_on.set_checked(multi_on);
        h.multi_off.set_checked(!multi_on);
        h.guardian_on.set_checked(guard_on);
        h.guardian_off.set_checked(!guard_on);
        if let Some(tray) = &self.tray_icon {
            let _ = tray.set_tooltip(Some(tooltip));
        }
        h.last_lang = lang;
        h.last_multi = multi_on;
        h.last_guardian = guard_on;
    }

    fn create_tray_icon(&mut self, ctx: &egui::Context) {
        let s = self.s().guardian;
        let lang = self.language;
        let multi_on = self.multi_copy_enabled;
        let guard_on = self.guardian_config.enabled;
        let (multi_sub_lbl, guard_sub_lbl, on_lbl, off_lbl, tooltip) =
            Self::tray_labels(lang, multi_on, guard_on);

        let tray_menu = Menu::new();
        let show_item = MenuItem::new(s.tray_show, true, None);
        let multi_on_item = CheckMenuItem::new(on_lbl, true, multi_on, None);
        let multi_off_item = CheckMenuItem::new(off_lbl, true, !multi_on, None);
        let multi_submenu = Submenu::new(multi_sub_lbl, true);
        let _ = multi_submenu.append(&multi_on_item);
        let _ = multi_submenu.append(&multi_off_item);

        let guard_on_item = CheckMenuItem::new(on_lbl, true, guard_on, None);
        let guard_off_item = CheckMenuItem::new(off_lbl, true, !guard_on, None);
        let guardian_submenu = Submenu::new(guard_sub_lbl, true);
        let _ = guardian_submenu.append(&guard_on_item);
        let _ = guardian_submenu.append(&guard_off_item);

        let exit_item = MenuItem::new(s.tray_exit, true, None);

        let show_id = show_item.id().clone();
        let multi_on_id = multi_on_item.id().clone();
        let multi_off_id = multi_off_item.id().clone();
        let guard_on_id = guard_on_item.id().clone();
        let guard_off_id = guard_off_item.id().clone();
        let exit_id = exit_item.id().clone();

        let _ = tray_menu.append(&show_item);
        let _ = tray_menu.append(&PredefinedMenuItem::separator());
        let _ = tray_menu.append(&multi_submenu);
        let _ = tray_menu.append(&guardian_submenu);
        let _ = tray_menu.append(&PredefinedMenuItem::separator());
        let _ = tray_menu.append(&exit_item);

        let (rgba, w, h) = crate::icon::render_green_m_rgba(32);
        let built_icon = TrayIconImage::from_rgba(rgba, w, h).ok().and_then(|tray_img| {
            TrayIconBuilder::new()
                .with_menu(Box::new(tray_menu))
                .with_menu_on_left_click(true)
                .with_tooltip(tooltip)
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
        let actions_queue = self.tray_actions.clone();
        MenuEvent::set_event_handler(Some(move |event: tray_icon::menu::MenuEvent| {
            let act = if event.id == show_id {
                Some(TrayMenuAction::Show)
            } else if event.id == multi_on_id {
                Some(TrayMenuAction::SetMultiCopy(true))
            } else if event.id == multi_off_id {
                Some(TrayMenuAction::SetMultiCopy(false))
            } else if event.id == guard_on_id {
                Some(TrayMenuAction::SetGuardian(true))
            } else if event.id == guard_off_id {
                Some(TrayMenuAction::SetGuardian(false))
            } else if event.id == exit_id {
                Some(TrayMenuAction::RequestExit)
            } else {
                None
            };
            if let Some(a) = act {
                if let Ok(mut q) = actions_queue.lock() {
                    q.push(a);
                }
                ctx_menu.request_repaint();
            }
        }));

        self.tray_icon = Some(built_icon);
        self.tray_menu_handles = Some(TrayMenuHandles {
            show_item,
            multi_submenu,
            multi_on: multi_on_item,
            multi_off: multi_off_item,
            guardian_submenu,
            guardian_on: guard_on_item,
            guardian_off: guard_off_item,
            exit_item,
            last_lang: lang,
            last_multi: multi_on,
            last_guardian: guard_on,
        });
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
        self.tray_menu_handles = None;
    }

    /// Relabels the tray menu items after a live language switch (the rest of the UI
    /// also updates without a restart).
    pub(super) fn refresh_tray_language(&mut self) {
        let s = self.s().guardian;
        if let Some(h) = &self.tray_menu_handles {
            h.show_item.set_text(s.tray_show);
            h.exit_item.set_text(s.tray_exit);
        }
        self.sync_tray_menu_status();
    }

    /// While Guardian or Multi Accounts copy is on, redirect the close button (titlebar "X" /
    /// File > Exit) to minimize-to-tray instead of quitting -- unless the tray's own "Exit"
    /// item (and confirmation) already approved a real exit via `tray_allow_exit`.
    pub(super) fn intercept_close_request(&mut self, ctx: &egui::Context) {
        if self.background_protection_active()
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

    pub(super) fn render_tray_exit_warning(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.show_tray_exit_warning {
            return;
        }
        let lang = self.language;
        let guard_on = self.guardian_config.enabled;
        let multi_on = self.multi_copy_enabled;
        let title = lang.pick([
            "Confirm Exit",
            "Çıkışı Onayla",
            "Beenden bestätigen",
            "Confirmer la fermeture",
            "Confirmar salida",
            "Conferma uscita",
            "Confirmar saída",
            "बाहर निकलने की पुष्टि करें",
            "Подтверждение выхода",
            "باہر نکلنے کی تصدیق کریں",
        ]);
        let body = lang.pick(match (guard_on, multi_on) {
            (true, true) => [
                "Guardian and Multi Accounts are currently active. Exiting the application will stop all trade protection and account copying.\n\nAre you sure you want to exit?",
                "Guardian ve Çoklu Hesap şu anda aktif. Uygulamadan çıkarsanız tüm işlem koruması ve hesap kopyalama duracaktır.\n\nÇıkmak istediğinize emin misiniz?",
                "Guardian und Mehrfachkonten sind aktiv. Beim Beenden stoppen jeglicher Handelsschutz und das Kontokopieren.\n\nWirklich beenden?",
                "Guardian et Multi-comptes sont actifs. Quitter l'application arrêtera toute protection et la copie entre comptes.\n\nVoulez-vous vraiment quitter ?",
                "Guardian y Multicuenta están activos. Al salir se detendrán la protección de operaciones y la copia entre cuentas.\n\n¿Seguro que desea salir?",
                "Guardian e Multi-conto sono attivi. Uscendo si fermeranno la protezione delle operazioni e la copia tra conti.\n\nUscire davvero?",
                "Guardian e Multicontas estão ativos. Sair do aplicativo interromperá a proteção das operações e a cópia entre contas.\n\nDeseja realmente sair?",
                "Guardian और मल्टी-अकाउंट अभी सक्रिय हैं। ऐप से बाहर निकलने पर सारी ट्रेड सुरक्षा और खाता कॉपी करना बंद हो जाएगा।\n\nक्या आप वाकई बाहर निकलना चाहते हैं?",
                "Guardian и мультисчета сейчас активны. При выходе из приложения вся защита сделок и копирование между счетами прекратятся.\n\nВы действительно хотите выйти?",
                "Guardian اور ملٹی اکاؤنٹس اس وقت فعال ہیں۔ ایپ سے باہر نکلنے پر ٹریڈز کا تمام تحفظ اور اکاؤنٹ کاپی کرنا رک جائے گا۔\n\nکیا آپ واقعی باہر نکلنا چاہتے ہیں؟",
            ],
            (true, false) => [
                "Guardian is currently active. Exiting the application will stop all trade protection.\n\nAre you sure you want to exit?",
                "Guardian şu anda aktif. Uygulamadan çıkarsanız tüm işlem koruması duracaktır.\n\nÇıkmak istediğinize emin misiniz?",
                "Guardian ist aktiv. Beim Beenden stoppt jeglicher Handelsschutz.\n\nWirklich beenden?",
                "Guardian est actif. Quitter l'application arrêtera toute protection des trades.\n\nVoulez-vous vraiment quitter ?",
                "Guardian está activo. Al salir se detendrá toda la protección de operaciones.\n\n¿Seguro que desea salir?",
                "Guardian è attivo. Uscendo si fermerà ogni protezione delle operazioni.\n\nUscire davvero?",
                "O Guardian está ativo. Sair do aplicativo interromperá toda a proteção das operações.\n\nDeseja realmente sair?",
                "Guardian अभी सक्रिय है। ऐप से बाहर निकलने पर सारी ट्रेड सुरक्षा बंद हो जाएगी।\n\nक्या आप वाकई बाहर निकलना चाहते हैं?",
                "Guardian сейчас активен. При выходе из приложения вся защита сделок прекратится.\n\nВы действительно хотите выйти?",
                "Guardian اس وقت فعال ہے۔ ایپ سے باہر نکلنے پر ٹریڈز کا تمام تحفظ رک جائے گا۔\n\nکیا آپ واقعی باہر نکلنا چاہتے ہیں؟",
            ],
            (false, true) => [
                "Multi Accounts is currently active. Exiting the application will stop all account copying.\n\nAre you sure you want to exit?",
                "Çoklu Hesap şu anda aktif. Uygulamadan çıkarsanız tüm hesap kopyalama duracaktır.\n\nÇıkmak istediğinize emin misiniz?",
                "Mehrfachkonten sind aktiv. Beim Beenden stoppt das gesamte Kontokopieren.\n\nWirklich beenden?",
                "Multi-comptes est actif. Quitter l'application arrêtera toute la copie entre comptes.\n\nVoulez-vous vraiment quitter ?",
                "Multicuenta está activo. Al salir se detendrá toda la copia entre cuentas.\n\n¿Seguro que desea salir?",
                "Multi-conto è attivo. Uscendo si fermerà tutta la copia tra conti.\n\nUscire davvero?",
                "Multicontas está ativo. Sair do aplicativo interromperá toda a cópia entre contas.\n\nDeseja realmente sair?",
                "मल्टी-अकाउंट अभी सक्रिय है। ऐप से बाहर निकलने पर खातों की सारी कॉपी बंद हो जाएगी।\n\nक्या आप वाकई बाहर निकलना चाहते हैं?",
                "Мультисчета сейчас активны. При выходе из приложения копирование между счетами прекратится.\n\nВы действительно хотите выйти?",
                "ملٹی اکاؤنٹس اس وقت فعال ہے۔ ایپ سے باہر نکلنے پر اکاؤنٹس کی تمام کاپی رک جائے گی۔\n\nکیا آپ واقعی باہر نکلنا چاہتے ہیں؟",
            ],
            (false, false) => [
                "Are you sure you want to exit?",
                "Çıkmak istediğinize emin misiniz?",
                "Wirklich beenden?",
                "Voulez-vous vraiment quitter ?",
                "¿Seguro que desea salir?",
                "Uscire davvero?",
                "Deseja realmente sair?",
                "क्या आप वाकई बाहर निकलना चाहते हैं?",
                "Вы действительно хотите выйти?",
                "کیا آپ واقعی باہر نکلنا چاہتے ہیں؟",
            ],
        });
        let mut open = true;
        let mut confirm_exit = false;
        let mut cancel_exit = false;
        let screen_rect = ctx.content_rect();
        egui::Area::new(egui::Id::NULL.with("tray_exit_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
                let scrim = if pal.is_dark {
                    egui::Color32::from_rgba_unmultiplied(10, 14, 22, 150)
                } else {
                    egui::Color32::from_rgba_unmultiplied(15, 23, 42, 95)
                };
                ui.painter().rect_filled(rect, 0.0, scrim);
            });

        egui::Window::new(title)
            .id(egui::Id::NULL.with("tray_exit_warning"))
            .order(egui::Order::Tooltip)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .auto_sized()
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(390.0);
                super::modal_title_bar(ui, title, &mut open);
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(body).color(pal.warn_fg)).wrap());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let exit_lbl = lang.pick([
                        "Exit Anyway",
                        "Yine de Çık",
                        "Trotzdem beenden",
                        "Quitter quand même",
                        "Salir de todos modos",
                        "Esci comunque",
                        "Sair mesmo assim",
                        "फिर भी बाहर निकलें",
                        "Всё равно выйти",
                        "پھر بھی باہر نکلیں",
                    ]);
                    let cancel_lbl = lang.pick([
                        "Cancel",
                        "İptal",
                        "Abbrechen",
                        "Annuler",
                        "Cancelar",
                        "Annulla",
                        "Cancelar",
                        "रद्द करें",
                        "Отмена",
                        "منسوخ کریں",
                    ]);
                    if ui
                        .button(RichText::new(exit_lbl).strong().color(pal.err_fg))
                        .clicked()
                    {
                        confirm_exit = true;
                    }
                    if ui.button(cancel_lbl).clicked() {
                        cancel_exit = true;
                    }
                });
            });
        if confirm_exit {
            self.show_tray_exit_warning = false;
            self.tray_allow_exit.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        } else if cancel_exit || !open {
            self.show_tray_exit_warning = false;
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
