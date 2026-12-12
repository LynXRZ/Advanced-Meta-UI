//! Windows-only: lets the custom-drawn minimize/maximize/close buttons behave
//! like the real system ones, specifically so hovering the maximize button
//! shows Windows 11's Snap Layout flyout. Follows the same recipe Firefox's
//! Gecko platform uses for its own custom titlebar (`widget/windows/nsWindow.cpp`,
//! which Zen Browser inherits unmodified): `winit`'s `with_decorations(false)`
//! already keeps `WS_MAXIMIZEBOX | WS_MINIMIZEBOX` (it only strips
//! `WS_CAPTION`/`WS_SIZEBOX`) and already shrinks the non-client area to
//! nothing via its own `WM_NCCALCSIZE` handling, so what's layered on here
//! is:
//! - `WM_NCHITTEST` answered with `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE`
//!   whenever the cursor is inside the matching button's screen rect
//!   (updated every frame from wherever egui actually painted it) -- this
//!   alone is what makes Windows offer the Snap Layout flyout on hover.
//! - `WM_NCLBUTTONUP` for those same hit-test values is handled explicitly,
//!   posting the matching `WM_SYSCOMMAND` (`SC_MINIMIZE`/`SC_MAXIMIZE`/
//!   `SC_RESTORE`/`SC_CLOSE`) -- `DefWindowProc` only auto-toggles on a
//!   caption click for a window with a *real* `WS_CAPTION`, which this one
//!   doesn't have, so without this the clicks landed but did nothing.
//! - `WS_SYSMENU` is stripped from the window style (keeping
//!   `WS_MAXIMIZEBOX`, which Snap Layouts specifically need) -- otherwise
//!   DWM draws its own small ghost min/max/close glyphs over the
//!   custom-painted ones the moment a point hit-tests as one of them.
//! - `DwmDefWindowProc` is given first refusal on every message (matching
//!   Gecko), in case DWM wants to handle something itself.
//!
//! Everything not claimed by the above is forwarded to winit's own WndProc
//! unchanged.

#[cfg(target_os = "windows")]
mod imp {
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::DwmDefWindowProc;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GetWindowLongPtrW, IsZoomed, PostMessageW, SetWindowLongPtrW,
        SetWindowPos, GWLP_WNDPROC, GWL_STYLE, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, SC_CLOSE,
        SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, WM_NCHITTEST, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_SYSCOMMAND,
        WS_SYSMENU,
    };

    thread_local! {
        static ORIGINAL_WNDPROC: Cell<isize> = Cell::new(0);
        static BUTTON_RECTS: Cell<[RECT; 3]> = Cell::new([RECT { left: 0, top: 0, right: 0, bottom: 0 }; 3]);
        // egui/winit only track hover via client-area WM_MOUSEMOVE, but once a
        // point hit-tests as HTMINBUTTON/HTMAXBUTTON/HTCLOSE, Windows stops
        // sending those for it (and even fires WM_MOUSELEAVE on the
        // client-to-non-client transition) -- so egui's own pointer position
        // goes stale/None while hovering these buttons. Track it here instead,
        // from the WM_NCHITTEST stream that keeps firing regardless, so the
        // top drawer's hover-to-stay-open check can fall back to this.
        static HOVERING_BUTTON: Cell<bool> = Cell::new(false);
    }

    fn point_in_rect(r: RECT, x: i32, y: i32) -> bool {
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    fn hit_test_button(x: i32, y: i32) -> Option<u32> {
        let rects = BUTTON_RECTS.with(|r| r.get());
        if point_in_rect(rects[0], x, y) {
            Some(HTMINBUTTON)
        } else if point_in_rect(rects[1], x, y) {
            Some(HTMAXBUTTON)
        } else if point_in_rect(rects[2], x, y) {
            Some(HTCLOSE)
        } else {
            None
        }
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let mut dwm_result: LRESULT = 0;
        if DwmDefWindowProc(hwnd, msg, wparam, lparam, &mut dwm_result) != 0 {
            return dwm_result;
        }

        if msg == WM_NCHITTEST {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            match hit_test_button(x, y) {
                Some(ht) => {
                    HOVERING_BUTTON.with(|h| h.set(true));
                    return ht as LRESULT;
                }
                None => HOVERING_BUTTON.with(|h| h.set(false)),
            }
        } else if msg == WM_NCMOUSELEAVE {
            HOVERING_BUTTON.with(|h| h.set(false));
        } else if msg == WM_NCLBUTTONUP {
            let sys_cmd = match wparam as u32 {
                HTMINBUTTON => Some(SC_MINIMIZE),
                HTMAXBUTTON => Some(if IsZoomed(hwnd) != 0 { SC_RESTORE } else { SC_MAXIMIZE }),
                HTCLOSE => Some(SC_CLOSE),
                _ => None,
            };
            if let Some(sys_cmd) = sys_cmd {
                PostMessageW(hwnd, WM_SYSCOMMAND, sys_cmd as usize, 0);
                return 0;
            }
        }
        let original = ORIGINAL_WNDPROC.with(|p| p.get());
        if original != 0 {
            let f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
                std::mem::transmute(original);
            CallWindowProcW(Some(f), hwnd, msg, wparam, lparam)
        } else {
            0
        }
    }

    pub(in crate::app) fn install(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        let already_installed = ORIGINAL_WNDPROC.with(|p| p.get() != 0);
        if already_installed {
            return;
        }
        unsafe {
            let hwnd = hwnd as HWND;
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, subclass_proc as *const () as isize);
            if prev != 0 {
                ORIGINAL_WNDPROC.with(|p| p.set(prev));
            }
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_SYSMENU as isize));
            SetWindowPos(
                hwnd,
                hwnd,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub(in crate::app) fn update_button_rects(
        hwnd: isize,
        logical_rects: [eframe::egui::Rect; 3],
        pixels_per_point: f32,
    ) {
        if hwnd == 0 {
            return;
        }
        let hwnd = hwnd as HWND;
        let screen_rects = logical_rects.map(|r| unsafe {
            let mut min = POINT {
                x: (r.min.x * pixels_per_point).round() as i32,
                y: (r.min.y * pixels_per_point).round() as i32,
            };
            let mut max = POINT {
                x: (r.max.x * pixels_per_point).round() as i32,
                y: (r.max.y * pixels_per_point).round() as i32,
            };
            ClientToScreen(hwnd, &mut min);
            ClientToScreen(hwnd, &mut max);
            RECT { left: min.x, top: min.y, right: max.x, bottom: max.y }
        });
        BUTTON_RECTS.with(|r| r.set(screen_rects));
    }

    pub(in crate::app) fn is_hovering_any_button() -> bool {
        HOVERING_BUTTON.with(|h| h.get())
    }
}

#[cfg(target_os = "windows")]
pub(super) use imp::{install, is_hovering_any_button, update_button_rects};

#[cfg(not(target_os = "windows"))]
pub(super) fn install(_hwnd: isize) {}

#[cfg(not(target_os = "windows"))]
pub(super) fn update_button_rects(
    _hwnd: isize,
    _logical_rects: [eframe::egui::Rect; 3],
    _pixels_per_point: f32,
) {
}

#[cfg(not(target_os = "windows"))]
pub(super) fn is_hovering_any_button() -> bool {
    false
}
