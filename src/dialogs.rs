use std::path::PathBuf;

/// Shows a native Windows error/warning message box.
/// Mirrors `dialog.showErrorBox` and `dialog.showMessageBox` in `main.cjs`.
pub fn show_message_box(title: &str, message: &str, is_error: bool) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, MB_ICONERROR, MB_ICONWARNING, MB_OK,
        };
        let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let msg_w: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let flags = MB_OK | if is_error { MB_ICONERROR } else { MB_ICONWARNING };
        MessageBoxW(std::ptr::null_mut(), msg_w.as_ptr(), title_w.as_ptr(), flags);
    }
    #[cfg(not(windows))]
    {
        eprintln!("[{title}] (error={is_error}): {message}");
    }
}

/// Shows a native Windows Save File Dialog for saving a PDF resume.
/// Mirrors `dialog.showSaveDialog(parent, { title: '保存定制 PDF 简历', defaultPath: fileName, filters: [{ name: 'PDF 文档', extensions: ['pdf'] }] })`.
pub fn show_save_pdf_dialog(default_file_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            GetSaveFileNameW, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
            OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };

        let mut file_buf = vec![0u16; 1024];
        let initial_utf16: Vec<u16> = default_file_name.encode_utf16().collect();
        let copy_len = initial_utf16.len().min(file_buf.len() - 1);
        file_buf[..copy_len].copy_from_slice(&initial_utf16[..copy_len]);

        // Double-null-terminated filter string: "PDF 文档 (*.pdf)\0*.pdf\0\0"
        let filter: Vec<u16> = "PDF 文档 (*.pdf)\0*.pdf\0\0".encode_utf16().collect();
        let title: Vec<u16> = "保存定制 PDF 简历\0".encode_utf16().collect();
        let def_ext: Vec<u16> = "pdf\0".encode_utf16().collect();

        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = def_ext.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR;

        if GetSaveFileNameW(&mut ofn) != 0 {
            let nul_pos = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..nul_pos]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        let _ = default_file_name;
        None
    }
}

/// Shows a native Windows Save File Dialog for saving a `.zip` data backup.
pub fn show_save_backup_dialog(default_file_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            GetSaveFileNameW, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
            OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };

        let mut file_buf = vec![0u16; 1024];
        let initial_utf16: Vec<u16> = default_file_name.encode_utf16().collect();
        let copy_len = initial_utf16.len().min(file_buf.len() - 1);
        file_buf[..copy_len].copy_from_slice(&initial_utf16[..copy_len]);

        let filter: Vec<u16> = "ZIP 备份包 (*.zip)\0*.zip\0\0".encode_utf16().collect();
        let title: Vec<u16> = "导出 BossHelper 全量数据备份\0".encode_utf16().collect();
        let def_ext: Vec<u16> = "zip\0".encode_utf16().collect();

        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = def_ext.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR;

        if GetSaveFileNameW(&mut ofn) != 0 {
            let nul_pos = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..nul_pos]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        let _ = default_file_name;
        None
    }
}

/// Shows a native Windows Save File Dialog for exporting delivery records as `.csv` (Excel).
pub fn show_save_csv_dialog(default_file_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            GetSaveFileNameW, OFN_EXPLORER, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
            OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };

        let mut file_buf = vec![0u16; 1024];
        let initial_utf16: Vec<u16> = default_file_name.encode_utf16().collect();
        let copy_len = initial_utf16.len().min(file_buf.len() - 1);
        file_buf[..copy_len].copy_from_slice(&initial_utf16[..copy_len]);

        let filter: Vec<u16> = "Excel 表格 (*.csv)\0*.csv\0\0".encode_utf16().collect();
        let title: Vec<u16> = "导出已投递公司台账 (CSV)\0".encode_utf16().collect();
        let def_ext: Vec<u16> = "csv\0".encode_utf16().collect();

        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = def_ext.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR;

        if GetSaveFileNameW(&mut ofn) != 0 {
            let nul_pos = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..nul_pos]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        let _ = default_file_name;
        None
    }
}

/// Shows a native Windows Open File Dialog for selecting a local resume file (`.pdf`, `.docx`, `.txt`, `.md`).
pub fn show_open_resume_dialog() -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        };

        let mut file_buf = vec![0u16; 1024];
        let filter: Vec<u16> =
            "简历文件 (*.pdf;*.docx;*.txt;*.md)\0*.pdf;*.docx;*.txt;*.md\0PDF 简历 (*.pdf)\0*.pdf\0Word 简历 (*.docx)\0*.docx\0所有文件 (*.*)\0*.*\0\0"
                .encode_utf16()
                .collect();
        let title: Vec<u16> = "选择本地附件简历 (PDF / Word / TXT)\0".encode_utf16().collect();

        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;

        if GetOpenFileNameW(&mut ofn) != 0 {
            let nul_pos = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..nul_pos]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        None
    }
}

/// Shows a native Windows Open File Dialog for selecting a `.zip` backup to restore.
pub fn show_open_backup_dialog() -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        };

        let mut file_buf = vec![0u16; 1024];
        let filter: Vec<u16> = "ZIP 备份包 (*.zip)\0*.zip\0\0".encode_utf16().collect();
        let title: Vec<u16> = "选择要恢复的 BossHelper 备份文件\0".encode_utf16().collect();

        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

        if GetOpenFileNameW(&mut ofn) != 0 {
            let nul_pos = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let path_str = String::from_utf16_lossy(&file_buf[..nul_pos]);
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        None
    }
}
