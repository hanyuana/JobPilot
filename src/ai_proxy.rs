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
}
