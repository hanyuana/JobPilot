use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

/// Strict delivery lifecycle state machine.
/// Enforces: `Draft -> PendingConfirm -> Sent | Failed | NeedsManual | AuditFailed`.
/// Direct transition from `Draft` or `NeedsManual` to `Sent` is forbidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    Draft,
    PendingConfirm,
    Sent,
    Failed,
    NeedsManual,
    AuditFailed,
}

impl DeliveryState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::PendingConfirm => "待确认",
            Self::Sent => "已发送",
            Self::Failed => "失败",
            Self::NeedsManual => "需人工处理",
            Self::AuditFailed => "审计失败",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "draft" | "草稿" => Some(Self::Draft),
            "pending_confirm" | "pendingconfirm" | "待确认" => Some(Self::PendingConfirm),
            "sent" | "已发送" => Some(Self::Sent),
            "failed" | "失败" => Some(Self::Failed),
            "needs_manual" | "needsmanual" | "需人工处理" => Some(Self::NeedsManual),
            "audit_failed" | "auditfailed" | "审计失败" => Some(Self::AuditFailed),
            _ => None,
        }
    }

    /// Validates whether transitioning from `self` to `next` is permitted by policy.
    /// Note: `NeedsManual` MUST return to `PendingConfirm` before it can ever become `Sent`.
    pub fn can_transition_to(self, next: Self) -> bool {
        use DeliveryState::*;
        matches!(
            (self, next),
            // Draft must go through PendingConfirm (or be flagged Failed / NeedsManual)
            (Draft, PendingConfirm)
                | (Draft, Failed)
                | (Draft, NeedsManual)
                // PendingConfirm can proceed to Sent, Failed, NeedsManual, or AuditFailed
                | (PendingConfirm, Sent)
                | (PendingConfirm, Failed)
                | (PendingConfirm, NeedsManual)
                | (PendingConfirm, AuditFailed)
                // Failed / NeedsManual / AuditFailed must return to PendingConfirm before sending
                | (Failed, PendingConfirm)
                | (Failed, NeedsManual)
                | (NeedsManual, PendingConfirm)
                | (NeedsManual, Failed)
                | (AuditFailed, PendingConfirm)
                | (AuditFailed, NeedsManual)
        )
    }
}

/// A single tracked delivery attempt governed by `DeliveryState`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryAttempt {
    pub id: String,
    pub platform: String,
    pub company: String,
    pub job_title: String,
    pub salary: String,
    pub target_person: String,
    pub resume_version: String,
    pub greeting_preview: String,
    pub page_url: String,
    pub state: DeliveryState,
    pub decision_reason: String,
    pub retry_count: u32,
    pub updated_at: String,
}

impl DeliveryAttempt {
    pub fn new_draft(
        id: impl Into<String>,
        platform: impl Into<String>,
        company: impl Into<String>,
        job_title: impl Into<String>,
        salary: impl Into<String>,
        target_person: impl Into<String>,
        resume_version: impl Into<String>,
        greeting_preview: impl Into<String>,
        page_url: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            platform: platform.into(),
            company: company.into(),
            job_title: job_title.into(),
            salary: salary.into(),
            target_person: target_person.into(),
            resume_version: resume_version.into(),
            greeting_preview: greeting_preview.into(),
            page_url: page_url.into(),
            state: DeliveryState::Draft,
            decision_reason: "新建候选草稿".to_string(),
            retry_count: 0,
            updated_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        }
    }

    pub fn transition(
        &mut self,
        next: DeliveryState,
        reason: impl Into<String>,
    ) -> Result<(), String> {
        if !self.state.can_transition_to(next) {
            return Err(format!(
                "非法状态迁移：禁止从「{}」直接跳转到「{}」",
                self.state.label_zh(),
                next.label_zh()
            ));
        }
        if self.state == DeliveryState::Failed && next == DeliveryState::PendingConfirm {
            self.retry_count = self.retry_count.saturating_add(1);
        }
        self.state = next;
        self.decision_reason = reason.into();
        self.updated_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        Ok(())
    }
    /// Atomically persists the audit evidence BEFORE allowing transition to `Sent`.
    /// If persisting the audit log fails, transitions the attempt to `AuditFailed` and forbids `Sent`.
    pub fn commit_sent_with_audit(
        &mut self,
        logger: &AuditLogger,
        reason: impl Into<String>,
        final_action: impl Into<String>,
    ) -> Result<(), String> {
        if !self.state.can_transition_to(DeliveryState::Sent) {
            return Err(format!(
                "非法状态迁移：禁止从「{}」直接跳转到「已发送」",
                self.state.label_zh()
            ));
        }
        let reason_str = reason.into();
        let ev = AuditEvent {
            timestamp: String::new(),
            timestamp_ms: 0,
            platform: self.platform.clone(),
            page_url: self.page_url.clone(),
            company: self.company.clone(),
            job_title: self.job_title.clone(),
            state_from: self.state.label_zh().to_string(),
            state_to: DeliveryState::Sent.label_zh().to_string(),
            decision_reason: reason_str.clone(),
            final_action: final_action.into(),
            retry_count: self.retry_count,
            screenshot_path: String::new(),
            error: String::new(),
        };
        if let Err(err) = logger.append(ev) {
            let _ = self.transition(DeliveryState::AuditFailed, format!("审计日志写入失败: {err}"));
            return Err(format!("审计日志落盘失败，已禁止标记为已发送：{err}"));
        }
        self.transition(DeliveryState::Sent, reason_str)
    }
}

/// Structured audit log entry persisted as JSONL in `%APPDATA%\BossHelper\audit-log.jsonl`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub timestamp: String,
    pub timestamp_ms: i64,
    pub platform: String,
    pub page_url: String,
    pub company: String,
    pub job_title: String,
    pub state_from: String,
    pub state_to: String,
    pub decision_reason: String,
    pub final_action: String,
    #[serde(default)]
    pub retry_count: u32,
    #[serde(default)]
    pub screenshot_path: String,
    #[serde(default)]
    pub error: String,
}

#[derive(Clone, Debug)]
pub struct AuditLogger {
    file_path: PathBuf,
    lock: Arc<Mutex<()>>,
}

impl AuditLogger {
    pub fn new(file_path: impl AsRef<Path>) -> Self {
        Self {
            file_path: file_path.as_ref().to_path_buf(),
            lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn default_app_audit_logger() -> Self {
        let base = dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base.join("BossHelper").join("audit-log.jsonl"))
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn append(&self, mut event: AuditEvent) -> Result<(), String> {
        if event.timestamp.is_empty() {
            event.timestamp = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        }
        if event.timestamp_ms == 0 {
            event.timestamp_ms = Local::now().timestamp_millis();
        }
        let _guard = self.lock.lock();
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建审计目录失败: {e}"))?;
        }
        let line = serde_json::to_string(&event).map_err(|e| format!("序列化审计事件失败: {e}"))?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file_path)
            .map_err(|e| format!("打开审计日志文件失败: {e}"))?;
        writeln!(f, "{line}").map_err(|e| format!("写入审计日志失败: {e}"))?;
        f.flush().map_err(|e| format!("刷新审计日志失败: {e}"))?;
        Ok(())
    }

    pub fn read_recent(&self, limit: usize) -> Vec<AuditEvent> {
        let _guard = self.lock.lock();
        let Ok(raw) = fs::read_to_string(&self.file_path) else {
            return Vec::new();
        };
        let mut events: Vec<AuditEvent> = raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| serde_json::from_str::<AuditEvent>(l).ok())
            .collect();
        events.reverse();
        events.truncate(limit);
        events
    }

    pub fn export_csv(&self, dest: &Path) -> std::io::Result<usize> {
        let events = self.read_recent(10_000);
        let mut out = String::from(
            "\u{FEFF}时间,平台,页面URL,公司,岗位,原状态,新状态,决策原因,最终动作,重试次数,截图路径,错误信息\r\n",
        );
        let esc = |s: &str| -> String {
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        for ev in &events {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
                esc(&ev.timestamp),
                esc(&ev.platform),
                esc(&ev.page_url),
                esc(&ev.company),
                esc(&ev.job_title),
                esc(&ev.state_from),
                esc(&ev.state_to),
                esc(&ev.decision_reason),
                esc(&ev.final_action),
                ev.retry_count,
                esc(&ev.screenshot_path),
                esc(&ev.error),
            ));
        }
        if let Some(parent) = dest.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(dest, out.as_bytes())?;
        Ok(events.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_machine_forbids_direct_draft_to_sent() {
        let mut attempt = DeliveryAttempt::new_draft(
            "job-1",
            "BOSS 直聘",
            "示例科技",
            "高级前端工程师",
            "25-35K",
            "王女士·HR",
            "主简历-v1",
            "您好，对贵司前端岗位非常感兴趣",
            "https://www.zhipin.com/web/geek/job",
        );
        assert_eq!(attempt.state, DeliveryState::Draft);
        // Must forbid jumping straight from Draft (AI output) to Sent
        let illegal = attempt.transition(DeliveryState::Sent, "AI评分90直接标已投");
        assert!(illegal.is_err());
        assert_eq!(attempt.state, DeliveryState::Draft);

        // Legal flow: Draft -> PendingConfirm -> Sent
        assert!(attempt
            .transition(DeliveryState::PendingConfirm, "Dry-run 预览等待用户确认")
            .is_ok());
        assert!(attempt
            .transition(DeliveryState::Sent, "用户确认并收到平台回执")
            .is_ok());
        assert_eq!(attempt.state, DeliveryState::Sent);
    }

    #[test]
    fn test_state_machine_retry_increments_counter() {
        let mut attempt = DeliveryAttempt::new_draft(
            "job-2",
            "BOSS 直聘",
            "测试公司",
            "全栈开发",
            "20-30K",
            "张先生",
            "主简历",
            "",
            "https://www.zhipin.com/web/geek/job",
        );
        attempt.transition(DeliveryState::PendingConfirm, "进入待确认").unwrap();
        attempt.transition(DeliveryState::Failed, "网络超时").unwrap();
        assert_eq!(attempt.retry_count, 0);
        attempt.transition(DeliveryState::PendingConfirm, "发起重试").unwrap();
        assert_eq!(attempt.retry_count, 1);
    }

    #[test]
    fn test_state_machine_forbids_needs_manual_to_sent_and_handles_audit_failure() {
        let mut attempt = DeliveryAttempt::new_draft(
            "job-3",
            "BOSS 直聘",
            "安全测试公司",
            "AI 应用开发",
            "20-30K",
            "HR",
            "主简历",
            "",
            "https://www.zhipin.com/web/geek/job",
        );
        attempt.transition(DeliveryState::NeedsManual, "触发人工确认").unwrap();
        // Must forbid NeedsManual -> Sent directly
        assert!(attempt.transition(DeliveryState::Sent, "绕过待确认").is_err());
        assert_eq!(attempt.state, DeliveryState::NeedsManual);

        // Must return to PendingConfirm first
        attempt.transition(DeliveryState::PendingConfirm, "人工确认后重入队列").unwrap();

        // Point logger at an existing directory path so file open fails deterministically
        let bad_dir = std::env::temp_dir().join(format!(
            "jobpilot_bad_audit_dir_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&bad_dir).unwrap();
        let bad_logger = AuditLogger::new(&bad_dir);
        let commit_res = attempt.commit_sent_with_audit(&bad_logger, "尝试标记已发送", "send");
        assert!(commit_res.is_err());
        assert_eq!(attempt.state, DeliveryState::AuditFailed);
        let _ = fs::remove_dir_all(&bad_dir);
    }

    #[test]
    fn test_audit_logger_append_and_export_csv() {
        let dir = std::env::temp_dir().join(format!(
            "jobpilot_audit_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let logger = AuditLogger::new(dir.join("audit.jsonl"));
        logger
            .append(AuditEvent {
            timestamp: String::new(),
            timestamp_ms: 0,
            platform: "BOSS 直聘".to_string(),
            page_url: "https://www.zhipin.com/web/geek/job".to_string(),
            company: "阿里云".to_string(),
            job_title: "AI 全栈工程师".to_string(),
            state_from: "pending_confirm".to_string(),
            state_to: "sent".to_string(),
            decision_reason: "Dry-run 用户手动确认发送".to_string(),
            final_action: "api_greet_ok".to_string(),
            retry_count: 0,
            screenshot_path: String::new(),
            error: String::new(),
        })
        .unwrap();

        let recent = logger.read_recent(10);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].company, "阿里云");

        let csv_path = dir.join("audit.csv");
        let count = logger.export_csv(&csv_path).unwrap();
        assert_eq!(count, 1);
        let csv_raw = fs::read_to_string(&csv_path).unwrap();
        assert!(csv_raw.contains("阿里云"));
        assert!(csv_raw.contains("Dry-run 用户手动确认发送"));
        let _ = fs::remove_dir_all(&dir);
    }
}
