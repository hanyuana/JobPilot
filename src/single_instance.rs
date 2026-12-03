/// Enforces a single application instance and focuses the existing window when a second
/// instance is launched. Mirrors `app.requestSingleInstanceLock()` in `main.cjs`.
pub struct SingleInstanceLock {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl SingleInstanceLock {
    /// Attempts to acquire the single-instance lock.
    /// Returns `Some(SingleInstanceLock)` if this is the primary instance, or `None` if another
    /// instance is already running (after restoring and focusing the existing window).
    pub fn try_acquire() -> Option<Self> {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
            use windows_sys::Win32::System::Threading::CreateMutexW;

            let mutex_name: Vec<u16> = "Local\\BossHelperDesktopSingleInstanceMutex\0"
                .encode_utf16()
                .collect();
            let handle = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
            if handle.is_null() {
                return Some(Self { handle });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                focus_existing_boss_helper_window();
                let _ = windows_sys::Win32::Foundation::CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }

        #[cfg(not(windows))]
        {
            Some(Self {})
        }
    }
}

impl Drop for SingleInstanceLock {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if !self.handle.is_null() {
                let _ = windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(windows)]
pub fn focus_existing_boss_helper_window() -> bool {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, FindWindowW, IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow,
            HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE,
            SW_SHOW,
        };

        let title: Vec<u16> = "BossHelper\0".encode_utf16().collect();
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        // Restore even if the window was hidden to the system tray (SW_HIDE) or minimized
        ShowWindow(hwnd, SW_SHOW);
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        // Briefly toggle TOPMOST so Windows brings the window to front across processes
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            hwnd,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        true
    }
}
