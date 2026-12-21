use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai_proxy::{
    AiFetchRequest, AiHrReplyRequest, AiQuickAssistRequest, AiTailorResumeRequest,
};
use crate::amap::AmapCommuteRequest;
use crate::boss_engine::NATIVE_BOSS_ENGINE_JS;
use crate::comctx::ComctxMessage;
use crate::multi_platform::MULTI_PLATFORM_HELPER_JS;
use crate::pdf::PdfSaveResult;

const EMBEDDED_CONTENT_CSS: &str = "";
pub const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
pub const EMBEDDED_ICON_ICO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.ico"));

/// Typed IPC messages sent from the WebView (`window.ipc.postMessage`) to the Rust host.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum IpcRequest {
    Comctx { payload: ComctxMessage },
    #[serde(rename = "boss:verification-required")]
    VerificationRequired {
        #[serde(default)]
        message: Option<String>,
    },
    #[serde(rename = "boss:focus-verification")]
    FocusVerification,
    #[serde(rename = "resume:save-pdf")]
    SavePdf {
        #[serde(rename = "requestId", default)]
        request_id: Value,
        #[serde(default)]
        html: String,
        #[serde(rename = "fileName", default)]
        file_name: Option<String>,
    },
    #[serde(rename = "boss:page-ready")]
    PageReady { url: String },
    #[serde(rename = "boss:shortcut")]
    Shortcut { action: String },
    #[serde(rename = "ai:fetch")]
    AiFetch(AiFetchRequest),
    #[serde(rename = "ai:quick-assist")]
    AiQuickAssist(AiQuickAssistRequest),
    #[serde(rename = "ai:reply-hr")]
    AiReplyHr(AiHrReplyRequest),
    #[serde(rename = "ai:tailor-pdf")]
    AiTailorPdf(AiTailorResumeRequest),
    #[serde(rename = "ai:save-model")]
    AiSaveModel {
        #[serde(default)]
        provider: String,
        #[serde(rename = "baseUrl")]
        base_url: String,
        #[serde(rename = "apiKey")]
        api_key: String,
        model: String,
    },
    #[serde(rename = "amap:commute")]
    AmapCommute(AmapCommuteRequest),
    #[serde(rename = "delivery:record")]
    DeliveryRecord {
        platform: String,
        #[serde(default)]
        company: String,
        #[serde(rename = "jobTitle", default)]
        job_title: String,
        #[serde(default)]
        salary: String,
        #[serde(rename = "jobDesc", default)]
        job_desc: String,
    },
    #[serde(rename = "delivery:update-greeting")]
    DeliveryUpdateGreeting {
        #[serde(default)]
        platform: String,
        #[serde(default)]
        company: String,
        #[serde(rename = "jobTitle", default)]
        job_title: String,
        #[serde(default)]
        greeting: String,
    },
    #[serde(rename = "delivery:update-stage")]
    DeliveryUpdateStage {
        #[serde(default)]
        platform: String,
        #[serde(default)]
        company: String,
        #[serde(rename = "jobTitle", default)]
        job_title: String,
        #[serde(default)]
        stage: String,
        #[serde(rename = "hrNote", default)]
        hr_note: String,
    },
    #[serde(rename = "boss:resume-synced")]
    ResumeSynced {
        ok: bool,
        #[serde(default)]
        text: String,
        #[serde(default)]
        error: Option<String>,
    },
    #[serde(rename = "boss:resume-pdf-synced")]
    ResumePdfSynced {
        #[serde(rename = "base64Pdf", default)]
        base64_pdf: String,
        #[serde(default)]
        file_name: String,
    },
    #[serde(rename = "resume:import-local")]
    ImportLocalResume,
    #[serde(rename = "boss:toggle-hr-auto")]
    BossToggleHrAuto { enabled: bool },
    #[serde(rename = "audit:log")]
    AuditLog {
        #[serde(default)]
        platform: String,
        #[serde(rename = "pageUrl", default)]
        page_url: String,
        #[serde(default)]
        company: String,
        #[serde(rename = "jobTitle", default)]
        job_title: String,
        #[serde(rename = "stateFrom", default)]
        state_from: String,
        #[serde(rename = "stateTo", default)]
        state_to: String,
        #[serde(rename = "decisionReason", default)]
        decision_reason: String,
        #[serde(rename = "finalAction", default)]
        final_action: String,
        #[serde(rename = "retryCount", default)]
        retry_count: u32,
        #[serde(default)]
        error: String,
    },
}

/// Locates an external `resources/extension` directory if present next to the executable.
pub fn resolve_extension_dir() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidate = exe_dir.join("resources").join("extension");
            if candidate.exists() {
                return candidate;
            }
            for ancestor in exe_dir.ancestors().skip(1).take(3) {
                let candidate = ancestor.join("resources").join("extension");
                if candidate.join("manifest.json").exists() {
                    return candidate;
                }
            }
        }
    }
    PathBuf::from("resources").join("extension")
}

/// Locates the application icon (`assets/icon.png`).
pub fn resolve_app_icon_path() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidate = exe_dir.join("assets").join("icon.png");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from("assets").join("icon.png")
}

/// Lightweight extension bundle powered by the native Rust + JS engine (no 4.65 MB legacy bloat).
#[derive(Debug, Clone)]
pub struct ExtensionBundle {
    pub extension_dir: PathBuf,
    pub content_css: String,
}

impl ExtensionBundle {
    pub fn load_from_dir(extension_dir: impl AsRef<Path>) -> Result<Self> {
        let dir = extension_dir.as_ref().to_path_buf();
        let content_css_path = dir.join("content-scripts").join("content.css");
        let content_css = fs::read_to_string(&content_css_path)
            .unwrap_or_else(|_| EMBEDDED_CONTENT_CSS.to_string());
        Ok(Self {
            extension_dir: dir,
            content_css,
        })
    }

    pub fn load_embedded_only() -> Result<Self> {
        Ok(Self {
            extension_dir: PathBuf::from("<embedded>"),
            content_css: EMBEDDED_CONTENT_CSS.to_string(),
        })
    }

    pub fn load_default() -> Result<Self> {
        Self::load_from_dir(resolve_extension_dir())
    }

    /// Generates the lightweight `document_start` initialization script:
    /// - Keyboard shortcut forwarding (`Ctrl+Shift+H`, `Ctrl+Shift+E`, `F11`)
    /// - Native lightweight Boss automation engine (Apple HIG toolbar + Amap + AI + PDF resume)
    /// - 5-platform universal floating helper (Liepin, IGuopin, Yingjiesheng, Zhaopin, 51Job)
    pub fn build_init_script(&self) -> String {
        format!(
            r#"(function() {{
  if (window !== window.top) return;
  if (window.__BOSS_HELPER_RUST_BRIDGE_INSTALLED__) return;
  window.__BOSS_HELPER_RUST_BRIDGE_INSTALLED__ = true;

  function postIpc(msg) {{
    try {{
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(JSON.stringify(msg));
      }}
    }} catch (_) {{}}
  }}

  window.addEventListener('keydown', function(ev) {{
    var ctrl = ev.ctrlKey || ev.metaKey;
    var key = (ev.key || '').toLowerCase();
    if (ctrl && ev.shiftKey && key === 'h') {{
      ev.preventDefault();
      postIpc({{ kind: 'boss:shortcut', action: 'home' }});
    }} else if (ctrl && ev.shiftKey && key === 'e') {{
      ev.preventDefault();
      postIpc({{ kind: 'boss:shortcut', action: 'edit_extension' }});
    }} else if (ev.key === 'F11') {{
      ev.preventDefault();
      postIpc({{ kind: 'boss:shortcut', action: 'fullscreen' }});
    }}
  }}, true);
}})();
{NATIVE_BOSS_ENGINE_JS}
{MULTI_PLATFORM_HELPER_JS}"#
        )
    }

    pub fn build_boss_js_eval_script(&self) -> String {
        String::new()
    }
}

/// Formats a JS snippet that delivers a `comctx` response.
pub fn format_comctx_delivery_js(response: &ComctxMessage) -> Result<String> {
    let json = serde_json::to_string(response)?;
    Ok(format!(
        "window.__BOSS_HELPER_DELIVER_COMCTX__ && window.__BOSS_HELPER_DELIVER_COMCTX__({json});"
    ))
}

/// Formats a JS snippet that delivers a `bosshelper-pdf-result` back to `window`.
pub fn format_pdf_result_delivery_js(request_id: &Value, result: &PdfSaveResult) -> Result<String> {
    let req_id_json = serde_json::to_string(request_id)?;
    let res_json = serde_json::to_string(result)?;
    Ok(format!(
        "window.__BOSS_HELPER_DELIVER_PDF_RESULT__ && window.__BOSS_HELPER_DELIVER_PDF_RESULT__({req_id_json}, {res_json});"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ipc_requests() {
        let verif_raw = r#"{"kind":"boss:verification-required","message":"请完成安全验证"}"#;
        let parsed: IpcRequest = serde_json::from_str(verif_raw).unwrap();
        match parsed {
            IpcRequest::VerificationRequired { message } => {
                assert_eq!(message.as_deref(), Some("请完成安全验证"));
            }
            other => panic!("unexpected variant: {other:?}"),
        }

        let amap_raw = r#"{"kind":"amap:commute","requestId":"r1","apiKey":"k","origin":"116.4,39.9","destination":"北京望京"}"#;
        let parsed_amap: IpcRequest = serde_json::from_str(amap_raw).unwrap();
        assert!(matches!(parsed_amap, IpcRequest::AmapCommute(_)));
    }

    #[test]
    fn test_load_default_and_embedded_extension_bundle() {
        let bundle = ExtensionBundle::load_default().expect("should load lightweight bundle");
        let init_script = bundle.build_init_script();
        assert!(init_script.contains("__BH_NATIVE_BOSS_ENGINE__"));
        assert!(init_script.contains("__BH_MULTI_PLATFORM_HELPER__"));
        // Verify we eliminated the 4.65 MB legacy bloat!
        assert!(init_script.len() < 200_000);
    }
}
