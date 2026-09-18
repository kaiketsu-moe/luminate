-- crates/lua-gui/scripts/main.lua
-- ГЛАВНАЯ ТОЧКА ВХОДА (ENTRYPOINT) ДЛЯ LUA GUI
-- Отсюда загружаются стили, дочерние модули вкладок и собирается рабочий экран

local styles = engine.require_asset("scripts/styles/global.lua")
ui.load_styles(styles)

-- Подключаем модули табов
local esp_tab = engine.require_asset("scripts/demo/tabs/esp.lua")
local aimbot_tab = engine.require_asset("scripts/demo/tabs/aimbot.lua")
local misc_tab = engine.require_asset("scripts/demo/tabs/misc.lua")

-- Единое состояние интерфейса (State)
state = {
    active_tab = "esp",

    -- Позиция основного окна
    menu_x = 40.0,
    menu_y = 40.0,

    -- Позиция модального ColorPicker (отдельная независимая позиция!)
    cp_x = nil,
    cp_y = nil,
    cp_esp_open = false,

    -- ESP settings
    esp_box = true,
    esp_lines = false,
    esp_distance = 150.0,
    esp_color = { r = 0.2, g = 0.8, b = 0.4, a = 1.0 },
    filter_team = true,

    -- Aimbot settings
    aim_enabled = false,
    aim_draw_fov = true,
    aim_fov = 45.0,
    aim_smooth = 5.0,

    -- Misc settings
    misc_bhop = true,
    fps = 60,
}

-- Перемещение только основного меню
function move_window(payload)
    if payload and payload.dx and payload.dy then
        state.menu_x = math.max(0.0, state.menu_x + payload.dx)
        state.menu_y = math.max(0.0, state.menu_y + payload.dy)
    end
end

-- Перемещение ТОЛЬКО модального ColorPicker (независимо от главного окна!)
function move_color_picker(payload)
    if payload and payload.dx and payload.dy then
        local cur_x = state.cp_x or 240.0
        local cur_y = state.cp_y or 120.0
        state.cp_x = math.max(0.0, cur_x + payload.dx)
        state.cp_y = math.max(0.0, cur_y + payload.dy)
    end
end

-- Главная функция рендеринга (вызывается Rust-движком)
function render(props)
    local function tab_style(tab_id)
        if state.active_tab == tab_id then
            return { r = 0.25, g = 0.55, b = 0.95, a = 1.0 }
        else
            return { r = 0.18, g = 0.20, b = 0.23, a = 1.0 }
        end
    end

    local content_view = nil
    if state.active_tab == "esp" then
        content_view = esp_tab.render(state)
    elseif state.active_tab == "aimbot" then
        content_view = aimbot_tab.render(state)
    elseif state.active_tab == "misc" then
        content_view = misc_tab.render(state)
    end

    return ui.Container {
        id = "root_viewport",
        width = 800.0,
        height = 640.0,
        children = {
            ui.Window {
                id = "demo_menu_window",
                class = "window",
                x = state.menu_x,
                y = state.menu_y,
                width = 560.0,
                height = 460.0,
                children = {
                    -- Шапка меню с перетаскиванием
                    ui.Container {
                        id = "header_bar",
                        class = "header",
                        draggable = true,
                        children = {
                            ui.Text {
                                id = "app_title",
                                class = "title",
                                text = "ImGui Native Controls (Entrypoint: scripts/main.lua)"
                            }
                        }
                    },

                    -- Навигация по вкладкам
                    ui.Container {
                        id = "tab_navigation",
                        flex_direction = "Row",
                        gap = 6.0,
                        children = {
                            ui.Button {
                                id = "btn_tab_esp",
                                label = "Visuals (ESP)",
                                bg = tab_style("esp"),
                                on_click = "set_tab_esp"
                            },
                            ui.Button {
                                id = "btn_tab_aimbot",
                                label = "Aimbot / Combat",
                                bg = tab_style("aimbot"),
                                on_click = "set_tab_aimbot"
                            },
                            ui.Button {
                                id = "btn_tab_misc",
                                label = "Misc / Diagnostics",
                                bg = tab_style("misc"),
                                on_click = "set_tab_misc"
                            }
                        }
                    },

                    -- Основная область контента
                    ui.Container {
                        id = "tab_content_area",
                        class = "card",
                        children = { content_view }
                    },

                    -- Футер
                    ui.Container {
                        id = "footer_bar",
                        flex_direction = "Row",
                        gap = 12.0,
                        children = {
                            ui.Text {
                                id = "status_mode",
                                class = "text-muted",
                                text = "Clean Architecture: Standalone scripts in crates/lua-gui/scripts"
                            }
                        }
                    }
                }
            }
        }
    }
end

-- Обработчики переключения вкладок
function set_tab_esp() state.active_tab = "esp" end
function set_tab_aimbot() state.active_tab = "aimbot" end
function set_tab_misc() state.active_tab = "misc" end

-- Обработчики чекбоксов
function toggle_esp_box() state.esp_box = not state.esp_box end
function toggle_esp_lines() state.esp_lines = not state.esp_lines end
function toggle_filter_team() state.filter_team = not state.filter_team end
function toggle_aim_enabled() state.aim_enabled = not state.aim_enabled end
function toggle_aim_fov() state.aim_draw_fov = not state.aim_draw_fov end
function toggle_misc_bhop() state.misc_bhop = not state.misc_bhop end

-- Обработчики слайдеров
function change_esp_distance(val) state.esp_distance = val end
function change_aim_fov(val) state.aim_fov = val end
function change_aim_smooth(val) state.aim_smooth = val end

-- Обработчики ColorPicker
function toggle_esp_color_picker()
    state.cp_esp_open = not state.cp_esp_open
    -- Если открываем первый раз, инициализируем позицию рядом с кнопкой
    if state.cp_esp_open and state.cp_x == nil then
        state.cp_x = state.menu_x + 200.0
        state.cp_y = state.menu_y + 80.0
    end
end

function change_esp_color(payload)
    if payload and payload.r and payload.g and payload.b then
        state.esp_color = { r = payload.r, g = payload.g, b = payload.b, a = payload.a or 1.0 }
    end
end

function calibrate_recoil()
    print("[Lua] Calibrating recoil via Rust IPC...")
    engine.invoke("calibrate_recoil", {})
end
