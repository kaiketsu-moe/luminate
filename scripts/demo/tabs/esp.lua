-- crates/lua-gui/scripts/demo/tabs/esp.lua
-- Вкладка Visuals (ESP) в графитово-коралловом стиле

local EspTab = {}

function EspTab.render(state)
    return ui.Container {
        id = "tab_esp_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            -- Заголовок секции
            ui.Container {
                id = "sec_esp_hdr",
                flex_direction = "Row",
                gap = 6.0,
                children = {
                    ui.Text {
                        id = "sec_esp_title",
                        class = "section-title",
                        text = "VISUALS & ENTITY ESP"
                    }
                }
            },

            -- Чекбоксы отображения
            ui.Checkbox {
                id = "chk_box",
                label = "2D Bounding Box (Enemies)",
                checked = state.esp_box,
                on_change = "toggle_esp_box"
            },

            ui.Checkbox {
                id = "chk_skeleton",
                label = "Skeleton Bone Mesh",
                checked = state.esp_skeleton,
                on_change = "toggle_esp_skeleton"
            },

            ui.Checkbox {
                id = "chk_lines",
                label = "Snaplines (Crosshair to target)",
                checked = state.esp_lines,
                on_change = "toggle_esp_lines"
            },

            ui.Checkbox {
                id = "chk_info",
                label = "Display Name & Distance Tags",
                checked = state.esp_info,
                on_change = "toggle_esp_info"
            },

            ui.Checkbox {
                id = "chk_health",
                label = "Health & Armor Status Bar",
                checked = state.esp_health,
                on_change = "toggle_esp_health"
            },

            ui.Checkbox {
                id = "chk_team",
                label = "Filter Friendly Teammates",
                checked = state.filter_team,
                on_change = "toggle_filter_team"
            },

            -- ColorPicker с независимыми координатами popup_x и popup_y
            ui.ColorPicker {
                id = "cp_esp_color",
                label = "ESP Accent Highlight Color",
                color = state.esp_color,
                is_open = state.cp_esp_open,
                popup_x = state.cp_x,
                popup_y = state.cp_y,
                on_change = "change_esp_color",
                on_toggle = "toggle_esp_color_picker"
            },

            -- Слайдер дистанции
            ui.Slider {
                id = "sld_max_dist",
                label = "Max Render Distance (m)",
                min = 10.0,
                max = 500.0,
                value = state.esp_distance,
                on_change = "change_esp_distance"
            }
        }
    }
end

return EspTab
