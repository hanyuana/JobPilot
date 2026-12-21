use std::collections::HashMap;
use std::io::Read;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::http_client::BackgroundHttpClient;
use crate::proxy::detect_system_proxy;
use crate::storage::ExtensionStorage;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiFetchRequest {
    pub request_id: String,
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub body: Option<String>,
}

fn default_method() -> String {
    "POST".to_string()
}

/// Strips `<think>...</think>` reasoning blocks from non-streaming AI JSON responses
/// so downstream JSON parsers (like `boss.js` `Ru()`) do not break on reasoning models.
pub fn strip_think_tags(text: &str) -> String {
    let mut result = text.to_string();
    loop {
        let lower = result.to_ascii_lowercase();
        let Some(start) = lower.find("<think>") else {
            break;
        };
        if let Some(end_rel) = lower[start..].find("</think>") {
            let end = start + end_rel + "</think>".len();
            result.replace_range(start..end, "");
        } else {
            break;
        }
    }
    result.trim().to_string()
}

/// Cleans `<think>...</think>` inside `choices[].message.content` of an OpenAI-compatible JSON payload.
pub fn sanitize_ai_json_response(bytes: &[u8]) -> Vec<u8> {
    let Ok(mut val) = serde_json::from_slice::<Value>(bytes) else {
        return bytes.to_vec();
    };
    let mut modified = false;
    if let Some(choices) = val.get_mut("choices").and_then(Value::as_array_mut) {
        for choice in choices {
            let cleaned_opt = choice
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
                .filter(|content| content.to_ascii_lowercase().contains("<think>"))
                .map(strip_think_tags);
            if let Some(cleaned) = cleaned_opt {
                if let Some(msg_obj) = choice.get_mut("message").and_then(Value::as_object_mut) {
                    msg_obj.insert("content".to_string(), Value::String(cleaned));
                    modified = true;
                }
            }
        }
    }
    if modified {
        serde_json::to_vec(&val).unwrap_or_else(|_| bytes.to_vec())
    } else {
        bytes.to_vec()
    }
}

/// Executes an AI `fetch()` request via Rust `BackgroundHttpClient` (CORS-free, follows system proxy)
/// and streams response metadata + chunks back to the WebView via `emit_js`.
pub fn execute_streaming_ai_fetch<F>(
    http_client: &BackgroundHttpClient,
    req: AiFetchRequest,
    mut emit_js: F,
) where
    F: FnMut(String),
{
    let req_id_json = serde_json::to_string(&req.request_id).unwrap_or_else(|_| "\"\"".to_string());

    let method = match Method::from_bytes(req.method.to_ascii_uppercase().as_bytes()) {
        Ok(m) => m,
        Err(err) => {
            let err_json = serde_json::to_string(&format!("无效 HTTP 方法: {err}"))
                .unwrap_or_else(|_| "\"Invalid method\"".to_string());
            emit_js(format!(
                "window.__BOSS_HELPER_AI_FETCH_ERROR__ && window.__BOSS_HELPER_AI_FETCH_ERROR__({req_id_json}, {err_json});"
            ));
            return;
        }
    };

    let client = http_client.client_for_url(&req.url);
    let mut builder = client
        .request(method, &req.url)
        .timeout(Duration::from_secs(180));

    for (k, v) in &req.headers {
        let lower = k.to_ascii_lowercase();
        if matches!(lower.as_str(), "host" | "content-length" | "origin" | "referer") {
            continue;
        }
        builder = builder.header(k.as_str(), v.as_str());
    }

    if let Some(body) = req.body {
        builder = builder.body(body);
    }

    let mut response = match builder.send() {
        Ok(resp) => resp,
        Err(err) => {
            let msg = if err.is_timeout() {
                "AI 接口请求超时，请检查网络或代理设置".to_string()
            } else {
                format!("AI 接口连接失败: {err}")
            };
            let err_json = serde_json::to_string(&msg).unwrap_or_else(|_| "\"Network error\"".to_string());
            emit_js(format!(
                "window.__BOSS_HELPER_AI_FETCH_ERROR__ && window.__BOSS_HELPER_AI_FETCH_ERROR__({req_id_json}, {err_json});"
            ));
            return;
        }
    };

    let status = response.status().as_u16();
    let status_text = response.status().canonical_reason().unwrap_or("").to_string();
    let mut resp_headers: HashMap<String, String> = HashMap::new();
    let mut is_json = false;
    for (name, value) in response.headers() {
        if let Ok(val_str) = value.to_str() {
            let k = name.as_str().to_ascii_lowercase();
            if k == "content-type" && val_str.to_ascii_lowercase().contains("application/json") {
                is_json = true;
            }
            if !matches!(k.as_str(), "content-encoding" | "transfer-encoding" | "content-length") {
                resp_headers.insert(k, val_str.to_string());
            }
        }
    }

    let status_text_json = serde_json::to_string(&status_text).unwrap_or_else(|_| "\"\"".to_string());
    let headers_json = serde_json::to_string(&resp_headers).unwrap_or_else(|_| "{}".to_string());
    emit_js(format!(
        "window.__BOSS_HELPER_AI_FETCH_START__ && window.__BOSS_HELPER_AI_FETCH_START__({req_id_json}, {status}, {status_text_json}, {headers_json});"
    ));

    if is_json {
        // Non-streaming JSON response: read completely, sanitize `<think>` blocks, and emit once
        let mut raw = Vec::new();
        if let Err(err) = response.read_to_end(&mut raw) {
            let err_json = serde_json::to_string(&format!("读取 AI 响应失败: {err}"))
                .unwrap_or_else(|_| "\"Read error\"".to_string());
            emit_js(format!(
                "window.__BOSS_HELPER_AI_FETCH_ERROR__ && window.__BOSS_HELPER_AI_FETCH_ERROR__({req_id_json}, {err_json});"
            ));
            return;
        }
        let cleaned = sanitize_ai_json_response(&raw);
        if !cleaned.is_empty() {
            let b64 = BASE64.encode(&cleaned);
            emit_js(format!(
                "window.__BOSS_HELPER_AI_FETCH_CHUNK__ && window.__BOSS_HELPER_AI_FETCH_CHUNK__({req_id_json}, \"{b64}\");"
            ));
        }
        emit_js(format!(
            "window.__BOSS_HELPER_AI_FETCH_END__ && window.__BOSS_HELPER_AI_FETCH_END__({req_id_json});"
        ));
        return;
    }

    // True streaming SSE / chunked response
    let mut buf = [0u8; 4096];
    loop {
        match response.read(&mut buf) {
            Ok(0) => {
                emit_js(format!(
                    "window.__BOSS_HELPER_AI_FETCH_END__ && window.__BOSS_HELPER_AI_FETCH_END__({req_id_json});"
                ));
                break;
            }
            Ok(n) => {
                let b64 = BASE64.encode(&buf[..n]);
                emit_js(format!(
                    "window.__BOSS_HELPER_AI_FETCH_CHUNK__ && window.__BOSS_HELPER_AI_FETCH_CHUNK__({req_id_json}, \"{b64}\");"
                ));
            }
            Err(err) => {
                let err_json = serde_json::to_string(&format!("流式读取中断: {err}"))
                    .unwrap_or_else(|_| "\"Stream error\"".to_string());
                emit_js(format!(
                    "window.__BOSS_HELPER_AI_FETCH_ERROR__ && window.__BOSS_HELPER_AI_FETCH_ERROR__({req_id_json}, {err_json});"
                ));
                break;
            }
        }
    }
}

/// Runs a live connectivity & latency diagnostic for all configured AI models stored in
/// `local:conf-model` (or `sync:conf-model`) and returns a human-readable Chinese report.
pub fn diagnose_ai_models(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
) -> String {
    let proxy_line = match detect_system_proxy() {
        Some(cfg) => format!("当前系统代理：已开启 ({}) —— AI 接口自动走代理，BOSS 网页纯直连", cfg.raw_server),
        None => "当前系统代理：未开启 —— AI 接口与 BOSS 网页均走直连".to_string(),
    };

    let models_val = storage
        .storage_get("local:conf-model", None)
        .ok()
        .filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false))
        .or_else(|| storage.storage_get("sync:conf-model", None).ok())
        .unwrap_or(Value::Array(vec![]));

    let models = models_val.as_array().cloned().unwrap_or_default();
    if models.is_empty() {
        return format!(
            "{proxy_line}\n\n尚未检测到已保存的 AI 模型配置。\n请在页面右侧 BossHelper 面板中点击“AI 模型配置”添加 API Key 后再试。"
        );
    }

    let mut lines = vec![proxy_line, String::new(), format!("共检测到 {} 个已配置模型：", models.len())];

    for (idx, item) in models.iter().enumerate() {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("未命名模型");
        let data = item.get("data").unwrap_or(&Value::Null);
        let base_url = data
            .get("base_url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .trim_end_matches('/');
        let api_key = data
            .get("api_key")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let model = data
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();

        if base_url.is_empty() || api_key.is_empty() || model.is_empty() {
            lines.push(format!(
                "{}. [{}] 配置不完整（缺少接口地址、API Key 或模型名）",
                idx + 1,
                name
            ));
            continue;
        }

        let endpoint = format!("{base_url}/chat/completions");
        let client = http_client.client_for_url(&endpoint);
        let payload = json!({
            "model": model,
            "messages": [{"role": "user", "content": "hi"}],
            "max_tokens": 8,
            "stream": false
        });

        let start = Instant::now();
        let res = client
            .post(&endpoint)
            .timeout(Duration::from_secs(15))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {api_key}"))
            .json(&payload)
            .send();
        let elapsed_ms = start.elapsed().as_millis();

        match res {
            Ok(resp) => {
                let status = resp.status();
                let code = status.as_u16();
                let body = resp.text().unwrap_or_default();
                if status.is_success() {
                    lines.push(format!(
                        "{}. [{}] ({}) ✅ 连通正常 | 耗时 {}ms",
                        idx + 1,
                        name,
                        model,
                        elapsed_ms
                    ));
                } else {
                    let hint = match code {
                        401 => "API Key 无效或已过期，请重新检查密钥",
                        402 => "账户余额不足，请充值",
                        403 => "无权限访问该模型或地区受限（请检查代理）",
                        404 => "接口地址或模型名不存在（如 DeepSeek 建议用 deepseek-chat）",
                        429 => "触发速率限制或配额耗尽",
                        _ => "服务返回异常",
                    };
                    let snippet: String = body.chars().take(120).collect();
                    lines.push(format!(
                        "{}. [{}] ({}) ❌ HTTP {} ({}) | {}ms\n   详情: {}",
                        idx + 1,
                        name,
                        model,
                        code,
                        hint,
                        elapsed_ms,
                        snippet
                    ));
                }
            }
            Err(err) => {
                let hint = if err.is_timeout() {
                    "连接超时（海外模型请确认系统代理已开启）"
                } else {
                    "无法连接服务器（请检查接口地址或代理端口）"
                };
                lines.push(format!(
                    "{}. [{}] ({}) ❌ {} | {}ms",
                    idx + 1,
                    name,
                    model,
                    hint,
                    elapsed_ms
                ));
            }
        }
    }

    lines.join("\n")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiQuickAssistRequest {
    pub request_id: String,
    pub mode: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub page_title: String,
    #[serde(default)]
    pub jd_text: String,
}

/// Executes a one-click AI job analysis (`mode = "score"`) or greeting generator (`mode = "greet"`)
/// for the 5 multi-platform floating helper (Liepin, IGuopin, Yingjiesheng, Zhaopin, 51Job),
/// reusing the first configured AI model from `local:conf-model` / `sync:conf-model`.
pub fn execute_ai_quick_assist(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    req: &AiQuickAssistRequest,
) -> Result<String, String> {
    let models_val = storage
        .storage_get("local:conf-model", None)
        .ok()
        .filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false))
        .or_else(|| storage.storage_get("sync:conf-model", None).ok())
        .unwrap_or(Value::Array(vec![]));

    let active_model = models_val
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|item| {
                let d = item.get("data").unwrap_or(&Value::Null);
                let url_str = d.get("base_url").and_then(Value::as_str).unwrap_or("").trim();
                let ok_url = !url_str.is_empty();
                let is_local = url_str.contains("127.0.0.1") || url_str.contains("localhost");
                let ok_key = d.get("api_key").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
                let ok_model = d.get("model").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
                ok_url && (ok_key || is_local) && ok_model
            })
        })
        .ok_or_else(|| "尚未配置可用 AI 模型，请先在顶部「🤖 AI / 高德」中心配置 API Key 或本地 Magpie。".to_string())?;

    let data = active_model.get("data").unwrap_or(&Value::Null);
    let base_url = data
        .get("base_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .trim_end_matches('/');
    let api_key = data
        .get("api_key")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let model = data
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();

    let jd_snippet: String = req.jd_text.chars().take(4000).collect();
    if jd_snippet.trim().is_empty() {
        return Err("当前页面未提取到足够的岗位文本，请先点开具体职位详情页再试。".to_string());
    }

    let pref: String = storage
        .storage_get("local:ai-preference", None)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default();
    let resume_brief: String = storage
        .storage_get("local:base-resume", None)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.chars().take(1500).collect()))
        .unwrap_or_default();

    let pref_block = if pref.trim().is_empty() {
        String::new()
    } else {
        format!("\n【求职者红线与偏好（请严格把关）】\n{}\n", pref.trim())
    };
    let resume_block = if resume_brief.trim().is_empty() {
        String::new()
    } else {
        format!("\n【求职者真实背景摘要】\n{}\n", resume_brief.trim())
    };

    let prompt = if req.mode == "greet" {
        format!(
            "你是专业求职沟通助手。请根据以下【{}】岗位信息与求职者真实背景，写一条自然、真诚、具体的首次打招呼语。\n\
             要求：60-110 字；称呼对方“您好”（英文岗位则写专业英文开场白）；挑出求职者最匹配该 JD 的 1-2 个真实亮点，绝不虚构；不要写“贵司”，不要输出引号或标题。\n\
             页面标题：{}\n岗位信息：\n{}{}{}",
            req.platform, req.page_title, jd_snippet, pref_block, resume_block
        )
    } else {
        format!(
            "你是资深求职顾问。请结合求职者真实背景与红线偏好，快速分析以下【{}】岗位信息，用简洁中文给出：\n\
             1. 综合建议（推荐投递 / 谨慎 / 不建议，并给 0-100 分，若触碰红线直接低于 50 分）\n\
             2. 核心技能要求与匹配度（3-4 点）\n\
             3. 潜在风险（是否疑似外包/驻场/短期/薪资虚标/单休加班）\n\
             页面标题：{}\n岗位信息：\n{}{}{}",
            req.platform, req.page_title, jd_snippet, pref_block, resume_block
        )
    };

    let endpoint = format!("{base_url}/chat/completions");
    let client = http_client.client_for_url(&endpoint);
    let payload = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "temperature": 0.3,
        "stream": false
    });

    let resp = client
        .post(&endpoint)
        .timeout(Duration::from_secs(60))
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {api_key}"))
        .json(&payload)
        .send()
        .map_err(|e| format!("AI 请求失败: {e}"))?;

    let status = resp.status();
    let body_text = resp.text().unwrap_or_default();
    if !status.is_success() {
        let snippet: String = body_text.chars().take(160).collect();
        return Err(format!("AI 接口返回 HTTP {}: {}", status.as_u16(), snippet));
    }

    let parsed: Value =
        serde_json::from_str(&body_text).map_err(|e| format!("解析 AI 返回失败: {e}"))?;
    let content = parsed["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim();
    let cleaned = strip_think_tags(content);
    if cleaned.is_empty() {
        return Err("AI 未返回有效正文".to_string());
    }
    Ok(cleaned)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTailorResumeRequest {
    pub request_id: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub job_title: String,
    #[serde(default)]
    pub jd_text: String,
    #[serde(default)]
    pub base_resume: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TailoredResumeExperience {
    #[serde(default)]
    title: String,
    #[serde(default)]
    org: String,
    #[serde(default)]
    period: String,
    #[serde(default)]
    highlights: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TailoredResumeDoc {
    #[serde(default)]
    target_company: String,
    #[serde(default)]
    target_position: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    contact: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    matched_keywords: Vec<String>,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(default)]
    experience: Vec<TailoredResumeExperience>,
    #[serde(default)]
    education: Vec<String>,
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Extracts the first JSON object `{...}` from a model output string after stripping `<think>` tags.
pub fn extract_json_object(raw: &str) -> Option<Value> {
    let cleaned = strip_think_tags(raw);
    if let Ok(v) = serde_json::from_str::<Value>(&cleaned) {
        if v.is_object() {
            return Some(v);
        }
    }
    let start = cleaned.find('{')?;
    let end = cleaned.rfind('}')?;
    if end > start {
        serde_json::from_str::<Value>(&cleaned[start..=end]).ok()
    } else {
        None
    }
}

/// Renders a clean, print-ready A4 HTML resume from AI-tailored structured data.
fn render_tailored_resume_html(doc: &TailoredResumeDoc) -> String {
    let keywords_html: String = doc
        .matched_keywords
        .iter()
        .map(|k| format!("<span class=\"tag\">{}</span>", escape_html(k)))
        .collect();
    let skills_html: String = doc
        .skills
        .iter()
        .map(|s| format!("<span class=\"skill\">{}</span>", escape_html(s)))
        .collect();
    let exp_html: String = doc
        .experience
        .iter()
        .map(|exp| {
            let bullets: String = exp
                .highlights
                .iter()
                .map(|h| format!("<li>{}</li>", escape_html(h)))
                .collect();
            format!(
                "<div class=\"exp-item\"><div class=\"exp-head\"><b>{}</b><span>{} · {}</span></div><ul>{}</ul></div>",
                escape_html(&exp.title),
                escape_html(&exp.org),
                escape_html(&exp.period),
                bullets
            )
        })
        .collect();
    let edu_html: String = doc
        .education
        .iter()
        .map(|e| format!("<li>{}</li>", escape_html(e)))
        .collect();

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<title>{} - 定制简历</title>
<style>
  body {{ font-family: "Microsoft YaHei", "PingFang SC", -apple-system, sans-serif; color: #1d1d1f; line-height: 1.6; font-size: 13px; margin: 0; padding: 0; }}
  .hdr {{ border-bottom: 2px solid #00bebd; padding-bottom: 12px; margin-bottom: 16px; }}
  .name {{ font-size: 22px; font-weight: 700; }}
  .target {{ font-size: 13px; color: #007a7a; margin-top: 4px; font-weight: 600; }}
  .contact {{ font-size: 12px; color: #555; margin-top: 4px; }}
  h2 {{ font-size: 15px; color: #111; border-left: 3.5px solid #00bebd; padding-left: 8px; margin: 16px 0 8px; }}
  .tags {{ display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px; }}
  .tag {{ background: #e6f7f7; color: #007a7a; padding: 2px 8px; border-radius: 4px; font-size: 11.5px; }}
  .skill {{ background: #f2f3f5; color: #222; padding: 3px 9px; border-radius: 4px; font-size: 12px; }}
  .exp-item {{ margin-bottom: 12px; }}
  .exp-head {{ display: flex; justify-content: space-between; font-size: 13.5px; margin-bottom: 4px; }}
  .exp-head span {{ color: #666; font-size: 12px; }}
  ul {{ margin: 4px 0 0 18px; padding: 0; }}
  li {{ margin-bottom: 3px; }}
</style>
</head>
<body>
  <div class="hdr">
    <div class="name">{}</div>
    <div class="target">应聘方向：{} · {}</div>
    <div class="contact">{}</div>
    <div class="tags">{}</div>
  </div>
  <h2>职业摘要</h2>
  <p>{}</p>
  <h2>核心技能</h2>
  <div class="tags">{}</div>
  <h2>项目与工作经历</h2>
  {}
  <h2>教育背景</h2>
  <ul>{}</ul>
</body>
</html>"#,
        escape_html(&doc.target_position),
        escape_html(if doc.name.is_empty() { "个人定制简历" } else { &doc.name }),
        escape_html(&doc.target_company),
        escape_html(&doc.target_position),
        escape_html(&doc.contact),
        keywords_html,
        escape_html(&doc.summary),
        skills_html,
        exp_html,
        edu_html
    )
}

/// Generates a tailored A4 HTML resume for the target job using the configured AI model.
pub fn generate_tailored_resume_html(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    req: &AiTailorResumeRequest,
) -> Result<(String, String), String> {
    if req.base_resume.trim().len() < 20 {
        return Err("请先在面板中填写或粘贴您的原始简历内容（至少 20 字）".to_string());
    }
    if req.jd_text.trim().len() < 10 {
        return Err("未获取到目标岗位描述，请先点击选中一个岗位后再定制简历".to_string());
    }

    let jd_snip: String = req.jd_text.chars().take(4000).collect();
    let resume_snip: String = req.base_resume.chars().take(8000).collect();
    let prompt = format!(
        "你是严谨的中文简历定制专家。请根据目标岗位要求，仅基于求职者原简历中真实存在的事实，生成一份针对该公司的定制简历。\n\
         规则：\n\
         1. 绝不捏造或夸大技能、公司、学历、项目经历与工作年限。\n\
         2. 优先把与岗位最匹配的真实经历与量化成果放在前面。\n\
         3. 只返回合法 JSON，不要输出任何额外说明：\n\
         {{\"targetCompany\":\"公司\",\"targetPosition\":\"岗位\",\"name\":\"姓名(原简历无则留空)\",\"contact\":\"联系方式(原简历无则留空)\",\"summary\":\"针对该岗位的3句职业摘要\",\"matchedKeywords\":[\"匹配关键词\"],\"skills\":[\"技能\"],\"experience\":[{{\"title\":\"职位/项目名\",\"org\":\"公司\",\"period\":\"时间\",\"highlights\":[\"成果1\",\"成果2\"]}}],\"education\":[\"学历信息\"]}}\n\n\
         目标公司：{}\n目标岗位：{}\n岗位要求：\n{}\n\n原始简历：\n{}",
        req.company, req.job_title, jd_snip, resume_snip
    );

    let quick_req = AiQuickAssistRequest {
        request_id: req.request_id.clone(),
        mode: "raw".to_string(),
        platform: "BOSS 直聘".to_string(),
        page_title: req.job_title.clone(),
        jd_text: prompt,
    };

    let raw_reply = execute_ai_raw_prompt(storage, http_client, &quick_req.jd_text)?;
    let json_val = extract_json_object(&raw_reply)
        .ok_or_else(|| "AI 返回的简历格式不是有效 JSON，请重试".to_string())?;
    let mut doc: TailoredResumeDoc = serde_json::from_value(json_val)
        .map_err(|e| format!("解析定制简历字段失败: {e}"))?;
    if doc.target_company.is_empty() {
        doc.target_company = req.company.clone();
    }
    if doc.target_position.is_empty() {
        doc.target_position = req.job_title.clone();
    }
    let html = render_tailored_resume_html(&doc);
    let clean_part = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' | '\t') {
                    '_'
                } else {
                    c
                }
            })
            .take(24)
            .collect::<String>()
            .trim_matches('_')
            .to_string()
    };
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let safe_name = format!(
        "定制简历_{}_{}_{stamp}.pdf",
        clean_part(&doc.target_company),
        clean_part(&doc.target_position)
    );
    Ok((html, safe_name))
}

/// Analyzes aggregated job requirements from applied positions and produces actionable resume optimization advice.
pub fn optimize_resume_from_jd_stats(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    base_resume: &str,
    jd_stats_brief: &str,
) -> Result<String, String> {
    if base_resume.trim().len() < 20 {
        return Err("请先粘贴您的原始简历内容（至少 20 字）".to_string());
    }
    if jd_stats_brief.trim().len() < 20 {
        return Err("暂无已记录的岗位招聘要求，请先投递几个岗位后再进行统计优化".to_string());
    }
    let resume_snip: String = base_resume.chars().take(7000).collect();
    let jd_snip: String = jd_stats_brief.chars().take(5500).collect();
    let prompt = format!(
        "你是资深技术招聘顾问与中文简历优化专家。请严格对比【近期已投递岗位的高频招聘要求统计】与【求职者原始简历】，给出一份可直接照着修改的高命中率简历优化方案。\n\
         要求：\n\
         1. 严禁虚构经历，所有改写必须基于求职者真实背景，通过更贴合市场高频关键词的表达和 STAR 量化方式提升面试邀约率。\n\
         2. 按以下 4 个部分清晰输出（中文、简洁实用）：\n\
            一、高频要求命中诊断（列出市场最高频的 5-8 项核心能力，标注：✅ 简历已突出 / ⚠️ 简历写得太弱 / ❌ 简历缺失）\n\
            二、个人总结 / 技能栏改写建议（直接给出可直接复制替换的精炼版本）\n\
            三、核心项目经历优化示例（挑出 2-3 条关键经历，给出【原表述 → 优化后表述】对比）\n\
            四、投递策略建议（2 条针对性建议）\n\n\
         {jd_snip}\n\n【求职者原始简历】\n{resume_snip}"
    );
    execute_ai_raw_prompt(storage, http_client, &prompt)
}

/// Automatically rewrites the user's complete master resume based on aggregated JD requirements,
/// returning clean ready-to-save resume text (strictly grounded in real experience).
pub fn auto_rewrite_resume_from_jd_stats(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    base_resume: &str,
    jd_stats_brief: &str,
) -> Result<String, String> {
    if base_resume.trim().len() < 20 {
        return Err("请先导入或粘贴您的原始简历内容（至少 20 字）".to_string());
    }
    let resume_snip: String = base_resume.chars().take(7500).collect();
    let jd_snip: String = jd_stats_brief.chars().take(5000).collect();
    let prompt = format!(
        "你是顶级中文简历精修专家。请根据【近期投递岗位高频招聘要求统计】自动直接修改并重写求职者的【原始简历】。\n\
         严格要求：\n\
         1. 绝不捏造学历、公司名称、起止时间、工作年限或不存在的项目。\n\
         2. 保留求职者真实基本信息与联系方式，使用更专业、贴合市场高频技术词（如前端工程化、性能优化、AI/Agent 应用落地、全栈协作）的表达方式与 STAR 量化结构重写核心优势、技能清单与项目经历。\n\
         3. 直接输出修改后的完整纯文本简历（使用【基本信息】【核心优势】【专业技能】【工作经历】【项目经历】【教育背景】清晰分节），不要输出任何开场白、解释说明或 Markdown 代码块包裹。\n\n\
         {jd_snip}\n\n【求职者原始简历】\n{resume_snip}"
    );
    execute_ai_raw_prompt(storage, http_client, &prompt)
}

/// Generates targeted interview prep questions & answer outlines for a specific applied company & JD.
pub fn generate_interview_prep(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    company: &str,
    job_title: &str,
    job_desc: &str,
) -> Result<String, String> {
    let resume: String = storage
        .storage_get("local:base-resume", None)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.chars().take(4500).collect()))
        .unwrap_or_default();
    let jd_snip: String = job_desc.chars().take(3500).collect();
    let prompt = format!(
        "你是大厂资深技术面试官。请针对以下【目标公司与岗位】和【求职者真实简历】，生成一份高命中率的《针对性面试押题与答题思路》。\n\
         输出格式（简洁实用，中文）：\n\
         一、核心技术深挖题（4-5 题，紧扣该岗位 JD 要求，每题附简要高分答题要点）\n\
         二、简历项目追问预测（2-3 题，基于求职者简历中最可能被深挖的点，给出 STAR 应答策略）\n\
         三、反问面试官建议（2 个体现专业度的好问题）\n\n\
         目标公司：{company}\n目标岗位：{job_title}\n岗位要求(JD)：\n{}\n\n求职者简历：\n{}",
        if jd_snip.trim().is_empty() {
            "（该记录未保存完整 JD，请按该岗位行业常见核心要求出题）"
        } else {
            &jd_snip
        },
        if resume.trim().is_empty() {
            "（暂未导入主简历，请给出通用高分答题框架）"
        } else {
            &resume
        }
    );
    execute_ai_raw_prompt(storage, http_client, &prompt)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

/// Multi-turn interactive AI chat for refining the user's resume with aggregated JD stats context.
pub fn execute_ai_resume_chat(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    base_resume: &str,
    jd_stats_brief: &str,
    history: &[ChatTurn],
    user_message: &str,
) -> Result<String, String> {
    let models_val = storage
        .storage_get("local:conf-model", None)
        .ok()
        .filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false))
        .or_else(|| storage.storage_get("sync:conf-model", None).ok())
        .unwrap_or(Value::Array(vec![]));

    let active_model = models_val
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|item| {
                let d = item.get("data").unwrap_or(&Value::Null);
                let url_str = d.get("base_url").and_then(Value::as_str).unwrap_or("").trim();
                let ok_url = !url_str.is_empty();
                let is_local = url_str.contains("127.0.0.1") || url_str.contains("localhost");
                let ok_key = d.get("api_key").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
                let ok_model = d.get("model").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
                ok_url && (ok_key || is_local) && ok_model
            })
        })
        .ok_or_else(|| "尚未配置可用 AI 模型，请先在上方配置 API Key 或点击「🐦 本地 Magpie」。".to_string())?;

    let data = active_model.get("data").unwrap_or(&Value::Null);
    let base_url = data.get("base_url").and_then(Value::as_str).unwrap_or("").trim().trim_end_matches('/');
    let api_key = data.get("api_key").and_then(Value::as_str).unwrap_or("").trim();
    let model = data.get("model").and_then(Value::as_str).unwrap_or("").trim();

    let resume_snip: String = base_resume.chars().take(6500).collect();
    let jd_snip: String = jd_stats_brief.chars().take(2500).collect();
    let sys_prompt = format!(
        "你是用户的专属资深求职顾问与中文简历精修专家（熟悉大厂与 AI 全栈 / 前端招聘标准）。\n\
         规则：\n\
         1. 严格基于用户真实经历改写，绝不虚构学历、公司或工作年限；但要帮用户扬长避短，重点突出真实工程深度、AI 应用落地与量化业务结果。\n\
         2. 如果用户要求输出完整修改后的简历正文，请直接输出干净的纯文本简历，方便用户一键写回主简历并导出 A4 PDF。\n\n\
         【用户当前主简历】\n{}\n\n【近期投递岗位高频要求参考】\n{}",
        if resume_snip.trim().is_empty() { "（暂未填写）" } else { &resume_snip },
        if jd_snip.trim().is_empty() { "（暂无记录）" } else { &jd_snip }
    );

    let mut messages = vec![json!({"role": "system", "content": sys_prompt})];
    for turn in history.iter().rev().take(8).rev() {
        let r = if turn.role == "assistant" { "assistant" } else { "user" };
        messages.push(json!({"role": r, "content": turn.content}));
    }
    messages.push(json!({"role": "user", "content": user_message}));

    let endpoint = format!("{base_url}/chat/completions");
    let client = http_client.client_for_url(&endpoint);
    let payload = json!({
        "model": model,
        "messages": messages,
        "temperature": 0.4,
        "stream": false
    });

    let mut req = client
        .post(&endpoint)
        .timeout(Duration::from_secs(90))
        .header("Content-Type", "application/json");
    if !api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {api_key}"));
    }
    let resp = req.json(&payload).send().map_err(|e| format!("AI 对话请求失败: {e}"))?;
    let status = resp.status();
    let body_text = resp.text().unwrap_or_default();
    if !status.is_success() {
        let snippet: String = body_text.chars().take(160).collect();
        return Err(format!("AI 接口返回 HTTP {}: {}", status.as_u16(), snippet));
    }
    let parsed: Value = serde_json::from_str(&body_text).map_err(|e| format!("解析 AI 返回失败: {e}"))?;
    let content = parsed["choices"][0]["message"]["content"].as_str().unwrap_or("").trim();
    let cleaned = strip_think_tags(content);
    if cleaned.is_empty() {
        return Err("AI 未返回有效内容".to_string());
    }
    Ok(cleaned)
}

/// Calls the first configured AI model with a raw user prompt and returns cleaned text.
pub fn execute_ai_raw_prompt(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    prompt: &str,
) -> Result<String, String> {
    let models_val = storage
        .storage_get("local:conf-model", None)
        .ok()
        .filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false))
        .or_else(|| storage.storage_get("sync:conf-model", None).ok())
        .unwrap_or(Value::Array(vec![]));

    let active_model = models_val
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|item| {
                let d = item.get("data").unwrap_or(&Value::Null);
                let url_str = d.get("base_url").and_then(Value::as_str).unwrap_or("").trim();
                let ok_url = !url_str.is_empty();
                let is_local = url_str.contains("127.0.0.1") || url_str.contains("localhost");
                let ok_key = d.get("api_key").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
                let ok_model = d.get("model").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
                ok_url && (ok_key || is_local) && ok_model
            })
        })
        .ok_or_else(|| "尚未配置可用 AI 模型，请在顶部「🤖 AI / 高德」中心配置接口地址与模型名。".to_string())?;

    let data = active_model.get("data").unwrap_or(&Value::Null);
    let base_url = data.get("base_url").and_then(Value::as_str).unwrap_or("").trim().trim_end_matches('/');
    let api_key = data.get("api_key").and_then(Value::as_str).unwrap_or("").trim();
    let model = data.get("model").and_then(Value::as_str).unwrap_or("").trim();

    let endpoint = format!("{base_url}/chat/completions");
    let client = http_client.client_for_url(&endpoint);
    let payload = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "temperature": 0.25,
        "stream": false
    });

    let resp = client
        .post(&endpoint)
        .timeout(Duration::from_secs(90))
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {api_key}"))
        .json(&payload)
        .send()
        .map_err(|e| format!("AI 请求失败: {e}"))?;

    let status = resp.status();
    let body_text = resp.text().unwrap_or_default();
    if !status.is_success() {
        let snippet: String = body_text.chars().take(160).collect();
        return Err(format!("AI 接口返回 HTTP {}: {}", status.as_u16(), snippet));
    }
    let parsed: Value = serde_json::from_str(&body_text).map_err(|e| format!("解析 AI 返回失败: {e}"))?;
    let content = parsed["choices"][0]["message"]["content"].as_str().unwrap_or("").trim();
    let cleaned = strip_think_tags(content);
    if cleaned.is_empty() {
        return Err("AI 未返回有效正文".to_string());
    }
    Ok(cleaned)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MagpieModelItem {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MagpieDiscoveryResult {
    pub ok: bool,
    pub online: bool,
    pub base_url: String,
    pub api_key: String,
    pub models: Vec<MagpieModelItem>,
    pub message: String,
}

/// Discovers local Magpie gateway URL, token, and all configured models
/// (both from local Magpie agent config and live `GET /v1/models`).
pub fn discover_local_magpie(http_client: &BackgroundHttpClient) -> MagpieDiscoveryResult {
    let mut base_url = "http://127.0.0.1:3425/v1".to_string();
    let mut api_key = String::new();
    let mut models: Vec<MagpieModelItem> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    // 1. Read Magpie-generated local models.json if present (e.g. ~/.workbuddy/models.json)
    if let Some(home) = dirs::home_dir() {
        let candidates = [
            home.join(".workbuddy").join("models.json"),
            home.join(".workbuddy-ai").join("models.json"),
        ];
        for path in candidates {
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            for item in arr {
                let vendor = item.get("vendor").and_then(Value::as_str).unwrap_or("");
                let url = item.get("url").and_then(Value::as_str).unwrap_or("");
                if !vendor.eq_ignore_ascii_case("magpie") && !url.contains("127.0.0.1") {
                    continue;
                }
                if !url.is_empty() {
                    let trimmed = url
                        .trim_end_matches("/chat/completions")
                        .trim_end_matches('/');
                    if !trimmed.is_empty() {
                        base_url = trimmed.to_string();
                    }
                }
                if api_key.is_empty() {
                    if let Some(k) = item.get("apiKey").and_then(Value::as_str) {
                        if !k.trim().is_empty() {
                            api_key = k.trim().to_string();
                        }
                    }
                }
                if let Some(id) = item.get("id").and_then(Value::as_str) {
                    let id_str = id.trim().to_string();
                    if !id_str.is_empty() && seen.insert(id_str.clone()) {
                        let name = item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(&id_str)
                            .trim()
                            .to_string();
                        models.push(MagpieModelItem {
                            id: id_str,
                            label: name,
                        });
                    }
                }
            }
            if !models.is_empty() {
                break;
            }
        }
    }

    // 2. Probe live Magpie OpenAI-compatible `/models` endpoint (direct, no proxy)
    let models_endpoint = format!("{}/models", base_url.trim_end_matches('/'));
    let client = http_client.client_for_url(&models_endpoint);
    let mut req = client.get(&models_endpoint).timeout(Duration::from_secs(4));
    if !api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {api_key}"));
    }
    let mut online = false;
    if let Ok(resp) = req.send() {
        if resp.status().is_success() {
            online = true;
            if let Ok(json) = resp.json::<Value>() {
                if let Some(arr) = json.get("data").and_then(Value::as_array) {
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(Value::as_str) {
                            let id_str = id.trim().to_string();
                            if !id_str.is_empty() && seen.insert(id_str.clone()) {
                                models.push(MagpieModelItem {
                                    label: id_str.clone(),
                                    id: id_str,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    let message = if online {
        format!(
            "已连接本地 Magpie 网关（{}），共发现 {} 个可用模型！",
            base_url,
            models.len()
        )
    } else if !models.is_empty() {
        format!(
            "已读取本地 Magpie 配置（{}，共 {} 个模型）。提示：当前网关未运行，请先打开本地 Magpie 再调用。",
            base_url,
            models.len()
        )
    } else {
        format!(
            "已切换为本地 Magpie 默认地址（{}），请先启动本机 Magpie 后再点「拉取模型」或「测试连接」。",
            base_url
        )
    };

    MagpieDiscoveryResult {
        ok: online || !models.is_empty(),
        online,
        base_url,
        api_key,
        models,
        message,
    }
}

fn html_escape_inline(s: &str) -> String {
    let escaped = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    // Convert **bold** markdown segments to <strong>
    let mut out = String::with_capacity(escaped.len() + 16);
    let mut rest = escaped.as_str();
    let mut in_bold = false;
    while let Some(idx) = rest.find("**") {
        out.push_str(&rest[..idx]);
        out.push_str(if in_bold { "</strong>" } else { "<strong>" });
        in_bold = !in_bold;
        rest = &rest[idx + 2..];
    }
    out.push_str(rest);
    if in_bold {
        out.push_str("</strong>");
    }
    out
}

/// Directly renders the user's current master resume text (plain text or Markdown) into a
/// clean, modern A4 HTML resume without calling AI to rewrite or alter any content.
pub fn render_plain_resume_to_a4_html(resume_text: &str) -> Result<(String, String), String> {
    let cleaned = resume_text.trim();
    if cleaned.chars().count() < 15 {
        return Err("主简历内容过短，请先粘贴或回填简历内容后再导出 PDF".to_string());
    }

    let mut body = String::with_capacity(cleaned.len() * 2 + 512);
    let mut in_list = false;
    let mut seen_header = false;

    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            continue;
        }
        if line == "---" || line == "***" || line == "===" {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            body.push_str("<hr class=\"divider\"/>\n");
            continue;
        }

        let is_section = line.starts_with("## ")
            || line.starts_with("### ")
            || (line.starts_with('【') && line.ends_with('】') && line.chars().count() <= 24);
        let is_h1 = line.starts_with("# ") && !line.starts_with("## ");

        if is_h1 {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            let title = line.trim_start_matches('#').trim();
            body.push_str(&format!("<h1 class=\"name\">{}</h1>\n", html_escape_inline(title)));
            seen_header = true;
            continue;
        }

        if is_section {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            let title = line
                .trim_start_matches('#')
                .trim()
                .trim_start_matches('【')
                .trim_end_matches('】')
                .trim();
            body.push_str(&format!("<h2 class=\"sec\">{}</h2>\n", html_escape_inline(title)));
            seen_header = true;
            continue;
        }

        if let Some(item) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "))
            .or_else(|| line.strip_prefix("· "))
        {
            if !in_list {
                body.push_str("<ul class=\"bullets\">\n");
                in_list = true;
            }
            body.push_str(&format!("<li>{}</li>\n", html_escape_inline(item.trim())));
            seen_header = true;
            continue;
        }

        if in_list {
            body.push_str("</ul>\n");
            in_list = false;
        }

        if !seen_header && line.chars().count() <= 20 && !line.contains('|') && !line.contains('：') {
            body.push_str(&format!("<h1 class=\"name\">{}</h1>\n", html_escape_inline(line)));
            seen_header = true;
        } else if line.contains('|') && line.chars().count() <= 90 {
            body.push_str(&format!("<div class=\"meta-row\">{}</div>\n", html_escape_inline(line)));
            seen_header = true;
        } else {
            body.push_str(&format!("<p class=\"para\">{}</p>\n", html_escape_inline(line)));
            seen_header = true;
        }
    }
    if in_list {
        body.push_str("</ul>\n");
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    font-family: -apple-system, BlinkMacSystemFont, "PingFang SC", "Microsoft YaHei", "Segoe UI", sans-serif;
    color: #1f2937; background: #ffffff; font-size: 13px; line-height: 1.65;
  }}
  .page {{ max-width: 780px; margin: 0 auto; }}
  h1.name {{
    font-size: 23px; font-weight: 700; color: #0f172a; letter-spacing: 0.5px;
    margin-bottom: 6px; padding-bottom: 6px; border-bottom: 2px solid #00bebd;
  }}
  .meta-row {{
    font-size: 12.5px; color: #334155; font-weight: 600;
    margin: 6px 0 4px;
  }}
  h2.sec {{
    font-size: 15px; font-weight: 700; color: #0f766e;
    margin: 14px 0 6px; padding: 3px 0 4px 9px;
    border-left: 3.5px solid #00bebd; border-bottom: 1px solid #e2e8f0;
  }}
  p.para {{ margin: 4px 0; color: #1f2937; white-space: pre-wrap; }}
  ul.bullets {{ margin: 4px 0 6px 18px; }}
  ul.bullets li {{ margin: 3px 0; color: #1f2937; }}
  hr.divider {{ border: none; border-top: 1px solid #e5e7eb; margin: 10px 0; }}
  strong {{ color: #0f172a; font-weight: 600; }}
</style>
</head>
<body><div class="page">{body}</div></body>
</html>"#
    );

    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let default_file_name = format!("我的简历_{stamp}.pdf");
    Ok((html, default_file_name))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiHrReplyRequest {
    pub request_id: String,
    #[serde(default)]
    pub hr_name: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub job_title: String,
    #[serde(default)]
    pub salary: String,
    #[serde(default)]
    pub messages: Vec<String>,
    #[serde(default)]
    pub faq_status: String,
    #[serde(default)]
    pub faq_salary: String,
    #[serde(default)]
    pub faq_arrival: String,
    #[serde(default)]
    pub faq_wechat: String,
    #[serde(default)]
    pub faq_extra: String,
    #[serde(default)]
    pub allow_send_resume: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiHrReplyResult {
    pub ok: bool,
    pub action: String,
    pub reply: String,
    pub intent: String,
    pub need_attention: bool,
    #[serde(default)]
    pub error: Option<String>,
}

impl AiHrReplyResult {
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            action: "ignore".to_string(),
            reply: String::new(),
            intent: "错误".to_string(),
            need_attention: false,
            error: Some(msg.into()),
        }
    }
}

/// Parses model output (JSON or plain text) into a structured `AiHrReplyResult`.
pub fn parse_hr_reply_output(raw: &str, allow_send_resume: bool) -> AiHrReplyResult {
    let cleaned = strip_think_tags(raw);
    if let Some(obj) = extract_json_object(&cleaned) {
        let mut action = obj
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("reply")
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            action.as_str(),
            "reply" | "send_resume" | "send_resume_and_reply" | "ignore"
        ) {
            action = "reply".to_string();
        }
        if !allow_send_resume && (action == "send_resume" || action == "send_resume_and_reply") {
            action = "reply".to_string();
        }
        let reply = obj
            .get("reply")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let intent = obj
            .get("intent")
            .and_then(Value::as_str)
            .unwrap_or("常规沟通")
            .trim()
            .to_string();
        let need_attention = obj
            .get("needAttention")
            .or_else(|| obj.get("need_attention"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if action == "reply" && reply.is_empty() {
            action = "ignore".to_string();
        }
        return AiHrReplyResult {
            ok: true,
            action,
            reply,
            intent,
            need_attention,
            error: None,
        };
    }

    let fallback = cleaned
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string();
    if fallback.is_empty() {
        AiHrReplyResult {
            ok: true,
            action: "ignore".to_string(),
            reply: String::new(),
            intent: "无需回复".to_string(),
            need_attention: false,
            error: None,
        }
    } else {
        AiHrReplyResult {
            ok: true,
            action: "reply".to_string(),
            reply: fallback.chars().take(160).collect(),
            intent: "常规沟通".to_string(),
            need_attention: false,
            error: None,
        }
    }
}

/// Generates an authentic, human-like HR chat reply using the active configured AI model,
/// grounded in the candidate's master resume and FAQ preferences.
pub fn execute_ai_hr_reply(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    req: &AiHrReplyRequest,
) -> AiHrReplyResult {
    let models_val = storage
        .storage_get("local:conf-model", None)
        .ok()
        .filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false))
        .or_else(|| storage.storage_get("sync:conf-model", None).ok())
        .unwrap_or(Value::Array(vec![]));

    let Some(active_model) = models_val.as_array().and_then(|arr| {
        arr.iter().find(|item| {
            let d = item.get("data").unwrap_or(&Value::Null);
            let url_str = d.get("base_url").and_then(Value::as_str).unwrap_or("").trim();
            let ok_url = !url_str.is_empty();
            let is_local = url_str.contains("127.0.0.1") || url_str.contains("localhost");
            let ok_key = d
                .get("api_key")
                .and_then(Value::as_str)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let ok_model = d
                .get("model")
                .and_then(Value::as_str)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            ok_url && (ok_key || is_local) && ok_model
        })
    }) else {
        return AiHrReplyResult::err(
            "尚未配置可用 AI 模型，请先在顶部「🤖 AI / 高德」中心配置 API Key 或本地 Magpie。",
        );
    };

    if req.messages.is_empty() {
        return AiHrReplyResult::err("未读取到聊天记录");
    }

    let data = active_model.get("data").unwrap_or(&Value::Null);
    let base_url = data
        .get("base_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .trim_end_matches('/');
    let api_key = data
        .get("api_key")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let model = data
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();

    let resume_brief: String = storage
        .storage_get("local:base-resume", None)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.chars().take(1800).collect()))
        .unwrap_or_default();

    let mut faq_lines = Vec::new();
    if !req.faq_status.trim().is_empty() {
        faq_lines.push(format!("- 当前在职状态：{}", req.faq_status.trim()));
    }
    if !req.faq_arrival.trim().is_empty() {
        faq_lines.push(format!("- 最快到岗时间：{}", req.faq_arrival.trim()));
    }
    if !req.faq_salary.trim().is_empty() {
        faq_lines.push(format!("- 期望薪资：{}", req.faq_salary.trim()));
    }
    if !req.faq_wechat.trim().is_empty() {
        faq_lines.push(format!("- 微信/联系方式策略：{}", req.faq_wechat.trim()));
    }
    if !req.faq_extra.trim().is_empty() {
        faq_lines.push(format!("- 其他补充：{}", req.faq_extra.trim()));
    }
    let faq_block = if faq_lines.is_empty() {
        "（未填写额外 FAQ，若涉及敏感薪资或具体面试排期，请礼貌表示稍后确认具体时间/面议）".to_string()
    } else {
        faq_lines.join("\n")
    };

    let chat_history = req
        .messages
        .iter()
        .rev()
        .take(10)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");

    let system_prompt = "你正在代表求职者本人（第一人称“我”）在 BOSS 直聘聊天窗口自动回复 HR/面试官。\
必须严格遵守以下规则：\n\
1. 语气自然、真诚、简练（20~100字），像真实职场人打字，严禁使用“作为一个AI”“根据您的要求”等机械套话。\n\
2. 严禁虚构简历里没有的项目、学历或技能；简历未提及的细节可礼貌回复“面试时可以详细沟通”。\n\
3. 只输出一个合法的 JSON 对象，不要包含 Markdown 代码块或任何额外解释，格式严格为：\n\
{\"action\":\"reply|send_resume|send_resume_and_reply|ignore\",\"intent\":\"要简历|约面试|问薪资|问基本信息|常规破冰|拒信结束|其他\",\"needAttention\":false,\"reply\":\"给HR的回复正文\"}\n\
4. action 判定标准：\n\
- 若 HR 明确表示不合适/已招满/暂不匹配，或最新消息只是系统自动卡片无需回复：action 必须为 \"ignore\"，reply 留空。\n\
- 若 HR 索要简历/附件简历：允许发简历时用 \"send_resume_and_reply\"，reply 写类似“您好，附件简历已发给您，请查收，期待进一步沟通~”；不允许发简历时用 \"reply\"。\n\
- 若 HR 约面试时间/发面试邀请/问具体薪资/要换微信：用 \"reply\" 礼貌承接（依据 FAQ 回答，没写 FAQ 则回复“好的，我看下日程稍后确认具体时间发您”或“薪资可以结合岗位定级面议”），并将 needAttention 设为 true。\n\
- 其他常规打招呼/询问技术栈/在职状态：用 \"reply\" 自然作答。";

    let user_prompt = format!(
        "【对方信息】\nHR：{}\n公司：{}\n职位：{}（薪资：{}）\n是否允许自动点发简历按钮：{}\n\n\
【我的个人 FAQ 设定】\n{}\n\n\
【我的简历摘要】\n{}\n\n\
【最近聊天记录（从旧到新）】\n{}\n\n\
请根据最新一条 HR 的消息输出严格 JSON：",
        req.hr_name.trim(),
        req.company.trim(),
        req.job_title.trim(),
        req.salary.trim(),
        if req.allow_send_resume { "允许" } else { "不允许" },
        faq_block,
        if resume_brief.trim().is_empty() {
            "（暂无主简历正文）"
        } else {
            resume_brief.trim()
        },
        chat_history
    );

    let endpoint = if base_url.ends_with("/chat/completions") {
        base_url.to_string()
    } else if base_url.ends_with("/v1") {
        format!("{base_url}/chat/completions")
    } else {
        format!("{base_url}/v1/chat/completions")
    };

    let payload = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "temperature": 0.45,
        "max_tokens": 360
    });

    let client = http_client.client_for_url(&endpoint);
    let mut rb = client
        .post(&endpoint)
        .timeout(Duration::from_secs(40))
        .header("Content-Type", "application/json");
    if !api_key.is_empty() {
        rb = rb.header("Authorization", format!("Bearer {api_key}"));
    }

    let resp = match rb.json(&payload).send() {
        Ok(r) => r,
        Err(e) => return AiHrReplyResult::err(format!("AI 请求失败: {e}")),
    };
    let status = resp.status();
    let body_text = match resp.text() {
        Ok(t) => t,
        Err(e) => return AiHrReplyResult::err(format!("读取 AI 响应失败: {e}")),
    };
    if !status.is_success() {
        let snippet: String = body_text.chars().take(180).collect();
        return AiHrReplyResult::err(format!("AI 接口返回 HTTP {status}: {snippet}"));
    }
    let val: Value = match serde_json::from_str(&body_text) {
        Ok(v) => v,
        Err(e) => return AiHrReplyResult::err(format!("解析 AI JSON 失败: {e}")),
    };
    let content = val
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if content.is_empty() {
        return AiHrReplyResult::err("AI 返回内容为空");
    }

    parse_hr_reply_output(content, req.allow_send_resume)
}

/// Diagnoses why delivered applications received rejections or no interview responses,
/// comparing the candidate's master resume against actual rejected / no-reply / positive samples.
pub fn analyze_rejection_and_no_interview(
    storage: &ExtensionStorage,
    http_client: &BackgroundHttpClient,
    base_resume: &str,
    diagnosis_brief: &str,
) -> Result<String, String> {
    let resume_clean: String = base_resume.trim().chars().take(3600).collect();
    let prompt = format!(
        "你是一位拥有 10 年大厂招聘与求职辅导经验的资深技术面试官兼 HRBP。\n\
请根据下方求职者的【真实投递漏斗、明确拒信样本、投后无沟通样本】以及【当前主简历】，深度诊断为什么没有获得面试/沟通或被拒绝，并给出可立刻落地的改进方案。\n\
要求：\n\
1. 必须严格基于下方真实数据和简历内容，严禁空泛鸡汤，严禁编造经历；\n\
2. 用简体中文清晰分 4 个板块输出：\n\
   一、【漏斗健康度与转化诊断】判断当前回复率/约面率处于什么水位；\n\
   二、【无面试 / 被拒绝的 Top 4 真实根因】（从简历硬门槛关键词缺失、薪资/职级错配、项目量化说服力、破冰招呼语同质化、投递方向偏移等维度，引用下方具体公司/JD 佐证）；\n\
   三、【拒信与无回复岗位对比拆解】指出简历里最容易被 HR 初筛 5 秒刷掉的痛点；\n\
   四、【立刻可执行的 5 条提分动作】具体到「简历哪一段补哪几个真实关键词」「投递筛选条件怎么调」「破冰招呼语怎么改写」。\n\n\
{}\n\n\
【求职者当前主简历】\n{}",
        diagnosis_brief,
        if resume_clean.is_empty() {
            "（尚未导入主简历，请重点结合投递岗位 JD 与薪资/招呼语给出通用诊断，并提示用户先导入主简历做精准比对）"
        } else {
            &resume_clean
        }
    );
    execute_ai_raw_prompt(storage, http_client, &prompt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_think_tags() {
        let raw = "<think>让我先分析岗位要求...\n1. Rust</think>\n{\"positive\":[],\"negative\":[]}";
        assert_eq!(strip_think_tags(raw), "{\"positive\":[],\"negative\":[]}");
    }

    #[test]
    fn test_sanitize_ai_json_response() {
        let raw = json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "<think>思考中</think>{\"score\": 95}"
                }
            }]
        });
        let bytes = serde_json::to_vec(&raw).unwrap();
        let cleaned = sanitize_ai_json_response(&bytes);
        let parsed: Value = serde_json::from_slice(&cleaned).unwrap();
        assert_eq!(parsed["choices"][0]["message"]["content"], "{\"score\": 95}");
    }

    #[test]
    fn test_parse_hr_reply_output_json_and_resume_guard() {
        let raw = "<think>HR 要简历</think>{\"action\":\"send_resume_and_reply\",\"intent\":\"要简历\",\"needAttention\":false,\"reply\":\"您好，简历已发给您，请查收~\"}";
        let res = parse_hr_reply_output(raw, true);
        assert!(res.ok);
        assert_eq!(res.action, "send_resume_and_reply");
        assert_eq!(res.intent, "要简历");
        assert!(!res.need_attention);
        assert!(res.reply.contains("请查收"));

        // When allow_send_resume is false, downgrade to reply
        let res_no_resume = parse_hr_reply_output(raw, false);
        assert_eq!(res_no_resume.action, "reply");
    }

    #[test]
    fn test_parse_hr_reply_output_plain_fallback() {
        let res = parse_hr_reply_output("您好，目前在职看机会，两周内可以到岗。", true);
        assert!(res.ok);
        assert_eq!(res.action, "reply");
        assert!(res.reply.contains("两周内"));
    }
}
