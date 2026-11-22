use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetImageInput {
    pub name: String,
    #[serde(rename = "type")]
    pub mime_type: String,
    pub buffer: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetImageOutput {
    pub success: bool,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetImageOutput {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ImageMeta {
    name: String,
    mime_type: String,
}

/// Computes the lowercase hex MD5 digest of a byte slice, matching `SparkMD5.ArrayBuffer.hash`.
pub fn compute_md5_hex(bytes: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Replaces IndexedDB `ExtensionGlobalDB` (`images` store) and `SparkMD5` from `background.js`.
#[derive(Clone, Debug)]
pub struct ImageStore {
    root_dir: PathBuf,
}

impl ImageStore {
    pub fn new(root_dir: impl AsRef<Path>) -> Result<Self> {
        let dir = root_dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        Ok(Self { root_dir: dir })
    }

    pub fn default_app_store() -> Result<Self> {
        let base_dir = dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base_dir.join("BossHelper").join("images"))
    }

    fn sanitize_key(key: &str) -> String {
        key.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect()
    }

    /// Hashes the image buffer with MD5, persists image bytes and metadata, and returns `img-<md5>`.
    /// Mirrors `_e.prototype.setImage` in `background.js`.
    pub fn set_image(&self, input: SetImageInput) -> Result<SetImageOutput> {
        fs::create_dir_all(&self.root_dir)?;
        let digest = compute_md5_hex(&input.buffer);
        let key = format!("img-{digest}");
        let safe_key = Self::sanitize_key(&key);

        let bin_path = self.root_dir.join(format!("{safe_key}.bin"));
        let meta_path = self.root_dir.join(format!("{safe_key}.json"));

        let meta = ImageMeta {
            name: input.name,
            mime_type: input.mime_type,
        };
        fs::write(&bin_path, &input.buffer)?;
        fs::write(&meta_path, serde_json::to_vec(&meta)?)?;

        Ok(SetImageOutput {
            success: true,
            key,
        })
    }

    /// Loads a stored image by key (`img-<md5>`).
    /// Mirrors `_e.prototype.getImage` in `background.js`.
    pub fn get_image(&self, key: &str) -> GetImageOutput {
        let safe_key = Self::sanitize_key(key);
        if safe_key.is_empty() {
            return GetImageOutput {
                success: false,
                name: None,
                mime_type: None,
                buffer: None,
            };
        }
        let bin_path = self.root_dir.join(format!("{safe_key}.bin"));
        let meta_path = self.root_dir.join(format!("{safe_key}.json"));

        let (Ok(buffer), Ok(meta_bytes)) = (fs::read(&bin_path), fs::read(&meta_path)) else {
            return GetImageOutput {
                success: false,
                name: None,
                mime_type: None,
                buffer: None,
            };
        };
        let Ok(meta) = serde_json::from_slice::<ImageMeta>(&meta_bytes) else {
            return GetImageOutput {
                success: false,
                name: None,
                mime_type: None,
                buffer: None,
            };
        };

        GetImageOutput {
            success: true,
            name: Some(meta.name),
            mime_type: Some(meta.mime_type),
            buffer: Some(buffer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_md5_matches_spark_md5() {
        // SparkMD5 self-test in background.js: c(a("hello"))
        assert_eq!(
            compute_md5_hex(b"hello"),
            "5d41402abc4b2a76b9719d911017c592"
        );
    }

    #[test]
    fn test_set_and_get_image() {
        let temp_dir = std::env::temp_dir().join(format!(
            "boss_helper_images_test_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let store = ImageStore::new(&temp_dir).unwrap();

        let missing = store.get_image("img-nonexistent");
        assert!(!missing.success);

        let payload = SetImageInput {
            name: "resume_avatar.png".to_string(),
            mime_type: "image/png".to_string(),
            buffer: b"hello".to_vec(),
        };
        let saved = store.set_image(payload).unwrap();
        assert!(saved.success);
        assert_eq!(saved.key, "img-5d41402abc4b2a76b9719d911017c592");

        let loaded = store.get_image(&saved.key);
        assert!(loaded.success);
        assert_eq!(loaded.name.as_deref(), Some("resume_avatar.png"));
        assert_eq!(loaded.mime_type.as_deref(), Some("image/png"));
        assert_eq!(loaded.buffer.as_deref(), Some(b"hello".as_slice()));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
