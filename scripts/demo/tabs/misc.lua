-- crates/lua-gui/scripts/demo/tabs/misc.lua
local MiscTab = {}

function MiscTab.render(state)
    return ui.Container {
        id = "tab_misc_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            ui.Text {
                id = "sec_misc_title",
                text = "SYSTEM & DIAGNOSTICS",
                font_size = 11.0,
                color = { r = 0.3, g = 0.75, b = 1.0, a = 1.0 }
            },

            ui.Checkbox {
                id = "chk_bhop",
                label = "Auto BunnyHop",
                checked = state.misc_bhop,
                on_change = "toggle_misc_bhop"
            },

            ui.Table {
                id = "entity_table",
                headers = { "Entity ID", "Type", "Distance", "Status" },
                rows = {
                    { "#1024", "Player_Enemy", "42.5m", "VISIBLE" },
                    { "#1025", "Player_Teammate", "12.0m", "SAFE" },
                    { "#1088", "Vehicle_Bike", "85.2m", "IDLE" },
                }
            },

            ui.Custom {
                id = "custom_badge",
                type_name = "fps_meter",
                height = 28.0,
                payload = { fps = state.fps, ping = 15 }
            }
        }
    }
end

return MiscTab
