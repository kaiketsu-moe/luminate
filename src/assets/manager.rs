use crate::core::mode::EngineMode;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub struct AssetManager {
    mode: Arc<RwLock<EngineMode>>,
    search_dirs: Arc<RwLock<Vec<PathBuf>>>,
    embedded_assets: Arc<RwLock<HashMap<String, &'static [u8]>>>,
    cached_text: Arc<RwLock<HashMap<String, String>>>,
}

impl Default for AssetManager {
    fn default() -> Self {
        Self {
            mode: Arc::new(RwLock::new(EngineMode::default())),
            search_dirs: Arc::new(RwLock::new(Vec::new())),
            embedded_assets: Arc::new(RwLock::new(HashMap::new())),
            cached_text: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl AssetManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_mode(mode: EngineMode) -> Self {
        let mgr = Self::default();
        *mgr.mode.write() = mode;
        if mode.is_release() {
            mgr.register_bundled_assets();
        }
        mgr
    }

    pub fn mode(&self) -> EngineMode {
        *self.mode.read()
    }

    pub fn set_mode(&self, mode: EngineMode) {
        *self.mode.write() = mode;
        if mode.is_release() {
            self.register_bundled_assets();
        }
    }

    /// Registers all compile-time embedded assets bundled by build.rs (Tauri-style).
    pub fn register_bundled_assets(&self) {
        for (virtual_path, bytes) in crate::assets::bundled::EMBEDDED_ASSET_ENTRIES {
            self.register_embedded(*virtual_path, *bytes);
        }
    }

    pub fn search_dirs(&self) -> Vec<PathBuf> {
        self.search_dirs.read().clone()
    }

    pub fn add_search_dir(&self, dir: impl AsRef<Path>) {
        let mut dirs = self.search_dirs.write();
        let path = dir.as_ref().to_path_buf();
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }

    pub fn register_embedded(&self, virtual_path: impl Into<String>, bytes: &'static [u8]) {
        let mut embedded = self.embedded_assets.write();
        embedded.insert(Self::normalize_key(&virtual_path.into()), bytes);
    }

    pub fn clear_cache(&self) {
        self.cached_text.write().clear();
    }

    pub fn invalidate(&self, path: impl AsRef<Path>) {
        let path_ref = path.as_ref();
        let path_str = path_ref.to_string_lossy();
        let norm = Self::normalize_key(&path_str);

        let mut cache = self.cached_text.write();
        cache.remove(&norm);

        let dirs = self.search_dirs.read();
        for dir in dirs.iter() {
            if let Ok(rel) = path_ref.strip_prefix(dir) {
                let rel_key = Self::normalize_key(&rel.to_string_lossy());
                cache.remove(&rel_key);
            }
        }

        cache.retain(|k, _| !norm.ends_with(k) && !k.ends_with(&norm));
    }

    pub fn load(&self, path: &str) -> Option<Vec<u8>> {
        let key = Self::normalize_key(path);

        // 1. В режиме Release сначала проверяем вшитые ассеты (автономный бинарник без диска)
        if self.mode().is_release() {
            let embedded = self.embedded_assets.read();
            if let Some(&bytes) = embedded.get(&key) {
                return Some(bytes.to_vec());
            }
        }

        // 2. В режиме Debug сначала ищем на диске для HMR и живого редактирования
        let dirs = self.search_dirs.read();
        for base in dirs.iter() {
            let candidate = base.join(path);
            if candidate.is_file() {
                if let Ok(bytes) = fs::read(&candidate) {
                    return Some(bytes);
                }
            }
        }

        // 3. Fallback: если на диске файл не найден, проверяем вшитые ассеты
        {
            let embedded = self.embedded_assets.read();
            if let Some(&bytes) = embedded.get(&key) {
                return Some(bytes.to_vec());
            }
        }

        None
    }

    pub fn load_text(&self, path: &str) -> Option<String> {
        let key = Self::normalize_key(path);

        {
            let cache = self.cached_text.read();
            if let Some(text) = cache.get(&key) {
                return Some(text.clone());
            }
        }

        if let Some(bytes) = self.load(path) {
            if let Ok(text) = String::from_utf8(bytes) {
                let mut cache = self.cached_text.write();
                cache.insert(key, text.clone());
                return Some(text);
            }
        }

        None
    }

    pub fn normalize_key(path: &str) -> String {
        path.replace('\\', "/").trim_start_matches('/').to_string()
    }
}
