-- crates/lua-gui/scripts/main.lua
-- ГЛАВНАЯ ТОЧКА ВХОДА (ENTRYPOINT) ДЛЯ LUA GUI
-- Стиль: Графитовый минимализм + Мягкий кораллово-розовый акцент (Graphite & Coral Pink)

local styles = engine.require_asset("scripts/styles/global.lua")
ui.load_styles(styles)

-- Подключаем модули табов
local esp_tab = engine.require_asset("scripts/demo/tabs/esp.lua")
local aimbot_tab = engine.require_asset("scripts/demo/tabs/aimbot.lua")
local misc_tab = engine.require_asset("scripts/demo/tabs/misc.lua")
local settings_tab = engine.require_asset("scripts/demo/tabs/settings.lua")

-- Единое состояние интерфейса (State)
state = {
    active_tab = "esp",

    -- Позиция основного окна
    menu_x = 40.0,
    menu_y = 40.0,

    -- Позиция модального ColorPicker
    cp_x = nil,
    cp_y = nil,
    cp_esp_open = false,

    -- ESP settings (с акцентным коралловым цветом по умолчанию)
    esp_box = true,
    esp_skeleton = true,
    esp_lines = false,
    esp_info = true,
    esp_health = true,
    esp_distance = 150.0,
    esp_color = { r = 0.941, g = 0.443, b = 0.522, a = 1.0 }, -- Мягкий коралловый (#f07185)
    filter_team = true,

    -- Aimbot settings
    aim_enabled = false,
    aim_silent = false,
    aim_draw_fov = true,
    aim_visible_only = true,
    aim_fov = 35.0,
    aim_smooth = 6.0,
    aim_rcs = 75.0,

    -- Misc settings
    misc_bhop = true,
    misc_strafe = true,
    misc_thirdperson = false,
    fps = 144,
    ping = 12,

    -- Settings & Config
    cfg_streamproof = false,
    cfg_watermark = true,
    cfg_antiscreenshot = true,
}

-- Перемещение основного меню
function move_window(payload)
    if payload and payload.dx and payload.dy then
        state.menu_x = math.max(0.0, state.menu_x + payload.dx)
        state.menu_y = math.max(0.0, state.menu_y + payload.dy)
    end
end

-- Перемещение ColorPicker
function move_color_picker(payload)
    if payload and payload.dx and payload.dy then
        local cur_x = state.cp_x or 240.0
        local cur_y = state.cp_y or 120.0
        state.cp_x = math.max(0.0, cur_x + payload.dx)
        state.cp_y = math.max(0.0, cur_y + payload.dy)
    end
end

-- Главная функция рендеринга
function render(props)
    local function tab_style(tab_id)
        if state.active_tab == tab_id then
            -- Мягкий коралловый активный таб
            return { r = 0.941, g = 0.443, b = 0.522, a = 1.0 }
        else
            -- Графитовый неактивный таб
            return { r = 0.114, g = 0.118, b = 0.137, a = 1.0 }
        end
    end

    local content_view = nil
    if state.active_tab == "esp" then
        content_view = esp_tab.render(state)
    elseif state.active_tab == "aimbot" then
        content_view = aimbot_tab.render(state)
    elseif state.active_tab == "misc" then
        content_view = misc_tab.render(state)
    elseif state.active_tab == "settings" then
        content_view = settings_tab.render(state)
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
                width = 580.0,
                height = 490.0,
                children = {
                    -- Шапка меню с перетаскиванием
                    ui.Container {
                        id = "header_bar",
                        class = "header",
                        draggable = true,
                        children = {
                            ui.Container {
                                id = "brand_block",
                                flex_direction = "Row",
                                gap = 8.0,
                                children = {
                                    ui.Text {
                                        id = "app_title",
                                        class = "title",
                                        text = "✦ RIDE MAGIC"
                                    },
                                    ui.Text {
                                        id = "app_sub",
                                        class = "subtitle",
                                        text = "v2.4.0 • GRAPHITE & CORAL"
                                    }
                                }
                            }
                        }
                    },

                    -- Навигация по вкладкам (минималистичные графитово-коралловые кнопки)
                    ui.Container {
                        id = "tab_navigation",
                        flex_direction = "Row",
                        gap = 6.0,
                        children = {
                            ui.Button {
                                id = "btn_tab_esp",
                                label = "Visuals",
                                bg = tab_style("esp"),
                                on_click = "set_tab_esp"
                            },
                            ui.Button {
                                id = "btn_tab_aimbot",
                                label = "Aimbot",
                                bg = tab_style("aimbot"),
                                on_click = "set_tab_aimbot"
                            },
                            ui.Button {
                                id = "btn_tab_misc",
                                label = "Movement & Misc",
                                bg = tab_style("misc"),
                                on_click = "set_tab_misc"
                            },
                            ui.Button {
                                id = "btn_tab_settings",
                                label = "Settings",
                                bg = tab_style("settings"),
                                on_click = "set_tab_settings"
                            }
                        }
                    },

                    -- Основная область контента
                    ui.Container {
                        id = "tab_content_area",
                        class = "card",
                        children = { content_view }
                    },

                    -- Футер со статусной строкой
                    ui.Container {
                        id = "footer_bar",
                        flex_direction = "Row",
                        gap = 12.0,
                        children = {
                            ui.Text {
                                id = "status_mode",
                                class = "text-muted",
                                text = "Ride Magic Engine | Minimalist Graphite & Coral | Toggle: [INSERT]"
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
function set_tab_settings() state.active_tab = "settings" end

-- Обработчики чекбоксов ESP
function toggle_esp_box() state.esp_box = not state.esp_box end
function toggle_esp_skeleton() state.esp_skeleton = not state.esp_skeleton end
function toggle_esp_lines() state.esp_lines = not state.esp_lines end
function toggle_esp_info() state.esp_info = not state.esp_info end
function toggle_esp_health() state.esp_health = not state.esp_health end
function toggle_filter_team() state.filter_team = not state.filter_team end

-- Обработчики чекбоксов Aimbot
function toggle_aim_enabled() state.aim_enabled = not state.aim_enabled end
function toggle_aim_silent() state.aim_silent = not state.aim_silent end
function toggle_aim_fov() state.aim_draw_fov = not state.aim_draw_fov end
function toggle_aim_visible() state.aim_visible_only = not state.aim_visible_only end

-- Обработчики чекбоксов Misc & Settings
function toggle_misc_bhop() state.misc_bhop = not state.misc_bhop end
function toggle_misc_strafe() state.misc_strafe = not state.misc_strafe end
function toggle_misc_thirdperson() state.misc_thirdperson = not state.misc_thirdperson end
function toggle_streamproof() state.cfg_streamproof = not state.cfg_streamproof end
function toggle_watermark() state.cfg_watermark = not state.cfg_watermark end
function toggle_antiscreenshot() state.cfg_antiscreenshot = not state.cfg_antiscreenshot end

-- Обработчики слайдеров
function change_esp_distance(val) state.esp_distance = val end
function change_aim_fov(val) state.aim_fov = val end
function change_aim_smooth(val) state.aim_smooth = val end
function change_aim_rcs(val) state.aim_rcs = val end

-- Обработчики ColorPicker
function toggle_esp_color_picker()
    state.cp_esp_open = not state.cp_esp_open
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

-- Дополнительные системные действия
function calibrate_recoil()
    print("[Lua] Calibrating recoil compensation via Rust IPC...")
    engine.invoke("calibrate_recoil", {})
end

function save_config()
    print("[Lua] Preset 'Coral.cfg' saved successfully.")
end

function load_config()
    print("[Lua] Preset 'Coral.cfg' loaded successfully.")
end

function unload_cheat()
    print("[Lua] Safe unloading cheat hook...")
end
