use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Context, Result};
use chrono::Local;

pub fn default_app_data_dir() -> PathBuf {
    dirs::data_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BossHelper")
}

pub fn default_backup_filename() -> String {
    let ts = Local::now().format("%Y%m%d-%H%M%S");
    format!("BossHelper-备份-{ts}.zip")
}

/// Exports `storage.json` and `images/` from `app_data_dir` into a `.zip` archive.
pub fn export_backup_zip(app_data_dir: &Path, dest_zip: &Path) -> Result<()> {
    let storage_file = app_data_dir.join("storage.json");
    let images_dir = app_data_dir.join("images");

    let mut sources: Vec<String> = Vec::new();
    if storage_file.exists() {
        sources.push(format!(
            "'{}'",
            storage_file.to_string_lossy().replace('\'', "''")
        ));
    }
    if images_dir.exists() {
        sources.push(format!(
            "'{}'",
            images_dir.to_string_lossy().replace('\'', "''")
        ));
    }

    if sources.is_empty() {
        return Err(anyhow!("当前没有可备份的配置或图片数据"));
    }

    if let Some(parent) = dest_zip.parent() {
        fs::create_dir_all(parent)?;
    }

    let dest_str = dest_zip.to_string_lossy().replace('\'', "''");
    let ps_script = format!(
        "Compress-Archive -Path @({}) -DestinationPath '{}' -Force",
        sources.join(", "),
        dest_str
    );

    let mut cmd = Command::new("powershell");
    cmd.env("PSModulePath", r"C:\Windows\System32\WindowsPowerShell\v1.0\Modules");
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

    let status = cmd.status().context("无法启动压缩进程")?;
    if !status.success() || !dest_zip.exists() {
        return Err(anyhow!("打包备份失败: {status}"));
    }
    Ok(())
}

/// Restores `storage.json` and `images/` from a `.zip` archive into `app_data_dir`.
pub fn restore_backup_zip(src_zip: &Path, app_data_dir: &Path) -> Result<()> {
    if !src_zip.exists() {
        return Err(anyhow!("备份文件不存在: {}", src_zip.display()));
    }
    fs::create_dir_all(app_data_dir)?;

    let src_str = src_zip.to_string_lossy().replace('\'', "''");
    let dest_str = app_data_dir.to_string_lossy().replace('\'', "''");
    let ps_script = format!("Expand-Archive -Path '{src_str}' -DestinationPath '{dest_str}' -Force");

    let mut cmd = Command::new("powershell");
    cmd.env("PSModulePath", r"C:\Windows\System32\WindowsPowerShell\v1.0\Modules");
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

    let status = cmd.status().context("无法启动解压进程")?;
    if !status.success() {
        return Err(anyhow!("解压恢复备份失败: {status}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backup_and_restore_roundtrip() {
        let ts = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let src_dir = std::env::temp_dir().join(format!("boss_helper_bak_src_{ts}"));
        let dst_dir = std::env::temp_dir().join(format!("boss_helper_bak_dst_{ts}"));
        let zip_path = std::env::temp_dir().join(format!("boss_helper_bak_{ts}.zip"));

        fs::create_dir_all(src_dir.join("images")).unwrap();
        fs::write(src_dir.join("storage.json"), r#"{"sync":{"hello":"world"}}"#).unwrap();
        fs::write(src_dir.join("images").join("img-test.bin"), b"pngdata").unwrap();

        export_backup_zip(&src_dir, &zip_path).unwrap();
        assert!(zip_path.exists());

        restore_backup_zip(&zip_path, &dst_dir).unwrap();
        assert_eq!(
            fs::read_to_string(dst_dir.join("storage.json")).unwrap(),
            r#"{"sync":{"hello":"world"}}"#
        );
        assert_eq!(
            fs::read(dst_dir.join("images").join("img-test.bin")).unwrap(),
            b"pngdata"
        );

        let _ = fs::remove_dir_all(&src_dir);
        let _ = fs::remove_dir_all(&dst_dir);
        let _ = fs::remove_file(&zip_path);
    }
}
