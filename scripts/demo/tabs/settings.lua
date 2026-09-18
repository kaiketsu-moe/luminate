-- crates/lua-gui/scripts/demo/tabs/settings.lua
-- Вкладка Settings / Config в графитово-коралловом стиле

local SettingsTab = {}

function SettingsTab.render(state)
    return ui.Container {
        id = "tab_settings_view",
        flex_direction = "Column",
        gap = 8.0,
        children = {
            -- Заголовок секции
            ui.Container {
                id = "sec_settings_hdr",
                flex_direction = "Row",
                gap = 6.0,
                children = {
                    ui.Text {
                        id = "sec_settings_title",
                        class = "section-title",
                        text = "SYSTEM & PROFILE CONFIGURATION"
                    }
                }
            },

            ui.Checkbox {
                id = "chk_streamproof",
                label = "StreamProof Overlay (OBS / Discord Bypass)",
                checked = state.cfg_streamproof,
                on_change = "toggle_streamproof"
            },

            ui.Checkbox {
                id = "chk_watermark",
                label = "Minimalist Coral Watermark",
                checked = state.cfg_watermark,
                on_change = "toggle_watermark"
            },

            ui.Checkbox {
                id = "chk_antiscreenshot",
                label = "Anti-Screenshot Protection",
                checked = state.cfg_antiscreenshot,
                on_change = "toggle_antiscreenshot"
            },

            ui.Container {
                id = "config_btn_row",
                flex_direction = "Row",
                gap = 8.0,
                children = {
                    ui.Button {
                        id = "btn_save_cfg",
                        class = "btn-primary",
                        label = "Save Preset [Coral.cfg]",
                        on_click = "save_config"
                    },
                    ui.Button {
                        id = "btn_load_cfg",
                        class = "btn-secondary",
                        label = "Load Preset",
                        on_click = "load_config"
                    }
                }
            },

            ui.Button {
                id = "btn_unload_cheat",
                class = "btn-danger",
                label = "Safe Unload & Detach Hook (END Key)",
                on_click = "unload_cheat"
            }
        }
    }
end

return SettingsTab
