use mlua::{Function, Lua, LuaSerdeExt, Result, Table, Value};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use crate::assets::AssetManager;
use crate::tree::{Color, ElementKind, FlexDirection, NodeStyle, UiNode};

pub type NativeHandler = Arc<dyn Fn(&serde_json::Value) -> std::result::Result<serde_json::Value, String> + Send + Sync>;

#[derive(Clone)]
pub struct ScriptEngine {
    lua: Arc<Lua>,
    commands: Arc<RwLock<HashMap<String, NativeHandler>>>,
    assets: AssetManager,
}

impl ScriptEngine {
    pub fn new() -> Result<Self> {
        Self::with_assets(AssetManager::new())
    }

    pub fn with_assets(assets: AssetManager) -> Result<Self> {
        let lua = Lua::new();
        let commands = Arc::new(RwLock::new(HashMap::new()));

        let engine = Self {
            lua: Arc::new(lua),
            commands,
            assets,
        };

        engine.setup_globals()?;
        Ok(engine)
    }

    pub fn assets(&self) -> &AssetManager {
        &self.assets
    }

    fn setup_globals(&self) -> Result<()> {
        let globals = self.lua.globals();

        // 1. engine.invoke(cmd_name, payload_table)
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

        // 2. engine.load_asset(virtual_path) -> string or nil
        let assets_clone = self.assets.clone();
        let load_asset_fn = self.lua.create_function(move |lua, path: String| {
            if let Some(text) = assets_clone.load_text(&path) {
                lua.to_value(&text)
            } else {
                Ok(Value::Nil)
            }
        })?;
        engine_table.set("load_text_asset", load_asset_fn)?;

        // 3. engine.require_asset(virtual_path) -> runs lua script from asset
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

        // 4. ui DSL helpers с поддержкой class и каскада стилей
        let ui_dsl = r#"
            ui = {}
            ui.styles = nil

            function ui.load_styles(stylesheet)
                ui.styles = stylesheet
            end

            -- Хелпер объединения стилей (class style + inline style)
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
                    kind = "Container",
                    style = {
                        width = st.width,
                        height = st.height,
                        flex_direction = st.flex_direction or "Column",
                        padding = st.padding or 16.0,
                        margin = st.margin or 0.0,
                        gap = st.gap or 10.0,
                        border_radius = st.border_radius or 8.0,
                        background_color = st.bg or { r = 0.11, g = 0.12, b = 0.14, a = 1.0 },
                        font_family = st.font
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
                    kind = "Container",
                    style = {
                        width = st.width,
                        height = st.height,
                        flex_direction = st.flex_direction or "Row",
                        padding = st.padding or 0.0,
                        margin = st.margin or 0.0,
                        gap = st.gap or 6.0,
                        border_radius = st.border_radius or 0.0,
                        background_color = st.bg,
                        font_family = st.font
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
                            font = st.font or (ui.styles and ui.styles.fonts and ui.styles.fonts.default)
                        }
                    },
                    style = {
                        margin = st.margin or 0.0,
                        padding = st.padding or 0.0,
                        font_family = st.font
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
                        background_color = st.bg or { r = 0.25, g = 0.55, b = 0.95, a = 1.0 },
                        font_family = st.font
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
            let background_color = bg_tbl.and_then(|bg| {
                Some(Color {
                    r: bg.get("r").unwrap_or(0.0),
                    g: bg.get("g").unwrap_or(0.0),
                    b: bg.get("b").unwrap_or(0.0),
                    a: bg.get("a").unwrap_or(1.0),
                })
            });

            NodeStyle {
                width: st.get("width").ok(),
                height: st.get("height").ok(),
                flex_direction,
                padding: st.get("padding").unwrap_or(0.0),
                margin: st.get("margin").unwrap_or(0.0),
                gap: st.get("gap").unwrap_or(0.0),
                border_radius: st.get("border_radius").unwrap_or(0.0),
                background_color,
                font_family: st.get("font_family").ok(),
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
                let color = color_tbl
                    .map(|c| Color {
                        r: c.get("r").unwrap_or(1.0),
                        g: c.get("g").unwrap_or(1.0),
                        b: c.get("b").unwrap_or(1.0),
                        a: c.get("a").unwrap_or(1.0),
                    })
                    .unwrap_or(Color::WHITE);

                ElementKind::Text {
                    text: text_tbl.get("text").unwrap_or_default(),
                    font_size: text_tbl.get("font_size").unwrap_or(14.0),
                    color,
                    font: text_tbl.get("font").ok(),
                }
            } else if let Ok(btn_tbl) = kind_tbl.get::<Table>("Button") {
                ElementKind::Button {
                    label: btn_tbl.get("label").unwrap_or_default(),
                    on_click: btn_tbl.get("on_click").ok(),
                    font: btn_tbl.get("font").ok(),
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
            style,
            kind,
            children,
        })
    }
}
