-- crates/lua-gui/scripts/demo/tabs/esp.lua
local EspTab = {}

function EspTab.render(state)
    return ui.Container {
        id = "tab_esp_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            ui.Text {
                id = "sec_esp_title",
                text = "ENTITY ESP SETTINGS",
                font_size = 11.0,
                color = { r = 0.3, g = 0.75, b = 1.0, a = 1.0 }
            },

            ui.Checkbox {
                id = "chk_box",
                label = "2D Bounding Boxes",
                checked = state.esp_box,
                on_change = "toggle_esp_box"
            },

            ui.Checkbox {
                id = "chk_lines",
                label = "Snaplines (Foot to target)",
                checked = state.esp_lines,
                on_change = "toggle_esp_lines"
            },

            -- ColorPicker с независимыми координатами popup_x и popup_y
            ui.ColorPicker {
                id = "cp_esp_color",
                label = "ESP Bounding Box Color",
                color = state.esp_color,
                is_open = state.cp_esp_open,
                popup_x = state.cp_x,
                popup_y = state.cp_y,
                on_change = "change_esp_color",
                on_toggle = "toggle_esp_color_picker"
            },

            ui.Slider {
                id = "sld_max_dist",
                label = "Max Render Distance (m)",
                min = 10.0,
                max = 500.0,
                value = state.esp_distance,
                on_change = "change_esp_distance"
            },

            ui.Checkbox {
                id = "chk_team",
                label = "Filter Teammates",
                checked = state.filter_team,
                on_change = "toggle_filter_team"
            }
        }
    }
end

return EspTab
