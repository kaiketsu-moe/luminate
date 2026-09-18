use crate::tree::CustomRenderHandler;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default, Clone)]
pub struct CustomElementRegistry {
    handlers: Arc<RwLock<HashMap<String, Arc<dyn CustomRenderHandler>>>>,
}

impl CustomElementRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Регистрация кастомного типа элемента из Rust
    pub fn register<H: CustomRenderHandler + 'static>(&self, type_name: impl Into<String>, handler: H) {
        let mut map = self.handlers.write();
        map.insert(type_name.into(), Arc::new(handler));
    }

    pub fn get(&self, type_name: &str) -> Option<Arc<dyn CustomRenderHandler>> {
        self.handlers.read().get(type_name).cloned()
    }
}
