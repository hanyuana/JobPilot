use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    /// Boss & 6 recruitment platforms direct, AI APIs follow Windows system proxy
    #[default]
    Split,
    /// Everything connects directly (never uses proxy ports)
    Direct,
    /// Everything follows Windows system proxy
    SystemProxy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalAiConfig {
    #[serde(default = "default_ai_provider")]
    pub provider: String,
    #[serde(default = "default_ai_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default = "default_ai_min_score")]
    pub min_score: u32,
    #[serde(default)]
    pub preference_prompt: String,
}

fn default_ai_provider() -> String {
    "deepseek".to_string()
}
fn default_ai_base_url() -> String {
    "https://api.deepseek.com".to_string()
}
fn default_ai_model() -> String {
    "deepseek-chat".to_string()
}
fn default_ai_min_score() -> u32 {
    70
}

impl Default for GlobalAiConfig {
    fn default() -> Self {
        Self {
            provider: default_ai_provider(),
            base_url: default_ai_base_url(),
            api_key: String::new(),
            model: default_ai_model(),
            min_score: default_ai_min_score(),
            preference_prompt: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalAmapConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default = "default_amap_city")]
    pub city: String,
    #[serde(default = "default_amap_mode")]
    pub mode: String,
    #[serde(default = "default_amap_max_km")]
    pub max_straight_km: u32,
    #[serde(default = "default_amap_max_min")]
    pub max_minutes: u32,
}

fn default_amap_city() -> String {
    "北京".to_string()
}
fn default_amap_mode() -> String {
    "transit".to_string()
}
fn default_amap_max_km() -> u32 {
    25
}
fn default_amap_max_min() -> u32 {
    60
}

impl Default for GlobalAmapConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            api_key: String::new(),
            origin: String::new(),
            city: default_amap_city(),
            mode: default_amap_mode(),
            max_straight_km: default_amap_max_km(),
            max_minutes: default_amap_max_min(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_schedule_slots")]
    pub slots: Vec<String>,
    #[serde(default = "default_schedule_max_per_run")]
    pub max_per_run: u32,
}

fn default_schedule_slots() -> Vec<String> {
    vec!["09:40".to_string(), "14:30".to_string()]
}

fn default_schedule_max_per_run() -> u32 {
    20
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            slots: default_schedule_slots(),
            max_per_run: default_schedule_max_per_run(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub proxy_mode: ProxyMode,
    #[serde(default)]
    pub prevent_sleep: bool,
    #[serde(default = "default_daily_limit")]
    pub daily_limit_per_platform: u32,
    #[serde(default)]
    pub custom_blacklist: Vec<String>,
    #[serde(default)]
    pub ai: GlobalAiConfig,
    #[serde(default)]
    pub amap: GlobalAmapConfig,
    #[serde(default)]
    pub schedule: ScheduleConfig,
}

fn default_daily_limit() -> u32 {
    80
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            proxy_mode: ProxyMode::Split,
            prevent_sleep: false,
            daily_limit_per_platform: default_daily_limit(),
            custom_blacklist: Vec::new(),
            ai: GlobalAiConfig::default(),
            amap: GlobalAmapConfig::default(),
            schedule: ScheduleConfig::default(),
        }
    }
}

impl AppSettings {
    pub fn default_file_path() -> PathBuf {
        dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BossHelper")
            .join("app-settings.json")
    }

    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).ok())
            .map(|mut s| {
                s.daily_limit_per_platform = s.daily_limit_per_platform.clamp(1, 500);
                s.custom_blacklist = s
                    .custom_blacklist
                    .into_iter()
                    .map(|k| k.trim().to_string())
                    .filter(|k| !k.is_empty())
                    .collect();
                s
            })
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = fs::write(path, bytes);
        }
    }
}

fn default_stage() -> String {
    "已投递".to_string()
}

pub fn stage_rank(stage: &str) -> u8 {
    match stage.trim() {
        "已投递" => 1,
        "HR已回" => 2,
        "约面试" => 3,
        "面试中" => 4,
        "已拿Offer" => 5,
        "已淘汰" => 6,
        _ => 1,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryRecord {
    pub platform: String,
    pub company: String,
    pub job_title: String,
    #[serde(default)]
    pub salary: String,
    #[serde(default)]
    pub job_desc: String,
    #[serde(default)]
    pub greeting: String,
    #[serde(default = "default_stage")]
    pub stage: String,
    #[serde(default)]
    pub last_hr_reply: String,
    pub date: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementStat {
    pub keyword: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    pub today_date: String,
    pub today_total: usize,
    pub all_time_total: usize,
    pub jd_recorded_count: usize,
    pub today_by_platform: HashMap<String, usize>,
    #[serde(default)]
    pub funnel_counts: HashMap<String, usize>,
    pub applied_companies: Vec<String>,
    pub top_requirements: Vec<RequirementStat>,
    pub recent_records: Vec<DeliveryRecord>,
    #[serde(default)]
    pub saved_resume: String,
    pub settings: AppSettings,
    pub detected_proxy: Option<String>,
}

/// Cross-platform delivery ledger & company deduplication store.
#[derive(Clone, Debug)]
pub struct DeliveryLedger {
    file_path: PathBuf,
    records: Arc<RwLock<Vec<DeliveryRecord>>>,
}

impl DeliveryLedger {
    pub fn new(file_path: impl AsRef<Path>) -> Self {
        let path = file_path.as_ref().to_path_buf();
        let initial = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<DeliveryRecord>>(&raw).ok())
            .unwrap_or_default();
        Self {
            file_path: path,
            records: Arc::new(RwLock::new(initial)),
        }
    }

    pub fn default_app_ledger() -> Self {
        let path = dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BossHelper")
            .join("delivery-ledger.json");
        Self::new(path)
    }

    fn persist_records(&self, list: &[DeliveryRecord]) {
        if let Some(parent) = self.file_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(bytes) = serde_json::to_vec(list) {
            let _ = fs::write(&self.file_path, bytes);
        }
    }

    pub fn normalize_company(raw: &str) -> String {
        raw.trim()
            .replace("股份有限公司", "")
            .replace("有限责任公司", "")
            .replace("有限公司", "")
            .replace(['(', ')', '（', '）', ' ', '\t', '\n', '\r'], "")
            .to_lowercase()
    }

    /// Strips BOSS anti-scraping inline CSS blocks like `.XyNAJhThGm{display:none!important;}` from JD text.
    pub fn sanitize_jd_text(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        let bytes = raw.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'.' {
                // Check if this starts a `.ClassName{...}` CSS rule
                if let Some(rel_open) = raw[i..].find('{') {
                    let selector = &raw[i + 1..i + rel_open];
                    if !selector.is_empty()
                        && selector.len() <= 48
                        && selector
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ')
                    {
                        if let Some(rel_close) = raw[i + rel_open..].find('}') {
                            i = i + rel_open + rel_close + 1;
                            continue;
                        }
                    }
                }
            }
            if let Some(ch) = raw[i..].chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn record_delivery(
        &self,
        platform: &str,
        company: &str,
        job_title: &str,
        salary: &str,
        job_desc: &str,
    ) {
        let company_clean = company.trim();
        let title_clean = job_title.trim();
        if company_clean.is_empty() && title_clean.is_empty() {
            return;
        }
        let desc_clean: String = Self::sanitize_jd_text(job_desc).chars().take(1800).collect();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let ts = Local::now().timestamp_millis().max(0) as u64;

        let mut guard = self.records.write();
        guard.push(DeliveryRecord {
            platform: platform.trim().to_string(),
            company: company_clean.to_string(),
            job_title: title_clean.to_string(),
            salary: salary.trim().to_string(),
            job_desc: desc_clean,
            greeting: String::new(),
            stage: default_stage(),
            last_hr_reply: String::new(),
            date: today,
            timestamp_ms: ts,
        });
        if guard.len() > 10000 {
            let drain_count = guard.len() - 10000;
            guard.drain(0..drain_count);
        }
        self.persist_records(&guard);
    }

    pub fn update_latest_greeting(
        &self,
        platform: &str,
        company: &str,
        job_title: &str,
        greeting: &str,
    ) {
        let g = greeting.trim();
        if g.is_empty() {
            return;
        }
        let p_norm = platform.trim();
        let c_norm = Self::normalize_company(company);
        let t_norm = job_title.trim().to_lowercase();
        let mut guard = self.records.write();
        if let Some(rec) = guard.iter_mut().rev().take(20).find(|r| {
            r.platform == p_norm
                && ((!c_norm.is_empty() && Self::normalize_company(&r.company) == c_norm)
                    || (!t_norm.is_empty() && r.job_title.trim().to_lowercase() == t_norm))
        }) {
            rec.greeting = g.chars().take(600).collect();
            self.persist_records(&guard);
        }
    }

    pub fn update_record_stage_by_ts(&self, timestamp_ms: u64, stage: &str) {
        let st = stage.trim();
        if st.is_empty() {
            return;
        }
        let mut guard = self.records.write();
        if let Some(rec) = guard.iter_mut().rev().find(|r| r.timestamp_ms == timestamp_ms) {
            rec.stage = st.to_string();
            self.persist_records(&guard);
        }
    }

    pub fn update_stage_from_hr_chat(
        &self,
        platform: &str,
        company: &str,
        job_title: &str,
        new_stage: &str,
        hr_note: &str,
    ) {
        let c_norm = Self::normalize_company(company);
        let t_norm = job_title.trim().to_lowercase();
        if c_norm.is_empty() && t_norm.is_empty() {
            return;
        }
        let p_norm = platform.trim();
        let mut guard = self.records.write();
        if let Some(rec) = guard.iter_mut().rev().take(400).find(|r| {
            (p_norm.is_empty() || r.platform == p_norm)
                && ((!c_norm.is_empty()
                    && (Self::normalize_company(&r.company) == c_norm
                        || Self::normalize_company(&r.company).contains(&c_norm)
                        || c_norm.contains(&Self::normalize_company(&r.company))))
                    || (!t_norm.is_empty() && r.job_title.trim().to_lowercase() == t_norm))
        }) {
            let next = new_stage.trim();
            if !next.is_empty() && stage_rank(next) >= stage_rank(&rec.stage) {
                rec.stage = next.to_string();
            }
            if !hr_note.trim().is_empty() {
                rec.last_hr_reply = hr_note.trim().chars().take(200).collect();
            }
            self.persist_records(&guard);
        }
    }

    pub fn compute_top_requirements(records: &[DeliveryRecord]) -> Vec<RequirementStat> {
        const SKILL_BUCKETS: &[(&str, &[&str])] = &[
            ("Vue / Vue3", &["vue", "vue3", "vue2", "vuex", "pinia"]),
            ("React", &["react", "redux", "nextjs", "next.js", "hooks"]),
            ("TypeScript", &["typescript", "ts"]),
            ("JavaScript / ES6+", &["javascript", "es6", "js"]),
            ("工程化 (Vite/Webpack)", &["webpack", "vite", "rollup", "工程化", "ci/cd"]),
            ("性能优化", &["性能优化", "首屏", "加载优化", "监控"]),
            ("Node.js", &["node.js", "nodejs", "node", "nest", "express", "koa"]),
            ("小程序 / 跨端", &["小程序", "uniapp", "uni-app", "taro", "flutter", "react native", "跨端"]),
            ("微前端 / 架构", &["微前端", "qiankun", "架构", "组件库", "低代码"]),
            ("数据可视化 / 大屏", &["echarts", "three.js", "threejs", "webgl", "canvas", "大屏", "可视化", "d3"]),
            ("AI / 大模型 / Agent", &["ai", "大模型", "llm", "agent", "rag", "prompt", "aigc"]),
            ("Linux / Nginx / Docker", &["linux", "nginx", "docker", "k8s", "部署"]),
            ("HTML5 / CSS3 / 响应式", &["html5", "h5", "css3", "tailwind", "less", "sass", "响应式"]),
            ("Electron / 桌面端", &["electron", "tauri", "桌面端", "webview"]),
            ("Java / Spring", &["java", "spring", "springboot", "mybatis"]),
            ("Python", &["python", "fastapi", "django", "pytorch"]),
            ("Go / Rust", &["golang", "rust"]),
            ("数据库 (MySQL/Redis)", &["mysql", "redis", "mongodb", "postgresql", "sql"]),
            ("本科及以上", &["本科", "统招本科", "硕士"]),
            ("3-5年以上经验", &["3年以上", "5年以上", "三年以上", "五年以上"]),
        ];

        let mut stats: Vec<RequirementStat> = SKILL_BUCKETS
            .iter()
            .filter_map(|(label, needles)| {
                let count = records
                    .iter()
                    .filter(|r| !r.job_desc.is_empty() || !r.job_title.is_empty())
                    .filter(|r| {
                        let hay = format!("{} {}", r.job_title, r.job_desc).to_lowercase();
                        needles.iter().any(|n| hay.contains(n))
                    })
                    .count();
                if count > 0 {
                    Some(RequirementStat {
                        keyword: (*label).to_string(),
                        count,
                    })
                } else {
                    None
                }
            })
            .collect();
        stats.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.keyword.cmp(&b.keyword)));
        stats.truncate(18);
        stats
    }

    pub fn build_aggregated_jd_brief(&self) -> (usize, String) {
        let guard = self.records.read();
        let top = Self::compute_top_requirements(&guard);
        let with_jd: Vec<&DeliveryRecord> = guard
            .iter()
            .rev()
            .filter(|r| !r.job_desc.trim().is_empty())
            .take(15)
            .collect();

        let mut brief = String::new();
        brief.push_str(&format!(
            "【已投递岗位统计】累计投递 {} 条，其中含完整招聘要求(JD) {} 条。\n",
            guard.len(),
            guard.iter().filter(|r| !r.job_desc.trim().is_empty()).count()
        ));
        if !top.is_empty() {
            brief.push_str("【高频技能与要求排行】\n");
            for s in &top {
                brief.push_str(&format!("- {}：出现 {} 次\n", s.keyword, s.count));
            }
        }
        if !with_jd.is_empty() {
            brief.push_str("\n【近期真实招聘要求样本】\n");
            for (idx, r) in with_jd.iter().enumerate() {
                let snippet: String = Self::sanitize_jd_text(&r.job_desc).chars().take(360).collect();
                brief.push_str(&format!(
                    "{}. [{} · {} · {}]\n{}\n",
                    idx + 1,
                    r.platform,
                    r.company,
                    r.job_title,
                    snippet
                ));
            }
        }
        (guard.len(), brief)
    }

    /// Aggregates rejected (`已淘汰`), no-reply (`已投递`), and positive (`HR已回`/`约面试`/`面试中`/`已拿Offer`)
    /// samples into a structured diagnostic brief for root-cause analysis of rejections & low interview rates.
    pub fn build_rejection_diagnosis_brief(&self) -> (usize, usize, usize, String) {
        let guard = self.records.read();
        let total = guard.len();
        let rejected: Vec<&DeliveryRecord> = guard
            .iter()
            .rev()
            .filter(|r| {
                r.stage == "已淘汰"
                    || r.last_hr_reply.contains("不合适")
                    || r.last_hr_reply.contains("不匹配")
                    || r.last_hr_reply.contains("拒信")
                    || r.last_hr_reply.contains("已招满")
            })
            .collect();
        let positive: Vec<&DeliveryRecord> = guard
            .iter()
            .rev()
            .filter(|r| matches!(r.stage.as_str(), "HR已回" | "约面试" | "面试中" | "已拿Offer"))
            .collect();
        let no_reply: Vec<&DeliveryRecord> = guard
            .iter()
            .rev()
            .filter(|r| {
                let st = if r.stage.trim().is_empty() { "已投递" } else { r.stage.trim() };
                st == "已投递" && r.last_hr_reply.trim().is_empty()
            })
            .collect();

        let no_reply_owned: Vec<DeliveryRecord> = no_reply.iter().map(|r| (*r).clone()).collect();
        let top_no_reply_skills = Self::compute_top_requirements(&no_reply_owned);

        let mut brief = String::new();
        let reply_rate = if total > 0 {
            (positive.len() * 100) / total
        } else {
            0
        };
        brief.push_str(&format!(
            "【投递漏斗概览】\n- 累计投递：{total} 条\n- 投后无沟通/已读不回：{} 条\n- 明确拒绝/已淘汰：{} 条\n- 收到回复/约面/进阶：{} 条（综合回复率 {reply_rate}%）\n",
            no_reply.len(),
            rejected.len(),
            positive.len()
        ));

        if !top_no_reply_skills.is_empty() {
            brief.push_str("\n【无回复/被拒岗位高频要求 Top 12】\n");
            for s in top_no_reply_skills.iter().take(12) {
                brief.push_str(&format!("- {}：{} 次\n", s.keyword, s.count));
            }
        }

        if !rejected.is_empty() {
            brief.push_str("\n【明确被拒/已淘汰样本（含 HR 原话）】\n");
            for (i, r) in rejected.iter().take(10).enumerate() {
                let jd_snip: String = Self::sanitize_jd_text(&r.job_desc).chars().take(180).collect();
                brief.push_str(&format!(
                    "{}. [{} · {} · {}] HR反馈：{} | JD摘要：{}\n",
                    i + 1,
                    r.company,
                    r.job_title,
                    r.salary,
                    if r.last_hr_reply.trim().is_empty() { "已淘汰（无文字说明）" } else { r.last_hr_reply.trim() },
                    jd_snip
                ));
            }
        }

        if !no_reply.is_empty() {
            brief.push_str("\n【近期投递后无沟通样本（前 10 条含薪资与 JD）】\n");
            for (i, r) in no_reply.iter().filter(|r| !r.job_desc.trim().is_empty()).take(10).enumerate() {
                let jd_snip: String = Self::sanitize_jd_text(&r.job_desc).chars().take(200).collect();
                let greet_snip: String = r.greeting.chars().take(80).collect();
                brief.push_str(&format!(
                    "{}. [{} · {} · {}] 招呼语：{} | JD：{}\n",
                    i + 1,
                    r.company,
                    r.job_title,
                    r.salary,
                    if greet_snip.is_empty() { "默认招呼语" } else { &greet_snip },
                    jd_snip
                ));
            }
        }

        if !positive.is_empty() {
            brief.push_str("\n【成功获得回复/约面的正向对照样本】\n");
            for (i, r) in positive.iter().take(6).enumerate() {
                brief.push_str(&format!(
                    "{}. [{} · {} · {}] 阶段：{} | 互动：{}\n",
                    i + 1,
                    r.company,
                    r.job_title,
                    r.salary,
                    r.stage,
                    r.last_hr_reply
                ));
            }
        }

        (total, no_reply.len(), rejected.len(), brief)
    }

    pub fn export_csv(&self, dest: &Path) -> std::io::Result<usize> {
        let guard = self.records.read();
        let mut out = String::from("\u{FEFF}日期,时间,平台,公司名称,投递岗位,薪资范围,跟进阶段,HR最新互动,AI招呼语,招聘要求\r\n");
        let csv_escape = |s: &str| -> String {
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        for r in guard.iter().rev() {
            let time_str = chrono::DateTime::from_timestamp_millis(r.timestamp_ms as i64)
                .map(|dt| dt.with_timezone(&Local).format("%H:%M:%S").to_string())
                .unwrap_or_default();
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{}\r\n",
                csv_escape(&r.date),
                csv_escape(&time_str),
                csv_escape(&r.platform),
                csv_escape(&r.company),
                csv_escape(&r.job_title),
                csv_escape(&r.salary),
                csv_escape(if r.stage.is_empty() { "已投递" } else { &r.stage }),
                csv_escape(&r.last_hr_reply),
                csv_escape(&r.greeting),
                csv_escape(&r.job_desc),
            ));
        }
        if let Some(parent) = dest.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(dest, out.as_bytes())?;
        Ok(guard.len())
    }

    pub fn clear_today(&self) {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let mut guard = self.records.write();
        guard.retain(|r| r.date != today);
        self.persist_records(&guard);
    }

    pub fn applied_companies_list(&self) -> Vec<String> {
        let guard = self.records.read();
        let mut set = HashSet::new();
        for r in guard.iter() {
            let norm = Self::normalize_company(&r.company);
            if norm.chars().count() >= 2 {
                set.insert(norm);
            }
        }
        let mut list: Vec<String> = set.into_iter().collect();
        list.sort();
        list
    }

    pub fn snapshot(&self, settings: &AppSettings, detected_proxy: Option<String>) -> DashboardSnapshot {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let guard = self.records.read();
        let mut today_by_platform: HashMap<String, usize> = HashMap::new();
        let mut funnel_counts: HashMap<String, usize> = HashMap::new();
        let mut today_total = 0usize;
        let mut company_set = HashSet::new();

        for r in guard.iter() {
            let norm = Self::normalize_company(&r.company);
            if norm.chars().count() >= 2 {
                company_set.insert(norm);
            }
            let st_key = if r.stage.trim().is_empty() {
                "已投递".to_string()
            } else {
                r.stage.trim().to_string()
            };
            *funnel_counts.entry(st_key).or_insert(0) += 1;
            if r.date == today {
                today_total += 1;
                *today_by_platform.entry(r.platform.clone()).or_insert(0) += 1;
            }
        }

        let jd_recorded_count = guard.iter().filter(|r| !r.job_desc.trim().is_empty()).count();
        let top_requirements = Self::compute_top_requirements(&guard);
        let recent_records: Vec<DeliveryRecord> = guard.iter().rev().take(2000).cloned().collect();
        let mut applied_companies: Vec<String> = company_set.into_iter().collect();
        applied_companies.sort();

        DashboardSnapshot {
            today_date: today,
            today_total,
            all_time_total: guard.len(),
            jd_recorded_count,
            today_by_platform,
            funnel_counts,
            applied_companies,
            top_requirements,
            recent_records,
            saved_resume: String::new(),
            settings: settings.clone(),
            detected_proxy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_settings_save_load() {
        let path = std::env::temp_dir().join(format!(
            "boss_helper_settings_{}.json",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let st = AppSettings {
            proxy_mode: ProxyMode::Direct,
            prevent_sleep: true,
            daily_limit_per_platform: 60,
            custom_blacklist: vec!["某外包公司".to_string(), "测试公司".to_string()],
            ..AppSettings::default()
        };
        st.save_to(&path);
        let loaded = AppSettings::load_from(&path);
        assert_eq!(loaded, st);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_delivery_ledger_and_cross_platform_dedup() {
        let path = std::env::temp_dir().join(format!(
            "boss_helper_ledger_{}.json",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let ledger = DeliveryLedger::new(&path);
        ledger.record_delivery("BOSS 直聘", "北京示例科技有限公司", "前端工程师", "20-30K", "熟悉 Vue3、TypeScript 和性能优化");
        ledger.record_delivery("猎聘", "示例科技", "资深前端", "25-35K", "精通 React、TypeScript 与工程化");

        let snap = ledger.snapshot(&AppSettings::default(), None);
        assert_eq!(snap.today_total, 2);
        assert_eq!(snap.jd_recorded_count, 2);
        assert!(snap.top_requirements.iter().any(|r| r.keyword == "TypeScript" && r.count == 2));
        assert_eq!(snap.today_by_platform.get("BOSS 直聘"), Some(&1));
        assert_eq!(snap.today_by_platform.get("猎聘"), Some(&1));
        assert!(snap.applied_companies.contains(&"示例科技".to_string()));

        // Verify CRM stage progression & anti-downgrade guard
        ledger.update_stage_from_hr_chat("BOSS 直聘", "示例科技", "", "HR已回", "方便发份简历吗");
        ledger.update_stage_from_hr_chat("BOSS 直聘", "示例科技", "", "约面试", "周三下午两点面试");
        // Lower stage should not downgrade an already advanced stage
        ledger.update_stage_from_hr_chat("BOSS 直聘", "示例科技", "", "HR已回", "收到");
        let snap2 = ledger.snapshot(&AppSettings::default(), None);
        assert_eq!(snap2.funnel_counts.get("约面试"), Some(&1));
        assert_eq!(snap2.funnel_counts.get("已投递"), Some(&1));

        let _ = fs::remove_file(&path);
    }
}
