use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai_proxy::{AiFetchRequest, AiQuickAssistRequest};
use crate::comctx::ComctxMessage;
use crate::multi_platform::MULTI_PLATFORM_HELPER_JS;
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
    /// Transparent CORS-free & system-proxy-aware streaming AI fetch request
    #[serde(rename = "ai:fetch")]
    AiFetch(AiFetchRequest),
    /// One-click AI job analysis / greeting generation for non-Boss recruitment platforms
    #[serde(rename = "ai:quick-assist")]
    AiQuickAssist(AiQuickAssistRequest),
    /// Records a successful delivery from any platform into the cross-platform ledger
    #[serde(rename = "delivery:record")]
    DeliveryRecord {
        platform: String,
        #[serde(default)]
        company: String,
        #[serde(rename = "jobTitle", default)]
        job_title: String,
    },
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

  // 2b. Transparent streaming AI fetch proxy (eliminates CORS & routes AI APIs via system proxy)
  var nativeFetch = window.fetch.bind(window);
  var aiFetchPending = new Map();
  var aiFetchSeq = 0;

  function b64ToBytes(b64) {{
    var bin = atob(b64);
    var out = new Uint8Array(bin.length);
    for (var i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }}

  window.__BOSS_HELPER_AI_FETCH_START__ = function(id, status, statusText, headersObj) {{
    var entry = aiFetchPending.get(id);
    if (!entry) return;
    var stream = new ReadableStream({{
      start: function(controller) {{
        entry.controller = controller;
      }},
      cancel: function() {{
        aiFetchPending.delete(id);
      }}
    }});
    entry.resolve(new Response(stream, {{
      status: status || 200,
      statusText: statusText || '',
      headers: headersObj || {{}}
    }}));
  }};

  window.__BOSS_HELPER_AI_FETCH_CHUNK__ = function(id, b64) {{
    var entry = aiFetchPending.get(id);
    if (!entry || !entry.controller) return;
    try {{
      entry.controller.enqueue(b64ToBytes(b64));
    }} catch (_) {{}}
  }};

  window.__BOSS_HELPER_AI_FETCH_END__ = function(id) {{
    var entry = aiFetchPending.get(id);
    if (!entry) return;
    aiFetchPending.delete(id);
    try {{
      if (entry.controller) entry.controller.close();
    }} catch (_) {{}}
  }};

  window.__BOSS_HELPER_AI_FETCH_ERROR__ = function(id, errMsg) {{
    var entry = aiFetchPending.get(id);
    if (!entry) return;
    aiFetchPending.delete(id);
    var err = new TypeError(errMsg || 'AI fetch failed');
    if (entry.controller) {{
      try {{ entry.controller.error(err); }} catch (_) {{}}
    }} else {{
      entry.reject(err);
    }}
  }};

  function shouldProxyAiFetch(urlStr, headersObj) {{
    try {{
      var u = new URL(urlStr, location.href);
      if (u.protocol !== 'http:' && u.protocol !== 'https:') return false;
      var h = u.hostname.toLowerCase();
      if (h === 'zhipin.com' || h.endsWith('.zhipin.com') ||
          h === 'bosszhipin.com' || h.endsWith('.bosszhipin.com') ||
          h === 'zhipin.cn' || h.endsWith('.zhipin.cn')) {{
        return false;
      }}
      var p = u.pathname.toLowerCase();
      if (h.endsWith('jsdelivr.net') && p.includes('net-conf.json')) {{
        return true;
      }}
      if (p.includes('/chat/completions') || p.includes('/responses') ||
          p.includes('/completions') || p.includes('/v1/models')) {{
        return true;
      }}
      for (var k in headersObj) {{
        if (k.toLowerCase() === 'authorization' && /^bearer\s+/i.test(String(headersObj[k] || ''))) {{
          return true;
        }}
      }}
      return false;
    }} catch (_) {{
      return false;
    }}
  }}

  window.fetch = function(input, init) {{
    try {{
      var urlStr = typeof input === 'string' ? input : (input && input.url ? input.url : '');
      var method = (init && init.method) || (input && input.method) || 'GET';
      var headersObj = {{}};
      var rawHeaders = (init && init.headers) || (input && input.headers);
      if (rawHeaders instanceof Headers) {{
        rawHeaders.forEach(function(v, k) {{ headersObj[k] = v; }});
      }} else if (Array.isArray(rawHeaders)) {{
        rawHeaders.forEach(function(pair) {{ if (pair && pair.length >= 2) headersObj[pair[0]] = String(pair[1]); }});
      }} else if (rawHeaders && typeof rawHeaders === 'object') {{
        Object.keys(rawHeaders).forEach(function(k) {{ headersObj[k] = String(rawHeaders[k]); }});
      }}

      if (!shouldProxyAiFetch(urlStr, headersObj)) {{
        return nativeFetch(input, init);
      }}

      var bodyPromise = Promise.resolve(null);
      if (init && init.body != null) {{
        if (typeof init.body === 'string') {{
          bodyPromise = Promise.resolve(init.body);
        }} else if (init.body instanceof URLSearchParams) {{
          bodyPromise = Promise.resolve(init.body.toString());
        }} else if (typeof Blob !== 'undefined' && init.body instanceof Blob) {{
          bodyPromise = init.body.text();
        }} else {{
          bodyPromise = Promise.resolve(String(init.body));
        }}
      }}

      return bodyPromise.then(function(bodyText) {{
        return new Promise(function(resolve, reject) {{
          var reqId = 'aifetch-' + (++aiFetchSeq) + '-' + Date.now();
          aiFetchPending.set(reqId, {{ resolve: resolve, reject: reject, controller: null }});
          if (init && init.signal) {{
            if (init.signal.aborted) {{
              aiFetchPending.delete(reqId);
              reject(new DOMException('The operation was aborted.', 'AbortError'));
              return;
            }}
            init.signal.addEventListener('abort', function() {{
              var entry = aiFetchPending.get(reqId);
              if (!entry) return;
              aiFetchPending.delete(reqId);
              var abortErr = new DOMException('The operation was aborted.', 'AbortError');
              if (entry.controller) {{
                try {{ entry.controller.error(abortErr); }} catch (_) {{}}
              }} else {{
                entry.reject(abortErr);
              }}
            }}, {{ once: true }});
          }}
          postIpc({{
            kind: 'ai:fetch',
            requestId: reqId,
            url: new URL(urlStr, location.href).href,
            method: String(method).toUpperCase(),
            headers: headersObj,
            body: bodyText
          }});
        }});
      }});
    }} catch (_) {{
      return nativeFetch(input, init);
    }}
  }};

  function isAuthOrCaptchaPage() {{
    var p = (location.pathname || '').toLowerCase();
    return p.startsWith('/web/user') || p.startsWith('/web/passport');
  }}

  // 2c. Collapsible flat card-grid & smart outsource/Free/cross-domain pre-filter toolbar
  var OUTSOURCE_RE = /软通动力|中软国际|法本|博彦|文思海辉|东软|润和软件|诚迈科技|德科|科锐|锐仕方达|中科创达|微创软件|纬创软件|汉得信息|神州信息|神州数码|宇信科技|高伟达|中科软|佰钧成|亿达|柯莱特|华路时代|易思博|科蓝|长亮科技|信雅达|南天信息|FESCO|外企德科|万宝盛华|任仕达|中智|人力派遣|劳务派遣|外包|驻场|派驻|外派|华为OD|某大型|某知名|某互联网|free岗|freelance|兼职|短期|外聘|\d+\s*个月/i;
  var TECH_EXPECT_RE = /前端|后端|开发|工程师|架构|全栈|java|python|golang|\bgo\b|rust|c\+\+|android|ios|算法|测试|运维|数据|vue|react|web/i;
  var NON_TECH_TITLE_RE = /原画|主美|美术|平面设计|插画|3d建模|动画师|视频剪辑|商务拓展|销售|电销|客服|行政|财务|会计|出纳|人事|招聘专员|法务|主播|酒店|餐饮|地产|置业顾问|保险|催收/i;

  function detectCurrentExpectText() {{
    var el = document.querySelector('.expect-item.active,.c-expect-select .active,.expect-select-filter .current-text');
    return ((el && el.textContent) || '').trim();
  }}

  window.__BH_SYNC_RUNTIME_CONFIG__ = function(cfg) {{
    if (!cfg) return;
    if (Array.isArray(cfg.customBlacklist)) {{
      localStorage.setItem('__BH_CUSTOM_BLACKLIST__', JSON.stringify(cfg.customBlacklist));
    }}
    if (typeof window.__BH_BOSS_REAPPLY__ === 'function') window.__BH_BOSS_REAPPLY__();
  }};

  function installCardWallEnhancer() {{
    if (window.__BH_CARD_ENHANCER_INSTALLED__) return;
    window.__BH_CARD_ENHANCER_INSTALLED__ = true;

    function enhanceShadow(hostEl) {{
      var sr = hostEl && hostEl.shadowRoot;
      if (!sr) return false;
      var cardWrap = sr.querySelector('.boss-helper-card');
      var grid = sr.querySelector('.card-grid');
      if (!cardWrap || !grid) return false;
      if (sr.getElementById('bh-rust-card-toolbar')) return true;

      var styleEl = document.createElement('style');
      styleEl.id = 'bh-rust-card-enhance';
      styleEl.textContent = [
        '.bh-rust-toolbar{{display:flex;flex-wrap:wrap;align-items:center;gap:10px;padding:8px 14px;margin:8px 0 4px;background:#f8fafc;border:1px solid #e2e8f0;border-radius:10px;font-size:13px;color:#334155;}}',
        '.bh-rust-btn{{cursor:pointer;padding:4px 10px;border-radius:6px;border:1px solid #cbd5e1;background:#fff;color:#0f172a;font-weight:500;font-size:12px;}}',
        '.bh-rust-btn:hover{{border-color:#00bebd;color:#00a6a7;}}',
        '.bh-rust-check{{display:inline-flex;align-items:center;gap:4px;cursor:pointer;user-select:none;font-size:12px;}}',
        '.bh-rust-input{{padding:3px 8px;border:1px solid #cbd5e1;border-radius:6px;font-size:12px;width:180px;outline:none;background:#fff;color:#0f172a;}}',
        '.bh-rust-input:focus{{border-color:#00bebd;}}',
        '.bh-rust-stat{{margin-left:auto;font-size:12px;color:#64748b;}}',
        '.boss-helper-card.bh-collapsed .card-grid,.boss-helper-card.bh-collapsed .card-grid-overlay{{display:none!important;}}',
        '.card-grid{{display:grid!important;grid-template-columns:repeat(auto-fill,minmax(255px,1fr))!important;gap:12px!important;padding:12px!important;max-height:460px!important;overflow-y:auto!important;overflow-x:hidden!important;}}',
        '.job-card{{margin:0!important;min-width:0!important;max-width:none!important;min-height:0!important;max-height:230px!important;padding:12px 14px!important;border-radius:10px!important;background:#fff!important;border:1px solid #e2e8f0!important;box-shadow:0 1px 4px rgba(15,23,42,.06)!important;transform:none!important;}}',
        '.job-card:hover,.job-card:hover~.job-card{{transform:none!important;border-color:#00bebd!important;}}',
        '.job-card .card-title{{font-size:14px!important;font-weight:600!important;margin:0 0 4px!important;line-height:1.35!important;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}}',
        '.job-card .card-salary{{font-size:14px!important;margin:0 0 6px!important;}}',
        '.job-card.bh-filtered-out{{display:none!important;}}'
      ].join('');
      sr.appendChild(styleEl);

      var expanded = localStorage.getItem('__BH_CARD_EXPANDED__') === '1';
      var filterOutsource = localStorage.getItem('__BH_FILTER_OUTSOURCE__') !== '0';
      var filterCrossDomain = localStorage.getItem('__BH_FILTER_CROSS_DOMAIN__') !== '0';
      var includeKw = localStorage.getItem('__BH_INCLUDE_KW__') || '';

      if (!expanded) cardWrap.classList.add('bh-collapsed');

      var bar = document.createElement('div');
      bar.id = 'bh-rust-card-toolbar';
      bar.className = 'bh-rust-toolbar';

      var toggleBtn = document.createElement('button');
      toggleBtn.type = 'button';
      toggleBtn.className = 'bh-rust-btn';
      function syncBtnText() {{
        toggleBtn.textContent = cardWrap.classList.contains('bh-collapsed')
          ? '▸ 展开岗位平铺列表'
          : '▾ 折叠岗位列表';
      }}
      syncBtnText();
      toggleBtn.onclick = function() {{
        var collapsed = cardWrap.classList.toggle('bh-collapsed');
        localStorage.setItem('__BH_CARD_EXPANDED__', collapsed ? '0' : '1');
        syncBtnText();
      }};

      var chkLabel = document.createElement('label');
      chkLabel.className = 'bh-rust-check';
      var chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = filterOutsource;
      chkLabel.appendChild(chk);
      chkLabel.appendChild(document.createTextNode('屏蔽外包/Free岗'));

      var crossLabel = document.createElement('label');
      crossLabel.className = 'bh-rust-check';
      crossLabel.title = '自动识别当前求职期望，拦截原画/主美/酒店商务/平面设计等明显跨行业岗位';
      var crossChk = document.createElement('input');
      crossChk.type = 'checkbox';
      crossChk.checked = filterCrossDomain;
      crossLabel.appendChild(crossChk);
      crossLabel.appendChild(document.createTextNode('防跨行业误投'));

      var kwInput = document.createElement('input');
      kwInput.type = 'text';
      kwInput.className = 'bh-rust-input';
      kwInput.placeholder = '只看标题含(逗号分隔,如 前端,Vue)';
      kwInput.value = includeKw;

      var stat = document.createElement('span');
      stat.className = 'bh-rust-stat';

      bar.appendChild(toggleBtn);
      bar.appendChild(chkLabel);
      bar.appendChild(crossLabel);
      bar.appendChild(kwInput);
      bar.appendChild(stat);
      cardWrap.parentNode.insertBefore(bar, cardWrap);

      function applyCardFilter() {{
        var cards = grid.querySelectorAll('.job-card');
        var kws = (kwInput.value || '')
          .split(/[,，\s]+/)
          .map(function(x) {{ return x.trim().toLowerCase(); }})
          .filter(Boolean);
        var expectText = detectCurrentExpectText();
        var isTechExpect = !expectText || TECH_EXPECT_RE.test(expectText);
        var customBl = [];
        try {{ customBl = JSON.parse(localStorage.getItem('__BH_CUSTOM_BLACKLIST__') || '[]'); }} catch (_) {{}}
        var total = cards.length;
        var hidden = 0;
        for (var i = 0; i < cards.length; i++) {{
          var card = cards[i];
          var text = card.textContent || '';
          var lowerText = text.toLowerCase();
          var titleEl = card.querySelector('.card-title');
          var titleText = ((titleEl && titleEl.textContent) || '').toLowerCase();
          var hide = false;
          if (chk.checked && OUTSOURCE_RE.test(text)) {{
            hide = true;
          }}
          if (!hide && Array.isArray(customBl) && customBl.length > 0 && customBl.some(function(b) {{ return b && lowerText.indexOf(String(b).toLowerCase()) !== -1; }})) {{
            hide = true;
          }}
          if (!hide && crossChk.checked && isTechExpect && kws.length === 0 && NON_TECH_TITLE_RE.test(titleText)) {{
            hide = true;
          }}
          if (!hide && kws.length > 0) {{
            var matched = kws.some(function(k) {{ return titleText.indexOf(k) !== -1; }});
            if (!matched) hide = true;
          }}
          if (hide) {{
            card.classList.add('bh-filtered-out');
            hidden++;
          }} else {{
            card.classList.remove('bh-filtered-out');
          }}
          // Auto-report newly delivered Boss jobs into the unified cross-platform ledger
          var statusEl = card.querySelector('.card-status');
          if (statusEl && /投递成功/.test(statusEl.textContent || '') && card.dataset.bhLedgerReported !== '1') {{
            card.dataset.bhLedgerReported = '1';
            var brandEl = card.querySelector('.card-footer,.brand-name,[class*="company"]');
            var brandTxt = ((brandEl && brandEl.textContent) || '').split(/\s+/)[0] || '';
            postIpc({{
              kind: 'delivery:record',
              platform: 'BOSS 直聘',
              company: brandTxt.slice(0, 48),
              jobTitle: ((titleEl && titleEl.textContent) || '').trim().slice(0, 48)
            }});
          }}
        }}
        stat.textContent = '岗位预览：显示 ' + (total - hidden) + ' / ' + total + (hidden > 0 ? '（已预筛 ' + hidden + '）' : '');
      }}
      window.__BH_BOSS_REAPPLY__ = applyCardFilter;

      chk.onchange = function() {{
        localStorage.setItem('__BH_FILTER_OUTSOURCE__', chk.checked ? '1' : '0');
        applyCardFilter();
      }};
      crossChk.onchange = function() {{
        localStorage.setItem('__BH_FILTER_CROSS_DOMAIN__', crossChk.checked ? '1' : '0');
        applyCardFilter();
      }};
      kwInput.oninput = function() {{
        localStorage.setItem('__BH_INCLUDE_KW__', kwInput.value.trim());
        applyCardFilter();
      }};

      applyCardFilter();
      var gridObs = new MutationObserver(applyCardFilter);
      gridObs.observe(grid, {{ childList: true, subtree: false }});
      return true;
    }}

    setInterval(function() {{
      var hostEl = document.querySelector('boss-helper-job');
      if (hostEl) enhanceShadow(hostEl);
    }}, 800);
  }}

  function mountStylesAndRequestBossJs() {{
    if (isAuthOrCaptchaPage()) {{
      return;
    }}
    installCardWallEnhancer();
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
}})();
{MULTI_PLATFORM_HELPER_JS}"#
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
