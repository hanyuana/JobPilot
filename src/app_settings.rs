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
pub struct AppSettings {
    #[serde(default)]
    pub proxy_mode: ProxyMode,
    #[serde(default)]
    pub prevent_sleep: bool,
    #[serde(default = "default_daily_limit")]
    pub daily_limit_per_platform: u32,
    #[serde(default)]
    pub custom_blacklist: Vec<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryRecord {
    pub platform: String,
    pub company: String,
    pub job_title: String,
    pub date: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    pub today_date: String,
    pub today_total: usize,
    pub all_time_total: usize,
    pub today_by_platform: HashMap<String, usize>,
    pub applied_companies: Vec<String>,
    pub recent_records: Vec<DeliveryRecord>,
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

    pub fn record_delivery(&self, platform: &str, company: &str, job_title: &str) {
        let company_clean = company.trim();
        let title_clean = job_title.trim();
        if company_clean.is_empty() && title_clean.is_empty() {
            return;
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        let ts = Local::now().timestamp_millis().max(0) as u64;

        let mut guard = self.records.write();
        guard.push(DeliveryRecord {
            platform: platform.trim().to_string(),
            company: company_clean.to_string(),
            job_title: title_clean.to_string(),
            date: today,
            timestamp_ms: ts,
        });
        if guard.len() > 10000 {
            let drain_count = guard.len() - 10000;
            guard.drain(0..drain_count);
        }
        self.persist_records(&guard);
    }

    pub fn export_csv(&self, dest: &Path) -> std::io::Result<usize> {
        let guard = self.records.read();
        let mut out = String::from("\u{FEFF}日期,时间,平台,公司名称,投递岗位\r\n");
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
                "{},{},{},{},{}\r\n",
                csv_escape(&r.date),
                csv_escape(&time_str),
                csv_escape(&r.platform),
                csv_escape(&r.company),
                csv_escape(&r.job_title),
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
        let mut today_total = 0usize;
        let mut company_set = HashSet::new();

        for r in guard.iter() {
            let norm = Self::normalize_company(&r.company);
            if norm.chars().count() >= 2 {
                company_set.insert(norm);
            }
            if r.date == today {
                today_total += 1;
                *today_by_platform.entry(r.platform.clone()).or_insert(0) += 1;
            }
        }

        let recent_records: Vec<DeliveryRecord> = guard.iter().rev().take(2000).cloned().collect();
        let mut applied_companies: Vec<String> = company_set.into_iter().collect();
        applied_companies.sort();

        DashboardSnapshot {
            today_date: today,
            today_total,
            all_time_total: guard.len(),
            today_by_platform,
            applied_companies,
            recent_records,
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
        ledger.record_delivery("BOSS 直聘", "北京示例科技有限公司", "前端工程师");
        ledger.record_delivery("猎聘", "示例科技", "资深前端");

        let snap = ledger.snapshot(&AppSettings::default(), None);
        assert_eq!(snap.today_total, 2);
        assert_eq!(snap.today_by_platform.get("BOSS 直聘"), Some(&1));
        assert_eq!(snap.today_by_platform.get("猎聘"), Some(&1));
        assert!(snap.applied_companies.contains(&"示例科技".to_string()));
        let _ = fs::remove_file(&path);
    }
}
