-- crates/lua-gui/scripts/demo/tabs/settings.lua
-- Вкладка Settings / Config в графитово-коралловом стиле
-- Демонстрация всех новых контролов: ComboBox, SelectableList, ListBox, Tooltip, TreeView, InputText, InputNumber, RadioButton, Separator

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
                        text = "SYSTEM, CONTROLS & NEW WIDGETS"
                    }
                }
            },

            ui.Separator { label = "POINTER & CURSOR STATES" },

            -- Демонстрация указателей (Pointer State)
            ui.Container {
                id = "pointer_buttons_row",
                flex_direction = "Row",
                gap = 6.0,
                children = {
                    ui.Button {
                        id = "btn_ptr_hand",
                        label = "Pointer: Hand",
                        cursor = "hand",
                        on_click = "set_ptr_hand"
                    },
                    ui.Button {
                        id = "btn_ptr_wait",
                        label = "Pointer: Wait",
                        cursor = "wait",
                        on_click = "set_ptr_wait"
                    },
                    ui.Button {
                        id = "btn_ptr_cross",
                        label = "Pointer: Crosshair",
                        cursor = "crosshair",
                        on_click = "set_ptr_crosshair"
                    },
                    ui.Button {
                        id = "btn_ptr_def",
                        label = "Reset Default",
                        cursor = "arrow",
                        on_click = "reset_ptr"
                    }
                }
            },

            ui.Separator { label = "NEW CONTROLS DEMO" },

            -- ComboBox & InputText row
            ui.Container {
                id = "row_combo_input",
                flex_direction = "Row",
                gap = 10.0,
                children = {
                    ui.ComboBox {
                        id = "combo_presets",
                        label = "Config",
                        items = { "Legit Profile #1", "Rage / HvH Alpha", "Matchmaking Soft", "Tournament Semi-Rage" },
                        selected_index = state.cfg_preset_idx or 1,
                        is_open = state.cfg_combo_open or false,
                        on_toggle = "toggle_combo_preset",
                        on_select = "select_combo_preset"
                    },
                    ui.InputText {
                        id = "input_profile_name",
                        label = "Profile Name",
                        value = state.cfg_profile_name or "GraphitePro",
                        placeholder = "Type name...",
                        on_change = "change_profile_name"
                    }
                }
            },

            -- InputNumber & RadioButtons row
            ui.Container {
                id = "row_num_radio",
                flex_direction = "Row",
                gap = 10.0,
                children = {
                    ui.InputNumber {
                        id = "input_tickrate",
                        label = "Tickrate",
                        value = state.cfg_tickrate or 128,
                        step = 1,
                        min = 32,
                        max = 256,
                        on_change = "change_tickrate"
                    },
                    ui.Container {
                        id = "radio_group_mode",
                        flex_direction = "Row",
                        gap = 12.0,
                        children = {
                            ui.RadioButton {
                                id = "radio_mode_legit",
                                label = "Legit",
                                selected = (state.cfg_mode == nil or state.cfg_mode == "legit"),
                                on_select = "set_mode_legit"
                            },
                            ui.RadioButton {
                                id = "radio_mode_rage",
                                label = "Rage",
                                selected = (state.cfg_mode == "rage"),
                                on_select = "set_mode_rage"
                            }
                        }
                    }
                }
            },

            -- ListBox & TreeView row
            ui.Container {
                id = "row_lists",
                flex_direction = "Row",
                gap = 12.0,
                children = {
                    ui.ListBox {
                        id = "list_configs",
                        label = "Available Cloud Profiles",
                        items = { "Default (Graphite)", "Semi-Rage HVH", "Low FOV Legit", "Sniper Only", "HvH Headshot" },
                        selected_index = state.cfg_list_idx or 1,
                        visible_items = 3,
                        on_select = "select_list_cfg"
                    },
                    ui.TreeView {
                        id = "tree_features",
                        items = {
                            {
                                id = "cat_esp",
                                label = "Visual Features",
                                is_expanded = (state.tree_esp_open ~= false),
                                children = {
                                    { id = "sub_boxes", label = "2D Bounding Boxes", is_selected = true },
                                    { id = "sub_snaplines", label = "Tracers / Snaplines", is_selected = false }
                                }
                            },
                            {
                                id = "cat_aim",
                                label = "Combat Modules",
                                is_expanded = (state.tree_aim_open == true),
                                children = {
                                    { id = "sub_rcs", label = "Recoil Control System", is_selected = false }
                                }
                            }
                        },
                        on_toggle = "toggle_tree_node"
                    }
                }
            },

            ui.Separator { label = "SYSTEM ACTIONS" },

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
