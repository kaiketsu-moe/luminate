pub const UI_DSL: &str = r#"
    ui = {}
    ui.styles = nil

    ui.WindowFlags = {
        None = 0,
        NoTitleBar = 1,
        NoResize = 2,
        NoMove = 4,
        NoScrollbar = 8,
        NoCollapse = 16,
        AlwaysAutoResize = 32,
        NoBackground = 64,
    }

    function ui.load_styles(stylesheet)
        ui.styles = stylesheet
    end

    local function merge_styles(class_name, inline_props)
        local merged = {}
        if ui.styles and ui.styles.classes and class_name then
            for cls in string.gmatch(class_name, "%S+") do
                local class_def = ui.styles.classes[cls]
                if class_def then
                    for k, v in pairs(class_def) do
                        merged[k] = v
                    end
                end
            end
        end
        if inline_props then
            for k, v in pairs(inline_props) do
                if v ~= nil then
                    merged[k] = v
                end
            end
        end
        return merged
    end

    function ui.Window(props)
        props = props or {}
        local st = merge_styles(props.class or "window", props)
        local flags = props.flags or 0
        local no_resize = (flags % 4 >= 2)
        local no_move = (flags % 8 >= 4)
        local is_drag
        if props.draggable ~= nil then
            is_drag = props.draggable
        else
            is_drag = not no_move
        end
        local is_resize
        if props.resizable ~= nil then
            is_resize = props.resizable
        else
            is_resize = not no_resize
        end

        return {
            id = props.id or "window",
            class = props.class,
            draggable = is_drag,
            resizable = is_resize,
            flags = flags,
            min_width = props.min_width or st.min_width or 120.0,
            min_height = props.min_height or st.min_height or 80.0,
            on_resize = props.on_resize or st.on_resize or "resize_window",
            kind = "Container",
            style = {
                x = props.x or st.x,
                y = props.y or st.y,
                width = st.width,
                height = st.height,
                flex_direction = st.flex_direction or "Column",
                padding = st.padding or 16.0,
                margin = st.margin or 0.0,
                gap = st.gap or 10.0,
                border_radius = st.border_radius or 8.0,
                border_width = st.border_width or 0.0,
                border_color = st.border_color,
                background_color = st.bg or { r = 0.11, g = 0.12, b = 0.14, a = 1.0 },
                font_family = st.font,
                text_stroke = st.text_stroke,
                cursor = props.cursor or st.cursor
            },
            children = props.children or {}
        }
    end

    function ui.Container(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "container",
            class = props.class,
            draggable = props.draggable or false,
            resizable = props.resizable or false,
            min_width = props.min_width or st.min_width or 60.0,
            min_height = props.min_height or st.min_height or 40.0,
            on_resize = props.on_resize or st.on_resize or "resize_window",
            kind = "Container",
            style = {
                x = props.x or st.x,
                y = props.y or st.y,
                width = st.width,
                height = st.height,
                flex_direction = st.flex_direction or "Row",
                padding = st.padding or 0.0,
                margin = st.margin or 0.0,
                gap = st.gap or 6.0,
                border_radius = st.border_radius or 0.0,
                border_width = st.border_width or 0.0,
                border_color = st.border_color,
                background_color = st.bg,
                font_family = st.font,
                text_stroke = st.text_stroke,
                cursor = props.cursor or st.cursor
            },
            children = props.children or {}
        }
    end

    function ui.Image(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        local w = props.width or st.width
        local h = props.height or st.height
        return {
            id = props.id or "image",
            class = props.class,
            kind = {
                Image = {
                    src = tostring(props.src or props.path or ""),
                    width = w,
                    height = h,
                    tint = props.tint or st.tint
                }
            },
            style = {
                x = props.x or st.x,
                y = props.y or st.y,
                width = w,
                height = h,
                margin = st.margin or 0.0,
                padding = st.padding or 0.0,
                border_radius = props.border_radius or st.border_radius or 0.0,
                border_width = st.border_width or 0.0,
                border_color = st.border_color,
                background_color = st.bg,
                cursor = props.cursor or st.cursor
            },
            children = {}
        }
    end

    function ui.Text(props)
        if type(props) == "string" then
            props = { text = props }
        end
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "text",
            class = props.class,
            kind = {
                Text = {
                    text = tostring(props.text or ""),
                    font_size = st.font_size or 14.0,
                    color = st.color or { r = 1.0, g = 1.0, b = 1.0, a = 1.0 },
                    font = st.font or (ui.styles and ui.styles.fonts and ui.styles.fonts.default),
                    stroke = st.text_stroke or props.stroke
                }
            },
            style = {
                margin = st.margin or 0.0,
                padding = st.padding or 0.0,
                font_family = st.font,
                text_stroke = st.text_stroke or props.stroke,
                cursor = props.cursor or st.cursor
            },
            children = {}
        }
    end

    function ui.Button(props)
        props = props or {}
        local st = merge_styles(props.class or "btn-primary", props)
        return {
            id = props.id or "button",
            class = props.class,
            kind = {
                Button = {
                    label = tostring(props.label or "Button"),
                    on_click = props.on_click,
                    font = st.font or (ui.styles and ui.styles.fonts and ui.styles.fonts.default)
                }
            },
            style = {
                width = st.width,
                height = st.height or 32.0,
                padding = st.padding or 6.0,
                border_radius = st.border_radius or 4.0,
                border_width = st.border_width or 0.0,
                border_color = st.border_color,
                background_color = st.bg or { r = 0.25, g = 0.55, b = 0.95, a = 1.0 },
                font_family = st.font,
                text_stroke = st.text_stroke,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.Checkbox(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "checkbox",
            class = props.class,
            kind = {
                Checkbox = {
                    label = tostring(props.label or "Checkbox"),
                    checked = props.checked or false,
                    on_change = props.on_change
                }
            },
            style = {
                width = st.width,
                height = st.height or 24.0,
                font_family = st.font,
                text_stroke = st.text_stroke,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.RadioButton(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "radio_button",
            class = props.class,
            kind = {
                RadioButton = {
                    label = tostring(props.label or "Option"),
                    selected = (props.selected ~= nil and props.selected) or false,
                    group = props.group,
                    on_select = props.on_select or props.on_change
                }
            },
            style = {
                width = st.width,
                height = st.height or 24.0,
                font_family = st.font,
                text_stroke = st.text_stroke,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.Slider(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "slider",
            class = props.class,
            kind = {
                Slider = {
                    label = tostring(props.label or "Slider"),
                    min = props.min or 0.0,
                    max = props.max or 100.0,
                    value = props.value or 0.0,
                    on_change = props.on_change
                }
            },
            style = {
                width = st.width or 220.0,
                height = st.height or 28.0,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.ColorPicker(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        local popup_cfg = props.popup or {}
        return {
            id = props.id or "color_picker",
            class = props.class,
            kind = {
                ColorPicker = {
                    label = tostring(props.label or "Color"),
                    color = props.color or { r = 1.0, g = 1.0, b = 1.0, a = 1.0 },
                    popup = {
                        is_open = (props.is_open ~= nil and props.is_open) or popup_cfg.is_open or false,
                        title = popup_cfg.title or props.label or "Color Picker",
                        x = props.popup_x or popup_cfg.x,
                        y = props.popup_y or popup_cfg.y,
                        width = popup_cfg.width or 230.0,
                        height = popup_cfg.height or 240.0,
                        draggable = (popup_cfg.draggable ~= nil and popup_cfg.draggable) or true,
                        close_on_click_outside = (popup_cfg.close_on_click_outside ~= nil and popup_cfg.close_on_click_outside) or true,
                        on_close = popup_cfg.on_close or props.on_toggle,
                        on_move = popup_cfg.on_move or props.on_move
                    },
                    on_change = props.on_change,
                    on_toggle = props.on_toggle
                }
            },
            style = {
                width = st.width or 180.0,
                height = st.height or 24.0,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.ComboBox(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "combobox",
            class = props.class,
            kind = {
                ComboBox = {
                    label = tostring(props.label or ""),
                    items = props.items or {},
                    selected_index = (props.selected_index and props.selected_index - 1) or 0,
                    is_open = (props.is_open ~= nil and props.is_open) or false,
                    on_select = props.on_select,
                    on_toggle = props.on_toggle
                }
            },
            style = {
                width = st.width or 220.0,
                height = st.height or 26.0,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.SelectableList(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        local sel_idx = nil
        if props.selected_index ~= nil then
            sel_idx = props.selected_index - 1
        end
        return {
            id = props.id or "selectable_list",
            class = props.class,
            kind = {
                SelectableList = {
                    items = props.items or {},
                    selected_index = sel_idx,
                    on_select = props.on_select
                }
            },
            style = {
                width = st.width,
                height = st.height,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.ListBox(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        local sel_idx = nil
        if props.selected_index ~= nil then
            sel_idx = props.selected_index - 1
        end
        return {
            id = props.id or "list_box",
            class = props.class,
            kind = {
                ListBox = {
                    label = tostring(props.label or "ListBox"),
                    items = props.items or {},
                    selected_index = sel_idx,
                    visible_items = props.visible_items or 5,
                    on_select = props.on_select
                }
            },
            style = {
                width = st.width or 220.0,
                height = st.height,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.Tooltip(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "tooltip",
            class = props.class,
            kind = {
                Tooltip = {
                    text = tostring(props.text or ""),
                    is_visible = (props.is_visible ~= nil and props.is_visible) or true
                }
            },
            style = {
                width = st.width,
                height = st.height,
                font_family = st.font
            },
            children = {}
        }
    end

    function ui.TreeView(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "tree_view",
            class = props.class,
            kind = {
                TreeView = {
                    items = props.items or {},
                    on_toggle = props.on_toggle,
                    on_select = props.on_select
                }
            },
            style = {
                width = st.width or 240.0,
                height = st.height,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.InputText(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "input_text",
            class = props.class,
            kind = {
                InputText = {
                    label = tostring(props.label or ""),
                    value = tostring(props.value or ""),
                    placeholder = tostring(props.placeholder or "Enter text..."),
                    is_focused = (props.is_focused ~= nil and props.is_focused) or false,
                    cursor_pos = props.cursor_pos or 0,
                    on_change = props.on_change
                }
            },
            style = {
                width = st.width or 220.0,
                height = st.height or 26.0,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "text"
            },
            children = {}
        }
    end

    function ui.InputNumber(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "input_number",
            class = props.class,
            kind = {
                InputNumber = {
                    label = tostring(props.label or ""),
                    value = tonumber(props.value or 0),
                    step = tonumber(props.step or 1),
                    min = props.min,
                    max = props.max,
                    format = props.format or "%.0f",
                    on_change = props.on_change
                }
            },
            style = {
                width = st.width or 220.0,
                height = st.height or 26.0,
                font_family = st.font,
                cursor = props.cursor or st.cursor or "hand"
            },
            children = {}
        }
    end

    function ui.Separator(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        local lbl = props.label or props.text
        return {
            id = props.id or "separator",
            class = props.class,
            kind = {
                Separator = {
                    label = lbl
                }
            },
            style = {
                width = st.width or props.width,
                height = st.height or (lbl and 18.0 or 8.0),
                font_family = st.font
            },
            children = {}
        }
    end

    function ui.Popup(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "popup",
            class = props.class,
            draggable = (props.draggable ~= nil and props.draggable) or true,
            kind = {
                Popup = {
                    is_open = props.is_open or false,
                    title = props.title or "Popup Window",
                    x = props.x,
                    y = props.y,
                    width = props.width or 240.0,
                    height = props.height or 200.0,
                    draggable = (props.draggable ~= nil and props.draggable) or true,
                    close_on_click_outside = (props.close_on_click_outside ~= nil and props.close_on_click_outside) or true,
                    on_close = props.on_close,
                    on_move = props.on_move
                }
            },
            style = {
                width = props.width or 240.0,
                height = props.height or 200.0,
                padding = st.padding or 12.0,
                border_radius = st.border_radius or 6.0,
                border_color = st.border_color or { r = 0.35, g = 0.40, b = 0.50, a = 1.0 },
                border_width = st.border_width or 1.5,
                background_color = st.bg or { r = 0.13, g = 0.14, b = 0.17, a = 1.0 },
                font_family = st.font,
                cursor = props.cursor or st.cursor
            },
            children = props.children or {}
        }
    end

    function ui.Table(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "table",
            class = props.class,
            kind = {
                Table = {
                    headers = props.headers or {},
                    rows = props.rows or {}
                }
            },
            style = {
                width = st.width,
                height = st.height,
                font_family = st.font,
                cursor = props.cursor or st.cursor
            },
            children = {}
        }
    end

    function ui.Custom(props)
        props = props or {}
        local st = merge_styles(props.class, props)
        return {
            id = props.id or "custom_elem",
            class = props.class,
            kind = {
                Custom = {
                    type_name = props.type_name or "custom",
                    payload = props.payload or {}
                }
            },
            style = {
                width = st.width,
                height = st.height,
                padding = st.padding or 0.0,
                margin = st.margin or 0.0,
                background_color = st.bg,
                border_color = st.border_color,
                border_width = st.border_width or 0.0,
                border_radius = st.border_radius or 0.0,
                font_family = st.font,
                cursor = props.cursor or st.cursor
            },
            children = {}
        }
    end
"#;
