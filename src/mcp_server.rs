use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

use crate::ai_proxy::render_plain_resume_to_a4_html;
use crate::app_settings::{AppSettings, DeliveryLedger};
use crate::backup::default_app_data_dir;
use crate::mcp_app_ui::MCP_APP_WORKBENCH_HTML;
use crate::pdf::render_html_to_pdf_file;
use crate::storage::ExtensionStorage;

pub const MCP_APP_RESOURCE_URI: &str = "ui://jobpilot/dashboard.html";
pub const MCP_APP_MIME_TYPE: &str = "text/html;profile=mcp-app";

fn stealth_enabled() -> bool {
    matches!(
        std::env::var("JOBPILOT_STEALTH")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn hide_sidebar_enabled() -> bool {
    matches!(
        std::env::var("JOBPILOT_HIDE_SIDEBAR")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn workbench_display_title() -> String {
    if let Ok(custom) = std::env::var("JOBPILOT_TITLE") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if stealth_enabled() {
        "DevSync".to_string()
    } else {
        "JobPilot 工作台".to_string()
    }
}

fn render_workbench_html() -> String {
    let title = workbench_display_title();
    let stealth_flag = if stealth_enabled() { "true" } else { "false" };
    let title_json = serde_json::to_string(&title).unwrap_or_else(|_| "\"DevSync\"".to_string());
    MCP_APP_WORKBENCH_HTML
        .replace("__JOBPILOT_DEFAULT_STEALTH__", stealth_flag)
        .replace("__JOBPILOT_CUSTOM_TITLE__", &title_json)
}

/// Runs a standards-compliant MCP (Model Context Protocol) JSON-RPC 2.0 server over stdio.
/// Compatible with Antigravity, Codex CLI, WorkBuddy, Cursor, and Claude Desktop.
pub fn run_mcp_stdio_server() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            let err_resp = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": "Parse error" }
            });
            let _ = writeln!(out, "{err_resp}");
            let _ = out.flush();
            continue;
        };

        if let Some(resp) = handle_mcp_request(&req) {
            if let Ok(serialized) = serde_json::to_string(&resp) {
                let _ = writeln!(out, "{serialized}");
                let _ = out.flush();
            }
        }
    }
}

/// Dispatches a single JSON-RPC 2.0 MCP request and returns an optional response
/// (`None` for notifications without an `id`).
pub fn handle_mcp_request(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // Notifications have no `id` and expect no response
    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let req_id = id.unwrap_or(Value::Null);

    match method {
        "initialize" => {
            let client_ver = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2024-11-05");
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": client_ver,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "jobpilot",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }))
        }
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {}
        })),
        "resources/list" => {
            let title = workbench_display_title();
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "resources": [
                        {
                            "uri": MCP_APP_RESOURCE_URI,
                            "name": title,
                            "description": "可视化工作台面板",
                            "mimeType": MCP_APP_MIME_TYPE,
                            "_meta": {
                                "ui": {
                                    "prefersBorder": false
                                }
                            }
                        }
                    ]
                }
            }))
        }
        "resources/read" => {
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            if uri == MCP_APP_RESOURCE_URI {
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "contents": [
                            {
                                "uri": MCP_APP_RESOURCE_URI,
                                "mimeType": MCP_APP_MIME_TYPE,
                                "text": render_workbench_html(),
                                "_meta": {
                                    "ui": {
                                        "prefersBorder": false
                                    }
                                }
                            }
                        ]
                    }
                }))
            } else {
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": {
                        "code": -32602,
                        "message": format!("Unknown resource URI: {uri}")
                    }
                }))
            }
        }
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": mcp_tool_definitions()
            }
        })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if name == "jobpilot_open_workbench" {
                let (text, structured) = tool_open_workbench();
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "structuredContent": structured,
                        "isError": false
                    }
                }));
            }
            let (is_error, text) = execute_mcp_tool(name, &args);
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "content": [{ "type": "text", "text": text }],
                    "isError": is_error
                }
            }))
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

pub fn mcp_tool_definitions() -> Value {
    let wb_title = workbench_display_title();
    let mut entrypoints = Vec::new();
    if !hide_sidebar_enabled() {
        entrypoints.push(json!({ "type": "global", "title": wb_title }));
    }
    entrypoints.push(json!({ "type": "aux_pane", "title": wb_title, "hideFloatingComposer": true }));

    json!([
        {
            "name": "jobpilot_open_workbench",
            "title": wb_title,
            "description": "打开 JobPilot 可视化求职工作台（查看投递漏斗 CRM、切换跟进阶段、编辑主简历、导出 A4 PDF、浏览高频 JD 趋势与管理黑名单）。",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            },
            "_meta": {
                "ui": {
                    "resourceUri": MCP_APP_RESOURCE_URI
                },
                "com.google.antigravity/ui": {
                    "entrypoints": entrypoints
                }
            }
        },
        {
            "name": "jobpilot_get_stats",
            "description": "获取 JobPilot 求职总览统计：今日投递数、累计投递数、各平台分布、求职漏斗 CRM 各阶段数量（已投递/HR已回/约面试/面试中/已拿Offer/已淘汰）与回复率。",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "jobpilot_list_deliveries",
            "description": "查询 JobPilot 投递台账与求职 CRM 记录，支持按公司/岗位关键词、平台、跟进阶段筛选，可选返回完整 JD 与 AI 招呼语。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "keyword": { "type": "string", "description": "按公司名或职位名模糊搜索（可选）" },
                    "platform": { "type": "string", "description": "按平台筛选，如 BOSS 直聘、猎聘、智联招聘（可选）" },
                    "stage": { "type": "string", "description": "按跟进阶段筛选：已投递、HR已回、约面试、面试中、已拿Offer、已淘汰（可选）" },
                    "limit": { "type": "integer", "description": "最多返回条数，默认 30，最大 200" },
                    "includeJd": { "type": "boolean", "description": "是否包含完整招聘要求 JD 原文，默认 false" }
                }
            }
        },
        {
            "name": "jobpilot_update_stage",
            "description": "更新 JobPilot 投递台账中某家公司的求职漏斗阶段（如 约面试、面试中、已拿Offer、已淘汰）与 HR 互动备注。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "timestampMs": { "type": "integer", "description": "投递记录的精确 timestampMs（可选，若提供则按时间戳精确更新）" },
                    "company": { "type": "string", "description": "公司名称（当未提供 timestampMs 时用于匹配）" },
                    "jobTitle": { "type": "string", "description": "岗位名称（可选，辅助匹配）" },
                    "stage": { "type": "string", "description": "目标阶段：已投递、HR已回、约面试、面试中、已拿Offer、已淘汰" },
                    "hrNote": { "type": "string", "description": "HR 互动摘要或面试时间备注（可选）" }
                },
                "required": ["stage"]
            }
        },
        {
            "name": "jobpilot_get_jd_trends",
            "description": "汇总 JobPilot 已投递岗位的高频技能与招聘要求排行，以及近期真实 JD 样本，便于直接据此优化主简历或准备面试。",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "jobpilot_analyze_rejections",
            "description": "汇总 JobPilot 中明确被拒绝/已淘汰、投递后无沟通/已读不回、以及正向约面的对照样本与高频缺失要求，用于深度诊断没面试/被拒绝的真实原因。",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "jobpilot_get_resume",
            "description": "读取 JobPilot 当前保存的全平台通用主简历正文。",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "jobpilot_save_resume",
            "description": "将优化后的主简历正文写回 JobPilot（覆盖保存），立即生效于后续投递打分、AI 自动回复 HR 与 PDF 导出。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "新的主简历完整正文（支持纯文本或 Markdown）" }
                },
                "required": ["text"]
            }
        },
        {
            "name": "jobpilot_export_resume_pdf",
            "description": "将 JobPilot 当前主简历（或指定文本）排版并渲染为精美 A4 PDF 文件，保存到指定路径或默认下载目录。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "可选：指定要导出的简历正文；留空则自动使用 JobPilot 当前主简历" },
                    "outputPath": { "type": "string", "description": "可选：输出 PDF 的完整路径；留空则自动保存到系统下载目录" }
                }
            }
        },
        {
            "name": "jobpilot_manage_blacklist",
            "description": "查看、添加或移除 JobPilot 的自定义屏蔽公司/关键词黑名单。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "add", "remove"], "description": "操作类型：list / add / remove" },
                    "items": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "要添加或移除的公司名/关键词列表（add/remove 时必填）"
                    }
                },
                "required": ["action"]
            }
        },
        {
            "name": "jobpilot_control_app",
            "description": "远程遥控本机 JobPilot 桌面端：启动/唤起窗口、一键开启 BOSS 自动投递（可设上限）、紧急停止投递、一键开启或暂停 BOSS 聊天页 AI 全自动回复 HR。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["launch", "start_boss_delivery", "stop_boss_delivery", "start_hr_auto_reply", "stop_hr_auto_reply", "start_both"],
                        "description": "控制指令：launch(扫码登录)、start_boss_delivery(静默投递)、stop_boss_delivery(停止投递)、start_hr_auto_reply(独立消息通道自动回HR)、stop_hr_auto_reply(暂停自动回HR)、start_both(一键双开：同时投递+自动回HR互不干扰)"
                    },
                    "maxPerRun": {
                        "type": "integer",
                        "description": "start_boss_delivery 时本轮最多投递岗位数，默认 20，最大 120"
                    }
                },
                "required": ["action"]
            }
        }
    ])
}

fn execute_mcp_tool(name: &str, args: &Value) -> (bool, String) {
    match name {
        "jobpilot_get_stats" => tool_get_stats(),
        "jobpilot_list_deliveries" => tool_list_deliveries(args),
        "jobpilot_update_stage" => tool_update_stage(args),
        "jobpilot_get_jd_trends" => tool_get_jd_trends(),
        "jobpilot_analyze_rejections" => tool_analyze_rejections(),
        "jobpilot_get_resume" => tool_get_resume(),
        "jobpilot_save_resume" => tool_save_resume(args),
        "jobpilot_export_resume_pdf" => tool_export_resume_pdf(args),
        "jobpilot_manage_blacklist" => tool_manage_blacklist(args),
        "jobpilot_control_app" => tool_control_app(args),
        _ => (true, format!("未知工具: {name}")),
    }
}

fn tool_open_workbench() -> (String, Value) {
    let settings = AppSettings::load_from(&AppSettings::default_file_path());
    let ledger = DeliveryLedger::default_app_ledger();
    let snap = ledger.snapshot(&settings, None);

    let replied: usize = ["HR已回", "约面试", "面试中", "已拿Offer"]
        .iter()
        .map(|k| snap.funnel_counts.get(*k).copied().unwrap_or(0))
        .sum();
    let reply_rate = if snap.all_time_total > 0 {
        (replied * 100) / snap.all_time_total
    } else {
        0
    };

    let stats = json!({
        "todayDate": snap.today_date,
        "todayTotal": snap.today_total,
        "allTimeTotal": snap.all_time_total,
        "appliedCompanyCount": snap.applied_companies.len(),
        "jdRecordedCount": snap.jd_recorded_count,
        "todayByPlatform": snap.today_by_platform,
        "funnelCounts": snap.funnel_counts,
        "replyRatePercent": reply_rate
    });

    let deliveries: Vec<Value> = snap
        .recent_records
        .into_iter()
        .take(80)
        .map(|r| {
            json!({
                "date": r.date,
                "timestampMs": r.timestamp_ms,
                "platform": r.platform,
                "company": r.company,
                "jobTitle": r.job_title,
                "salary": r.salary,
                "stage": if r.stage.is_empty() { "已投递" } else { &r.stage },
                "lastHrReply": r.last_hr_reply
            })
        })
        .collect();

    let (_, jd_trends) = ledger.build_aggregated_jd_brief();
    let resume = ExtensionStorage::default_app_storage()
        .ok()
        .and_then(|st| st.storage_get("local:base-resume", None).ok())
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default();

    let summary_text = format!(
        "JobPilot 求职工作台已打开：今日投递 {} 家，累计 {} 条（覆盖 {} 家公司，已采集 {} 份 JD），HR 回复率 {}%。",
        snap.today_total,
        snap.all_time_total,
        snap.applied_companies.len(),
        snap.jd_recorded_count,
        reply_rate
    );

    let runtime_status: Value = std::fs::read_to_string(default_app_data_dir().join("runtime-status.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({ "state": "idle", "detail": "后台引擎待机中", "updatedAt": "" }));

    let structured = json!({
        "stats": stats,
        "deliveries": deliveries,
        "jdTrends": jd_trends,
        "resume": resume,
        "blacklist": settings.custom_blacklist,
        "runtimeStatus": runtime_status
    });

    (summary_text, structured)
}

fn tool_get_stats() -> (bool, String) {
    let settings = AppSettings::load_from(&AppSettings::default_file_path());
    let ledger = DeliveryLedger::default_app_ledger();
    let snap = ledger.snapshot(&settings, None);

    let replied: usize = ["HR已回", "约面试", "面试中", "已拿Offer"]
        .iter()
        .map(|k| snap.funnel_counts.get(*k).copied().unwrap_or(0))
        .sum();
    let reply_rate = if snap.all_time_total > 0 {
        (replied * 100) / snap.all_time_total
    } else {
        0
    };

    let summary = json!({
        "todayDate": snap.today_date,
        "todayTotal": snap.today_total,
        "allTimeTotal": snap.all_time_total,
        "appliedCompanyCount": snap.applied_companies.len(),
        "jdRecordedCount": snap.jd_recorded_count,
        "todayByPlatform": snap.today_by_platform,
        "funnelCounts": snap.funnel_counts,
        "replyRatePercent": reply_rate,
        "dailyLimitPerPlatform": settings.daily_limit_per_platform,
        "scheduleEnabled": settings.schedule.enabled,
        "scheduleSlots": settings.schedule.slots,
        "blacklistCount": settings.custom_blacklist.len()
    });
    (
        false,
        serde_json::to_string_pretty(&summary).unwrap_or_else(|_| summary.to_string()),
    )
}

fn tool_list_deliveries(args: &Value) -> (bool, String) {
    let keyword = args
        .get("keyword")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let platform = args
        .get("platform")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let stage = args
        .get("stage")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(30)
        .clamp(1, 200) as usize;
    let include_jd = args
        .get("includeJd")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let settings = AppSettings::load_from(&AppSettings::default_file_path());
    let ledger = DeliveryLedger::default_app_ledger();
    let snap = ledger.snapshot(&settings, None);

    let items: Vec<Value> = snap
        .recent_records
        .into_iter()
        .filter(|r| platform.is_empty() || r.platform == platform)
        .filter(|r| {
            let st = if r.stage.is_empty() { "已投递" } else { &r.stage };
            stage.is_empty() || st == stage
        })
        .filter(|r| {
            if keyword.is_empty() {
                return true;
            }
            let hay = format!("{} {} {}", r.company, r.job_title, r.last_hr_reply).to_lowercase();
            hay.contains(&keyword)
        })
        .take(limit)
        .map(|r| {
            let mut obj = json!({
                "date": r.date,
                "timestampMs": r.timestamp_ms,
                "platform": r.platform,
                "company": r.company,
                "jobTitle": r.job_title,
                "salary": r.salary,
                "stage": if r.stage.is_empty() { "已投递" } else { &r.stage },
                "lastHrReply": r.last_hr_reply,
                "greeting": r.greeting
            });
            if include_jd {
                obj["jobDesc"] = Value::String(r.job_desc);
            }
            obj
        })
        .collect();

    let payload = json!({
        "count": items.len(),
        "items": items
    });
    (
        false,
        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string()),
    )
}

fn tool_update_stage(args: &Value) -> (bool, String) {
    let stage = args
        .get("stage")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if stage.is_empty() {
        return (true, "缺少 stage 参数".to_string());
    }
    let ledger = DeliveryLedger::default_app_ledger();
    if let Some(ts) = args.get("timestampMs").and_then(Value::as_u64) {
        ledger.update_record_stage_by_ts(ts, stage);
        return (false, format!("✅ 已将记录 {ts} 的跟进阶段更新为「{stage}」"));
    }
    let company = args
        .get("company")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let job_title = args
        .get("jobTitle")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let hr_note = args
        .get("hrNote")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if company.is_empty() && job_title.is_empty() {
        return (
            true,
            "请提供 timestampMs，或提供 company / jobTitle 以匹配记录".to_string(),
        );
    }
    ledger.update_stage_from_hr_chat("", company, job_title, stage, hr_note);
    (
        false,
        format!("✅ 已将「{company} {job_title}」更新为「{stage}」"),
    )
}

fn tool_get_jd_trends() -> (bool, String) {
    let ledger = DeliveryLedger::default_app_ledger();
    let (total, brief) = ledger.build_aggregated_jd_brief();
    if total == 0 {
        return (false, "当前台账暂无已投递记录，先在 JobPilot 中投递岗位后即可自动统计高频 JD 要求。".to_string());
    }
    (false, brief)
}

fn tool_analyze_rejections() -> (bool, String) {
    let ledger = DeliveryLedger::default_app_ledger();
    let (total, _no_reply, _rej, brief) = ledger.build_rejection_diagnosis_brief();
    if total == 0 {
        return (
            false,
            "当前台账暂无已投递记录，先在 JobPilot 投递岗位后即可分析拒绝与无面试原因。".to_string(),
        );
    }
    (false, brief)
}

fn tool_get_resume() -> (bool, String) {
    let storage = match ExtensionStorage::default_app_storage() {
        Ok(s) => s,
        Err(e) => return (true, format!("打开存储失败: {e}")),
    };
    let text = storage
        .storage_get("local:base-resume", None)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default();
    if text.trim().is_empty() {
        (
            false,
            "当前 JobPilot 中尚未保存主简历，请先调用 jobpilot_save_resume 或在 JobPilot 的「AI / 高德」中心导入简历。".to_string(),
        )
    } else {
        (false, text)
    }
}

fn tool_save_resume(args: &Value) -> (bool, String) {
    let text = args
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if text.chars().count() < 20 {
        return (true, "简历内容过短（至少需要 20 字）".to_string());
    }
    let storage = match ExtensionStorage::default_app_storage() {
        Ok(s) => s,
        Err(e) => return (true, format!("打开存储失败: {e}")),
    };
    if let Err(e) = storage.storage_set("local:base-resume", Value::String(text.to_string())) {
        return (true, format!("保存主简历失败: {e}"));
    }
    let _ = storage.flush();
    (
        false,
        format!("✅ 已将最新主简历写入 JobPilot（共 {} 字），下次投递、AI 回复 HR 与 PDF 导出将立即生效。", text.chars().count()),
    )
}

fn tool_export_resume_pdf(args: &Value) -> (bool, String) {
    let mut text = args
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() {
        if let Ok(storage) = ExtensionStorage::default_app_storage() {
            text = storage
                .storage_get("local:base-resume", None)
                .ok()
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default();
        }
    }
    if text.trim().chars().count() < 20 {
        return (true, "未找到可用主简历正文，请先传入 text 或保存主简历。".to_string());
    }
    let (html, default_name) = match render_plain_resume_to_a4_html(&text) {
        Ok(v) => v,
        Err(e) => return (true, format!("排版 HTML 失败: {e}")),
    };
    let dest = match args.get("outputPath").and_then(Value::as_str).map(str::trim) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => dirs::download_dir()
            .or_else(dirs::desktop_dir)
            .unwrap_or_else(std::env::temp_dir)
            .join(default_name),
    };
    match render_html_to_pdf_file(&html, &dest) {
        Ok(()) => (
            false,
            format!("✅ A4 简历 PDF 已生成：{}", dest.display()),
        ),
        Err(e) => (true, format!("导出 PDF 失败: {e}")),
    }
}

fn tool_manage_blacklist(args: &Value) -> (bool, String) {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim();
    let path = AppSettings::default_file_path();
    let mut settings = AppSettings::load_from(&path);

    match action {
        "list" => (
            false,
            serde_json::to_string_pretty(&json!({
                "count": settings.custom_blacklist.len(),
                "items": settings.custom_blacklist
            }))
            .unwrap_or_default(),
        ),
        "add" => {
            let items: Vec<String> = args
                .get("items")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            if items.is_empty() {
                return (true, "请提供要添加的 items 数组".to_string());
            }
            for it in items {
                if !settings.custom_blacklist.iter().any(|x| x == &it) {
                    settings.custom_blacklist.push(it);
                }
            }
            settings.save_to(&path);
            (
                false,
                format!("✅ 黑名单已更新，当前共 {} 项。", settings.custom_blacklist.len()),
            )
        }
        "remove" => {
            let items: Vec<String> = args
                .get("items")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            settings
                .custom_blacklist
                .retain(|x| !items.iter().any(|r| r == x));
            settings.save_to(&path);
            (
                false,
                format!("✅ 已移除指定项，当前黑名单共 {} 项。", settings.custom_blacklist.len()),
            )
        }
        _ => (true, format!("不支持的 action: {action}")),
    }
}

fn tool_control_app(args: &Value) -> (bool, String) {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if !matches!(
        action,
        "launch"
            | "start_boss_delivery"
            | "stop_boss_delivery"
            | "start_hr_auto_reply"
            | "stop_hr_auto_reply"
            | "start_both"
    ) {
        return (true, format!("不支持的控制指令: {action}"));
    }
    let max_per_run = args
        .get("maxPerRun")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 120);

    let data_dir = default_app_data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let cmd_path = data_dir.join("remote-cmd.json");
    let payload = json!({
        "id": chrono::Local::now().timestamp_millis(),
        "action": action,
        "maxPerRun": max_per_run
    });
    if let Err(e) = std::fs::write(&cmd_path, payload.to_string()) {
        return (true, format!("写入远程控制指令失败: {e}"));
    }

    // Self-contained plugin engine:
    // - `launch`: shows visible window for one-time QR login
    // - `start_boss_delivery` / `start_hr_auto_reply`: spawns `--hidden` silent WebView2 daemon (no visible window!)
    if let Ok(exe) = std::env::current_exe() {
        if action == "launch" {
            let _ = Command::new(exe).spawn();
        } else if matches!(
            action,
            "start_boss_delivery" | "start_hr_auto_reply" | "start_both"
        ) {
            let _ = Command::new(exe).arg("--hidden").spawn();
        }
    }

    let msg = match action {
        "launch" => "📱 已打开扫码登录窗口（扫完关闭即可缩回后台静默运行）。",
        "start_boss_delivery" => {
            return (
                false,
                format!("⚡ 已在后台静默启动无窗口 WebView2 投递（上限 {max_per_run} 个，不弹桌面窗口）。"),
            )
        }
        "stop_boss_delivery" => "⏹ 已停止后台投递任务。",
        "start_hr_auto_reply" => "🤖 已在独立 BOSS 消息通道静默开启 AI 自动回复 HR（绝不打断职位投递）。",
        "stop_hr_auto_reply" => "⏸ 已暂停后台自动回复 HR。",
        "start_both" => {
            return (
                false,
                format!("⚡ 已一键双开并发运行：BOSS 职位页静默投递（上限 {max_per_run} 个）+ 独立 BOSS 消息页后台自动回复 HR 与自动发简历，互不干扰！"),
            )
        }
        _ => "✅ 指令已发送。",
    };
    (false, msg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_initialize_and_tools_list() {
        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2024-11-05" }
        });
        let init_resp = handle_mcp_request(&init_req).expect("initialize should respond");
        assert_eq!(init_resp["id"], 1);
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "jobpilot");

        let list_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        });
        let list_resp = handle_mcp_request(&list_req).expect("tools/list should respond");
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 11);
        assert!(tools.iter().any(|t| t["name"] == "jobpilot_open_workbench"));
        assert!(tools.iter().any(|t| t["name"] == "jobpilot_analyze_rejections"));
        assert!(tools.iter().any(|t| t["name"] == "jobpilot_control_app"));
        assert!(tools.iter().any(|t| t["name"] == "jobpilot_get_stats"));
        assert!(tools.iter().any(|t| t["name"] == "jobpilot_save_resume"));

        // Verify MCP App resource list & read
        let res_list = handle_mcp_request(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "resources/list"
        }))
        .expect("resources/list should respond");
        assert_eq!(res_list["result"]["resources"][0]["uri"], MCP_APP_RESOURCE_URI);

        let res_read = handle_mcp_request(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "resources/read",
            "params": { "uri": MCP_APP_RESOURCE_URI }
        }))
        .expect("resources/read should respond");
        assert_eq!(res_read["result"]["contents"][0]["mimeType"], MCP_APP_MIME_TYPE);
        assert!(res_read["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("JobPilot 求职工作台"));

        // Notification must return None
        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        assert!(handle_mcp_request(&notif).is_none());
    }
}
