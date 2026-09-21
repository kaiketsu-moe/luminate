use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub type HmrCallback = Arc<dyn Fn(&Path) + Send + Sync + 'static>;

/// Background handle for an active HMR worker thread.
pub struct HmrWorkerHandle {
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl HmrWorkerHandle {
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for HmrWorkerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// File and directory watcher with debouncing designed for Hot Module Reloading.
pub struct HmrWatcher {
    watcher: Option<RecommendedWatcher>,
    rx: Receiver<notify::Result<Event>>,
    pending_events: HashMap<PathBuf, Instant>,
    debounce: Duration,
    watched_paths: Vec<PathBuf>,
    allowed_extensions: Vec<String>,
}

impl HmrWatcher {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_debounce(Duration::from_millis(60))
    }

    pub fn with_debounce(debounce: Duration) -> Result<Self, Box<dyn std::error::Error>> {
        let (tx, rx) = channel();
        let watcher = RecommendedWatcher::new(
            move |res| {
                let _ = tx.send(res);
            },
            Config::default(),
        )?;

        Ok(Self {
            watcher: Some(watcher),
            rx,
            pending_events: HashMap::new(),
            debounce,
            watched_paths: Vec::new(),
            allowed_extensions: vec![
                "lua".into(),
                "json".into(),
                "css".into(),
                "toml".into(),
                "txt".into(),
            ],
        })
    }

    /// Set allowed file extensions (e.g. `["lua", "json"]`).
    pub fn set_extensions(&mut self, extensions: Vec<String>) {
        self.allowed_extensions = extensions
            .into_iter()
            .map(|ext| ext.trim_start_matches('.').to_lowercase())
            .collect();
    }

    /// Watch a directory recursively.
    pub fn watch_dir(&mut self, dir: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error>> {
        let raw_path = dir.as_ref();
        let path = std::fs::canonicalize(raw_path).unwrap_or_else(|_| raw_path.to_path_buf());
        if path.is_dir() && !self.watched_paths.contains(&path) {
            if let Some(ref mut watcher) = self.watcher {
                watcher.watch(&path, RecursiveMode::Recursive)?;
                self.watched_paths.push(path);
            }
        }
        Ok(())
    }

    /// Watch a single file.
    pub fn watch_file(&mut self, file: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error>> {
        let raw_path = file.as_ref();
        let path = std::fs::canonicalize(raw_path).unwrap_or_else(|_| raw_path.to_path_buf());
        if path.exists() && !self.watched_paths.contains(&path) {
            if let Some(ref mut watcher) = self.watcher {
                watcher.watch(&path, RecursiveMode::NonRecursive)?;
                self.watched_paths.push(path);
            }
        }
        Ok(())
    }

    /// Watch all search directories registered in `AssetManager`.
    pub fn watch_asset_manager(&mut self, assets: &crate::assets::AssetManager) -> Result<(), Box<dyn std::error::Error>> {
        for dir in assets.search_dirs() {
            let _ = self.watch_dir(&dir);
        }
        Ok(())
    }

    pub fn watched_paths(&self) -> &[PathBuf] {
        &self.watched_paths
    }

    fn is_relevant_file(&self, path: &Path) -> bool {
        // Ignore hidden or temporary editor files
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.starts_with('.') || name.starts_with('#') || name.ends_with('~') || name.ends_with(".tmp") {
                return false;
            }
        }

        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext_lower = ext.to_lowercase();
            return self.allowed_extensions.iter().any(|allowed| allowed == &ext_lower);
        }

        false
    }

    /// Poll for debounced file change events.
    /// Drains incoming raw events and returns a list of paths whose debounce window has elapsed.
    pub fn poll_changed(&mut self) -> Vec<PathBuf> {
        let now = Instant::now();

        // 1. Drain raw OS events from notify channel
        while let Ok(res) = self.rx.try_recv() {
            if let Ok(event) = res {
                let is_change = match event.kind {
                    EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_) | EventKind::Any => true,
                    _ => false,
                };
                if is_change {
                    for path in event.paths {
                        if self.is_relevant_file(&path) {
                            // Reset debounce deadline for this path
                            self.pending_events.insert(path, now + self.debounce);
                        }
                    }
                }
            }
        }

        // 2. Collect files that have settled (deadline <= now)
        let mut ready = Vec::new();
        let mut remaining = HashMap::new();

        for (path, deadline) in self.pending_events.drain() {
            if now >= deadline {
                ready.push(path);
            } else {
                remaining.insert(path, deadline);
            }
        }

        self.pending_events = remaining;
        ready
    }

    /// Convenience check returning true if any changed files are ready.
    pub fn has_changes(&mut self) -> bool {
        !self.poll_changed().is_empty()
    }

    /// Spawns a background worker thread that monitors changes and invokes `callback` whenever files settle.
    pub fn spawn_worker<F>(mut self, callback: F) -> HmrWorkerHandle
    where
        F: Fn(&Path) + Send + Sync + 'static,
    {
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();
        let callback = Arc::new(callback);

        let thread = thread::spawn(move || {
            while running_clone.load(Ordering::Relaxed) {
                let changed = self.poll_changed();
                for path in changed {
                    callback(&path);
                }
                thread::sleep(Duration::from_millis(20));
            }
        });

        HmrWorkerHandle {
            running,
            thread: Some(thread),
        }
    }
}
