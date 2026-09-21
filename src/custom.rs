use crate::tree::{CustomRenderHandler, Widget};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default, Clone)]
pub struct CustomElementRegistry {
    handlers: Arc<RwLock<HashMap<String, Arc<dyn CustomRenderHandler>>>>,
    widgets: Arc<RwLock<HashMap<String, Arc<dyn Widget>>>>,
}

impl CustomElementRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Регистрация кастомного типа элемента из Rust (прямой рендер через HDC)
    pub fn register<H: CustomRenderHandler + 'static>(&self, type_name: impl Into<String>, handler: H) {
        let mut map = self.handlers.write();
        map.insert(type_name.into(), Arc::new(handler));
    }

    pub fn get(&self, type_name: &str) -> Option<Arc<dyn CustomRenderHandler>> {
        self.handlers.read().get(type_name).cloned()
    }

    /// Регистрация полноценного пользовательского виджета, реализующего трейт Widget
    pub fn register_widget<W: Widget + 'static>(&self, type_name: impl Into<String>, widget: W) {
        let mut map = self.widgets.write();
        map.insert(type_name.into(), Arc::new(widget));
    }

    pub fn get_widget(&self, type_name: &str) -> Option<Arc<dyn Widget>> {
        self.widgets.read().get(type_name).cloned()
    }
}
