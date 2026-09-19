pub mod assets;
#[cfg(windows)]
pub mod color_popup;
pub mod context;
pub mod custom;
pub mod draw_list;
pub mod draw_list_builder;
pub mod input;
pub mod layout;
pub mod pointer;
#[cfg(windows)]
pub mod renderer;
pub mod script;
pub mod tree;

pub use assets::AssetManager;
pub use context::GuiContext;
pub use custom::CustomElementRegistry;
pub use draw_list::{DrawCmd, DrawList, Rect, Vec2};
pub use draw_list_builder::DrawListBuilder;
pub use input::{ActiveDrag, InputState, UiAction};
pub use layout::LayoutEngine;
pub use pointer::PointerShape;
#[cfg(windows)]
pub use renderer::Win32GdiRenderer;
pub use script::ScriptEngine;
pub use tree::{
    Color, ComputedLayout, CustomRenderHandler, ElementKind, FlexDirection, NodeStyle, PopupConfig,
    TextStroke, TreeNodeItem, UiNode,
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

    #[test]
    fn test_new_controls_dsl_and_layout() {
        let engine = ScriptEngine::new().expect("Failed to create ScriptEngine");
        let script = r#"
            function render()
                return ui.Container {
                    id = "root",
                    children = {
                        ui.ComboBox {
                            id = "combo1",
                            label = "TestCombo",
                            items = { "A", "B", "C" },
                            selected_index = 1,
                            is_open = false
                        },
                        ui.SelectableList {
                            id = "list1",
                            items = { "Item 1", "Item 2" },
                            selected_index = 2
                        },
                        ui.ListBox {
                            id = "listbox1",
                            label = "ListBox",
                            items = { "X", "Y", "Z" },
                            visible_items = 3
                        },
                        ui.Tooltip {
                            id = "tip1",
                            text = "Help tooltip"
                        },
                        ui.TreeView {
                            id = "tree1",
                            items = {
                                { id = "1", label = "Node 1", is_expanded = true, children = {
                                    { id = "2", label = "Subnode 2" }
                                }}
                            }
                        },
                        ui.InputText {
                            id = "input1",
                            label = "Text",
                            value = "Hello",
                            cursor = "text"
                        },
                        ui.InputNumber {
                            id = "num1",
                            label = "Number",
                            value = 42,
                            cursor = "hand"
                        },
                        ui.RadioButton {
                            id = "radio1",
                            label = "Radio",
                            selected = true
                        },
                        ui.Separator {
                            id = "sep1",
                            label = "Section Separator"
                        }
                    }
                }
            end
        "#;
        engine.load_script(script).expect("Failed to load script with new controls");
        let tree = engine.render_tree(&json!({})).expect("Failed to render tree");
        assert_eq!(tree.children.len(), 9);

        let mut layout_engine = LayoutEngine::new();
        layout_engine.compute(&tree, 600.0, 800.0).expect("Layout compute failed");

        for child in &tree.children {
            let layout = layout_engine.get_layout(&child.id);
            assert!(layout.is_some(), "Layout missing for {}", child.id);
            let l = layout.unwrap();
            assert!(l.width > 0.0, "Width must be > 0 for {}", child.id);
            assert!(l.height > 0.0, "Height must be > 0 for {}", child.id);
        }
    }

    #[test]
    fn test_draw_list_compilation() {
        let engine = ScriptEngine::new().expect("Failed to create ScriptEngine");
        let script = r#"
            function render()
                return ui.Window {
                    id = "wnd",
                    children = {
                        ui.Text { text = "Hello DrawList" },
                        ui.Button { label = "Click me" }
                    }
                }
            end
        "#;
        engine.load_script(script).expect("Failed to load script");
        let tree = engine.render_tree(&json!({})).expect("Render tree failed");
        let mut layout_engine = LayoutEngine::new();
        layout_engine.compute(&tree, 400.0, 300.0).expect("Layout failed");

        let draw_list = DrawListBuilder::build(&tree, layout_engine.layouts());
        assert!(!draw_list.commands.is_empty());
    }

    #[test]
    fn test_pointer_shapes() {
        assert_eq!(PointerShape::from_str_name("hand"), PointerShape::Hand);
        assert_eq!(PointerShape::from_str_name("wait"), PointerShape::Wait);
        assert_eq!(PointerShape::from_str_name("crosshair"), PointerShape::Crosshair);
        assert_eq!(PointerShape::from_str_name("text"), PointerShape::Text);
        assert_eq!(PointerShape::from_str_name("default"), PointerShape::Default);
        assert_eq!(PointerShape::from_str_name("arrow"), PointerShape::Default);
        assert_eq!(PointerShape::from_str_name("move"), PointerShape::SizeAll);
    }
}
