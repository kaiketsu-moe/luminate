use luminate::{LayoutEngine, ScriptEngine};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Lua GUI Engine Basic Self-Contained Demo ===");

    // Базовый пример не зависит от внешних относительных путей:
    // скрипт выполняется напрямую из строкового литерала или встроенных ресурсов.
    let script_engine = ScriptEngine::new()?;

    script_engine.register_command("calculate_stats", |payload| {
        let items = payload["items"].as_i64().unwrap_or(10);
        let result = items * 42;
        println!("[Rust Core] Native computation: items={}, result={}", items, result);
        Ok(json!({ "computed_value": result, "status": "ok" }))
    });

    let lua_code = r#"
        local state = {
            click_count = 0,
            calculated_result = 0
        }

        function render(props)
            return ui.Window {
                id = "main_window",
                width = 320.0,
                height = 200.0,
                padding = 16.0,
                gap = 10.0,
                children = {
                    ui.Text {
                        id = "header_title",
                        text = "Self-Contained Basic Example",
                        font_size = 16.0
                    },
                    ui.Checkbox {
                        id = "chk_demo",
                        label = "Native Checkbox",
                        checked = true
                    },
                    ui.Slider {
                        id = "sld_demo",
                        label = "Native Slider",
                        min = 0.0,
                        max = 100.0,
                        value = 65.0
                    },
                    ui.Button {
                        id = "btn_calc",
                        label = "Invoke Rust Command",
                        on_click = "on_heavy_click"
                    }
                }
            }
        end

        function on_heavy_click()
            state.click_count = state.click_count + 1
            local res = engine.invoke("calculate_stats", { items = state.click_count })
            state.calculated_result = res.computed_value
        end
    "#;

    script_engine.load_script(lua_code)?;

    let tree = script_engine.render_tree(&json!({}))?;
    println!("Built UI Tree: root id = '{}', children count = {}", tree.id, tree.children.len());

    let mut layout_engine = LayoutEngine::new();
    layout_engine.compute(&tree, 800.0, 600.0)?;

    for (node_id, computed) in layout_engine.layouts() {
        println!("Layout [{}]: x={:.1}, y={:.1}, w={:.1}, h={:.1}", 
            node_id, computed.x, computed.y, computed.width, computed.height
        );
    }

    println!("\n--- Simulating User Click ---");
    script_engine.trigger_event("on_heavy_click", &json!({}))?;

    let updated_tree = script_engine.render_tree(&json!({}))?;
    layout_engine.compute(&updated_tree, 800.0, 600.0)?;
    println!("Updated Layout computed successfully. All checks passed!");

    Ok(())
}
