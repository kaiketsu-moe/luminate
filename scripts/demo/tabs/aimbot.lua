-- crates/lua-gui/scripts/demo/tabs/aimbot.lua
local AimbotTab = {}

function AimbotTab.render(state)
    return ui.Container {
        id = "tab_aimbot_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            ui.Text {
                id = "sec_aim_title",
                text = "TARGETING & COMBAT",
                font_size = 11.0,
                color = { r = 0.3, g = 0.75, b = 1.0, a = 1.0 }
            },

            ui.Checkbox {
                id = "chk_aim_enable",
                label = "Master Aimbot Active",
                checked = state.aim_enabled,
                on_change = "toggle_aim_enabled"
            },

            ui.Checkbox {
                id = "chk_aim_fov",
                label = "Draw FOV Circle",
                checked = state.aim_draw_fov,
                on_change = "toggle_aim_fov"
            },

            ui.Slider {
                id = "sld_aim_fov",
                label = "Aimbot Field Of View (deg)",
                min = 5.0,
                max = 180.0,
                value = state.aim_fov,
                on_change = "change_aim_fov"
            },

            ui.Slider {
                id = "sld_aim_smooth",
                label = "Smooth Factor",
                min = 1.0,
                max = 20.0,
                value = state.aim_smooth,
                on_change = "change_aim_smooth"
            },

            ui.Button {
                id = "btn_calibrate_recoil",
                class = "btn-primary",
                label = "Auto-Calibrate Recoil Compensation",
                on_click = "calibrate_recoil"
            }
        }
    }
end

return AimbotTab
