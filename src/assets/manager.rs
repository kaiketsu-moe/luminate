use parking_lot::RwLock;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct AssetManager {
    search_dirs: Arc<RwLock<Vec<PathBuf>>>,
    embedded_assets: Arc<RwLock<HashMap<String, &'static [u8]>>>,
    cached_text: Arc<RwLock<HashMap<String, String>>>,
}

impl AssetManager {
    pub fn new() -> Self {
        Self::default()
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

    pub fn load(&self, path: &str) -> Option<Vec<u8>> {
        let key = Self::normalize_key(path);

        {
            let embedded = self.embedded_assets.read();
            if let Some(&bytes) = embedded.get(&key) {
                return Some(bytes.to_vec());
            }
        }

        let dirs = self.search_dirs.read();
        for base in dirs.iter() {
            let candidate = base.join(path);
            if candidate.is_file() {
                if let Ok(bytes) = fs::read(&candidate) {
                    return Some(bytes);
                }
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

    fn normalize_key(path: &str) -> String {
        path.replace('\\', "/").trim_start_matches('/').to_string()
    }
}
