use std::thread;

/// Enables or disables Windows sleep prevention (`SetThreadExecutionState`)
/// so long background auto-delivery runs do not get interrupted by system sleep.
pub fn set_prevent_sleep(enable: bool) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };
        let flags = if enable {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        SetThreadExecutionState(flags);
    }
    #[cfg(not(windows))]
    {
        let _ = enable;
    }
}

/// Spawns a lightweight background thread registering the global Boss Key (`Alt + Shift + B`)
/// using native Win32 `RegisterHotKey`. Invokes `on_trigger` each time the hotkey is pressed.
pub fn spawn_boss_key_listener<F>(on_trigger: F)
where
    F: Fn() + Send + 'static,
{
    #[cfg(windows)]
    thread::spawn(move || unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

        const HOTKEY_ID: i32 = 0xB055;
        const VK_B: u32 = 0x42;

        if RegisterHotKey(
            std::ptr::null_mut(),
            HOTKEY_ID,
            MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            VK_B,
        ) == 0
        {
            return;
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_ID {
                on_trigger();
            }
        }

        UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
    });

    #[cfg(not(windows))]
    {
        let _ = on_trigger;
    }
}
