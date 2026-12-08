use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use crate::bridge::{ExtensionBundle, EMBEDDED_ICON_ICO, EMBEDDED_ICON_PNG};

/// Ensures an `.ico` icon file exists on disk so Windows shortcuts display the BossHelper logo.
pub fn ensure_app_ico_file(dir: &Path) -> PathBuf {
    let ico_path = dir.join("app.ico");
    let _ = fs::create_dir_all(dir);
    let needs_write = match fs::metadata(&ico_path) {
        Ok(meta) => meta.len() != EMBEDDED_ICON_ICO.len() as u64,
        Err(_) => true,
    };
    if needs_write {
        let _ = fs::write(&ico_path, EMBEDDED_ICON_ICO);
    }
    ico_path
}

/// Exports the embedded extension files (`content.css`, `boss.css`, `boss.js`, `icons/256.png`)
/// into `<base_dir>/resources/extension` so the user can freely inspect and edit them.
/// Existing files are preserved so user edits are never overwritten.
pub fn export_editable_extension_dir(base_dir: impl AsRef<Path>) -> Result<PathBuf> {
    let ext_dir = base_dir.as_ref().join("resources").join("extension");
    let content_scripts_dir = ext_dir.join("content-scripts");
    let assets_dir = ext_dir.join("assets");
    let icons_dir = ext_dir.join("icons");

    fs::create_dir_all(&content_scripts_dir)?;
    fs::create_dir_all(&assets_dir)?;
    fs::create_dir_all(&icons_dir)?;

    let embedded = ExtensionBundle::load_embedded_only()?;

    let content_css_path = content_scripts_dir.join("content.css");
    if !content_css_path.exists() {
        fs::write(&content_css_path, embedded.content_css.as_bytes())?;
    }

    let icon_path = icons_dir.join("256.png");
    if !icon_path.exists() {
        fs::write(&icon_path, EMBEDDED_ICON_PNG)?;
    }

    let readme_path = ext_dir.join("README-编辑说明.txt");
    if !readme_path.exists() {
        let guide = "BossHelper (全原生 Rust 极速引擎版)\r\n\
                     ===================================\r\n\
                     本版本已移除 4.65MB 旧版压缩脚本，采用原生 Rust + 轻量化引擎。\r\n";
        fs::write(&readme_path, guide.as_bytes())?;
    }

    Ok(ext_dir)
}

/// Creates a Windows `.lnk` shortcut pointing to `target_exe`, using `icon_ico` if available.
pub fn create_windows_shortcut(
    target_exe: &Path,
    shortcut_lnk: &Path,
    description: &str,
    icon_ico: Option<&Path>,
) -> Result<()> {
    let working_dir = target_exe
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_string_lossy();
    let target_str = target_exe.to_string_lossy();
    let lnk_str = shortcut_lnk.to_string_lossy();
    let icon_loc = match icon_ico {
        Some(p) if p.exists() => p.to_string_lossy().to_string(),
        _ => format!("{target_str},0"),
    };

    let ps_script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{lnk}'); \
         $s.TargetPath = '{target}'; \
         $s.WorkingDirectory = '{wd}'; \
         $s.Description = '{desc}'; \
         $s.IconLocation = '{icon}'; \
         $s.Save()",
        lnk = lnk_str.replace('\'', "''"),
        target = target_str.replace('\'', "''"),
        wd = working_dir.replace('\'', "''"),
        desc = description.replace('\'', "''"),
        icon = icon_loc.replace('\'', "''"),
    );

    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &ps_script,
    ]);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let status = cmd.status().context("无法调用 PowerShell 创建快捷方式")?;

    if !status.success() {
        anyhow::bail!("创建快捷方式失败: {status}");
    }
    Ok(())
}

/// Creates a Desktop shortcut for the currently running executable.
pub fn create_desktop_shortcut_for_current_exe() -> Result<PathBuf> {
    let exe_path = std::env::current_exe().context("无法获取当前程序路径")?;
    let desktop_dir = dirs::desktop_dir().context("无法定位桌面目录")?;
    let shortcut_path = desktop_dir.join("BossHelper.lnk");
    let ico_dir = dirs::data_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BossHelper");
    let ico_path = ensure_app_ico_file(&ico_dir);
    create_windows_shortcut(
        &exe_path,
        &shortcut_path,
        "BossHelper 桌面版 (Rust 轻量版)",
        Some(&ico_path),
    )?;
    Ok(shortcut_path)
}

/// Performs a one-click installation to `%LOCALAPPDATA%\Programs\BossHelper`,
/// extracts the editable `resources/extension` folder, and creates Desktop & Start Menu shortcuts.
pub fn install_application() -> Result<PathBuf> {
    let current_exe = std::env::current_exe().context("无法获取当前安装包路径")?;
    let local_app_data = dirs::data_local_dir().context("无法获取 LOCALAPPDATA 目录")?;
    let install_dir = local_app_data.join("Programs").join("BossHelper");
    fs::create_dir_all(&install_dir)?;

    let installed_exe = install_dir.join("BossHelper.exe");
    if current_exe != installed_exe {
        if let Err(err) = fs::copy(&current_exe, &installed_exe) {
            anyhow::bail!(
                "复制主程序失败（可能旧版 BossHelper 正在运行）：{err}\n请先右键右下角系统托盘退出正在运行的 BossHelper 后重试安装。"
            );
        }
    }

    export_editable_extension_dir(&install_dir)?;
    let ico_path = ensure_app_ico_file(&install_dir);

    if let Some(desktop) = dirs::desktop_dir() {
        let _ = create_windows_shortcut(
            &installed_exe,
            &desktop.join("BossHelper.lnk"),
            "BossHelper 桌面版 (Rust 轻量版)",
            Some(&ico_path),
        );
    }

    if let Some(data_dir) = dirs::data_dir() {
        let start_menu_dir = data_dir
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        if start_menu_dir.exists() {
            let _ = create_windows_shortcut(
                &installed_exe,
                &start_menu_dir.join("BossHelper.lnk"),
                "BossHelper 桌面版 (Rust 轻量版)",
                Some(&ico_path),
            );
        }
    }

    Ok(installed_exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_editable_extension_dir() {
        let temp_dir = std::env::temp_dir().join(format!(
            "boss_helper_export_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let ext_dir = export_editable_extension_dir(&temp_dir).unwrap();
        assert!(ext_dir.join("content-scripts").join("content.css").exists());
        assert!(ext_dir.join("icons").join("256.png").exists());
        assert!(ext_dir.join("README-编辑说明.txt").exists());
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
