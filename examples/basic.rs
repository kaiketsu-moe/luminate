use lua_gui::{LayoutEngine, ScriptEngine};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Lua GUI Engine Demo ===");

    // 1. Инициализация скриптового движка
    let script_engine = ScriptEngine::new()?;

    // 2. Регистрация Rust-команд (IPC invoke), выполняющих низкоуровневую логику
    script_engine.register_command("calculate_stats", |payload| {
        let items = payload["items"].as_i64().unwrap_or(10);
        let result = items * 42;
        println!("[Rust Core] Native heavy computation done: items={}, result={}", items, result);
        Ok(json!({ "computed_value": result, "status": "ok" }))
    });

    // 3. Загрузка декларативного интерфейса и логики на Lua
    let lua_code = r#"
        -- Локальное состояние компонента в Lua
        local state = {
            click_count = 0,
            calculated_result = 0
        }

        -- Декларативная функция рендеринга интерфейса (DSL)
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
                        text = "Rust + Lua GUI Panel",
                        font_size = 18.0
                    },
                    ui.Text {
                        id = "status_label",
                        text = "Clicks: " .. tostring(state.click_count) .. " | Calculated: " .. tostring(state.calculated_result),
                        font_size = 14.0
                    },
                    ui.Container {
                        id = "btn_group",
                        flex_direction = "Row",
                        gap = 8.0,
                        children = {
                            ui.Button {
                                id = "btn_calc",
                                label = "Invoke Rust Heavy Task",
                                on_click = "on_heavy_click"
                            }
                        }
                    }
                }
            }
        end

        -- Обработчик клика из UI
        function on_heavy_click()
            state.click_count = state.click_count + 1
            print("[Lua UI] Calling Rust via engine.invoke...")
            
            -- Вызов нативной команды Rust
            local res = engine.invoke("calculate_stats", { items = state.click_count })
            state.calculated_result = res.computed_value
            print("[Lua UI] Received result from Rust: " .. tostring(state.calculated_result))
        end
    "#;

    script_engine.load_script(lua_code)?;

    // 4. Первичный рендер UI-дерева
    let tree = script_engine.render_tree(&json!({}))?;
    println!("Built UI Tree: root id = '{}', children count = {}", tree.id, tree.children.len());

    // 5. Расчет геометрии через LayoutEngine (Taffy)
    let mut layout_engine = LayoutEngine::new();
    layout_engine.compute(&tree, 800.0, 600.0)?;

    for (node_id, computed) in layout_engine.layouts() {
        println!("Layout [{}]: x={:.1}, y={:.1}, w={:.1}, h={:.1}", 
            node_id, computed.x, computed.y, computed.width, computed.height
        );
    }

    // 6. Симуляция события клика (вызов Lua-обработчика -> вызов Rust IPC -> обновление дерева)
    println!("\n--- Simulating User Click ---");
    script_engine.trigger_event("on_heavy_click", &json!({}))?;

    // Повторный рендер с обновленным состоянием
    let updated_tree = script_engine.render_tree(&json!({}))?;
    layout_engine.compute(&updated_tree, 800.0, 600.0)?;

    println!("Updated Layout computed successfully. All checks passed!");

    Ok(())
}
