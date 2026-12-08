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
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, EnumWindows, GetWindowTextW, IsIconic, SetForegroundWindow,
            SetWindowPos, ShowWindow, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE,
            SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
        };

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let mut buf = [0u16; 128];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title == "BossHelper" || title.starts_with("BossHelper - ") {
                    *(lparam as *mut HWND) = hwnd;
                    return 0;
                }
            }
            1
        }

        let mut hwnd: HWND = std::ptr::null_mut();
        EnumWindows(Some(enum_proc), (&mut hwnd as *mut HWND) as LPARAM);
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
