use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{anyhow, Context, Result};

/// Extracts clean text from a PDF byte slice (supports Chinese/English ToUnicode CMaps).
pub fn extract_text_from_pdf_bytes(bytes: &[u8]) -> Result<String> {
    if bytes.is_empty() {
        return Err(anyhow!("PDF 内容为空"));
    }
    let raw = pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| anyhow!("解析 PDF 文本失败（若为纯图片扫描版简历请先转为文字版或直接粘贴）: {e}"))?;
    let cleaned = normalize_extracted_text(&raw);
    if cleaned.chars().count() < 15 {
        return Err(anyhow!(
            "未能从该 PDF 提取出有效文字（可能是图片扫描版 PDF，建议直接复制简历文字粘贴）"
        ));
    }
    Ok(cleaned)
}

/// Extracts clean text from a local `.pdf`, `.docx`, `.txt`, or `.md` resume file.
pub fn extract_text_from_resume_file(path: &Path) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "pdf" => {
            let bytes = fs::read(path).with_context(|| format!("无法读取文件: {}", path.display()))?;
            extract_text_from_pdf_bytes(&bytes)
        }
        "docx" => extract_text_from_docx_file(path),
        "txt" | "md" | "markdown" => {
            let raw = fs::read_to_string(path)
                .with_context(|| format!("无法读取文本文件: {}", path.display()))?;
            let cleaned = normalize_extracted_text(&raw);
            if cleaned.chars().count() < 10 {
                return Err(anyhow!("文件内容过短或为空"));
            }
            Ok(cleaned)
        }
        _ => Err(anyhow!("暂不支持的文件格式 .{ext}，请选择 PDF / DOCX / TXT / MD 简历")),
    }
}

fn extract_text_from_docx_file(path: &Path) -> Result<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let escaped = path.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             Add-Type -AssemblyName System.IO.Compression.FileSystem; \
             $zip = [System.IO.Compression.ZipFile]::OpenRead('{escaped}'); \
             try {{ \
               $entry = $zip.GetEntry('word/document.xml'); \
               if ($null -eq $entry) {{ throw 'not a valid docx' }} \
               $sr = New-Object System.IO.StreamReader($entry.Open(), [System.Text.Encoding]::UTF8); \
               $xml = $sr.ReadToEnd(); $sr.Close(); \
               $xml = $xml -replace '</w:p>', \"`n\" -replace '<[^>]+>', ''; \
               Write-Output ([System.Net.WebUtility]::HtmlDecode($xml)) \
             }} finally {{ $zip.Dispose() }}"
        );

        let output = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .context("调用 PowerShell 解析 DOCX 失败")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("解析 DOCX 失败: {}", stderr.trim()));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let cleaned = normalize_extracted_text(&text);
        if cleaned.chars().count() < 15 {
            return Err(anyhow!("未能从 DOCX 中提取出有效简历文字"));
        }
        Ok(cleaned)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err(anyhow!("当前系统暂不支持解析 DOCX"))
    }
}

pub fn normalize_extracted_text(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank_run = 0usize;
    for line in raw.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            blank_run = 0;
            lines.push(trimmed.to_string());
        }
    }
    let joined = lines.join("\n").trim().to_string();
    joined.chars().take(12000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_extracted_text_collapses_blank_lines() {
        let raw = "  张三  \r\n\r\n\r\n  前端开发工程师 \n\n  熟悉 Vue3 / React  ";
        assert_eq!(
            normalize_extracted_text(raw),
            "张三\n\n前端开发工程师\n\n熟悉 Vue3 / React"
        );
    }

    #[test]
    fn test_extract_txt_resume_file() {
        let path = std::env::temp_dir().join(format!(
            "boss_helper_resume_{}.txt",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::write(&path, "张三\n资深前端开发工程师，5年 Vue3 / React / TypeScript 经验").unwrap();
        let text = extract_text_from_resume_file(&path).unwrap();
        assert!(text.contains("Vue3"));
        let _ = fs::remove_file(&path);
    }
}
