pub mod assets;
#[cfg(windows)]
pub mod color_popup;
pub mod context;
pub mod core;
pub mod custom;
pub mod hmr;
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
pub use core::{Color, ComputedLayout, EngineMode, Padding, Rect, ResizeEdge, Vec2};
pub use custom::CustomElementRegistry;
pub use hmr::{HmrWatcher, HmrWorkerHandle};
pub use input::{ActiveDrag, HitAction, InputContext, PointerShape, UiAction};
pub use layout::LayoutEngine;
#[cfg(windows)]
pub use platform::{GdiBackbuffer, Win32WindowApp};
pub use render::{
    DrawCmd, DrawList, DrawRect, DrawVec2, FontCache, GlyphInfo, GpuDrawCall, GpuFontAtlasData,
    GpuMesh, GpuVertex, WgpuRenderer, Win32GdiRenderer,
};
#[cfg(windows)]
pub use render::{
    Dx11DeviceContext, Dx11StateGuard, Dx12DeviceContext, DxDrawCall, DxMesh, DxVertex,
    NativeDx11Renderer, NativeDx12Renderer, Win32Dx11Renderer, Win32Dx12Renderer, Win32VulkanRenderer,
};
pub use script::ScriptEngine;
pub use tree::{
    BaseWidget, ButtonBase, CardBase, CustomRenderHandler, ElementKind, FlexDirection, NodeStyle,
    PopupConfig, SliderBase, TextBase, TextStroke, ToggleBase, TreeNodeItem, UiNode, Widget,
    WindowFlags,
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

    #[test]
    fn test_engine_mode_debug_and_release_globals() {
        // 1. Debug mode
        let debug_engine = ScriptEngine::with_mode(EngineMode::Debug).expect("Failed to create debug engine");
        debug_engine.load_script(r#"
            assert(__DEBUG__ == true, "__DEBUG__ must be true")
            assert(__RELEASE__ == false, "__RELEASE__ must be false")
            assert(__MODE__ == "debug", "__MODE__ must be debug")
            assert(engine.is_debug == true, "engine.is_debug must be true")
            assert(engine.is_release == false, "engine.is_release must be false")
            assert(engine.mode == "debug", "engine.mode must be debug")
        "#).expect("Debug script assertion failed");

        // 2. Release mode
        let release_engine = ScriptEngine::with_mode(EngineMode::Release).expect("Failed to create release engine");
        release_engine.load_script(r#"
            assert(__DEBUG__ == false, "__DEBUG__ must be false")
            assert(__RELEASE__ == true, "__RELEASE__ must be true")
            assert(__MODE__ == "release", "__MODE__ must be release")
            assert(engine.is_debug == false, "engine.is_debug must be false")
            assert(engine.is_release == true, "engine.is_release must be true")
            assert(engine.mode == "release", "engine.mode must be release")
        "#).expect("Release script assertion failed");
    }

    #[test]
    fn test_asset_manager_cache_invalidation() {
        let assets = AssetManager::new();
        assets.register_embedded("test/dummy.txt", b"v1");

        let text1 = assets.load_text("test/dummy.txt").expect("Failed to load");
        assert_eq!(text1, "v1");

        // Overwrite embedded asset to simulate file change on disk
        assets.register_embedded("test/dummy.txt", b"v2");

        // Without cache invalidation, cached_text returns v1
        let text_cached = assets.load_text("test/dummy.txt").expect("Failed to load");
        assert_eq!(text_cached, "v1");

        // After invalidation, loads fresh v2
        assets.invalidate("test/dummy.txt");
        let text2 = assets.load_text("test/dummy.txt").expect("Failed to load after invalidate");
        assert_eq!(text2, "v2");
    }

    #[test]
    fn test_hmr_state_persistence_and_hooks() {
        let engine = ScriptEngine::with_mode(EngineMode::Debug).expect("Failed to create engine");

        let v1 = r#"
            state = {
                counter = 10,
                active_tab = "settings",
                nested = { value = 100 }
            }

            reloaded_count = 0
            engine.on_reload(function(old_state)
                reloaded_count = reloaded_count + 1
            end)

            function render()
                return ui.Window { id = "win", children = {} }
            end
        "#;
        engine.load_script(v1).expect("Failed to load v1");

        // Simulate user interacting with GUI and modifying state in Lua
        engine.load_script(r#"
            state.counter = 42
            state.nested.value = 999
        "#).expect("Failed to mutate state");

        // Verify state was mutated
        let state_before = engine.extract_state().expect("Must extract state");
        assert_eq!(state_before["counter"], 42);
        assert_eq!(state_before["nested"]["value"], 999);

        // Now Hot-Reload script with v2:
        // v2 introduces `new_feature = true` and defaults `counter = 0`, `active_tab = "home"`
        let v2 = r#"
            state = {
                counter = 0,
                active_tab = "home",
                new_feature = true,
                nested = { value = 0 }
            }

            function on_reload(old_state)
                global_on_reload_called = true
            end

            function render()
                return ui.Window { id = "win_v2", children = {} }
            end
        "#;

        engine.reload_script(v2).expect("Hot-reload v2 must succeed");

        // State persistence check: user's live values are preserved!
        let state_after = engine.extract_state().expect("Must extract state");
        assert_eq!(state_after["counter"], 42, "User counter must be preserved");
        assert_eq!(state_after["nested"]["value"], 999, "Nested table value must be preserved");
        assert_eq!(state_after["new_feature"], true, "New field from v2 must be present");

        // Verify on_reload hook was executed
        engine.with_lua(|lua| {
            let called: bool = lua.globals().get("global_on_reload_called").unwrap_or(false);
            assert!(called, "global on_reload hook must have been executed");
        });
    }

    #[test]
    fn test_hmr_error_shielding() {
        let engine = ScriptEngine::with_mode(EngineMode::Debug).expect("Failed to create engine");

        let working_script = r#"
            state = { valid = true }
            function render()
                return ui.Window { id = "safe_window", children = {} }
            end
        "#;
        engine.load_script(working_script).expect("Working script must load");

        // Attempt reload with invalid syntax
        let broken_script = r#"
            state = { valid = false }
            function render( syntax error !!!
        "#;

        let reload_res = engine.reload_script(broken_script);
        assert!(reload_res.is_err(), "Reload with syntax error must return Err");

        // Current VM must remain intact and functional!
        let node = engine.render_tree(&json!({})).expect("Existing VM must still render successfully");
        assert_eq!(node.id, "safe_window");
    }

    #[test]
    fn test_hmr_watcher_file_change() {
        let temp_dir = std::env::temp_dir().join(format!("luminate_hmr_test_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()));
        std::fs::create_dir_all(&temp_dir).expect("Failed to create temp test dir");

        let test_file = temp_dir.join("test_script.lua");
        std::fs::write(&test_file, "-- initial").expect("Failed to write initial file");

        let mut watcher = HmrWatcher::with_debounce(std::time::Duration::from_millis(30)).expect("Failed to create watcher");
        watcher.watch_dir(&temp_dir).expect("Failed to watch dir");

        // Drain any initial events
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = watcher.poll_changed();

        // Mutate the file
        std::fs::write(&test_file, "-- modified content").expect("Failed to modify file");

        // Wait for OS event and debounce with polling loop
        let mut found = false;
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_millis(1000) {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let changed = watcher.poll_changed();
            if changed.iter().any(|p| p.file_name() == test_file.file_name()) {
                found = true;
                break;
            }
        }
        assert!(found, "HmrWatcher must detect modified .lua file in watched directory");

        // Clean up
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_hit_test_and_cursor_beyond_parent_bounds() {
        use crate::input::hit_test::{hit_test, hit_test_cursor, HitAction};

        let button = UiNode::new(
            "btn_test",
            ElementKind::Button {
                label: "Click Me".into(),
                on_click: Some("on_btn_click".into()),
                font: None,
            },
        );

        let mut child_window = UiNode::new("child_window", ElementKind::Container);
        child_window.draggable = true;
        child_window.children.push(button);

        let mut root = UiNode::new("root_viewport", ElementKind::Container);
        root.children.push(child_window);

        let mut layouts = HashMap::new();
        // Root container is at 0, 0, 800 x 640 (old bounds before resize)
        layouts.insert("root_viewport".into(), ComputedLayout { x: 0.0, y: 0.0, width: 800.0, height: 640.0 });
        // Child window has been moved BEYOND root container's bounds to x = 950, y = 200
        layouts.insert("child_window".into(), ComputedLayout { x: 950.0, y: 200.0, width: 300.0, height: 200.0 });
        // Button inside child window at x = 960, y = 220
        layouts.insert("btn_test".into(), ComputedLayout { x: 960.0, y: 220.0, width: 100.0, height: 30.0 });

        // 1. Click on the button at (970, 230) — way outside root (800x640)
        let hit_btn = hit_test(&root, &layouts, 970.0, 230.0);
        assert!(matches!(hit_btn, Some(HitAction::Button(ref h)) if h == "on_btn_click"), "Must hit button even if beyond parent container bounds");

        // 2. Cursor over the button at (970, 230)
        let cursor_btn = hit_test_cursor(&root, &layouts, 970.0, 230.0);
        assert_eq!(cursor_btn, Some(PointerShape::Hand), "Must resolve Hand cursor for button beyond parent bounds");

        // 3. Click on the child window header/body at (955, 205) — to drag it
        let hit_win = hit_test(&root, &layouts, 955.0, 205.0);
        assert!(matches!(hit_win, Some(HitAction::DraggableWindow)), "Must hit draggable window even if beyond parent container bounds");

        // 4. Cursor over draggable window
        let cursor_win = hit_test_cursor(&root, &layouts, 955.0, 205.0);
        assert_eq!(cursor_win, Some(PointerShape::SizeAll), "Must resolve SizeAll cursor for draggable window beyond parent bounds");
    }

    #[test]
    fn test_embedded_assets_bundle_in_release() {
        // Проверяем, что build.rs упаковал файлы из scripts/ в бинарник
        assert!(!crate::assets::bundled::EMBEDDED_ASSET_ENTRIES.is_empty(), "Embedded assets must not be empty");

        let has_main = crate::assets::bundled::EMBEDDED_ASSET_ENTRIES
            .iter()
            .any(|(path, _)| *path == "scripts/main.lua" || path.ends_with("main.lua"));
        assert!(has_main, "Embedded assets must include scripts/main.lua");

        // В режиме Release AssetManager автоматически регистрирует вшитые ассеты
        let release_assets = AssetManager::with_mode(EngineMode::Release);
        let main_lua = release_assets.load_text("scripts/main.lua");
        assert!(main_lua.is_some(), "Release AssetManager must load scripts/main.lua from embedded bundle");
    }

    #[test]
    fn test_image_loading_and_rendering() {
        use crate::render::ImageCache;

        // Создаем assets/logo.png если его еще нет
        let assets_dir = std::path::Path::new("assets");
        let logo_path = assets_dir.join("logo.png");
        if !logo_path.exists() {
            let mut logo_buf = image::RgbaImage::new(32, 32);
            for pixel in logo_buf.pixels_mut() {
                *pixel = image::Rgba([240, 113, 133, 255]);
            }
            let _ = logo_buf.save(&logo_path);
        }

        // 1. Создаем тестовое изображение 4x4 PNG в памяти
        let mut img_buf = image::RgbaImage::new(4, 4);
        for pixel in img_buf.pixels_mut() {
            *pixel = image::Rgba([240, 113, 133, 255]); // Soft coral
        }
        let mut png_bytes = Vec::new();
        img_buf.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).expect("Failed to encode PNG");

        // 2. Регистрируем изображение в AssetManager
        let assets = AssetManager::new();
        assets.register_embedded("test/logo.png", Box::leak(png_bytes.into_boxed_slice()));

        // 3. Проверяем декодирование и кэширование через ImageCache
        let cache = ImageCache::new();
        let decoded = cache.get_or_load("test/logo.png", &assets).expect("Must decode image");
        assert_eq!(decoded.width, 4);
        assert_eq!(decoded.height, 4);

        // 4. Тестируем ui.Image в Lua
        let mut gui = GuiContext::new(assets).expect("Failed to create GuiContext");
        let script = r#"
            function render()
                return ui.Window {
                    id = "img_window",
                    children = {
                        ui.Image {
                            id = "my_logo",
                            src = "test/logo.png",
                            width = 64.0,
                            height = 64.0,
                            border_radius = 8.0
                        }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script).expect("Failed to load script with ui.Image");
        let updated = gui.update(&json!({}), 400.0, 400.0);
        assert!(updated, "GuiContext update must succeed");

        // 5. Проверяем, что в DrawList попала команда DrawCmd::Image
        let has_image_cmd = gui.current_draw_list.commands.iter().any(|cmd| {
            matches!(cmd, DrawCmd::Image { src, rect, border_radius, .. } if src == "test/logo.png" && rect.width == 64.0 && *border_radius == 8.0)
        });
        assert!(has_image_cmd, "DrawList must contain DrawCmd::Image with correct parameters");
    }

    #[test]
    fn test_resize_all_edges_and_corners() {
        use crate::input::hit_test::{detect_resize_edge, hit_test, hit_test_cursor, HitAction};

        let layout = ComputedLayout { x: 100.0, y: 100.0, width: 400.0, height: 300.0 };

        // 1. Проверка детекции всех 8 зон ресайза (4 края + 4 угла)
        // Top-Left corner (102, 102)
        let edge_tl = detect_resize_edge(&layout, 102.0, 102.0);
        assert_eq!(edge_tl, Some(ResizeEdge::TopLeft));
        assert_eq!(edge_tl.unwrap().to_pointer_shape(), PointerShape::SizeNWSE);

        // Top-Right corner (498, 102)
        let edge_tr = detect_resize_edge(&layout, 498.0, 102.0);
        assert_eq!(edge_tr, Some(ResizeEdge::TopRight));
        assert_eq!(edge_tr.unwrap().to_pointer_shape(), PointerShape::SizeNESW);

        // Bottom-Left corner (102, 398)
        let edge_bl = detect_resize_edge(&layout, 102.0, 398.0);
        assert_eq!(edge_bl, Some(ResizeEdge::BottomLeft));
        assert_eq!(edge_bl.unwrap().to_pointer_shape(), PointerShape::SizeNESW);

        // Bottom-Right corner (498, 398)
        let edge_br = detect_resize_edge(&layout, 498.0, 398.0);
        assert_eq!(edge_br, Some(ResizeEdge::BottomRight));
        assert_eq!(edge_br.unwrap().to_pointer_shape(), PointerShape::SizeNWSE);

        // Left edge (102, 250)
        let edge_l = detect_resize_edge(&layout, 102.0, 250.0);
        assert_eq!(edge_l, Some(ResizeEdge::Left));
        assert_eq!(edge_l.unwrap().to_pointer_shape(), PointerShape::SizeWE);

        // Right edge (498, 250)
        let edge_r = detect_resize_edge(&layout, 498.0, 250.0);
        assert_eq!(edge_r, Some(ResizeEdge::Right));
        assert_eq!(edge_r.unwrap().to_pointer_shape(), PointerShape::SizeWE);

        // Top edge (300, 102)
        let edge_t = detect_resize_edge(&layout, 300.0, 102.0);
        assert_eq!(edge_t, Some(ResizeEdge::Top));
        assert_eq!(edge_t.unwrap().to_pointer_shape(), PointerShape::SizeNS);

        // Bottom edge (300, 398)
        let edge_b = detect_resize_edge(&layout, 300.0, 398.0);
        assert_eq!(edge_b, Some(ResizeEdge::Bottom));
        assert_eq!(edge_b.unwrap().to_pointer_shape(), PointerShape::SizeNS);

        // Center (250, 250) - не край ресайза!
        let edge_center = detect_resize_edge(&layout, 250.0, 250.0);
        assert_eq!(edge_center, None);

        // 2. Интеграция с деревом UiNode и hit_test
        let mut window_node = UiNode::new("resizable_window", ElementKind::Container);
        window_node.resizable = true;
        window_node.draggable = true;
        window_node.min_width = 150.0;
        window_node.min_height = 100.0;

        let mut layouts = HashMap::new();
        layouts.insert("resizable_window".into(), layout);

        // Клик по правому краю
        let hit = hit_test(&window_node, &layouts, 498.0, 250.0);
        assert!(matches!(hit, Some(HitAction::ResizeStart { edge: ResizeEdge::Right, .. })));

        // Курсор над правым краем
        let cursor = hit_test_cursor(&window_node, &layouts, 498.0, 250.0);
        assert_eq!(cursor, Some(PointerShape::SizeWE));

        // 3. Проверка перетаскивания и ресайза через InputContext
        let mut input = InputContext::new();
        let down_actions = input.handle_mouse_down(498.0, 250.0, &window_node, &layouts);
        assert!(down_actions.iter().any(|a| matches!(a, UiAction::CaptureMouse)));

        // Тянем вправо на +50 пикселей (x: 498 -> 548)
        let move_actions = input.handle_mouse_move(548.0, 250.0, &layouts);
        let resize_event = move_actions.iter().find_map(|a| match a {
            UiAction::TriggerEvent { event, payload } if event == "resize_window" => Some(payload),
            _ => None,
        }).expect("Must emit resize_window event");

        assert_eq!(resize_event["width"], 450.0, "Width must expand from 400 to 450");
    }

    #[test]
    fn test_dpi_scaling_system() {
        let assets = AssetManager::new();
        let mut gui = GuiContext::new(assets).expect("Failed to create GuiContext");

        assert_eq!(gui.dpi_scale(), 1.0);

        // Устанавливаем 150% DPI scale
        gui.set_dpi_scale(1.5);
        assert_eq!(gui.dpi_scale(), 1.5);
        assert_eq!(gui.renderer.dpi_scale(), 1.5);
        assert_eq!(gui.script_engine.dpi_scale(), 1.5);

        // Проверяем доступность и расчет в Lua
        let script = r#"
            assert(__DPI_SCALE__ == 1.5, "__DPI_SCALE__ must be 1.5")
            assert(engine.get_dpi_scale() == 1.5, "engine.get_dpi_scale() must be 1.5")
            assert(engine.scale(100.0) == 150.0, "engine.scale(100) must return 150")
        "#;
        gui.script_engine.load_script(script).expect("Lua DPI assertions failed");
    }

    #[test]
    fn test_reactive_dirty_cycle_and_backbuffer() {
        let assets = AssetManager::new();
        let mut gui = GuiContext::new(assets).expect("Failed to create GuiContext");

        let script = r#"
            function render(props)
                return ui.Window {
                    id = "main_window",
                    children = {
                        ui.Text { text = "Count: " .. tostring(props.count or 0) }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script).expect("Failed to load script");

        // 1. Первый вызов update() всегда возвращает true (начальная отрисовка)
        let first_update = gui.update(&json!({ "count": 0 }), 800.0, 600.0);
        assert!(first_update, "First frame update must return true");

        // 2. Второй вызов update() с теми же параметрами и без dirty возвращает false (покой)
        let second_update = gui.update(&json!({ "count": 0 }), 800.0, 600.0);
        assert!(!second_update, "Second identical frame must return false (0% CPU idle)");

        // 3. Вызов с измененным состоянием возвращает true
        let state_update = gui.update(&json!({ "count": 1 }), 800.0, 600.0);
        assert!(state_update, "State change must trigger update");

        // 4. После этого снова покой
        assert!(!gui.update(&json!({ "count": 1 }), 800.0, 600.0));

        // 5. Изменение размеров окна вызывает пересчет
        let resize_update = gui.update(&json!({ "count": 1 }), 850.0, 600.0);
        assert!(resize_update, "Window resize must trigger update");

        // 6. Явный вызов mark_dirty вызывает пересчет
        gui.mark_dirty();
        let manual_dirty_update = gui.update(&json!({ "count": 1 }), 850.0, 600.0);
        assert!(manual_dirty_update, "mark_dirty must trigger update");
    }

    #[test]
    fn test_custom_widget_inheritance_and_registry() {
        // Создаем свой кастомный виджет через наследование/композицию от ButtonBase
        struct DangerButton {
            pub button: ButtonBase,
            pub alert_code: u32,
        }

        impl DangerButton {
            pub fn new(label: impl Into<String>, alert_code: u32) -> Self {
                let mut button = ButtonBase::new(label)
                    .with_colors(Color::rgba(0.9, 0.2, 0.2, 1.0), Color::WHITE);
                button.base.border_color = Some(Color::rgba(1.0, 0.4, 0.4, 1.0));
                button.base.border_width = 2.0;
                button.base.border_radius = 6.0;

                Self { button, alert_code }
            }
        }

        impl Widget for DangerButton {
            fn type_name(&self) -> &str {
                "DangerButton"
            }

            fn compute_size(&self, style: &NodeStyle) -> (Option<f32>, Option<f32>) {
                self.button.compute_size(style)
            }

            fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
                // Делегируем отрисовку базовой кнопке
                self.button.compile(node, layout, dl);
            }

            fn hit_test(&self, _node: &UiNode, layout: &ComputedLayout, mx: f32, my: f32) -> Option<HitAction> {
                let inside = mx >= layout.x
                    && mx <= (layout.x + layout.width)
                    && my >= layout.y
                    && my <= (layout.y + layout.height);

                if inside {
                    Some(HitAction::Custom {
                        event: "on_danger_triggered".into(),
                        payload: json!({ "alert_code": self.alert_code }),
                    })
                } else {
                    None
                }
            }

            fn cursor(&self, node: &UiNode, layout: &ComputedLayout, mx: f32, my: f32) -> Option<PointerShape> {
                self.button.cursor(node, layout, mx, my)
            }
        }

        // 1. Проверяем прямое создание узла UiNode в Rust из пользовательского виджета
        let danger_widget = DangerButton::new("Детонация", 999);
        let node = UiNode::from_widget("nuke_btn", danger_widget);
        assert!(matches!(node.kind, ElementKind::Widget(_)));

        // 2. Проверяем регистрацию виджета в CustomElementRegistry и вызов из Lua через ui.Custom
        let assets = AssetManager::new();
        let registry = CustomElementRegistry::new();
        registry.register_widget("danger_btn", DangerButton::new("Самоуничтожение", 1001));

        let mut gui = GuiContext::with_custom(assets, registry).expect("Failed to create GuiContext");

        let script = r#"
            function render()
                return ui.Window {
                    id = "custom_test_win",
                    children = {
                        ui.Custom {
                            type_name = "danger_btn"
                        }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script).expect("Failed to load script");

        let updated = gui.update(&json!({}), 600.0, 400.0);
        assert!(updated, "Initial update must succeed");
        assert!(gui.current_tree.is_some());

        // Проверяем, что в скомпилированном DrawList есть команды отрисовки кастомной кнопки
        assert!(!gui.current_draw_list.commands.is_empty());
        let has_text = gui.current_draw_list.commands.iter().any(|cmd| {
            if let DrawCmd::Text { text, .. } = cmd {
                text == "Самоуничтожение"
            } else {
                false
            }
        });
        assert!(has_text, "DrawList must contain custom widget button text");

        // 3. Проверяем Hit-Testing кастомного виджета
        let mut input = InputContext::new();
        let root = gui.current_tree.as_ref().unwrap();
        let custom_child = &root.children[0];
        let layout = gui.layouts.get(&custom_child.id).copied().unwrap_or(ComputedLayout {
            x: 20.0,
            y: 20.0,
            width: 150.0,
            height: 32.0,
        });
        let mut test_layouts = HashMap::new();
        test_layouts.insert(custom_child.id.clone(), layout);

        let actions = input.handle_mouse_down(layout.x + 10.0, layout.y + 10.0, root, &test_layouts);
        assert!(!actions.is_empty(), "Must produce UiAction on click");
        let has_danger_event = actions.iter().any(|a| {
            if let UiAction::TriggerEvent { event, payload } = a {
                event == "on_danger_triggered" && payload["alert_code"] == 1001
            } else {
                false
            }
        });
        assert!(has_danger_event, "Custom widget must emit custom HitAction event with payload");

        // 4. Проверяем разрешение курсора Hand для кастомного виджета
        let cursor = input.resolve_cursor(root, &test_layouts, layout.x + 10.0, layout.y + 10.0);
        assert_eq!(cursor, PointerShape::Hand, "Custom button must yield Hand cursor");
    }

    #[test]
    #[cfg(windows)]
    fn test_dx11_mesh_and_constant_buffer() {
        use crate::render::backends::dx11::{DxMesh, DxConstantBuffer};

        // 1. Проверяем расчет матрицы ортографической проекции
        let cb = DxConstantBuffer::orthographic(800.0, 600.0);
        assert_eq!(cb.projection_matrix[0][0], 2.0 / 800.0);
        assert_eq!(cb.projection_matrix[1][1], -2.0 / 600.0);
        assert_eq!(cb.projection_matrix[3][0], -1.0);
        assert_eq!(cb.projection_matrix[3][1], 1.0);

        // 2. Проверяем генерацию вершин и индексов в DxMesh
        let mut mesh = DxMesh::new();

        // Добавляем прямоугольник
        mesh.add_rect_filled(&DrawRect::new(10.0, 10.0, 100.0, 50.0), &Color::RED);
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.indices.len(), 6);
        assert_eq!(mesh.draw_calls.len(), 1);
        assert_eq!(mesh.draw_calls[0].index_count, 6);

        // Добавляем линию
        mesh.add_line(&DrawVec2::new(0.0, 0.0), &DrawVec2::new(100.0, 100.0), 2.0, &Color::GREEN);
        assert_eq!(mesh.vertices.len(), 8);
        assert_eq!(mesh.indices.len(), 12);
        // Линия с тем же клипом и текстурой должна объединяться в один DrawCall (батчинг!)
        assert_eq!(mesh.draw_calls.len(), 1);
        assert_eq!(mesh.draw_calls[0].index_count, 12);

        // Добавляем скругленный прямоугольник
        mesh.add_rect_rounded_filled(&DrawRect::new(200.0, 200.0, 80.0, 80.0), 8.0, &Color::BLUE);
        assert!(mesh.vertices.len() > 8);
        assert!(mesh.indices.len() > 12);

        // Добавляем круг
        mesh.add_circle_filled(&DrawVec2::new(400.0, 300.0), 25.0, &Color::WHITE);
        assert!(mesh.draw_calls[0].index_count > 20);

        // Смена clip_rect порождает новый батч
        mesh.set_clip_rect([50.0, 50.0, 200.0, 200.0]);
        mesh.add_rect_filled(&DrawRect::new(60.0, 60.0, 40.0, 40.0), &Color::YELLOW);
        assert_eq!(mesh.draw_calls.len(), 2);
    }

    #[test]
    #[cfg(windows)]
    fn test_dx11_present_overlay_and_state_guard() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Direct3D11::D3D11_VIEWPORT;

        let assets = AssetManager::new();
        let hinstance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name = windows::core::w!("Dx11OverlayTestClass");
        unsafe extern "system" fn dummy_wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class); }
        let hwnd = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::w!("Dx11OverlayTest"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 400, 300,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance.0)), None,
            ).unwrap()
        };

        // 1. Инициализируем рендерер для окна
        let mut renderer = match unsafe { Win32Dx11Renderer::new_for_hwnd(hwnd, 400, 300, &assets) } {
            Ok(r) => r,
            Err(e) => {
                println!("D3D11 device not available on this runner: {:?}", e);
                return;
            }
        };

        let swap_chain = renderer.device_ctx.swap_chain.clone().expect("SwapChain should exist");

        // 2. Тестируем Dx11StateGuard: сохранение и восстановление вьюпорта
        unsafe {
            let context = &renderer.device_ctx.context;
            let original_vp = D3D11_VIEWPORT {
                TopLeftX: 12.0,
                TopLeftY: 34.0,
                Width: 200.0,
                Height: 150.0,
                MinDepth: 0.1,
                MaxDepth: 0.9,
            };
            context.RSSetViewports(Some(&[original_vp]));

            {
                // Захватываем состояние
                let guard = Dx11StateGuard::capture(context);

                // Изменяем вьюпорт на другой
                let altered_vp = D3D11_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: 800.0,
                    Height: 600.0,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                context.RSSetViewports(Some(&[altered_vp]));

                // Проверяем, что вьюпорт действительно изменился
                let mut check_vp = [D3D11_VIEWPORT::default(); 1];
                let mut count = 1u32;
                context.RSGetViewports(&mut count, Some(check_vp.as_mut_ptr()));
                assert_eq!(check_vp[0].Width, 800.0);

                // При выходе из блока guard сработает drop и вызовет restore
                drop(guard);
            }

            // Проверяем, что исходный вьюпорт полностью восстановился!
            let mut restored_vp = [D3D11_VIEWPORT::default(); 1];
            let mut count = 1u32;
            context.RSGetViewports(&mut count, Some(restored_vp.as_mut_ptr()));
            assert_eq!(restored_vp[0].TopLeftX, 12.0);
            assert_eq!(restored_vp[0].TopLeftY, 34.0);
            assert_eq!(restored_vp[0].Width, 200.0);
            assert_eq!(restored_vp[0].Height, 150.0);
        }

        // 3. Тестируем render_to_swap_chain (как в Present хуке)
        let mut dl = DrawList::new();
        dl.add_rect(DrawRect::new(20.0, 20.0, 150.0, 60.0), 4.0, Some(Color::rgba(0.2, 0.4, 0.8, 1.0)), None, 0.0);
        dl.add_text("Overlay Menu", DrawRect::new(25.0, 25.0, 140.0, 30.0), None, 14.0, Color::WHITE, None, false, false);
        renderer.compile_draw_list_to_mesh(&dl);

        let res = unsafe { renderer.render_to_swap_chain(&swap_chain) };
        assert!(res.is_ok(), "render_to_swap_chain failed: {:?}", res);

        // 4. Тестируем сброс RenderTargetView перед ResizeBuffers
        renderer.release_render_target();
        assert!(renderer.device_ctx.render_target_view.is_none());

        // 5. Повторный вызов render_to_swap_chain должен автоматически пересоздать RTV
        let res2 = unsafe { renderer.render_to_swap_chain(&swap_chain) };
        assert!(res2.is_ok(), "render_to_swap_chain after release failed: {:?}", res2);
        assert!(renderer.device_ctx.render_target_view.is_some());

        // 6. Тестируем инициализацию рендерера напрямую из SwapChain: Win32Dx11Renderer::from_swap_chain
        let overlay_renderer = unsafe { Win32Dx11Renderer::from_swap_chain(&swap_chain, &assets) };
        assert!(overlay_renderer.is_ok(), "from_swap_chain failed: {:?}", overlay_renderer.err());
    }

    #[test]
    #[cfg(windows)]
    fn test_native_dx11_init_and_render() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        let assets = AssetManager::new();
        let hinstance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name = windows::core::w!("NativeDx11TestClass");
        unsafe extern "system" fn dummy_wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class); }
        let hwnd = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::w!("Native DX11 Test"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 400, 300,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance.0)), None,
            ).unwrap()
        };

        let mut renderer = match unsafe { NativeDx11Renderer::new_for_hwnd(hwnd, 400, 300, &assets) } {
            Ok(r) => r,
            Err(e) => {
                println!("Native D3D11 device not available on this runner: {:?}", e);
                return;
            }
        };

        let mut dl = DrawList::new();
        dl.add_rect(DrawRect::new(10.0, 10.0, 100.0, 50.0), 4.0, Some(Color::rgba(0.2, 0.4, 0.8, 1.0)), Some(Color::WHITE), 1.0);
        dl.add_circle(DrawVec2::new(150.0, 50.0), 20.0, Some(Color::RED), None, 0.0);
        dl.add_line(DrawVec2::new(10.0, 80.0), DrawVec2::new(200.0, 80.0), Color::GREEN, 2.0);
        dl.add_text("Native C++ DX11", DrawRect::new(10.0, 90.0, 150.0, 25.0), None, 14.0, Color::WHITE, None, false, false);
        renderer.compile_draw_list_to_mesh(&dl);

        let res = unsafe { renderer.render(400.0, 300.0, Some(Color::rgba(0.05, 0.05, 0.05, 1.0))) };
        assert!(res.is_ok(), "Native DX11 render failed: {:?}", res);

        let resize_res = unsafe { renderer.resize(500, 400) };
        assert!(resize_res.is_ok(), "Native DX11 resize failed: {:?}", resize_res);

        // Test dynamic texture creation and destruction
        let dummy_pixels = [255u8; 16]; // 2x2 RGBA
        let tex = renderer.create_texture(&dummy_pixels, 2, 2);
        assert!(!tex.is_null(), "Native DX11 texture creation failed");
        renderer.destroy_texture(tex);
    }

    #[test]
    #[cfg(windows)]
    fn test_native_dx11_with_main_lua() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        let assets = AssetManager::new();
        assets.add_search_dir(".");
        assets.add_search_dir("scripts");
        let custom_registry = CustomElementRegistry::new();
        let mut gui = GuiContext::with_custom(assets.clone(), custom_registry).unwrap();
        let main_script = assets.load_text("scripts/main.lua").expect("scripts/main.lua not found");
        gui.script_engine.load_script(&main_script).unwrap();
        let updated = gui.update(&json!({}), 1000.0, 720.0);
        println!("GUI updated: {}, draw list commands: {}", updated, gui.current_draw_list.commands.len());
        for (i, cmd) in gui.current_draw_list.commands.iter().enumerate() {
            println!("CMD {}: {:?}", i, cmd);
        }
        assert!(!gui.current_draw_list.commands.is_empty(), "Draw list is empty!");

        let hinstance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name = windows::core::w!("NativeDx11MainLuaClass");
        unsafe extern "system" fn dummy_wnd_proc2(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc2),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class); }
        let hwnd = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::w!("Test Window"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 1000, 720,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance.0)), None,
            ).unwrap()
        };
        let mut renderer = unsafe { NativeDx11Renderer::new_for_hwnd(hwnd, 1000, 720, &assets) }.unwrap();
        renderer.compile_draw_list_to_mesh(&gui.current_draw_list);
        println!("Vertices: {}, Indices: {}, Draw calls: {}", renderer.mesh.vertices.len(), renderer.mesh.indices.len(), renderer.mesh.draw_calls.len());
        for (i, call) in renderer.mesh.draw_calls.iter().enumerate() {
            println!("Call {}: indices={}, offset={}, clip={:?}, tex={}", i, call.index_count, call.index_offset, call.clip_rect, call.texture_id);
        }
        let res = unsafe { renderer.render(1000.0, 720.0, Some(Color::rgba(0.06, 0.07, 0.09, 1.0))) };
        println!("Render result: {:?}", res);
        assert!(res.is_ok());

        // Test NativeDx12Renderer with the same GUI
        let hinstance2 = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name2 = windows::core::w!("NativeDx12MainLuaClass");
        unsafe extern "system" fn dummy_wnd_proc3(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class2 = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc3),
            hInstance: hinstance2.into(),
            lpszClassName: class_name2,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class2); }
        let hwnd2 = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name2,
                windows::core::w!("Test Window 2"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 1000, 720,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance2.0)), None,
            ).unwrap()
        };
        let mut native_dx12 = unsafe { NativeDx12Renderer::new_for_hwnd(hwnd2, 1000, 720, &assets) }.unwrap();
        native_dx12.compile_draw_list_to_mesh(&gui.current_draw_list);
        println!("Native DX12 Vertices: {}, Indices: {}, Draw calls: {}", native_dx12.mesh.vertices.len(), native_dx12.mesh.indices.len(), native_dx12.mesh.draw_calls.len());
        let dx12_res = unsafe { native_dx12.render(1000.0, 720.0, Some(Color::rgba(0.06, 0.07, 0.09, 1.0))) };
        assert!(dx12_res.is_ok());
    }

    #[test]
    #[cfg(windows)]
    fn test_native_dx12_init_and_render() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        let assets = AssetManager::new();
        let hinstance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name = windows::core::w!("NativeDx12TestClass");
        unsafe extern "system" fn dummy_wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class); }
        let hwnd = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::w!("Native DX12 Test"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 400, 300,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance.0)), None,
            ).unwrap()
        };

        let mut renderer = match unsafe { NativeDx12Renderer::new_for_hwnd(hwnd, 400, 300, &assets) } {
            Ok(r) => r,
            Err(e) => {
                println!("Native D3D12 device not available on this runner: {:?}", e);
                return;
            }
        };

        let mut dl = DrawList::new();
        dl.add_rect(DrawRect::new(10.0, 10.0, 100.0, 50.0), 4.0, Some(Color::rgba(0.2, 0.4, 0.8, 1.0)), Some(Color::WHITE), 1.0);
        dl.add_circle(DrawVec2::new(150.0, 50.0), 20.0, Some(Color::RED), None, 0.0);
        dl.add_line(DrawVec2::new(10.0, 80.0), DrawVec2::new(200.0, 80.0), Color::GREEN, 2.0);
        dl.add_text("Native C++ DX12", DrawRect::new(10.0, 90.0, 150.0, 25.0), None, 14.0, Color::WHITE, None, false, false);
        renderer.compile_draw_list_to_mesh(&dl);

        let res = unsafe { renderer.render(400.0, 300.0, Some(Color::rgba(0.05, 0.05, 0.05, 1.0))) };
        assert!(res.is_ok(), "Native DX12 render failed: {:?}", res);

        let resize_res = unsafe { renderer.resize(500, 400) };
        assert!(resize_res.is_ok(), "Native DX12 resize failed: {:?}", resize_res);

        // Test dynamic texture creation and destruction
        let dummy_pixels = [255u8; 16]; // 2x2 RGBA
        let tex_id = renderer.create_texture(&dummy_pixels, 2, 2);
        assert_ne!(tex_id, 0, "Native DX12 texture creation failed");
        renderer.destroy_texture(tex_id);
    }

    #[test]
    #[cfg(windows)]
    fn test_vulkan_init_and_render_frame() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        let assets = AssetManager::new();
        let hinstance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name = windows::core::w!("VkTestClass");
        unsafe extern "system" fn dummy_wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class); }
        let hwnd = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::w!("VkTest"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 400, 300,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance.0)), None,
            ).unwrap()
        };

        match unsafe { Win32VulkanRenderer::new_for_hwnd(hwnd, 400, 300, &assets) } {
            Ok(mut renderer) => {
                println!("Win32VulkanRenderer initialized successfully!");
                let mut dl = DrawList::new();
                dl.add_rect(DrawRect::new(10.0, 10.0, 100.0, 50.0), 0.0, Some(Color::RED), None, 0.0);
                dl.add_text("Hello Vulkan", DrawRect::new(15.0, 15.0, 90.0, 30.0), None, 14.0, Color::WHITE, None, false, false);
                renderer.compile_draw_list_to_mesh(&dl);
                let res = unsafe { renderer.render(400.0, 300.0, Some(Color::BLACK)) };
                match res {
                    Ok(_) => println!("Vulkan frame rendered successfully!"),
                    Err(e) => panic!("Vulkan render error: {:?}", e),
                }

                // Тестируем рендеринг оверлея перед vkQueuePresentKHR
                let overlay_res = unsafe { renderer.render_to_queue_present(0, &[]) };
                match overlay_res {
                    Ok(sem) => {
                        println!("Vulkan overlay rendered successfully, finished sem: {:?}", sem);
                        assert_ne!(sem, ash::vk::Semaphore::null());
                    }
                    Err(e) => panic!("Vulkan overlay render error: {:?}", e),
                }
            }
            Err(e) => {
                println!("Vulkan not supported on this system or driver: {:?}", e);
            }
        }
    }

    #[test]
    #[cfg(windows)]
    fn test_dx12_pipeline_init() {
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};

        let mut device_opt: Option<ID3D12Device> = None;
        let res = unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device_opt) };
        if res.is_err() {
            println!("D3D12 not supported on this adapter/driver, skipping");
            return;
        }
        let _device = device_opt.unwrap();
        println!("D3D12 device created successfully!");

        // Test root signature and PSO creation
        let assets = AssetManager::new();
        // Create invisible test window
        let hinstance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()).unwrap() };
        let class_name = windows::core::w!("Dx12TestClass");
        unsafe extern "system" fn dummy_wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, w, l) }
        }
        let wnd_class = windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW {
            cbSize: std::mem::size_of::<windows::Win32::UI::WindowsAndMessaging::WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dummy_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassExW(&wnd_class); }
        let hwnd = unsafe {
            windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::w!("Dx12Test"),
                windows::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0, 0, 100, 100,
                None, None, Some(windows::Win32::Foundation::HINSTANCE(hinstance.0)), None,
            ).unwrap()
        };

        match unsafe { Win32Dx12Renderer::new_for_hwnd(hwnd, 100, 100, &assets) } {
            Ok(mut renderer) => {
                println!("Win32Dx12Renderer initialized successfully!");
                let swap_chain = renderer.device_ctx.swap_chain.clone().expect("SwapChain should exist");
                let _command_queue = renderer.device_ctx.command_queue.clone();

                // Тестируем render_to_swap_chain
                let mut dl = DrawList::new();
                dl.add_rect(DrawRect::new(5.0, 5.0, 40.0, 20.0), 0.0, Some(Color::rgba(0.2, 0.5, 0.8, 1.0)), None, 0.0);
                renderer.compile_draw_list_to_mesh(&dl);

                let res = unsafe { renderer.render_to_swap_chain(&swap_chain) };
                assert!(res.is_ok(), "DX12 render_to_swap_chain failed: {:?}", res);

                // Тестируем сброс render targets перед ResizeBuffers
                renderer.release_render_targets();
                assert!(renderer.device_ctx.render_targets[0].is_none());

                // Повторный вызов должен пересоздать RTV
                let res2 = unsafe { renderer.render_to_swap_chain(&swap_chain) };
                assert!(res2.is_ok(), "DX12 render_to_swap_chain after release failed: {:?}", res2);
                assert!(renderer.device_ctx.render_targets[0].is_some());

                // Тестируем обычный render и последующий resize
                let render_res = unsafe { renderer.render(100.0, 100.0, Some(Color::rgba(0.1, 0.1, 0.1, 1.0))) };
                assert!(render_res.is_ok(), "renderer.render failed: {:?}", render_res);

                let resize_res = unsafe { renderer.resize(200, 200) };
                assert!(resize_res.is_ok(), "renderer.resize failed: {:?}", resize_res);
            }
            Err(e) => panic!("Win32Dx12Renderer error: {:?}", e),
        }
    }

    #[test]
    fn test_lua_window_flags_and_resizing() {
        let assets = AssetManager::new();
        let mut gui = GuiContext::new(assets).expect("Failed to create GuiContext");

        // 1. Окно с флагом NoResize
        let script_no_resize = r#"
            function render()
                return ui.Window {
                    id = "fixed_window",
                    flags = ui.WindowFlags.NoResize,
                    x = 10,
                    y = 10,
                    children = {
                        ui.Text { text = "Fixed size window" }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script_no_resize).expect("Load script failed");
        gui.update(&json!({}), 800.0, 600.0);

        let tree = gui.current_tree.as_ref().unwrap();
        assert!(!tree.is_resizable(), "Window with NoResize flag must not be resizable");
        assert!(tree.is_draggable(), "Window without NoMove flag must remain draggable");

        // Проверяем, что курсор на границе не становится стрелкой ресайза
        let cursor_at_edge = gui.input.resolve_cursor(tree, &gui.layouts, 11.0, 11.0);
        assert_ne!(cursor_at_edge, PointerShape::SizeNWSE, "NoResize window must not show resize cursor");

        // 2. Окно с флагом NoMove
        let script_no_move = r#"
            function render()
                return ui.Window {
                    id = "immobile_window",
                    flags = ui.WindowFlags.NoMove,
                    resizable = true,
                    x = 20,
                    y = 20,
                    children = {
                        ui.Text { text = "Immobile window" }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script_no_move).expect("Load script failed");
        gui.update(&json!({}), 800.0, 600.0);

        let tree2 = gui.current_tree.as_ref().unwrap();
        assert!(tree2.is_resizable(), "Window with resizable=true must be resizable");
        assert!(!tree2.is_draggable(), "Window with NoMove flag must not be draggable");

        // 3. Окно с разрешенным ресайзингом
        let script_resizable = r#"
            function render()
                return ui.Window {
                    id = "scalable_window",
                    resizable = true,
                    on_resize = "on_window_resized",
                    x = 50,
                    y = 50,
                    children = {
                        ui.Text { text = "Scalable window" }
                    }
                }
            end
        "#;
        gui.script_engine.load_script(script_resizable).expect("Load script failed");
        gui.update(&json!({}), 800.0, 600.0);

        let tree3 = gui.current_tree.as_ref().unwrap();
        assert!(tree3.is_resizable(), "Resizable window must return true for is_resizable");

        // Проверяем, что клик по правому нижнему краю инициирует ResizeStart и CaptureMouse
        let layout = gui.layouts.get(&tree3.id).unwrap();
        let hit = gui.input.handle_mouse_down(layout.x + layout.width - 2.0, layout.y + layout.height - 2.0, tree3, &gui.layouts);
        assert!(gui.input.drag.is_dragging(), "Click on corner of resizable window must activate drag state");
        assert!(hit.iter().any(|a| matches!(a, UiAction::CaptureMouse)), "Resize start must request CaptureMouse");

        // Движение мыши во время активного ресайза инициирует событие и Repaint
        let move_actions = gui.input.handle_mouse_move(layout.x + layout.width + 10.0, layout.y + layout.height + 10.0, &gui.layouts);
        let has_resize_event = move_actions.iter().any(|a| matches!(a, UiAction::TriggerEvent { event, .. } if event == "on_window_resized"));
        assert!(has_resize_event, "Mouse move during resize drag must emit on_resize event");

        let has_repaint = move_actions.iter().any(|a| matches!(a, UiAction::Repaint));
        assert!(has_repaint, "Resize move action must trigger Repaint");
    }
}
