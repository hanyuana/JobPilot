use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{SecondsFormat, Utc};
use parking_lot::Mutex;

const MAX_LOG_SIZE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct RuntimeLogger {
    log_file: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

impl RuntimeLogger {
    pub fn new(log_dir: impl AsRef<Path>) -> Self {
        let dir = log_dir.as_ref();
        let _ = fs::create_dir_all(dir);
        Self {
            log_file: dir.join("boss-helper-runtime.log"),
            write_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn default_app_logger() -> Self {
        let base_dir = dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base_dir.join("BossHelper").join("logs"))
    }

    pub fn log_file_path(&self) -> &Path {
        &self.log_file
    }

    pub fn log_dir(&self) -> PathBuf {
        self.log_file
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn rotate_if_needed(&self) {
        if let Ok(meta) = fs::metadata(&self.log_file) {
            if meta.len() >= MAX_LOG_SIZE_BYTES {
                let backup = self.log_file.with_extension("log.old");
                let _ = fs::remove_file(&backup);
                let _ = fs::rename(&self.log_file, &backup);
            }
        }
    }

    pub fn log(&self, event: &str, detail: &str) {
        let _guard = self.write_lock.lock();
        if let Some(parent) = self.log_file.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                eprintln!("Unable to create runtime log directory: {err}");
                return;
            }
        }
        self.rotate_if_needed();
        let timestamp = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let line = format!("{timestamp} [{event}] {detail}\n");
        match OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_file)
        {
            Ok(mut file) => {
                if let Err(err) = file.write_all(line.as_bytes()) {
                    eprintln!("Unable to write runtime log: {err}");
                }
            }
            Err(err) => {
                eprintln!("Unable to open runtime log: {err}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_logger_writes_formatted_lines() {
        let temp_dir = std::env::temp_dir().join(format!(
            "boss_helper_logger_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let logger = RuntimeLogger::new(&temp_dir);
        logger.log("human-verification-required", "请完成滑块验证");
        logger.log("main-window-closed", "");

        let content = fs::read_to_string(logger.log_file_path()).expect("log file should exist");
        assert!(content.contains("[human-verification-required] 请完成滑块验证"));
        assert!(content.contains("[main-window-closed] "));
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
