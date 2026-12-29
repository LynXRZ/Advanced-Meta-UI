//! Native Windows desktop notifications for Copy Trader (no PowerShell).

/// Dispatches a native Windows notification owned by Advanced Meta UI on a
/// detached background thread. Silently no-ops on non-Windows hosts.
pub fn send_toast(title: &str, body: &str) {
    #[cfg(windows)]
    {
        let title = title.to_string();
        let body = body.to_string();
        std::thread::spawn(move || {
            use std::sync::atomic::{AtomicU32, Ordering};
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            use windows_sys::Win32::UI::Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_LARGE_ICON, NIIF_USER,
                NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, LoadIconW, HWND_MESSAGE, IDI_APPLICATION,
            };

            static NEXT_UID: AtomicU32 = AtomicU32::new(100);

            fn copy_utf16_fixed<const N: usize>(dst: &mut [u16; N], src: &str) {
                let mut i = 0;
                for u in src.encode_utf16() {
                    if i + 1 >= N {
                        break;
                    }
                    dst[i] = u;
                    i += 1;
                }
                dst[i] = 0;
            }

            unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
                let class_w: Vec<u16> = "STATIC\0".encode_utf16().collect();
                let hwnd = CreateWindowExW(
                    0,
                    class_w.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    return;
                }

                // winres embeds assets/icon.ico at resource ID 1; fall back to default app icon.
                let mut hicon = LoadIconW(hinst, 1usize as *const u16);
                if hicon.is_null() {
                    hicon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
                }

                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = NEXT_UID.fetch_add(1, Ordering::Relaxed);
                nid.uFlags = NIF_ICON | NIF_TIP | NIF_INFO;
                nid.hIcon = hicon;
                nid.hBalloonIcon = hicon;
                nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
                copy_utf16_fixed(&mut nid.szTip, "Advanced Meta UI");
                copy_utf16_fixed(&mut nid.szInfoTitle, &title);
                copy_utf16_fixed(&mut nid.szInfo, &body);

                Shell_NotifyIconW(NIM_ADD, &nid);
                std::thread::sleep(std::time::Duration::from_millis(120));
                Shell_NotifyIconW(NIM_DELETE, &nid);
                DestroyWindow(hwnd);
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}
