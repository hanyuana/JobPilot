use std::fs;

use job_pilot::app_settings::{AppSettings, DeliveryLedger};
use job_pilot::audit::{AuditEvent, AuditLogger, DeliveryAttempt, DeliveryState};
use job_pilot::boss_engine::NATIVE_BOSS_ENGINE_JS;
use job_pilot::bridge::IpcRequest;
use job_pilot::mcp_server::handle_mcp_request;
use serde_json::json;

#[test]
fn e2e_delivery_state_machine_blocks_direct_ai_to_sent() {
    let mut attempt = DeliveryAttempt::new_draft(
        "e2e-1",
        "BOSS 直聘",
        "示例科技",
        "AI 应用前端工程师",
        "25-35K",
        "李女士 · HRBP",
        "主简历-2026",
        "您好，看到贵司前端岗非常匹配",
        "https://www.zhipin.com/web/geek/job",
    );

    // 1. Forbidden: jumping directly from Draft (AI output) to Sent
    assert!(attempt
        .transition(DeliveryState::Sent, "AI高分直接投递")
        .is_err());
    assert_eq!(attempt.state, DeliveryState::Draft);

    // 2. Legal path: Draft -> PendingConfirm -> Failed -> retry -> PendingConfirm -> Sent
    attempt
        .transition(DeliveryState::PendingConfirm, "进入 Dry-run 预演确认")
        .unwrap();
    attempt
        .transition(DeliveryState::Failed, "BOSS 接口超时")
        .unwrap();
    attempt
        .transition(DeliveryState::PendingConfirm, "发起第 1 次失败重试")
        .unwrap();
    assert_eq!(attempt.retry_count, 1);
    attempt
        .transition(DeliveryState::Sent, "用户确认并收到平台回执")
        .unwrap();
    assert_eq!(attempt.state, DeliveryState::Sent);
}

#[test]
fn e2e_audit_log_records_decisions_and_exports_csv() {
    let tmp = std::env::temp_dir().join(format!(
        "jobpilot_e2e_audit_{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let audit = AuditLogger::new(tmp.join("audit-log.jsonl"));

    audit
        .append(AuditEvent {
            timestamp: String::new(),
            timestamp_ms: 0,
            platform: "BOSS 直聘".to_string(),
            page_url: "https://www.zhipin.com/web/geek/job".to_string(),
            company: "字节跳动".to_string(),
            job_title: "前端架构师".to_string(),
            state_from: "draft".to_string(),
            state_to: "pending_confirm".to_string(),
            decision_reason: "进入 Dry-run 预演确认".to_string(),
            final_action: "enter_pending_confirm".to_string(),
            retry_count: 0,
            screenshot_path: String::new(),
            error: String::new(),
        })
        .unwrap();
    audit
        .append(AuditEvent {
            timestamp: String::new(),
            timestamp_ms: 0,
            platform: "BOSS 直聘".to_string(),
            page_url: "https://www.zhipin.com/web/geek/chat".to_string(),
            company: "字节跳动".to_string(),
            job_title: "前端架构师".to_string(),
            state_from: "pending_confirm".to_string(),
            state_to: "needs_manual".to_string(),
            decision_reason: "HR 索要简历但会话未单独授权".to_string(),
            final_action: "resume_blocked_need_auth".to_string(),
            retry_count: 0,
            screenshot_path: String::new(),
            error: String::new(),
        })
        .unwrap();

    let events = audit.read_recent(10);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].final_action, "resume_blocked_need_auth");

    let csv_dest = tmp.join("audit-export.csv");
    let exported = audit.export_csv(&csv_dest).unwrap();
    assert_eq!(exported, 2);
    let content = fs::read_to_string(&csv_dest).unwrap();
    assert!(content.contains("字节跳动"));
    assert!(content.contains("resume_blocked_need_auth"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn e2e_boss_engine_covers_issue1_dryrun_resume_auth_and_esc_stop() {
    // Issue #1: non-job-list guide bar & scheduled delivery entry
    assert!(NATIVE_BOSS_ENGINE_JS.contains("mountBossGuideBar"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("前往职位列表开始投递"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("__BH_START_SCHEDULED_RUN__"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("__BH_STOP_BOSS_RUN__"));

    // Dry-run preview confirmation UI & audit log hooks
    assert!(NATIVE_BOSS_ENGINE_JS.contains("bh-quick-dryrun"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("bh-dryrun-box"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("确认真实投递"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("audit:log"));

    // HR auto-reply & resume sending split: default OFF + per-session authorization
    assert!(NATIVE_BOSS_ENGINE_JS.contains("allowSendResume: false"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("HR_RESUME_AUTH_KEY"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("isHrAuthorizedForResume"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("showResumeAuthPrompt"));

    // Unread scan, bubble direction fallback, and emergency Esc stop
    assert!(NATIVE_BOSS_ENGINE_JS.contains("findUnreadBossContact"));
    assert!(NATIVE_BOSS_ENGINE_JS.contains("e.key === 'Escape'"));
}

#[test]
fn e2e_ipc_and_mcp_protocol_contracts() {
    let audit_ipc = r#"{"kind":"audit:log","platform":"BOSS 直聘","pageUrl":"https://www.zhipin.com/web/geek/job","company":"测试","jobTitle":"前端","stateFrom":"draft","stateTo":"pending_confirm","decisionReason":"预演","finalAction":"enter_pending_confirm","retryCount":0,"error":""}"#;
    let parsed: IpcRequest = serde_json::from_str(audit_ipc).expect("audit:log IPC should parse");
    assert!(matches!(parsed, IpcRequest::AuditLog { .. }));

    let toggle_ipc = r#"{"kind":"boss:toggle-hr-auto","enabled":true}"#;
    let parsed_toggle: IpcRequest =
        serde_json::from_str(toggle_ipc).expect("boss:toggle-hr-auto IPC should parse");
    assert!(matches!(
        parsed_toggle,
        IpcRequest::BossToggleHrAuto { enabled: true }
    ));

    let mcp_list = handle_mcp_request(&json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/list"
    }))
    .unwrap();
    let tools = mcp_list["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "jobpilot_control_app"));

    // Verify ledger + stage CRM progression
    let tmp = std::env::temp_dir().join(format!(
        "jobpilot_e2e_ledger_{}.json",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let ledger = DeliveryLedger::new(&tmp);
    ledger.record_delivery("BOSS 直聘", "示例科技", "前端", "20-30K", "Vue3 TypeScript");
    ledger.update_stage_from_hr_chat("BOSS 直聘", "示例科技", "前端", "约面试", "周四面试");
    let snap = ledger.snapshot(&AppSettings::default(), None);
    assert_eq!(snap.funnel_counts.get("约面试"), Some(&1));
    let _ = fs::remove_file(&tmp);
}
