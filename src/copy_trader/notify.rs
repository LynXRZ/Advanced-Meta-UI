//! Lightweight, non-blocking desktop toast notifications for Copy Trader.

/// Dispatches a Windows Toast notification in a detached background thread.
/// Never blocks the copier polling loop; silently no-ops on non-Windows hosts.
pub fn send_toast(title: &str, body: &str) {
    #[cfg(windows)]
    {
        let title = title.to_string();
        let body = body.to_string();
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            use std::process::{Command, Stdio};

            const CREATE_NO_WINDOW: u32 = 0x08000000;
            // Use env vars so quotes/newlines in symbol names or prices cannot break PowerShell syntax.
            const PS_SCRIPT: &str = "\
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
$xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
$texts = $xml.GetElementsByTagName('text'); \
$texts[0].AppendChild($xml.CreateTextNode($env:COPY_TRADER_TOAST_TITLE)) | Out-Null; \
$texts[1].AppendChild($xml.CreateTextNode($env:COPY_TRADER_TOAST_BODY)) | Out-Null; \
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show($toast)";

            let mut cmd = Command::new("powershell");
            cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", PS_SCRIPT])
                .env("COPY_TRADER_TOAST_TITLE", title)
                .env("COPY_TRADER_TOAST_BODY", body)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.spawn();
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}
