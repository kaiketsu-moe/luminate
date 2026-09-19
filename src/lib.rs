pub mod assets;
#[cfg(windows)]
pub mod color_popup;
pub mod context;
pub mod core;
pub mod custom;
pub mod input;
pub mod layout;
#[cfg(windows)]
pub mod platform;
pub mod render;
pub mod script;
pub mod tree;

// Реэкспорт основных типов для пользователей крейта
pub use assets::AssetManager;
pub use context::GuiContext;
pub use core::{Color, ComputedLayout, Padding, Rect, Vec2};
pub use custom::CustomElementRegistry;
pub use input::{ActiveDrag, InputContext, PointerShape, UiAction};
pub use layout::LayoutEngine;
#[cfg(windows)]
pub use platform::Win32WindowApp;
pub use render::{DrawCmd, DrawList, DrawRect, DrawVec2, FontCache, Win32GdiRenderer};
pub use script::ScriptEngine;
pub use tree::{
    CustomRenderHandler, ElementKind, FlexDirection, NodeStyle, PopupConfig, TextStroke,
    TreeNodeItem, UiNode,
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;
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

    #[test]
    fn test_modular_gui_context_and_draw_list() {
        let assets = AssetManager::new();
        let mut gui = GuiContext::new(assets).expect("Failed to create GuiContext");

        let script = r#"
            function render()
                return ui.Window {
                    id = "main_window",
                    children = {
                        ui.Text { text = "Modular Architecture Test" },
                        ui.Button { label = "OK" },
                        ui.InputText { id = "inp", value = "hello" },
                        ui.ListBox {
                            id = "lb",
                            items = { "Item1", "Item2", "Item3" },
                            visible_items = 2
                        }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script).expect("Failed to load script");
        let updated = gui.update(&json!({}), 600.0, 400.0);
        assert!(updated, "GuiContext update must succeed");
        assert!(!gui.current_draw_list.commands.is_empty());

        // Проверяем наличие PushClipRect/PopClipRect для ListBox
        let has_clip = gui.current_draw_list.commands.iter().any(|cmd| matches!(cmd, DrawCmd::PushClipRect(_)));
        assert!(has_clip, "DrawList must contain Scissor Rect for ListBox");
    }

    #[test]
    fn test_keyboard_input_stack() {
        let mut input = InputContext::new();
        let root = UiNode::new(
            "input_node",
            ElementKind::InputText {
                label: "Name".into(),
                value: "Test".into(),
                placeholder: "".into(),
                is_focused: false,
                cursor_pos: 4,
                on_change: Some("on_name_change".into()),
            },
        );
        let mut layouts = HashMap::new();
        layouts.insert("input_node".into(), ComputedLayout { x: 10.0, y: 10.0, width: 200.0, height: 30.0 });

        // Клик по полю ввода -> фокус
        let _ = input.handle_mouse_down(20.0, 20.0, &root, &layouts);
        assert!(input.focused_text.is_some());
        assert_eq!(input.focused_text.as_ref().unwrap().text, "Test");

        // Ввод символа '!'
        let actions = input.handle_char('!');
        assert_eq!(input.focused_text.as_ref().unwrap().text, "Test!");
        assert!(!actions.is_empty());

        // Нажатие Backspace
        let _ = input.handle_key_down(0x08);
        assert_eq!(input.focused_text.as_ref().unwrap().text, "Test");
    }
}
