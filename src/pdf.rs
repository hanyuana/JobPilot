use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};

const PRINT_PAGE_STYLE: &str = r#"<style id="boss-helper-pdf-print-style">
@page {
  size: A4;
  margin: 0.55in;
}
html, body {
  -webkit-print-color-adjust: exact !important;
  print-color-adjust: exact !important;
}
</style>"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfSaveRequest {
    #[serde(default)]
    pub html: String,
    #[serde(default)]
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfSaveResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canceled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl PdfSaveResult {
    pub fn ok(path: impl Into<String>) -> Self {
        Self {
            success: true,
            canceled: None,
            file_path: Some(path.into()),
            error: None,
        }
    }

    pub fn canceled() -> Self {
        Self {
            success: false,
            canceled: Some(true),
            file_path: None,
            error: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            canceled: None,
            file_path: None,
            error: Some(msg.into()),
        }
    }
}

/// Normalizes the default PDF filename, falling back to `"定制简历.pdf"`.
pub fn normalize_pdf_filename(file_name: Option<&str>) -> String {
    let raw: String = file_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("定制简历.pdf")
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' | '\t'))
        .take(96)
        .collect();
    let cleaned = if raw.trim().is_empty() {
        "定制简历.pdf".to_string()
    } else {
        raw.trim().to_string()
    };
    if cleaned.to_ascii_lowercase().ends_with(".pdf") {
        cleaned
    } else {
        format!("{cleaned}.pdf")
    }
}

/// Injects A4 page size (0.55in margins) and background color print preservation into the HTML.
pub fn prepare_printable_html(html: &str) -> String {
    if let Some(head_idx) = html.to_ascii_lowercase().find("</head>") {
        let mut out = String::with_capacity(html.len() + PRINT_PAGE_STYLE.len() + 4);
        out.push_str(&html[..head_idx]);
        out.push_str(PRINT_PAGE_STYLE);
        out.push_str(&html[head_idx..]);
        out
    } else {
        format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\">{PRINT_PAGE_STYLE}</head><body>{html}</body></html>")
    }
}

/// Locates an installed Chromium-based browser (Edge or Chrome) on Windows for headless PDF printing.
pub fn find_chromium_browser() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ];
    for candidate in candidates {
        let path = PathBuf::from(candidate);
        if path.exists() {
            return Some(path);
        }
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        for rel in [
            r"Microsoft\Edge\Application\msedge.exe",
            r"Google\Chrome\Application\chrome.exe",
        ] {
            let p = PathBuf::from(&local_app_data).join(rel);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// Renders an HTML string into an A4 PDF file at `output_pdf_path`.
pub fn render_html_to_pdf_file(html: &str, output_pdf_path: &Path) -> Result<()> {
    if html.trim().is_empty() {
        return Err(anyhow!("没有可生成的简历内容"));
    }
    let browser = find_chromium_browser()
        .ok_or_else(|| anyhow!("未找到 Microsoft Edge 或 Chrome 浏览器用于生成 PDF"))?;

    let ts = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let prepared_html = prepare_printable_html(html);
    let temp_html_path = std::env::temp_dir().join(format!("boss_helper_resume_{ts}.html"));
    let temp_pdf_path = std::env::temp_dir().join(format!("boss_helper_resume_{ts}.pdf"));
    let temp_profile_dir = std::env::temp_dir().join(format!("boss_helper_pdf_profile_{ts}"));
    fs::write(&temp_html_path, prepared_html.as_bytes())?;

    if let Some(parent) = output_pdf_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let file_url = url::Url::from_file_path(&temp_html_path)
        .map(|u| u.to_string())
        .unwrap_or_else(|_| temp_html_path.to_string_lossy().to_string());

    let mut cmd = Command::new(&browser);
    cmd.arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--no-pdf-header-footer")
        .arg("--print-to-pdf-no-header")
        .arg(format!("--user-data-dir={}", temp_profile_dir.display()))
        .arg(format!("--print-to-pdf={}", temp_pdf_path.display()))
        .arg(&file_url);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd.output();

    let _ = fs::remove_file(&temp_html_path);
    let _ = fs::remove_dir_all(&temp_profile_dir);

    let render_ok = match output {
        Ok(out) if out.status.success() && temp_pdf_path.exists() => {
            fs::metadata(&temp_pdf_path).map(|m| m.len() > 200).unwrap_or(false)
        }
        Ok(out) => {
            let _ = fs::remove_file(&temp_pdf_path);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let hint: String = stderr.trim().chars().take(180).collect();
            return Err(anyhow!("PDF 渲染进程退出码异常 ({}): {}", out.status, hint));
        }
        Err(err) => {
            let _ = fs::remove_file(&temp_pdf_path);
            return Err(anyhow!("无法启动 PDF 渲染进程: {err}"));
        }
    };

    if !render_ok {
        let _ = fs::remove_file(&temp_pdf_path);
        return Err(anyhow!("浏览器未能生成有效的 PDF 文件"));
    }

    // 先写临时文件再覆盖目标文件：若旧 PDF 正被阅读器打开锁定，自动在同目录另存带时间戳副本，绝不白等
    let copy_res = fs::copy(&temp_pdf_path, output_pdf_path);
    match copy_res {
        Ok(_) => {
            let _ = fs::remove_file(&temp_pdf_path);
            Ok(())
        }
        Err(err) => {
            let stem = output_pdf_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("定制简历");
            let suffix = chrono::Local::now().format("%H%M%S");
            let fallback = output_pdf_path.with_file_name(format!("{stem}_{suffix}.pdf"));
            if fs::copy(&temp_pdf_path, &fallback).is_ok() {
                let _ = fs::remove_file(&temp_pdf_path);
                return Err(anyhow!(
                    "原文件正被阅读器打开占用无法覆盖，已自动为您另存为新文件：{}",
                    fallback.display()
                ));
            }
            let _ = fs::remove_file(&temp_pdf_path);
            Err(anyhow!(
                "写入目标 PDF 失败（请确认该 PDF 未被 Edge/WPS 等阅读器打开占用，或另存为新文件名）: {err}"
            ))
        }
    }
}

/// Handles a `resume:save-pdf` request using the provided file-picker callback.
/// Mirrors `ipcMain.handle('resume:save-pdf', ...)` in `main.cjs`.
pub fn handle_save_pdf_with_picker<F, R>(
    req: PdfSaveRequest,
    pick_save_path: F,
    render_fn: R,
) -> PdfSaveResult
where
    F: FnOnce(&str) -> Option<PathBuf>,
    R: FnOnce(&str, &Path) -> Result<()>,
{
    if req.html.trim().is_empty() {
        return PdfSaveResult::err("没有可生成的简历内容");
    }
    let default_name = normalize_pdf_filename(req.file_name.as_deref());
    let Some(target_path) = pick_save_path(&default_name) else {
        return PdfSaveResult::canceled();
    };
    match render_fn(&req.html, &target_path) {
        Ok(()) => PdfSaveResult::ok(target_path.to_string_lossy().to_string()),
        Err(err) => PdfSaveResult::err(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_html_returns_expected_error() {
        let res = handle_save_pdf_with_picker(
            PdfSaveRequest {
                html: "".to_string(),
                file_name: None,
            },
            |_| unreachable!("picker should not be called when html is empty"),
            |_, _| Ok(()),
        );
        assert_eq!(res, PdfSaveResult::err("没有可生成的简历内容"));
    }

    #[test]
    fn test_canceled_dialog_returns_canceled_result() {
        let res = handle_save_pdf_with_picker(
            PdfSaveRequest {
                html: "<h1>简历</h1>".to_string(),
                file_name: Some("张三_Rust工程师".to_string()),
            },
            |default_name| {
                assert_eq!(default_name, "张三_Rust工程师.pdf");
                None
            },
            |_, _| Ok(()),
        );
        assert_eq!(res, PdfSaveResult::canceled());
    }

    #[test]
    fn test_prepare_printable_html_injects_a4_style() {
        let html = "<html><head><title>简历</title></head><body>Hello</body></html>";
        let prepared = prepare_printable_html(html);
        assert!(prepared.contains("size: A4;"));
        assert!(prepared.contains("margin: 0.55in;"));
    }
}
