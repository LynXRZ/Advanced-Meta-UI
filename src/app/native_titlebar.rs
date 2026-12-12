//! Windows-only: lets the custom-drawn minimize/maximize/close buttons behave
//! like the real system ones, specifically so hovering the maximize button
//! shows Windows 11's Snap Layout flyout. `winit`'s `with_decorations(false)`
//! already keeps `WS_SYSMENU | WS_MAXIMIZEBOX | WS_MINIMIZEBOX` (it only
//! strips `WS_CAPTION`/`WS_SIZEBOX`) and already shrinks the non-client area
//! to nothing via its own `WM_NCCALCSIZE` handling, so the only missing
//! piece is `WM_NCHITTEST`: Windows only offers the Snap Layout flyout (and
//! native press/click handling) for a point hit-tested as `HTMAXBUTTON`.
//! This subclasses the window's WndProc to answer `WM_NCHITTEST` with
//! `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE` whenever the cursor is inside the
//! matching button's screen rect, updated every frame from wherever egui
//! actually painted it, and forwards everything else to winit's own WndProc
//! unchanged.

#[cfg(target_os = "windows")]
mod imp {
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, SetWindowLongPtrW, GWLP_WNDPROC, HTCLOSE, HTMAXBUTTON, HTMINBUTTON,
        WM_NCHITTEST,
    };

    thread_local! {
        static ORIGINAL_WNDPROC: Cell<isize> = Cell::new(0);
        static BUTTON_RECTS: Cell<[RECT; 3]> = Cell::new([RECT { left: 0, top: 0, right: 0, bottom: 0 }; 3]);
    }

    fn point_in_rect(r: RECT, x: i32, y: i32) -> bool {
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCHITTEST {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let rects = BUTTON_RECTS.with(|r| r.get());
            if point_in_rect(rects[0], x, y) {
                return HTMINBUTTON as LRESULT;
            }
            if point_in_rect(rects[1], x, y) {
                return HTMAXBUTTON as LRESULT;
            }
            if point_in_rect(rects[2], x, y) {
                return HTCLOSE as LRESULT;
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
            let prev =
                SetWindowLongPtrW(hwnd as HWND, GWLP_WNDPROC, subclass_proc as *const () as isize);
            if prev != 0 {
                ORIGINAL_WNDPROC.with(|p| p.set(prev));
            }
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
}

#[cfg(target_os = "windows")]
pub(super) use imp::{install, update_button_rects};

#[cfg(not(target_os = "windows"))]
pub(super) fn install(_hwnd: isize) {}

#[cfg(not(target_os = "windows"))]
pub(super) fn update_button_rects(
    _hwnd: isize,
    _logical_rects: [eframe::egui::Rect; 3],
    _pixels_per_point: f32,
) {
}
