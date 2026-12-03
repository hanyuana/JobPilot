use std::process::Command;
use std::thread;

/// Plays a native Windows alert sound (used for human verification / risk-control alerts).
pub fn play_alert_beep() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;
        MessageBeep(MB_ICONEXCLAMATION);
    }
}

/// Sends a non-blocking Windows desktop Toast/balloon notification in a background thread
/// with `CREATE_NO_WINDOW` so no console window ever flashes.
pub fn send_windows_notification(title: &str, message: &str) {
    let title_owned = title.trim().to_string();
    let msg_owned = message.trim().to_string();
    if title_owned.is_empty() && msg_owned.is_empty() {
        return;
    }

    #[cfg(windows)]
    thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let esc_xml = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "&apos;")
        };

        let safe_title = esc_xml(if title_owned.is_empty() {
            "BossHelper"
        } else {
            &title_owned
        });
        let safe_msg = esc_xml(&msg_owned);

        // Use Windows WinRT ToastNotificationManager with PowerShell AppId for native Action Center toast
        let ps_script = format!(
            "$ErrorActionPreference='SilentlyContinue'; \
             [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null; \
             $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; \
             $xml.LoadXml('<toast><visual><binding template=\"ToastText02\"><text id=\"1\">{safe_title}</text><text id=\"2\">{safe_msg}</text></binding></visual></toast>'); \
             $toast = New-Object Windows.UI.Notifications.ToastNotification $xml; \
             $notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe'); \
             $notifier.Show($toast)"
        );

        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &ps_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    });

    #[cfg(not(windows))]
    {
        let _ = (title_owned, msg_owned);
    }
}
