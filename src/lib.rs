pub mod assets;
#[cfg(windows)]
pub mod color_popup;
pub mod custom;
pub mod layout;
#[cfg(windows)]
pub mod renderer;
pub mod script;
pub mod tree;

pub use assets::AssetManager;
pub use custom::{CustomElementRegistry};
pub use layout::LayoutEngine;
#[cfg(windows)]
pub use renderer::Win32GdiRenderer;
pub use script::ScriptEngine;
pub use tree::{
    Color, ComputedLayout, CustomRenderHandler, ElementKind, FlexDirection, NodeStyle, PopupConfig,
    TextStroke, UiNode,
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn test_menu_scripts_render_all_tabs() {
        let assets = AssetManager::new();
        assets.add_search_dir("scripts");
        assets.add_search_dir("crates/lua-gui");
        assets.add_search_dir("../crates/lua-gui");
        assets.add_search_dir("../../crates/lua-gui");
        assets.add_search_dir(".");
        assets.add_search_dir("../..");

        let engine = ScriptEngine::with_assets(assets).expect("Failed to create ScriptEngine");
        
        // Find and load main.lua
        let candidates = [
            PathBuf::from("crates/lua-gui/scripts/main.lua"),
            PathBuf::from("scripts/main.lua"),
            PathBuf::from("../../crates/lua-gui/scripts/main.lua"),
        ];

        let mut loaded = false;
        for path in &candidates {
            if path.is_file() {
                let code = std::fs::read_to_string(path).expect("Failed to read script");
                engine.load_script(&code).expect("Failed to load script");
                loaded = true;
                break;
            }
        }
        assert!(loaded, "main.lua was not found in test candidates");

        let mut layout_engine = LayoutEngine::new();

        for tab in &["esp", "aimbot", "misc", "settings"] {
            let tab_fn = format!("set_tab_{}", tab);
            engine.trigger_event(&tab_fn, &json!({})).expect("Failed to trigger tab switch");
            let tree = engine.render_tree(&json!({})).expect("Failed to render tree");
            layout_engine.compute(&tree, 800.0, 600.0).expect("Failed to compute layout");
            assert!(!layout_engine.layouts().is_empty());
        }
    }
}
