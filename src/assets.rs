use parking_lot::RwLock;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct AssetManager {
    inner: Arc<RwLock<AssetManagerInner>>,
}

#[derive(Default)]
struct AssetManagerInner {
    // Вшитые ассеты в памяти (для автономных DLL / Android APK)
    embedded: HashMap<String, Cow<'static, [u8]>>,
    // Локальные папки для поиска файлов с диска (для Live Hot-Reload в Designer)
    search_dirs: Vec<PathBuf>,
}

impl AssetManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Добавить путь к локальной директории поиска ассетов на диске
    pub fn add_search_dir<P: AsRef<Path>>(&self, path: P) {
        let mut inner = self.inner.write();
        let buf = path.as_ref().to_path_buf();
        if !inner.search_dirs.contains(&buf) {
            inner.search_dirs.push(buf);
        }
    }

    /// Зарегистрировать статически вшитый ассет (например, через include_bytes!)
    pub fn register_embedded(&self, virtual_path: impl Into<String>, data: &'static [u8]) {
        let key = Self::normalize_key(&virtual_path.into());
        let mut inner = self.inner.write();
        inner.embedded.insert(key, Cow::Borrowed(data));
    }

    /// Зарегистрировать ассет из вектора байтов
    pub fn register_dynamic(&self, virtual_path: impl Into<String>, data: Vec<u8>) {
        let key = Self::normalize_key(&virtual_path.into());
        let mut inner = self.inner.write();
        inner.embedded.insert(key, Cow::Owned(data));
    }

    /// Загрузить ассет: сначала поиск в search_dirs (для live hot-reload), затем во вшитых
    pub fn load(&self, path: &str) -> Option<Vec<u8>> {
        let norm_path = Self::normalize_key(path);
        let inner = self.inner.read();

        // 1. Поиск на диске по всем зарегистрированным путям
        for dir in &inner.search_dirs {
            let disk_path = dir.join(&norm_path);
            if disk_path.is_file() {
                if let Ok(bytes) = fs::read(&disk_path) {
                    return Some(bytes);
                }
            }
        }

        // 2. Поиск среди вшитых ресурсов
        if let Some(embedded_data) = inner.embedded.get(&norm_path) {
            return Some(embedded_data.as_ref().to_vec());
        }

        None
    }

    /// Загрузить текстовый ассет (UTF-8)
    pub fn load_text(&self, path: &str) -> Option<String> {
        self.load(path).and_then(|bytes| String::from_utf8(bytes).ok())
    }

    /// Проверить наличие ассета
    pub fn exists(&self, path: &str) -> bool {
        let norm_path = Self::normalize_key(path);
        let inner = self.inner.read();

        for dir in &inner.search_dirs {
            if dir.join(&norm_path).is_file() {
                return true;
            }
        }

        inner.embedded.contains_key(&norm_path)
    }

    fn normalize_key(path: &str) -> String {
        path.replace('\\', "/").trim_start_matches('/').to_string()
    }
}
