use std::collections::HashMap;
use std::time::Duration;

use anyhow::{anyhow, Result};
use reqwest::blocking::Client;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RequestData {
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Option<HashMap<String, Value>>,
    #[serde(default)]
    pub body: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundRequest {
    pub url: String,
    #[serde(default)]
    pub timeout: Option<f64>,
    #[serde(default)]
    pub response_type: Option<String>,
    #[serde(default)]
    pub data: Option<RequestData>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Option<HashMap<String, Value>>,
}

/// CORS-free background HTTP client replacing `_e.prototype.request` in `background.js`.
#[derive(Clone, Debug)]
pub struct BackgroundHttpClient {
    client: Client,
}

impl Default for BackgroundHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl BackgroundHttpClient {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36")
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { client }
    }

    /// Executes a background HTTP request and returns either parsed JSON or text.
    /// Mirrors `_e.prototype.request(e)` in `background.js`.
    pub fn execute(&self, req: BackgroundRequest) -> Result<Value> {
        let method_str = req
            .data
            .as_ref()
            .and_then(|d| d.method.as_deref())
            .or(req.method.as_deref())
            .unwrap_or("GET")
            .to_ascii_uppercase();

        let method = Method::from_bytes(method_str.as_bytes())
            .map_err(|e| anyhow!("无效的 HTTP 方法 {method_str}: {e}"))?;

        let timeout_secs = req.timeout.unwrap_or(18.0).clamp(1.0, 600.0);
        let mut builder = self
            .client
            .request(method, &req.url)
            .timeout(Duration::from_secs_f64(timeout_secs));

        let headers = req
            .data
            .as_ref()
            .and_then(|d| d.headers.as_ref())
            .or(req.headers.as_ref());

        if let Some(hdrs) = headers {
            for (k, v) in hdrs {
                let val_str = match v {
                    Value::String(s) => s.clone(),
                    Value::Null => continue,
                    other => other.to_string(),
                };
                builder = builder.header(k.as_str(), val_str);
            }
        }

        if let Some(body) = req.data.and_then(|d| d.body) {
            match body {
                Value::Null => {}
                Value::String(raw) => {
                    builder = builder.body(raw);
                }
                other => {
                    builder = builder.body(serde_json::to_vec(&other)?);
                }
            }
        }

        let response = builder.send().map_err(|err| {
            if err.is_timeout() {
                anyhow!("请求超时 ({timeout_secs}s)")
            } else {
                anyhow!("{err}")
            }
        })?;

        let status = response.status();
        let body_text = response.text().unwrap_or_default();

        if !status.is_success() || status.as_u16() >= 400 {
            return Err(anyhow!("状态码: {}: {}", status.as_u16(), body_text));
        }

        let response_type = req.response_type.as_deref().unwrap_or("json");
        if response_type.eq_ignore_ascii_case("json") {
            let parsed: Value = serde_json::from_str(&body_text)
                .map_err(|e| anyhow!("JSON 解析失败: {e} | 原始响应: {body_text}"))?;
            Ok(parsed)
        } else {
            Ok(Value::String(body_text))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn test_http_client_json_and_error_status() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let handle = thread::spawn(move || {
            // Request 1: 200 JSON
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let body = r#"{"choices":[{"message":{"content":"你好，我是匹配的候选人"}}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
            // Request 2: 401 Error
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let body = "invalid api key";
                let resp = format!(
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let client = BackgroundHttpClient::new();
        let res = client
            .execute(BackgroundRequest {
                url: format!("http://{addr}/v1/chat/completions"),
                timeout: Some(5.0),
                response_type: Some("json".to_string()),
                data: Some(RequestData {
                    method: Some("POST".to_string()),
                    headers: Some(HashMap::from([(
                        "Content-Type".to_string(),
                        Value::String("application/json".to_string()),
                    )])),
                    body: Some(Value::String(r#"{"model":"deepseek-chat"}"#.to_string())),
                }),
                method: None,
                headers: None,
            })
            .unwrap();

        assert_eq!(
            res["choices"][0]["message"]["content"],
            Value::String("你好，我是匹配的候选人".to_string())
        );

        let err = client
            .execute(BackgroundRequest {
                url: format!("http://{addr}/v1/chat/completions"),
                timeout: Some(5.0),
                response_type: Some("json".to_string()),
                data: None,
                method: Some("GET".to_string()),
                headers: None,
            })
            .unwrap_err();
        assert!(err.to_string().contains("状态码: 401: invalid api key"));

        let _ = handle.join();
    }
}
