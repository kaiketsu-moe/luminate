use mlua::{Function, Lua, LuaSerdeExt, Result, Table, Value};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use crate::assets::AssetManager;
use crate::custom::CustomElementRegistry;
use crate::pointer::PointerShape;
use crate::tree::{Color, ElementKind, FlexDirection, NodeStyle, PopupConfig, TextStroke, TreeNodeItem, UiNode};

pub type NativeHandler = Arc<dyn Fn(&serde_json::Value) -> std::result::Result<serde_json::Value, String> + Send + Sync>;

#[derive(Clone)]
pub struct ScriptEngine {
    lua: Arc<Lua>,
    commands: Arc<RwLock<HashMap<String, NativeHandler>>>,
    assets: AssetManager,
    custom_registry: CustomElementRegistry,
}

impl ScriptEngine {
    pub fn new() -> Result<Self> {
        Self::with_assets(AssetManager::new())
    }

    pub fn with_assets(assets: AssetManager) -> Result<Self> {
        Self::with_assets_and_custom(assets, CustomElementRegistry::new())
    }

    pub fn with_assets_and_custom(assets: AssetManager, custom_registry: CustomElementRegistry) -> Result<Self> {
        let lua = Lua::new();
        let commands = Arc::new(RwLock::new(HashMap::new()));

        let engine = Self {
            lua: Arc::new(lua),
            commands,
            assets,
            custom_registry,
        };

        engine.setup_globals()?;
        Ok(engine)
    }

    pub fn assets(&self) -> &AssetManager {
        &self.assets
    }

    pub fn custom_registry(&self) -> &CustomElementRegistry {
        &self.custom_registry
    }

    fn setup_globals(&self) -> Result<()> {
        let globals = self.lua.globals();

        let commands_clone = self.commands.clone();
        let invoke_fn = self.lua.create_function(move |lua, (cmd, payload): (String, Value)| {
            let json_val: serde_json::Value = match payload {
                Value::Nil => serde_json::Value::Null,
                _ => lua.from_value(payload)?,
            };

            let handler = {
                let cmds = commands_clone.read();
                cmds.get(&cmd).cloned()
            };

            match handler {
                Some(h) => match h(&json_val) {
                    Ok(res) => lua.to_value(&res),
                    Err(e) => Err(mlua::Error::RuntimeError(format!("Invoke error: {}", e))),
                },
                None => Err(mlua::Error::RuntimeError(format!("Command '{}' not found", cmd))),
            }
        })?;

        let engine_table = self.lua.create_table()?;
        engine_table.set("invoke", invoke_fn)?;

        // Поддержка установки формы курсора из Lua: engine.set_pointer("hand" | "arrow" | "wait" | "text"...)
        let set_pointer_fn = self.lua.create_function(|_lua, shape_name: String| {
            let shape = PointerShape::from_str_name(&shape_name);
            #[cfg(windows)]
            {
                crate::pointer::win32::apply_win32_cursor(shape);
            }
            Ok(shape.to_str_name())
        })?;
        engine_table.set("set_pointer", set_pointer_fn.clone())?;
        engine_table.set("set_cursor", set_pointer_fn)?;

        // Поддержка сброса формы курсора в default
        let reset_pointer_fn = self.lua.create_function(|_lua, ()| {
            #[cfg(windows)]
            {
                crate::pointer::win32::apply_win32_cursor(PointerShape::Default);
            }
            Ok(true)
        })?;
        engine_table.set("reset_pointer", reset_pointer_fn.clone())?;
        engine_table.set("reset_cursor", reset_pointer_fn)?;

        let assets_clone = self.assets.clone();
        let load_asset_fn = self.lua.create_function(move |lua, path: String| {
            if let Some(text) = assets_clone.load_text(&path) {
                lua.to_value(&text)
            } else {
                Ok(Value::Nil)
            }
        })?;
        engine_table.set("load_text_asset", load_asset_fn)?;

        let assets_req = self.assets.clone();
        let require_asset_fn = self.lua.create_function(move |lua, path: String| {
            if let Some(code) = assets_req.load_text(&path) {
                lua.load(&code).eval::<Value>()
            } else {
                Err(mlua::Error::RuntimeError(format!("Asset '{}' not found", path)))
            }
        })?;
        engine_table.set("require_asset", require_asset_fn)?;

        globals.set("engine", engine_table)?;

        let ui_dsl = r#"
            ui = {}
            ui.styles = nil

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
                return {
                    id = props.id or "window",
                    class = props.class,
                    draggable = (props.draggable ~= nil and props.draggable) or false,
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
        self.lua.load(ui_dsl).exec()?;

        Ok(())
    }

    pub fn register_command<F>(&self, name: impl Into<String>, handler: F)
    where
        F: Fn(&serde_json::Value) -> std::result::Result<serde_json::Value, String> + Send + Sync + 'static,
    {
        let mut cmds = self.commands.write();
        cmds.insert(name.into(), Arc::new(handler));
    }

    pub fn load_script(&self, script: &str) -> Result<()> {
        self.lua.load(script).exec()
    }

    pub fn render_tree(&self, state: &serde_json::Value) -> Result<UiNode> {
        let globals = self.lua.globals();
        let render_fn: Function = globals.get("render")?;

        let lua_state = self.lua.to_value(state)?;
        let result_tbl: Table = render_fn.call(lua_state)?;

        self.parse_ui_node(&result_tbl)
    }

    pub fn trigger_event(&self, event_name: &str, payload: &serde_json::Value) -> Result<()> {
        let globals = self.lua.globals();
        if let Ok(handler) = globals.get::<Function>(event_name) {
            let lua_payload = self.lua.to_value(payload)?;
            handler.call::<()>(lua_payload)?;
        }
        Ok(())
    }

    fn parse_color(&self, tbl: &Option<Table>) -> Option<Color> {
        tbl.as_ref().map(|c| Color {
            r: c.get("r").unwrap_or(1.0),
            g: c.get("g").unwrap_or(1.0),
            b: c.get("b").unwrap_or(1.0),
            a: c.get("a").unwrap_or(1.0),
        })
    }

    fn parse_stroke(&self, tbl: &Option<Table>) -> Option<TextStroke> {
        if let Some(st) = tbl {
            let color_tbl: Option<Table> = st.get("color").ok();
            let color = self.parse_color(&color_tbl).unwrap_or(Color::BLACK);
            let width: f32 = st.get("width").unwrap_or(1.0);
            Some(TextStroke { color, width })
        } else {
            None
        }
    }

    fn parse_tree_node_item(&self, tbl: &Table) -> TreeNodeItem {
        let id: String = tbl.get("id").unwrap_or_else(|_| "node".to_string());
        let label: String = tbl.get("label").unwrap_or_else(|_| "Item".to_string());
        let icon: Option<String> = tbl.get("icon").ok();
        let is_expanded: bool = tbl.get("is_expanded").unwrap_or(false);
        let is_selected: bool = tbl.get("is_selected").unwrap_or(false);

        let mut children = Vec::new();
        if let Ok(children_tbl) = tbl.get::<Table>("children") {
            for val in children_tbl.sequence_values::<Table>() {
                if let Ok(child_tbl) = val {
                    children.push(self.parse_tree_node_item(&child_tbl));
                }
            }
        }

        TreeNodeItem {
            id,
            label,
            icon,
            is_expanded,
            is_selected,
            children,
        }
    }

    fn parse_ui_node(&self, tbl: &Table) -> Result<UiNode> {
        let id: String = tbl.get("id").unwrap_or_else(|_| "node".to_string());
        let class_name: Option<String> = tbl.get("class").ok();

        let style_tbl: Option<Table> = tbl.get("style").ok();
        let style = if let Some(st) = style_tbl {
            let flex_dir_str: String = st.get("flex_direction").unwrap_or_else(|_| "Column".to_string());
            let flex_direction = if flex_dir_str.eq_ignore_ascii_case("Row") {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            };

            let bg_tbl: Option<Table> = st.get("background_color").ok();
            let border_tbl: Option<Table> = st.get("border_color").ok();
            let stroke_tbl: Option<Table> = st.get("text_stroke").ok();
            let cursor_str: Option<String> = st.get("cursor").ok();
            let cursor = cursor_str.as_deref().map(PointerShape::from_str_name);

            NodeStyle {
                x: st.get("x").ok(),
                y: st.get("y").ok(),
                width: st.get("width").ok(),
                height: st.get("height").ok(),
                flex_direction,
                padding: st.get("padding").unwrap_or(0.0),
                margin: st.get("margin").unwrap_or(0.0),
                gap: st.get("gap").unwrap_or(0.0),
                border_radius: st.get("border_radius").unwrap_or(0.0),
                border_width: st.get("border_width").unwrap_or(0.0),
                border_color: self.parse_color(&border_tbl),
                background_color: self.parse_color(&bg_tbl),
                font_family: st.get("font_family").ok(),
                text_stroke: self.parse_stroke(&stroke_tbl),
                cursor,
            }
        } else {
            NodeStyle::default()
        };

        let kind = if let Ok(kind_str) = tbl.get::<String>("kind") {
            if kind_str == "Container" {
                ElementKind::Container
            } else {
                ElementKind::Container
            }
        } else if let Ok(kind_tbl) = tbl.get::<Table>("kind") {
            if let Ok(text_tbl) = kind_tbl.get::<Table>("Text") {
                let color_tbl: Option<Table> = text_tbl.get("color").ok();
                let stroke_tbl: Option<Table> = text_tbl.get("stroke").ok();
                ElementKind::Text {
                    text: text_tbl.get("text").unwrap_or_default(),
                    font_size: text_tbl.get("font_size").unwrap_or(14.0),
                    color: self.parse_color(&color_tbl).unwrap_or(Color::WHITE),
                    font: text_tbl.get("font").ok(),
                    stroke: self.parse_stroke(&stroke_tbl),
                }
            } else if let Ok(btn_tbl) = kind_tbl.get::<Table>("Button") {
                ElementKind::Button {
                    label: btn_tbl.get("label").unwrap_or_default(),
                    on_click: btn_tbl.get("on_click").ok(),
                    font: btn_tbl.get("font").ok(),
                }
            } else if let Ok(chk_tbl) = kind_tbl.get::<Table>("Checkbox") {
                ElementKind::Checkbox {
                    label: chk_tbl.get("label").unwrap_or_default(),
                    checked: chk_tbl.get("checked").unwrap_or(false),
                    on_change: chk_tbl.get("on_change").ok(),
                }
            } else if let Ok(radio_tbl) = kind_tbl.get::<Table>("RadioButton") {
                ElementKind::RadioButton {
                    label: radio_tbl.get("label").unwrap_or_default(),
                    selected: radio_tbl.get("selected").unwrap_or(false),
                    group: radio_tbl.get("group").ok(),
                    on_select: radio_tbl.get("on_select").ok(),
                }
            } else if let Ok(sld_tbl) = kind_tbl.get::<Table>("Slider") {
                ElementKind::Slider {
                    label: sld_tbl.get("label").unwrap_or_default(),
                    min: sld_tbl.get("min").unwrap_or(0.0),
                    max: sld_tbl.get("max").unwrap_or(100.0),
                    value: sld_tbl.get("value").unwrap_or(0.0),
                    on_change: sld_tbl.get("on_change").ok(),
                }
            } else if let Ok(cp_tbl) = kind_tbl.get::<Table>("ColorPicker") {
                let c_tbl: Option<Table> = cp_tbl.get("color").ok();
                let pop_tbl: Option<Table> = cp_tbl.get("popup").ok();
                let popup = if let Some(p) = pop_tbl {
                    PopupConfig {
                        is_open: p.get("is_open").unwrap_or(false),
                        title: p.get("title").ok(),
                        x: p.get("x").ok(),
                        y: p.get("y").ok(),
                        width: p.get("width").unwrap_or(230.0),
                        height: p.get("height").unwrap_or(240.0),
                        draggable: p.get("draggable").unwrap_or(true),
                        close_on_click_outside: p.get("close_on_click_outside").unwrap_or(true),
                        on_close: p.get("on_close").ok(),
                        on_move: p.get("on_move").ok(),
                    }
                } else {
                    PopupConfig::default()
                };

                ElementKind::ColorPicker {
                    label: cp_tbl.get("label").unwrap_or_default(),
                    color: self.parse_color(&c_tbl).unwrap_or(Color::WHITE),
                    popup,
                    on_change: cp_tbl.get("on_change").ok(),
                    on_toggle: cp_tbl.get("on_toggle").ok(),
                }
            } else if let Ok(combo_tbl) = kind_tbl.get::<Table>("ComboBox") {
                let items = combo_tbl.get::<Vec<String>>("items").unwrap_or_default();
                let selected_index = combo_tbl.get::<usize>("selected_index").unwrap_or(0);
                let is_open = combo_tbl.get::<bool>("is_open").unwrap_or(false);
                ElementKind::ComboBox {
                    label: combo_tbl.get("label").unwrap_or_default(),
                    items,
                    selected_index,
                    is_open,
                    on_select: combo_tbl.get("on_select").ok(),
                    on_toggle: combo_tbl.get("on_toggle").ok(),
                }
            } else if let Ok(list_tbl) = kind_tbl.get::<Table>("SelectableList") {
                let items = list_tbl.get::<Vec<String>>("items").unwrap_or_default();
                let selected_index = list_tbl.get::<Option<usize>>("selected_index").ok().flatten();
                ElementKind::SelectableList {
                    items,
                    selected_index,
                    on_select: list_tbl.get("on_select").ok(),
                }
            } else if let Ok(listbox_tbl) = kind_tbl.get::<Table>("ListBox") {
                let items = listbox_tbl.get::<Vec<String>>("items").unwrap_or_default();
                let selected_index = listbox_tbl.get::<Option<usize>>("selected_index").ok().flatten();
                let visible_items = listbox_tbl.get::<usize>("visible_items").unwrap_or(5);
                ElementKind::ListBox {
                    label: listbox_tbl.get("label").unwrap_or_default(),
                    items,
                    selected_index,
                    visible_items,
                    on_select: listbox_tbl.get("on_select").ok(),
                }
            } else if let Ok(tt_tbl) = kind_tbl.get::<Table>("Tooltip") {
                ElementKind::Tooltip {
                    text: tt_tbl.get("text").unwrap_or_default(),
                    is_visible: tt_tbl.get("is_visible").unwrap_or(true),
                }
            } else if let Ok(tree_tbl) = kind_tbl.get::<Table>("TreeView") {
                let mut items = Vec::new();
                if let Ok(items_tbl) = tree_tbl.get::<Table>("items") {
                    for val in items_tbl.sequence_values::<Table>() {
                        if let Ok(item_t) = val {
                            items.push(self.parse_tree_node_item(&item_t));
                        }
                    }
                }
                ElementKind::TreeView {
                    items,
                    on_toggle: tree_tbl.get("on_toggle").ok(),
                    on_select: tree_tbl.get("on_select").ok(),
                }
            } else if let Ok(inp_tbl) = kind_tbl.get::<Table>("InputText") {
                ElementKind::InputText {
                    label: inp_tbl.get("label").unwrap_or_default(),
                    value: inp_tbl.get("value").unwrap_or_default(),
                    placeholder: inp_tbl.get("placeholder").unwrap_or_default(),
                    is_focused: inp_tbl.get("is_focused").unwrap_or(false),
                    on_change: inp_tbl.get("on_change").ok(),
                }
            } else if let Ok(num_tbl) = kind_tbl.get::<Table>("InputNumber") {
                ElementKind::InputNumber {
                    label: num_tbl.get("label").unwrap_or_default(),
                    value: num_tbl.get("value").unwrap_or(0.0),
                    step: num_tbl.get("step").unwrap_or(1.0),
                    min: num_tbl.get("min").ok(),
                    max: num_tbl.get("max").ok(),
                    format: num_tbl.get("format").unwrap_or_else(|_| "%.0f".to_string()),
                    on_change: num_tbl.get("on_change").ok(),
                }
            } else if let Ok(sep_tbl) = kind_tbl.get::<Table>("Separator") {
                ElementKind::Separator {
                    label: sep_tbl.get("label").ok(),
                }
            } else if let Ok(pop_tbl) = kind_tbl.get::<Table>("Popup") {
                let popup = PopupConfig {
                    is_open: pop_tbl.get("is_open").unwrap_or(false),
                    title: pop_tbl.get("title").ok(),
                    x: pop_tbl.get("x").ok(),
                    y: pop_tbl.get("y").ok(),
                    width: pop_tbl.get("width").unwrap_or(240.0),
                    height: pop_tbl.get("height").unwrap_or(200.0),
                    draggable: pop_tbl.get("draggable").unwrap_or(true),
                    close_on_click_outside: pop_tbl.get("close_on_click_outside").unwrap_or(true),
                    on_close: pop_tbl.get("on_close").ok(),
                    on_move: pop_tbl.get("on_move").ok(),
                };
                ElementKind::Popup(popup)
            } else if let Ok(tbl_tbl) = kind_tbl.get::<Table>("Table") {
                let headers = tbl_tbl.get::<Vec<String>>("headers").unwrap_or_default();
                let rows = tbl_tbl.get::<Vec<Vec<String>>>("rows").unwrap_or_default();
                ElementKind::Table { headers, rows }
            } else if let Ok(custom_tbl) = kind_tbl.get::<Table>("Custom") {
                let type_name: String = custom_tbl.get("type_name").unwrap_or_default();
                let payload_val: Value = custom_tbl.get("payload").unwrap_or(Value::Nil);
                let json_payload: serde_json::Value = self.lua.from_value(payload_val).unwrap_or(serde_json::Value::Null);
                let renderer = self.custom_registry.get(&type_name);
                ElementKind::Custom {
                    type_name,
                    payload: json_payload,
                    renderer,
                }
            } else {
                ElementKind::Container
            }
        } else {
            ElementKind::Container
        };

        let mut children = Vec::new();
        if let Ok(children_tbl) = tbl.get::<Table>("children") {
            for val in children_tbl.sequence_values::<Table>() {
                if let Ok(child_tbl) = val {
                    children.push(self.parse_ui_node(&child_tbl)?);
                }
            }
        }

        Ok(UiNode {
            id,
            class_name,
            draggable: tbl.get("draggable").unwrap_or(false),
            style,
            kind,
            children,
        })
    }
}
