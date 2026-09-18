-- crates/lua-gui/scripts/demo/tabs/misc.lua
-- Вкладка Misc / Diagnostics в графитово-коралловом стиле

local MiscTab = {}

function MiscTab.render(state)
    return ui.Container {
        id = "tab_misc_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            -- Заголовок секции
            ui.Container {
                id = "sec_misc_hdr",
                flex_direction = "Row",
                gap = 6.0,
                children = {
                    ui.Text {
                        id = "sec_misc_title",
                        class = "section-title",
                        text = "MOVEMENT & DIAGNOSTICS"
                    }
                }
            },

            ui.Checkbox {
                id = "chk_bhop",
                label = "Auto BunnyHop (Spacehold)",
                checked = state.misc_bhop,
                on_change = "toggle_misc_bhop"
            },

            ui.Checkbox {
                id = "chk_strafe",
                label = "Air Strafe Optimizer",
                checked = state.misc_strafe,
                on_change = "toggle_misc_strafe"
            },

            ui.Checkbox {
                id = "chk_thirdperson",
                label = "Thirdperson Camera Override",
                checked = state.misc_thirdperson,
                on_change = "toggle_misc_thirdperson"
            },

            -- Таблица сущностей / радара
            ui.Table {
                id = "entity_table",
                headers = { "Entity", "Type", "Range", "Status" },
                rows = {
                    { "#1024", "Player_Enemy", "42.5m", "VISIBLE" },
                    { "#1025", "Player_Teammate", "12.0m", "SAFE" },
                    { "#1088", "Vehicle_Bike", "85.2m", "IDLE" },
                }
            },

            -- Нативный FPS бейдж
            ui.Custom {
                id = "custom_badge",
                type_name = "fps_meter",
                height = 24.0,
                payload = { fps = state.fps or 144, ping = state.ping or 12 }
            }
        }
    }
end

return MiscTab
