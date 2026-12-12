//! Windows-only: lets the custom-drawn minimize/maximize/close buttons behave
//! like the real system ones. `winit`'s `with_decorations(false)` already
//! keeps `WS_MAXIMIZEBOX | WS_MINIMIZEBOX` (it only strips
//! `WS_CAPTION`/`WS_SIZEBOX`) and already shrinks the non-client area to
//! nothing via its own `WM_NCCALCSIZE` handling. On top of that, this
//! subclasses the window's WndProc to:
//!
//! - Answer `WM_NCHITTEST` with `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE`
//!   whenever the cursor is inside the matching button's screen rect
//!   (updated every frame from wherever egui actually painted it) -- this
//!   alone is what makes Windows offer the Snap Layout flyout on hover.
//! - Swallow `WM_NCLBUTTONDOWN` for those same hit-test values (returning 0
//!   without forwarding it): `DefWindowProc`'s default handling of a
//!   caption-button press calls `SetCapture`, which hijacks the matching
//!   mouse-release into a plain client `WM_LBUTTONUP` instead of
//!   `WM_NCLBUTTONUP` -- so without this, the click-up handler below never
//!   actually received its message.
//! - Handle `WM_NCLBUTTONUP` for those hit-test values by posting the
//!   matching `WM_SYSCOMMAND` (`SC_MINIMIZE`/`SC_MAXIMIZE`/`SC_RESTORE`/
//!   `SC_CLOSE`) ourselves -- `DefWindowProc` doesn't auto-wire a caption
//!   button click into the real action for a window with no true
//!   `WS_CAPTION`. `winit`'s own WndProc already has a `WM_SYSCOMMAND` case
//!   that forwards those to `DefWindowProc`, which performs it.
//! - Strip `WS_SYSMENU` from the window style (keeping `WS_MAXIMIZEBOX`,
//!   which Snap Layouts specifically need) -- otherwise DWM briefly flashes
//!   its own default hover-highlight box (red for close) over the
//!   custom-painted buttons the instant a point hit-tests as one of them.
//!   Safe to do now that clicks no longer rely on `DefWindowProc`'s default
//!   button behavior at all.
//!
//! Everything not claimed by the above is forwarded to winit's own WndProc
//! unchanged.

#[cfg(target_os = "windows")]
mod imp {
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GetWindowLongPtrW, IsZoomed, PostMessageW, SetWindowLongPtrW,
        SetWindowPos, GWLP_WNDPROC, GWL_STYLE, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, SC_CLOSE,
        SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE,
        WM_SYSCOMMAND, WS_SYSMENU,
    };

    thread_local! {
        static ORIGINAL_WNDPROC: Cell<isize> = Cell::new(0);
        static BUTTON_RECTS: Cell<[RECT; 3]> = Cell::new([RECT { left: 0, top: 0, right: 0, bottom: 0 }; 3]);
        // egui/winit only track hover via client-area WM_MOUSEMOVE, but once a
        // point hit-tests as HTMINBUTTON/HTMAXBUTTON/HTCLOSE, Windows stops
        // sending those for it (and even fires WM_MOUSELEAVE on the
        // client-to-non-client transition) -- so egui's own `Response::hovered()`
        // for these buttons flickers true for one frame (whatever the last
        // client-side pointer position was) and then stays stuck false even
        // though the cursor is still sitting right there, which is why the
        // button's own hover-highlight painted a brief flash-then-vanish box.
        // Track hover here instead (0 = minimize, 1 = maximize, 2 = close),
        // from the WM_NCHITTEST stream that keeps firing regardless, so both
        // the top drawer's hover-to-stay-open check AND the buttons' own
        // paint code can use this instead of egui's stale pointer state.
        static HOVERED_INDEX: Cell<Option<u8>> = Cell::new(None);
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
                HOVERED_INDEX.with(|h| h.set(Some(0)));
                return HTMINBUTTON as LRESULT;
            }
            if point_in_rect(rects[1], x, y) {
                HOVERED_INDEX.with(|h| h.set(Some(1)));
                return HTMAXBUTTON as LRESULT;
            }
            if point_in_rect(rects[2], x, y) {
                HOVERED_INDEX.with(|h| h.set(Some(2)));
                return HTCLOSE as LRESULT;
            }
            HOVERED_INDEX.with(|h| h.set(None));
        } else if msg == WM_NCMOUSELEAVE {
            HOVERED_INDEX.with(|h| h.set(None));
        } else if msg == WM_NCLBUTTONDOWN {
            // DefWindowProc's default WM_NCLBUTTONDOWN handling for a
            // caption button calls SetCapture, which hijacks the matching
            // mouse-up into a plain client WM_LBUTTONUP instead of
            // WM_NCLBUTTONUP -- so the WM_NCLBUTTONUP branch below never
            // ran. Swallow the down-click for our 3 buttons so DefWindowProc
            // never sees it and never captures the mouse.
            if matches!(wparam as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) {
                return 0;
            }
        } else if msg == WM_NCLBUTTONUP {
            let sc = match wparam as u32 {
                HTMINBUTTON => Some(SC_MINIMIZE),
                HTMAXBUTTON => Some(if IsZoomed(hwnd) != 0 { SC_RESTORE } else { SC_MAXIMIZE }),
                HTCLOSE => Some(SC_CLOSE),
                _ => None,
            };
            if let Some(sc) = sc {
                PostMessageW(hwnd, WM_SYSCOMMAND, sc as usize, 0);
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
            // Stop DWM from flashing its own default hover-highlight box
            // (red for close) over the custom-painted buttons the instant a
            // point hit-tests as one of them -- it only does that for a
            // window that still advertises WS_SYSMENU. WS_MAXIMIZEBOX and
            // WS_MINIMIZEBOX must stay (Snap Layouts need WS_MAXIMIZEBOX);
            // clicks no longer depend on WS_SYSMENU since WM_NCLBUTTONDOWN/
            // WM_NCLBUTTONUP for our 3 buttons are handled explicitly above.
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
        HOVERED_INDEX.with(|h| h.get().is_some())
    }

    /// 0 = minimize, 1 = maximize/restore, 2 = close -- whichever of those
    /// screen rects (from the previous frame's `update_button_rects` call)
    /// the cursor currently sits in, per the live `WM_NCHITTEST` stream.
    pub(in crate::app) fn hovered_button_index() -> Option<u8> {
        HOVERED_INDEX.with(|h| h.get())
    }
}

#[cfg(target_os = "windows")]
pub(super) use imp::{hovered_button_index, install, is_hovering_any_button, update_button_rects};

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

#[cfg(not(target_os = "windows"))]
pub(super) fn hovered_button_index() -> Option<u8> {
    None
}
