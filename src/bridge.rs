use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::comctx::ComctxMessage;
use crate::pdf::PdfSaveResult;

const EMBEDDED_CONTENT_CSS: &str =
    include_str!("../resources/extension/content-scripts/content.css");
const EMBEDDED_BOSS_CSS: &str = include_str!("../resources/extension/assets/boss.css");
const EMBEDDED_BOSS_JS_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/boss.js.gz"));
pub const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../resources/extension/icons/256.png");
pub const EMBEDDED_ICON_ICO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.ico"));

/// Typed IPC messages sent from the WebView (`window.ipc.postMessage`) to the Rust host.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum IpcRequest {
    /// A `comctx` RPC request (`ping` or `apply`) from `boss.js`
    Comctx { payload: ComctxMessage },
    /// Triggered by `window.postMessage({ type: 'bosshelper-verification-required', message })`
    #[serde(rename = "boss:verification-required")]
    VerificationRequired {
        #[serde(default)]
        message: Option<String>,
    },
    /// Triggered by `window.postMessage({ type: 'bosshelper-focus-verification' })`
    #[serde(rename = "boss:focus-verification")]
    FocusVerification,
    /// Triggered by `window.postMessage({ type: 'bosshelper-save-pdf', requestId, html, fileName })`
    #[serde(rename = "resume:save-pdf")]
    SavePdf {
        #[serde(rename = "requestId", default)]
        request_id: Value,
        #[serde(default)]
        html: String,
        #[serde(rename = "fileName", default)]
        file_name: Option<String>,
    },
    /// Notifies the Rust host that a Boss直聘 page is ready for `boss.js` evaluation
    #[serde(rename = "boss:page-ready")]
    PageReady { url: String },
    /// Forwards keyboard shortcuts pressed inside WebView2 to the Rust menu handler
    #[serde(rename = "boss:shortcut")]
    Shortcut { action: String },
}

/// Locates an external `resources/extension` directory if present next to the executable or working directory.
/// When present, files in `resources/extension` override the embedded assets for easy live editing.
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

/// Locates the application icon (`resources/extension/icons/256.png`).
pub fn resolve_app_icon_path() -> PathBuf {
    resolve_extension_dir().join("icons").join("256.png")
}

/// Decompresses the compile-time embedded `boss.js.gz` asset in memory.
pub fn decompress_embedded_boss_js() -> Result<String> {
    let mut decoder = GzDecoder::new(EMBEDDED_BOSS_JS_GZ);
    let mut out = String::with_capacity(4_800_000);
    decoder
        .read_to_string(&mut out)
        .context("解压内嵌 boss.js 资源失败")?;
    Ok(out)
}

/// Bundles extension assets (`content.css`, `boss.css`, `boss.js`).
/// Supports both zero-dependency single-file embedded mode and external `resources/extension` override mode.
#[derive(Debug, Clone)]
pub struct ExtensionBundle {
    pub extension_dir: PathBuf,
    pub content_css: String,
    pub boss_css: String,
    pub boss_js: String,
}

impl ExtensionBundle {
    pub fn load_from_dir(extension_dir: impl AsRef<Path>) -> Result<Self> {
        let dir = extension_dir.as_ref().to_path_buf();
        let content_css_path = dir.join("content-scripts").join("content.css");
        let boss_css_path = dir.join("assets").join("boss.css");
        let boss_js_path = dir.join("boss.js");

        let content_css = fs::read_to_string(&content_css_path)
            .unwrap_or_else(|_| EMBEDDED_CONTENT_CSS.to_string());
        let boss_css =
            fs::read_to_string(&boss_css_path).unwrap_or_else(|_| EMBEDDED_BOSS_CSS.to_string());
        let boss_js = match fs::read_to_string(&boss_js_path) {
            Ok(external_js) if !external_js.is_empty() => external_js,
            _ => decompress_embedded_boss_js()?,
        };

        Ok(Self {
            extension_dir: dir,
            content_css,
            boss_css,
            boss_js,
        })
    }

    pub fn load_embedded_only() -> Result<Self> {
        Ok(Self {
            extension_dir: PathBuf::from("<embedded>"),
            content_css: EMBEDDED_CONTENT_CSS.to_string(),
            boss_css: EMBEDDED_BOSS_CSS.to_string(),
            boss_js: decompress_embedded_boss_js()?,
        })
    }

    pub fn load_default() -> Result<Self> {
        Self::load_from_dir(resolve_extension_dir())
    }

    /// Generates the lightweight `document_start` initialization script that replaces both
    /// `preload.cjs` and `content-scripts/content.js`.
    pub fn build_init_script(&self) -> String {
        let combined_css = format!("{}\n{}", self.content_css, self.boss_css);
        let css_json = serde_json::to_string(&combined_css).unwrap_or_else(|_| "\"\"".to_string());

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
    }} catch (err) {{
      console.error('[BossHelper Rust Bridge] IPC error:', err);
    }}
  }}

  // 1. Preload message bridge (replaces legacy-electron/preload.cjs)
  window.addEventListener('message', function(event) {{
    if (event.source !== window || !event.data) return;
    var type = event.data.type;
    if (type === 'bosshelper-verification-required') {{
      postIpc({{
        kind: 'boss:verification-required',
        message: event.data.message || ''
      }});
      return;
    }}
    if (type === 'bosshelper-focus-verification') {{
      postIpc({{
        kind: 'boss:focus-verification'
      }});
      return;
    }}
    if (type === 'bosshelper-save-pdf') {{
      postIpc({{
        kind: 'resume:save-pdf',
        requestId: event.data.requestId,
        html: event.data.html || '',
        fileName: event.data.fileName || '定制简历.pdf'
      }});
      return;
    }}
  }});

  // 1b. Forward app menu shortcuts when WebView2 has focus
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

  // 2. Content script + comctx bridge (only on zhipin.com / *.zhipin.com)
  var host = (location.hostname || '').toLowerCase();
  if (host !== 'zhipin.com' && !host.endsWith('.zhipin.com')) return;

  var bridgeScript = document.createElement('script');
  bridgeScript.id = 'boss-helper-rust-bridge';
  bridgeScript.type = 'text/plain';
  window.__BOSS_HELPER_BRIDGE_ELEMENT__ = bridgeScript;

  bridgeScript.addEventListener('_boss-helper-message_', function(ev) {{
    try {{
      var msg = typeof ev.detail === 'string' ? JSON.parse(ev.detail) : ev.detail;
      if (!msg || !msg.sender || msg.sender.type !== 'injector') return;
      // Fast-path 0ms heartbeat response for comctx PING
      if (msg.type === 'ping') {{
        var pong = {{
          type: 'pong',
          sender: {{ type: 'provider', name: 'boss-helper-rust' }},
          id: msg.id,
          path: msg.path || [],
          meta: msg.meta || {{}},
          namespace: msg.namespace,
          timeStamp: Date.now()
        }};
        queueMicrotask(function() {{
          bridgeScript.dispatchEvent(new CustomEvent('_boss-helper-message_', {{ detail: JSON.stringify(pong) }}));
        }});
        return;
      }}
      postIpc({{
        kind: 'comctx',
        payload: msg
      }});
    }} catch (err) {{
      console.error('[BossHelper Rust Bridge] Failed to forward comctx message:', err);
    }}
  }});

  window.__BOSS_HELPER_DELIVER_COMCTX__ = function(responseMsg) {{
    try {{
      var detail = typeof responseMsg === 'string' ? responseMsg : JSON.stringify(responseMsg);
      bridgeScript.dispatchEvent(new CustomEvent('_boss-helper-message_', {{ detail: detail }}));
    }} catch (err) {{
      console.error('[BossHelper Rust Bridge] Failed to deliver comctx message:', err);
    }}
  }};

  window.__BOSS_HELPER_DELIVER_PDF_RESULT__ = function(requestId, result) {{
    window.postMessage({{
      type: 'bosshelper-pdf-result',
      requestId: requestId,
      result: result
    }}, '*');
  }};

  function mountStylesAndRequestBossJs() {{
    var root = document.head || document.documentElement;
    if (!root) {{
      setTimeout(mountStylesAndRequestBossJs, 15);
      return;
    }}
    if (!document.getElementById('boss-helper-rust-styles')) {{
      var styleEl = document.createElement('style');
      styleEl.id = 'boss-helper-rust-styles';
      styleEl.textContent = {css_json};
      root.appendChild(styleEl);
    }}
    if (!bridgeScript.isConnected) {{
      root.appendChild(bridgeScript);
    }}
    postIpc({{
      kind: 'boss:page-ready',
      url: location.href
    }});
  }}

  if (document.readyState === 'loading') {{
    document.addEventListener('DOMContentLoaded', mountStylesAndRequestBossJs, {{ once: true }});
  }} else {{
    mountStylesAndRequestBossJs();
  }}
}})();"#
        )
    }

    /// Generates the evaluation script that refreshes hot-edited CSS, binds `document.currentScript`
    /// to the `comctx` bridge element, and executes `boss.js` once per document.
    pub fn build_boss_js_eval_script(&self) -> String {
        let combined_css = format!("{}\n{}", self.content_css, self.boss_css);
        let css_json = serde_json::to_string(&combined_css).unwrap_or_else(|_| "\"\"".to_string());
        format!(
            r#"(function() {{
  var styleEl = document.getElementById('boss-helper-rust-styles');
  if (styleEl) {{
    styleEl.textContent = {css_json};
  }}
  if (window.__BOSS_HELPER_BOSS_JS_LOADED__) return;
  var bridgeEl = window.__BOSS_HELPER_BRIDGE_ELEMENT__ || document.getElementById('boss-helper-rust-bridge');
  if (!bridgeEl) return;
  window.__BOSS_HELPER_BOSS_JS_LOADED__ = true;
  try {{
    Object.defineProperty(document, 'currentScript', {{
      configurable: true,
      get: function() {{ return bridgeEl; }}
    }});
    {}
  }} finally {{
    try {{ delete document.currentScript; }} catch (_) {{}}
  }}
}})();"#,
            self.boss_js
        )
    }
}

/// Formats a JS snippet that delivers a `comctx` response back to `boss.js`.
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

        let pdf_raw = r#"{"kind":"resume:save-pdf","requestId":"req-1","html":"<p>Resume</p>","fileName":"test.pdf"}"#;
        let parsed_pdf: IpcRequest = serde_json::from_str(pdf_raw).unwrap();
        match parsed_pdf {
            IpcRequest::SavePdf {
                request_id,
                html,
                file_name,
            } => {
                assert_eq!(request_id, Value::String("req-1".to_string()));
                assert_eq!(html, "<p>Resume</p>");
                assert_eq!(file_name.as_deref(), Some("test.pdf"));
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn test_load_default_and_embedded_extension_bundle() {
        let bundle = ExtensionBundle::load_default().expect("should load resources/extension");
        assert!(!bundle.content_css.is_empty());
        assert!(!bundle.boss_css.is_empty());
        assert!(bundle.boss_js.len() > 1_000_000);

        // Verify standalone embedded fallback works even with a nonexistent directory
        let embedded = ExtensionBundle::load_from_dir("nonexistent_dir_12345")
            .expect("should fallback to embedded gzipped bundle");
        assert_eq!(embedded.content_css, bundle.content_css);
        assert_eq!(embedded.boss_css, bundle.boss_css);
        assert_eq!(embedded.boss_js.len(), bundle.boss_js.len());
    }
}
