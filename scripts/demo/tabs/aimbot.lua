-- crates/lua-gui/scripts/demo/tabs/aimbot.lua
-- Вкладка Aimbot / Combat в графитово-коралловом стиле

local AimbotTab = {}

function AimbotTab.render(state)
    return ui.Container {
        id = "tab_aimbot_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            -- Заголовок секции
            ui.Container {
                id = "sec_aim_hdr",
                flex_direction = "Row",
                gap = 6.0,
                children = {
                    ui.Text {
                        id = "sec_aim_title",
                        class = "section-title",
                        text = "TARGETING & COMBAT CONFIG"
                    }
                }
            },

            ui.Checkbox {
                id = "chk_aim_enable",
                label = "Master Aimbot Active",
                checked = state.aim_enabled,
                on_change = "toggle_aim_enabled"
            },

            ui.Checkbox {
                id = "chk_aim_silent",
                label = "Silent Aim (Direct Angle Injection)",
                checked = state.aim_silent,
                on_change = "toggle_aim_silent"
            },

            ui.Checkbox {
                id = "chk_aim_fov",
                label = "Draw FOV Targeting Ring",
                checked = state.aim_draw_fov,
                on_change = "toggle_aim_fov"
            },

            ui.Checkbox {
                id = "chk_aim_visible",
                label = "Visible Check (Raycast / LineOfSight)",
                checked = state.aim_visible_only,
                on_change = "toggle_aim_visible"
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
                label = "Aim Smoothing Factor",
                min = 1.0,
                max = 20.0,
                value = state.aim_smooth,
                on_change = "change_aim_smooth"
            },

            ui.Slider {
                id = "sld_aim_rcs",
                label = "Recoil Control System (RCS %)",
                min = 0.0,
                max = 100.0,
                value = state.aim_rcs,
                on_change = "change_aim_rcs"
            },

            ui.Button {
                id = "btn_calibrate_recoil",
                class = "btn-primary",
                label = "Auto-Calibrate Weapon Recoil Compensation",
                on_click = "calibrate_recoil"
            }
        }
    }
end

return AimbotTab
