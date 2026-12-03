use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::{anyhow, Result};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageArea {
    Local,
    Session,
    Sync,
    Managed,
}

impl StorageArea {
    pub fn parse(area: &str) -> Result<Self> {
        match area {
            "local" => Ok(Self::Local),
            "session" => Ok(Self::Session),
            "sync" => Ok(Self::Sync),
            "managed" => Ok(Self::Managed),
            other => Err(anyhow!(
                "Invalid area \"{other}\". Options: local, session, sync, managed"
            )),
        }
    }

    pub fn is_persistent(self) -> bool {
        !matches!(self, Self::Session)
    }
}

/// Normalizes a storage key so unprefixed keys default to the `sync:` area.
/// Mirrors `function X(e)` in `content.js`.
pub fn normalize_storage_key(raw_key: &str) -> String {
    const KNOWN_PREFIXES: &[&str] = &["local:", "session:", "sync:", "managed:"];
    if KNOWN_PREFIXES.iter().any(|p| raw_key.starts_with(p)) {
        raw_key.to_string()
    } else {
        format!("sync:{raw_key}")
    }
}

/// Splits a storage key in `"area:key"` form into `(StorageArea, driver_key)`.
/// Mirrors `r(e)` in `ge()` of `content.js`.
pub fn split_area_key(key: &str) -> Result<(StorageArea, &str)> {
    let Some(idx) = key.find(':') else {
        return Err(anyhow!(
            "Storage key should be in the form of \"area:key\", but received \"{key}\""
        ));
    };
    let area_str = &key[..idx];
    let driver_key = &key[idx + 1..];
    if driver_key.is_empty() {
        return Err(anyhow!(
            "Storage key should be in the form of \"area:key\", but received \"{key}\""
        ));
    }
    let area = StorageArea::parse(area_str)?;
    Ok((area, driver_key))
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct PersistedAreas {
    #[serde(default)]
    local: HashMap<String, Value>,
    #[serde(default)]
    sync: HashMap<String, Value>,
    #[serde(default)]
    managed: HashMap<String, Value>,
}

#[derive(Debug, Default)]
struct StorageState {
    persisted: PersistedAreas,
    session: HashMap<String, Value>,
}

impl StorageState {
    fn area_map(&self, area: StorageArea) -> &HashMap<String, Value> {
        match area {
            StorageArea::Local => &self.persisted.local,
            StorageArea::Sync => &self.persisted.sync,
            StorageArea::Managed => &self.persisted.managed,
            StorageArea::Session => &self.session,
        }
    }

    fn area_map_mut(&mut self, area: StorageArea) -> &mut HashMap<String, Value> {
        match area {
            StorageArea::Local => &mut self.persisted.local,
            StorageArea::Sync => &mut self.persisted.sync,
            StorageArea::Managed => &mut self.persisted.managed,
            StorageArea::Session => &mut self.session,
        }
    }
}

/// Thread-safe WXT-compatible extension storage backed by a JSON file on disk
/// with debounced background flushing and atomic Windows-safe retries.
#[derive(Clone, Debug)]
pub struct ExtensionStorage {
    storage_file: PathBuf,
    state: Arc<RwLock<StorageState>>,
    dirty: Arc<AtomicBool>,
    flush_scheduled: Arc<AtomicBool>,
    flush_lock: Arc<Mutex<()>>,
}

impl Drop for ExtensionStorage {
    fn drop(&mut self) {
        if Arc::strong_count(&self.state) == 1 && self.dirty.load(Ordering::Acquire) {
            let _ = self.flush();
        }
    }
}

impl ExtensionStorage {
    pub fn new(storage_file: impl AsRef<Path>) -> Result<Self> {
        let path = storage_file.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let persisted = Self::read_persisted_from_disk(&path);

        Ok(Self {
            storage_file: path,
            state: Arc::new(RwLock::new(StorageState {
                persisted,
                session: HashMap::new(),
            })),
            dirty: Arc::new(AtomicBool::new(false)),
            flush_scheduled: Arc::new(AtomicBool::new(false)),
            flush_lock: Arc::new(Mutex::new(())),
        })
    }

    fn read_persisted_from_disk(path: &Path) -> PersistedAreas {
        if path.exists() {
            match fs::read_to_string(path) {
                Ok(raw) if !raw.trim().is_empty() => {
                    serde_json::from_str::<PersistedAreas>(&raw).unwrap_or_default()
                }
                _ => PersistedAreas::default(),
            }
        } else {
            PersistedAreas::default()
        }
    }

    pub fn default_app_storage() -> Result<Self> {
        let base_dir = dirs::data_dir()
            .or_else(dirs::config_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base_dir.join("BossHelper").join("storage.json"))
    }

    pub fn storage_file_path(&self) -> &Path {
        &self.storage_file
    }

    /// Reloads persisted areas from disk (used after restoring a backup).
    pub fn reload_from_disk(&self) -> Result<()> {
        let persisted = Self::read_persisted_from_disk(&self.storage_file);
        let mut guard = self.state.write();
        guard.persisted = persisted;
        self.dirty.store(false, Ordering::Release);
        Ok(())
    }

    fn write_snapshot_atomic(&self, persisted: &PersistedAreas) -> Result<()> {
        let _flush_guard = self.flush_lock.lock();
        if let Some(parent) = self.storage_file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp_path = self.storage_file.with_extension("json.tmp");
        let serialized = serde_json::to_vec(persisted)?;
        fs::write(&tmp_path, serialized)?;

        let mut last_err = None;
        for attempt in 0..4 {
            match fs::rename(&tmp_path, &self.storage_file) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = Some(err);
                    thread::sleep(Duration::from_millis(25 * (attempt + 1)));
                }
            }
        }
        // Fallback: direct overwrite if rename is still blocked by antivirus
        if let Ok(bytes) = fs::read(&tmp_path) {
            fs::write(&self.storage_file, bytes)?;
            let _ = fs::remove_file(&tmp_path);
            return Ok(());
        }
        Err(last_err.unwrap().into())
    }

    /// Immediately flushes any pending in-memory changes to disk.
    pub fn flush(&self) -> Result<()> {
        if !self.dirty.swap(false, Ordering::AcqRel) {
            return Ok(());
        }
        let snapshot = self.state.read().persisted.clone();
        if let Err(err) = self.write_snapshot_atomic(&snapshot) {
            self.dirty.store(true, Ordering::Release);
            return Err(err);
        }
        Ok(())
    }

    fn schedule_flush(&self) {
        self.dirty.store(true, Ordering::Release);
        if self
            .flush_scheduled
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let storage_clone = self.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            storage_clone.flush_scheduled.store(false, Ordering::Release);
            let _ = storage_clone.flush();
        });
    }

    /// Reads an item from storage, normalizing unprefixed keys to `sync:` and falling back to
    /// `fallback` (or `Value::Null`) if the value is absent or `null`.
    /// Mirrors `ve.prototype.storageGet(key, fallback)` in `content.js`.
    pub fn storage_get(&self, raw_key: &str, fallback: Option<Value>) -> Result<Value> {
        let normalized = normalize_storage_key(raw_key);
        let (area, driver_key) = split_area_key(&normalized)?;
        let guard = self.state.read();
        let value = guard.area_map(area).get(driver_key).cloned();
        Ok(match value {
            Some(v) if !v.is_null() => v,
            _ => fallback.unwrap_or(Value::Null),
        })
    }

    /// Writes an item to storage. Passing `Value::Null` removes the item, matching WXT `setItem`.
    /// Mirrors `ve.prototype.storageSet(key, value)` in `content.js`.
    pub fn storage_set(&self, raw_key: &str, value: Value) -> Result<bool> {
        let normalized = normalize_storage_key(raw_key);
        let (area, driver_key) = split_area_key(&normalized)?;
        let mut guard = self.state.write();
        let map = guard.area_map_mut(area);
        if value.is_null() {
            map.remove(driver_key);
        } else {
            map.insert(driver_key.to_string(), value);
        }
        drop(guard);
        if area.is_persistent() {
            self.schedule_flush();
        }
        Ok(true)
    }

    /// Removes an item from storage.
    /// Mirrors `ve.prototype.storageRm(key)` in `content.js`.
    pub fn storage_rm(&self, raw_key: &str, remove_meta: bool) -> Result<bool> {
        let normalized = normalize_storage_key(raw_key);
        let (area, driver_key) = split_area_key(&normalized)?;
        let mut guard = self.state.write();
        let map = guard.area_map_mut(area);
        map.remove(driver_key);
        if remove_meta {
            map.remove(&format!("{driver_key}$"));
        }
        drop(guard);
        if area.is_persistent() {
            self.schedule_flush();
        }
        Ok(true)
    }

    /// Gets metadata object stored at `${driverKey}$`.
    pub fn get_meta(&self, raw_key: &str) -> Result<Value> {
        let normalized = normalize_storage_key(raw_key);
        let (area, driver_key) = split_area_key(&normalized)?;
        let meta_key = format!("{driver_key}$");
        let guard = self.state.read();
        match guard.area_map(area).get(&meta_key) {
            Some(Value::Object(map)) => Ok(Value::Object(map.clone())),
            _ => Ok(Value::Object(Map::new())),
        }
    }

    /// Merges properties into metadata object at `${driverKey}$`, deleting keys set to `null`.
    pub fn set_meta(&self, raw_key: &str, properties: Map<String, Value>) -> Result<()> {
        let normalized = normalize_storage_key(raw_key);
        let (area, driver_key) = split_area_key(&normalized)?;
        let meta_key = format!("{driver_key}$");
        let mut guard = self.state.write();
        let map = guard.area_map_mut(area);
        let mut current = match map.get(&meta_key) {
            Some(Value::Object(existing)) => existing.clone(),
            _ => Map::new(),
        };
        for (k, v) in properties {
            if v.is_null() {
                current.remove(&k);
            } else {
                current.insert(k, v);
            }
        }
        map.insert(meta_key, Value::Object(current));
        drop(guard);
        if area.is_persistent() {
            self.schedule_flush();
        }
        Ok(())
    }

    pub fn clear_area(&self, area: StorageArea) -> Result<()> {
        let mut guard = self.state.write();
        guard.area_map_mut(area).clear();
        drop(guard);
        if area.is_persistent() {
            self.schedule_flush();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_normalize_and_split_keys() {
        assert_eq!(normalize_storage_key("conf-model"), "sync:conf-model");
        assert_eq!(normalize_storage_key("local:conf-model"), "local:conf-model");
        assert_eq!(normalize_storage_key("session:temp"), "session:temp");

        let normalized = normalize_storage_key("conf-model");
        let (area, key) = split_area_key(&normalized).unwrap();
        assert_eq!(area, StorageArea::Sync);
        assert_eq!(key, "conf-model");
    }

    #[test]
    fn test_storage_crud_and_persistence() {
        let temp_file = std::env::temp_dir().join(format!(
            "boss_helper_storage_test_{}.json",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));

        {
            let storage = ExtensionStorage::new(&temp_file).unwrap();
            assert_eq!(
                storage.storage_get("missing", Some(json!("default_val"))).unwrap(),
                json!("default_val")
            );

            storage.storage_set("preset", json!("custom")).unwrap();
            storage
                .storage_set("local:conf-model", json!([{"name": "deepseek"}]))
                .unwrap();
            storage
                .storage_set("session:ephemeral", json!(42))
                .unwrap();

            assert_eq!(storage.storage_get("preset", None).unwrap(), json!("custom"));
            assert_eq!(
                storage.storage_get("sync:preset", None).unwrap(),
                json!("custom")
            );
            assert_eq!(
                storage.storage_get("local:conf-model", None).unwrap(),
                json!([{"name": "deepseek"}])
            );
            assert_eq!(
                storage.storage_get("session:ephemeral", None).unwrap(),
                json!(42)
            );
            storage.flush().unwrap();
        }

        // Reopen from disk: `sync` and `local` should persist, `session` should reset
        {
            let reopened = ExtensionStorage::new(&temp_file).unwrap();
            assert_eq!(reopened.storage_get("preset", None).unwrap(), json!("custom"));
            assert_eq!(
                reopened.storage_get("local:conf-model", None).unwrap(),
                json!([{"name": "deepseek"}])
            );
            assert_eq!(
                reopened
                    .storage_get("session:ephemeral", Some(json!("gone")))
                    .unwrap(),
                json!("gone")
            );

            // Setting null or calling storage_rm removes the key
            reopened.storage_set("preset", Value::Null).unwrap();
            assert_eq!(
                reopened.storage_get("preset", Some(json!("fallback"))).unwrap(),
                json!("fallback")
            );

            reopened.storage_rm("local:conf-model", true).unwrap();
            assert_eq!(
                reopened.storage_get("local:conf-model", Some(json!([]))).unwrap(),
                json!([])
            );
        }

        let _ = fs::remove_file(&temp_file);
    }
}
