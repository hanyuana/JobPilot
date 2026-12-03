use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_WIDTH: f64 = 1440.0;
pub const DEFAULT_HEIGHT: f64 = 920.0;
pub const MIN_WIDTH: f64 = 1024.0;
pub const MIN_HEIGHT: f64 = 680.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub width: f64,
    pub height: f64,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        }
    }
}

impl WindowState {
    pub fn clamped(self) -> Self {
        Self {
            width: self.width.clamp(MIN_WIDTH, 3840.0),
            height: self.height.clamp(MIN_HEIGHT, 2160.0),
        }
    }

    pub fn default_file_path() -> PathBuf {
        dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BossHelper")
            .join("window-state.json")
    }

    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<WindowState>(&raw).ok())
            .map(WindowState::clamped)
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let clamped = self.clamped();
        if let Ok(bytes) = serde_json::to_vec(&clamped) {
            let _ = fs::write(path, bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_state_save_load_and_clamp() {
        let path = std::env::temp_dir().join(format!(
            "boss_helper_win_state_{}.json",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let st = WindowState {
            width: 1600.0,
            height: 980.0,
        };
        st.save_to(&path);
        assert_eq!(WindowState::load_from(&path), st);

        let tiny = WindowState {
            width: 100.0,
            height: 100.0,
        }
        .clamped();
        assert_eq!(tiny.width, MIN_WIDTH);
        assert_eq!(tiny.height, MIN_HEIGHT);

        let _ = fs::remove_file(&path);
    }
}
