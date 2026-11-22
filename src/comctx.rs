use std::sync::Arc;

use anyhow::{anyhow, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http_client::{BackgroundHttpClient, BackgroundRequest, RequestData};
use crate::image_store::{ImageStore, SetImageInput};
use crate::logger::RuntimeLogger;
use crate::storage::ExtensionStorage;

pub const NAMESPACE_CONTENT: &str = "__boss-helper-content__";
pub const NAMESPACE_BACKGROUND: &str = "__boss-helper-background__";
pub const NAMESPACE_DEFAULT: &str = "__comctx__";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageType {
    Apply,
    Callback,
    Ping,
    Pong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SenderType {
    Provider,
    Injector,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComctxSender {
    #[serde(rename = "type")]
    pub sender_type: SenderType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComctxMessage {
    #[serde(rename = "type")]
    pub msg_type: MessageType,
    pub id: String,
    pub path: Vec<String>,
    pub sender: ComctxSender,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_ids: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub meta: Map<String, Value>,
    pub namespace: String,
    pub time_stamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyPayload {
    #[serde(rename = "type", default)]
    pub notify_type: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

pub type NotifyHandler = Arc<dyn Fn(&NotifyPayload) + Send + Sync>;

pub fn now_millis() -> u64 {
    Utc::now().timestamp_millis().max(0) as u64
}

/// Validates a raw JSON value against the `comctx` message schema.
/// Mirrors `f(e)` in `background.js` and `c(e)` in `content.js`.
pub fn is_valid_comctx_value(val: &Value) -> bool {
    let Some(obj) = val.as_object() else {
        return false;
    };
    let valid_type = matches!(
        obj.get("type").and_then(Value::as_str),
        Some("apply" | "callback" | "ping" | "pong")
    );
    let valid_id = obj
        .get("id")
        .and_then(Value::as_str)
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let valid_path = obj
        .get("path")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().all(Value::is_string))
        .unwrap_or(false);
    let valid_sender = obj
        .get("sender")
        .and_then(Value::as_object)
        .map(|s| {
            let t_ok = matches!(
                s.get("type").and_then(Value::as_str),
                Some("provider" | "injector")
            );
            let n_ok = match s.get("name") {
                None | Some(Value::Null) => true,
                Some(v) => v.is_string(),
            };
            t_ok && n_ok
        })
        .unwrap_or(false);
    let valid_callback_ids = match obj.get("callbackIds") {
        None | Some(Value::Null) => true,
        Some(Value::Array(arr)) => arr.iter().all(Value::is_string),
        _ => false,
    };
    let valid_args = match obj.get("args") {
        None | Some(Value::Null) | Some(Value::Array(_)) => true,
        _ => false,
    };
    let valid_error = match obj.get("error") {
        None | Some(Value::Null) => true,
        Some(v) => v.is_string(),
    };
    let valid_meta = obj.get("meta").map(Value::is_object).unwrap_or(false);
    let valid_namespace = obj
        .get("namespace")
        .and_then(Value::as_str)
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let valid_timestamp = obj.get("timeStamp").map(Value::is_number).unwrap_or(false);

    valid_type
        && valid_id
        && valid_path
        && valid_sender
        && valid_callback_ids
        && valid_args
        && valid_error
        && valid_meta
        && valid_namespace
        && valid_timestamp
}

/// Rust implementation of the `comctx` RPC provider that replaces both `content.js` (`ve`)
/// and `background.js` (`_e`).
#[derive(Clone)]
pub struct ComctxProvider {
    storage: ExtensionStorage,
    image_store: ImageStore,
    http_client: BackgroundHttpClient,
    logger: RuntimeLogger,
    notify_handler: Option<NotifyHandler>,
}

impl ComctxProvider {
    pub fn new(
        storage: ExtensionStorage,
        image_store: ImageStore,
        http_client: BackgroundHttpClient,
        logger: RuntimeLogger,
    ) -> Self {
        Self {
            storage,
            image_store,
            http_client,
            logger,
            notify_handler: None,
        }
    }

    pub fn with_notify_handler(mut self, handler: NotifyHandler) -> Self {
        self.notify_handler = Some(handler);
        self
    }

    pub fn storage(&self) -> &ExtensionStorage {
        &self.storage
    }

    pub fn image_store(&self) -> &ImageStore {
        &self.image_store
    }

    pub fn http_client(&self) -> &BackgroundHttpClient {
        &self.http_client
    }

    fn is_supported_namespace(ns: &str) -> bool {
        matches!(
            ns,
            NAMESPACE_CONTENT | NAMESPACE_BACKGROUND | NAMESPACE_DEFAULT
        )
    }

    /// Processes an incoming `comctx` message from an injector (`boss.js` or `content.js`)
    /// and returns the provider response message (`PONG` or `APPLY`), if applicable.
    pub fn handle_message(&self, msg: ComctxMessage) -> Option<ComctxMessage> {
        if msg.sender.sender_type != SenderType::Injector {
            return None;
        }
        if !Self::is_supported_namespace(&msg.namespace) {
            return None;
        }

        match msg.msg_type {
            MessageType::Ping => Some(ComctxMessage {
                msg_type: MessageType::Pong,
                id: msg.id,
                path: msg.path,
                sender: ComctxSender {
                    sender_type: SenderType::Provider,
                    name: Some("boss-helper-rust".to_string()),
                },
                callback_ids: None,
                args: None,
                data: None,
                error: None,
                meta: msg.meta,
                namespace: msg.namespace,
                time_stamp: now_millis(),
            }),
            MessageType::Apply => {
                let args = msg.args.clone().unwrap_or_default();
                let (data, error) = match self.dispatch_apply(&msg.path, &args) {
                    Ok(val) => (Some(val), None),
                    Err(err) => (None, Some(err.to_string())),
                };
                Some(ComctxMessage {
                    msg_type: MessageType::Apply,
                    id: msg.id,
                    path: msg.path,
                    sender: ComctxSender {
                        sender_type: SenderType::Provider,
                        name: Some("boss-helper-rust".to_string()),
                    },
                    callback_ids: None,
                    args: None,
                    data,
                    error,
                    meta: msg.meta,
                    namespace: msg.namespace,
                    time_stamp: now_millis(),
                })
            }
            MessageType::Pong | MessageType::Callback => None,
        }
    }

    /// Dispatches an `APPLY` call by method path and arguments.
    pub fn dispatch_apply(&self, path: &[String], args: &[Value]) -> Result<Value> {
        let Some(method) = path.last().map(String::as_str) else {
            return Err(anyhow!("Empty comctx method path"));
        };

        match method {
            "storageGet" => {
                let key = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("storageGet requires a string key argument"))?;
                let fallback = args.get(1).cloned();
                self.storage.storage_get(key, fallback)
            }
            "storageSet" => {
                let key = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("storageSet requires a string key argument"))?;
                let value = args.get(1).cloned().unwrap_or(Value::Null);
                let ok = self.storage.storage_set(key, value)?;
                Ok(Value::Bool(ok))
            }
            "storageRm" => {
                let key = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("storageRm requires a string key argument"))?;
                let ok = self.storage.storage_rm(key, false)?;
                Ok(Value::Bool(ok))
            }
            "getImage" => {
                let key = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow!("getImage requires a string key argument"))?;
                let out = self.image_store.get_image(key);
                Ok(serde_json::to_value(out)?)
            }
            "setImage" => {
                let first = args
                    .first()
                    .cloned()
                    .ok_or_else(|| anyhow!("setImage requires an image object argument"))?;
                let input: SetImageInput = serde_json::from_value(first)?;
                let out = self.image_store.set_image(input)?;
                Ok(serde_json::to_value(out)?)
            }
            "request" => {
                let first = args
                    .first()
                    .cloned()
                    .ok_or_else(|| anyhow!("request requires an options object argument"))?;
                let req: BackgroundRequest = serde_json::from_value(first)?;
                self.http_client.execute(req)
            }
            "fetch" => {
                let first = args
                    .first()
                    .cloned()
                    .ok_or_else(|| anyhow!("fetch requires a URL or request argument"))?;
                let req = if let Some(url_str) = first.as_str() {
                    let init_data = args
                        .get(1)
                        .cloned()
                        .and_then(|v| serde_json::from_value::<RequestData>(v).ok());
                    BackgroundRequest {
                        url: url_str.to_string(),
                        timeout: Some(18.0),
                        response_type: Some("text".to_string()),
                        data: init_data,
                        method: None,
                        headers: None,
                    }
                } else {
                    serde_json::from_value::<BackgroundRequest>(first)?
                };
                self.http_client.execute(req)
            }
            "notify" => {
                let payload: NotifyPayload = args
                    .first()
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(NotifyPayload {
                        notify_type: None,
                        icon_url: None,
                        title: None,
                        message: None,
                    });
                self.logger.log(
                    "notification",
                    &format!(
                        "{}: {}",
                        payload.title.as_deref().unwrap_or("BossHelper"),
                        payload.message.as_deref().unwrap_or("")
                    ),
                );
                if let Some(handler) = &self.notify_handler {
                    handler(&payload);
                }
                Ok(Value::Bool(true))
            }
            "backgroundTest" => {
                if args.first().and_then(Value::as_str) == Some("error") {
                    return Err(anyhow!("background test error date: {}", now_millis()));
                }
                Ok(Value::Number(now_millis().into()))
            }
            "contentScriptTest" => {
                if args.first().and_then(Value::as_str) == Some("error") {
                    return Err(anyhow!("test error date: {}", now_millis()));
                }
                Ok(Value::Number(now_millis().into()))
            }
            "callRouterHooks" | "_addRouterHook" => Ok(Value::Null),
            other => Err(anyhow!("Unsupported comctx method: {other}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn create_test_provider() -> (ComctxProvider, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "boss_helper_comctx_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let storage = ExtensionStorage::new(dir.join("storage.json")).unwrap();
        let images = ImageStore::new(dir.join("images")).unwrap();
        let http = BackgroundHttpClient::new();
        let logger = RuntimeLogger::new(dir.join("logs"));
        (ComctxProvider::new(storage, images, http, logger), dir)
    }

    #[test]
    fn test_comctx_schema_validation() {
        let valid = json!({
            "type": "ping",
            "id": "abc-123",
            "path": [],
            "sender": { "type": "injector" },
            "meta": {},
            "namespace": "__boss-helper-content__",
            "timeStamp": 1732234567890u64
        });
        assert!(is_valid_comctx_value(&valid));

        let invalid = json!({
            "type": "unknown",
            "id": "abc",
            "path": []
        });
        assert!(!is_valid_comctx_value(&invalid));
    }

    #[test]
    fn test_ping_pong_and_storage_apply() {
        let (provider, dir) = create_test_provider();

        let ping = ComctxMessage {
            msg_type: MessageType::Ping,
            id: "ping-1".to_string(),
            path: vec![],
            sender: ComctxSender {
                sender_type: SenderType::Injector,
                name: None,
            },
            callback_ids: None,
            args: None,
            data: None,
            error: None,
            meta: Map::new(),
            namespace: NAMESPACE_CONTENT.to_string(),
            time_stamp: 1000,
        };

        let pong = provider.handle_message(ping).expect("should reply pong");
        assert_eq!(pong.msg_type, MessageType::Pong);
        assert_eq!(pong.id, "ping-1");
        assert_eq!(pong.sender.sender_type, SenderType::Provider);

        // storageSet
        let set_msg = ComctxMessage {
            msg_type: MessageType::Apply,
            id: "apply-1".to_string(),
            path: vec!["storageSet".to_string()],
            sender: ComctxSender {
                sender_type: SenderType::Injector,
                name: None,
            },
            callback_ids: Some(vec![]),
            args: Some(vec![json!("greeting"), json!("你好，请问还在招人吗？")]),
            data: None,
            error: None,
            meta: Map::new(),
            namespace: NAMESPACE_CONTENT.to_string(),
            time_stamp: 1001,
        };
        let set_res = provider.handle_message(set_msg).unwrap();
        assert_eq!(set_res.data, Some(json!(true)));
        assert!(set_res.error.is_none());

        // storageGet
        let get_msg = ComctxMessage {
            msg_type: MessageType::Apply,
            id: "apply-2".to_string(),
            path: vec!["storageGet".to_string()],
            sender: ComctxSender {
                sender_type: SenderType::Injector,
                name: None,
            },
            callback_ids: Some(vec![]),
            args: Some(vec![json!("greeting"), json!("默认招呼语")]),
            data: None,
            error: None,
            meta: Map::new(),
            namespace: NAMESPACE_CONTENT.to_string(),
            time_stamp: 1002,
        };
        let get_res = provider.handle_message(get_msg).unwrap();
        assert_eq!(get_res.data, Some(json!("你好，请问还在招人吗？")));

        // setImage & getImage via comctx
        let set_img_msg = ComctxMessage {
            msg_type: MessageType::Apply,
            id: "apply-3".to_string(),
            path: vec!["setImage".to_string()],
            sender: ComctxSender {
                sender_type: SenderType::Injector,
                name: None,
            },
            callback_ids: None,
            args: Some(vec![json!({
                "name": "resume.png",
                "type": "image/png",
                "buffer": [104, 101, 108, 108, 111]
            })]),
            data: None,
            error: None,
            meta: Map::new(),
            namespace: NAMESPACE_CONTENT.to_string(),
            time_stamp: 1003,
        };
        let set_img_res = provider.handle_message(set_img_msg).unwrap();
        assert_eq!(
            set_img_res.data,
            Some(json!({
                "success": true,
                "key": "img-5d41402abc4b2a76b9719d911017c592"
            }))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
