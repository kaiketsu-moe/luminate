use crate::assets::AssetManager;
use crate::custom::CustomElementRegistry;
use crate::input::pointer::PointerShape;
use crate::script::dsl::UI_DSL;
use crate::script::parser::NodeParser;
use crate::tree::node::UiNode;
use mlua::{Function, Lua, LuaSerdeExt, Result, Table, Value};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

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

        // Установка и сброс формы указателя
        let set_pointer_fn = self.lua.create_function(|_lua, shape_name: String| {
            let shape = PointerShape::from_str_name(&shape_name);
            #[cfg(windows)]
            {
                crate::input::win32::apply_win32_cursor(shape);
            }
            Ok(shape.to_str_name())
        })?;
        engine_table.set("set_pointer", set_pointer_fn.clone())?;
        engine_table.set("set_cursor", set_pointer_fn)?;

        let reset_pointer_fn = self.lua.create_function(|_lua, ()| {
            #[cfg(windows)]
            {
                crate::input::win32::apply_win32_cursor(PointerShape::Default);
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
        self.lua.load(UI_DSL).exec()?;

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

        let parser = NodeParser::new(&self.lua, &self.custom_registry);
        parser.parse_ui_node(&result_tbl)
    }

    pub fn trigger_event(&self, event_name: &str, payload: &serde_json::Value) -> Result<()> {
        let globals = self.lua.globals();
        if let Ok(handler) = globals.get::<Function>(event_name) {
            let lua_payload = self.lua.to_value(payload)?;
            handler.call::<()>(lua_payload)?;
        }
        Ok(())
    }
}
