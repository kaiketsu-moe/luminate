use crate::assets::AssetManager;
use crate::core::mode::EngineMode;
use crate::custom::CustomElementRegistry;
use crate::input::pointer::PointerShape;
use crate::script::dsl::UI_DSL;
use crate::script::parser::NodeParser;
use crate::tree::node::UiNode;
use mlua::{Function, Lua, LuaSerdeExt, Result, Table, Value};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub type NativeHandler = Arc<dyn Fn(&serde_json::Value) -> std::result::Result<serde_json::Value, String> + Send + Sync>;

struct ScriptEngineInner {
    lua: Lua,
    last_script: Option<String>,
}

#[derive(Clone)]
pub struct ScriptEngine {
    inner: Arc<RwLock<ScriptEngineInner>>,
    commands: Arc<RwLock<HashMap<String, NativeHandler>>>,
    assets: AssetManager,
    custom_registry: CustomElementRegistry,
    mode: Arc<RwLock<EngineMode>>,
    dpi_scale: Arc<RwLock<f32>>,
    dirty: Arc<AtomicBool>,
}

impl ScriptEngine {
    pub fn new() -> Result<Self> {
        Self::with_options(AssetManager::new(), CustomElementRegistry::new(), EngineMode::default())
    }

    pub fn with_mode(mode: EngineMode) -> Result<Self> {
        Self::with_options(AssetManager::new(), CustomElementRegistry::new(), mode)
    }

    pub fn with_assets(assets: AssetManager) -> Result<Self> {
        let mode = assets.mode();
        Self::with_options(assets, CustomElementRegistry::new(), mode)
    }

    pub fn with_assets_and_custom(assets: AssetManager, custom_registry: CustomElementRegistry) -> Result<Self> {
        let mode = assets.mode();
        Self::with_options(assets, custom_registry, mode)
    }

    pub fn with_options(
        assets: AssetManager,
        custom_registry: CustomElementRegistry,
        mode: EngineMode,
    ) -> Result<Self> {
        let lua = Lua::new();
        let commands = Arc::new(RwLock::new(HashMap::new()));
        let mode_lock = Arc::new(RwLock::new(mode));
        let dpi_scale = Arc::new(RwLock::new(1.0));
        let dirty = Arc::new(AtomicBool::new(true));

        Self::setup_globals_in_lua(&lua, &commands, &assets, mode, &dpi_scale, &dirty)?;

        let inner = Arc::new(RwLock::new(ScriptEngineInner {
            lua,
            last_script: None,
        }));

        Ok(Self {
            inner,
            commands,
            assets,
            custom_registry,
            mode: mode_lock,
            dpi_scale,
            dirty,
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }

    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Release);
    }

    pub fn clear_dirty(&self) {
        self.dirty.store(false, Ordering::Release);
    }

    pub fn dpi_scale(&self) -> f32 {
        *self.dpi_scale.read()
    }

    pub fn set_dpi_scale(&self, scale: f32) {
        let valid_scale = scale.max(0.5);
        *self.dpi_scale.write() = valid_scale;
        let inner = self.inner.read();
        let _ = inner.lua.globals().set("__DPI_SCALE__", valid_scale);
        if let Ok(engine_tbl) = inner.lua.globals().get::<Table>("engine") {
            let _ = engine_tbl.set("dpi_scale", valid_scale);
        }
    }

    pub fn mode(&self) -> EngineMode {
        *self.mode.read()
    }

    pub fn set_mode(&self, mode: EngineMode) {
        *self.mode.write() = mode;
        self.assets.set_mode(mode);
        // Also update globals in current Lua instance
        let inner = self.inner.read();
        let _ = inner.lua.globals().set("__DEBUG__", mode.is_debug());
        let _ = inner.lua.globals().set("__RELEASE__", mode.is_release());
        let _ = inner.lua.globals().set("__MODE__", mode.as_str());
        if let Ok(engine_tbl) = inner.lua.globals().get::<Table>("engine") {
            let _ = engine_tbl.set("mode", mode.as_str());
            let _ = engine_tbl.set("is_debug", mode.is_debug());
            let _ = engine_tbl.set("is_release", mode.is_release());
        }
    }

    pub fn assets(&self) -> &AssetManager {
        &self.assets
    }

    pub fn custom_registry(&self) -> &CustomElementRegistry {
        &self.custom_registry
    }

    fn setup_globals_in_lua(
        lua: &Lua,
        commands: &Arc<RwLock<HashMap<String, NativeHandler>>>,
        assets: &AssetManager,
        mode: EngineMode,
        dpi_scale: &Arc<RwLock<f32>>,
        dirty: &Arc<AtomicBool>,
    ) -> Result<()> {
        let globals = lua.globals();

        // 1. Injected mode flags
        globals.set("__DEBUG__", mode.is_debug())?;
        globals.set("__RELEASE__", mode.is_release())?;
        globals.set("__MODE__", mode.as_str())?;

        // 2. Native invoke command handler
        let commands_clone = commands.clone();
        let dirty_clone = dirty.clone();
        let invoke_fn = lua.create_function(move |l, (cmd, payload): (String, Value)| {
            dirty_clone.store(true, Ordering::Release);
            let json_val: serde_json::Value = match payload {
                Value::Nil => serde_json::Value::Null,
                _ => l.from_value(payload)?,
            };

            let handler = {
                let cmds = commands_clone.read();
                cmds.get(&cmd).cloned()
            };

            match handler {
                Some(h) => match h(&json_val) {
                    Ok(res) => l.to_value(&res),
                    Err(e) => Err(mlua::Error::RuntimeError(format!("Invoke error: {}", e))),
                },
                None => Err(mlua::Error::RuntimeError(format!("Command '{}' not found", cmd))),
            }
        })?;

        let engine_table = lua.create_table()?;
        engine_table.set("mode", mode.as_str())?;
        engine_table.set("is_debug", mode.is_debug())?;
        engine_table.set("is_release", mode.is_release())?;
        engine_table.set("invoke", invoke_fn)?;

        // Repaint / dirty flag controls
        let dirty_request = dirty.clone();
        let repaint_fn = lua.create_function(move |_, ()| {
            dirty_request.store(true, Ordering::Release);
            Ok(())
        })?;
        engine_table.set("repaint", repaint_fn.clone())?;
        engine_table.set("request_paint", repaint_fn)?;

        // 3. Pointer and cursor control
        let set_pointer_fn = lua.create_function(|_l, shape_name: String| {
            let shape = PointerShape::from_str_name(&shape_name);
            #[cfg(windows)]
            {
                crate::input::win32::apply_win32_cursor(shape);
            }
            Ok(shape.to_str_name())
        })?;
        engine_table.set("set_pointer", set_pointer_fn.clone())?;
        engine_table.set("set_cursor", set_pointer_fn)?;

        let reset_pointer_fn = lua.create_function(|_l, ()| {
            #[cfg(windows)]
            {
                crate::input::win32::apply_win32_cursor(PointerShape::Default);
            }
            Ok(true)
        })?;
        engine_table.set("reset_pointer", reset_pointer_fn.clone())?;
        engine_table.set("reset_cursor", reset_pointer_fn)?;

        // 4. Asset loading
        let assets_clone = assets.clone();
        let load_asset_fn = lua.create_function(move |l, path: String| {
            if let Some(text) = assets_clone.load_text(&path) {
                l.to_value(&text)
            } else {
                Ok(Value::Nil)
            }
        })?;
        engine_table.set("load_text_asset", load_asset_fn)?;

        let assets_req = assets.clone();
        let require_asset_fn = lua.create_function(move |l, path: String| {
            if let Some(code) = assets_req.load_text(&path) {
                l.load(&code).eval::<Value>()
            } else {
                Err(mlua::Error::RuntimeError(format!("Asset '{}' not found", path)))
            }
        })?;
        engine_table.set("require_asset", require_asset_fn)?;

        // 5. HMR reload callback registration from Lua
        let reload_hooks_table = lua.create_table()?;
        globals.set("__luminate_reload_hooks", reload_hooks_table)?;

        let on_reload_fn = lua.create_function(|l, callback: Function| {
            let globals = l.globals();
            let hooks: Table = globals.get("__luminate_reload_hooks")?;
            let len = hooks.raw_len();
            hooks.raw_set(len + 1, callback)?;
            Ok(())
        })?;
        engine_table.set("on_reload", on_reload_fn)?;

        // 6. Logging helper
        let log_fn = lua.create_function(move |_l, msg: String| {
            if mode.is_debug() {
                println!("[Lua:DEBUG] {}", msg);
            } else {
                log::info!("[Lua] {}", msg);
            }
            Ok(())
        })?;
        engine_table.set("log", log_fn)?;

        // 7. DPI Scaling helpers
        globals.set("__DPI_SCALE__", *dpi_scale.read())?;
        engine_table.set("dpi_scale", *dpi_scale.read())?;

        let dpi_get = dpi_scale.clone();
        let get_dpi_fn = lua.create_function(move |_, ()| Ok(*dpi_get.read()))?;
        engine_table.set("get_dpi_scale", get_dpi_fn)?;

        let dpi_calc = dpi_scale.clone();
        let scale_fn = lua.create_function(move |_, val: f32| Ok(val * *dpi_calc.read()))?;
        engine_table.set("scale", scale_fn)?;

        globals.set("engine", engine_table)?;
        lua.load(UI_DSL).exec()?;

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
        self.mark_dirty();
        let mut inner = self.inner.write();
        inner.lua.load(script).exec()?;
        inner.last_script = Some(script.to_string());
        Ok(())
    }

    /// Extract serializable fields from Lua's global `state` table.
    pub fn extract_state(&self) -> Option<serde_json::Value> {
        let inner = self.inner.read();
        Self::extract_state_in_lua(&inner.lua)
    }

    fn extract_state_in_lua(lua: &Lua) -> Option<serde_json::Value> {
        let globals = lua.globals();
        let state_val: Value = globals.get("state").ok()?;
        match state_val {
            Value::Table(tbl) => {
                let mut map = serde_json::Map::new();
                for pair in tbl.pairs::<Value, Value>() {
                    if let Ok((k, v)) = pair {
                        let key_str = match k {
                            Value::String(s) => s.to_str().ok().map(|s| s.to_string()),
                            Value::Integer(i) => Some(i.to_string()),
                            _ => None,
                        };
                        if let Some(key) = key_str {
                            if let Ok(json_val) = lua.from_value::<serde_json::Value>(v) {
                                map.insert(key, json_val);
                            }
                        }
                    }
                }
                Some(serde_json::Value::Object(map))
            }
            _ => None,
        }
    }

    /// Restore saved state into Lua's global `state` table.
    pub fn restore_state(&self, saved_state: &serde_json::Value) -> Result<()> {
        let inner = self.inner.read();
        Self::restore_state_in_lua(&inner.lua, saved_state)
    }

    fn restore_state_in_lua(lua: &Lua, saved_state: &serde_json::Value) -> Result<()> {
        if let Some(obj) = saved_state.as_object() {
            let globals = lua.globals();
            let current_state_val: Value = globals.get("state").unwrap_or(Value::Nil);
            let target_tbl = match current_state_val {
                Value::Table(tbl) => tbl,
                _ => {
                    let tbl = lua.create_table()?;
                    globals.set("state", tbl.clone())?;
                    tbl
                }
            };

            for (k, v) in obj {
                let lua_val = lua.to_value(v)?;
                target_tbl.set(k.as_str(), lua_val)?;
            }
        }
        Ok(())
    }

    fn trigger_reload_hooks_in_lua(lua: &Lua, saved_state: Option<&serde_json::Value>) -> Result<()> {
        let globals = lua.globals();
        let state_arg = match saved_state {
            Some(s) => lua.to_value(s)?,
            None => Value::Nil,
        };

        // 1. Call global function `on_reload(state)` if defined in the script
        if let Ok(hook) = globals.get::<Function>("on_reload") {
            if let Err(e) = hook.call::<()>(state_arg.clone()) {
                eprintln!("[HMR:Lua] Warning: on_reload global hook returned error: {:?}", e);
            }
        }

        // 2. Call registered callbacks in `__luminate_reload_hooks`
        if let Ok(hooks_tbl) = globals.get::<Table>("__luminate_reload_hooks") {
            for pair in hooks_tbl.pairs::<Value, Function>() {
                if let Ok((_, f)) = pair {
                    if let Err(e) = f.call::<()>(state_arg.clone()) {
                        eprintln!("[HMR:Lua] Warning: on_reload callback returned error: {:?}", e);
                    }
                }
            }
        }

        Ok(())
    }

    /// Re-evaluates the last loaded script with state preservation and cache clearing.
    pub fn reload(&self) -> Result<()> {
        let last_script = {
            let inner = self.inner.read();
            inner.last_script.clone()
        };

        if let Some(script) = last_script {
            self.reload_script(&script)
        } else {
            Ok(())
        }
    }

    /// Safely hot-reloads with a new script string:
    /// 1. Extracts current state from the running VM.
    /// 2. Clears text asset cache so required modules re-read from disk.
    /// 3. Compiles and runs the new script in a fresh isolated Lua VM.
    /// 4. If execution succeeds, restores state and calls reload hooks.
    /// 5. Atomically replaces the Lua VM.
    /// If execution fails, returns Err without touching the running VM (no crashes).
    pub fn reload_script(&self, new_script: &str) -> Result<()> {
        // 1. Extract current state
        let saved_state = self.extract_state();

        // 2. Clear asset text cache so fresh files are loaded
        self.assets.clear_cache();

        // 3. Compile in a fresh Lua VM
        let new_lua = Lua::new();
        let mode = *self.mode.read();
        Self::setup_globals_in_lua(&new_lua, &self.commands, &self.assets, mode, &self.dpi_scale, &self.dirty)?;

        // Execute new script — if it fails, error is returned here, keeping current VM untouched!
        new_lua.load(new_script).exec()?;

        // 4. Restore state
        if let Some(ref state) = saved_state {
            let _ = Self::restore_state_in_lua(&new_lua, state);
        }

        // 5. Trigger reload hooks
        let _ = Self::trigger_reload_hooks_in_lua(&new_lua, saved_state.as_ref());

        // 6. Swap into active VM
        {
            let mut inner = self.inner.write();
            inner.lua = new_lua;
            inner.last_script = Some(new_script.to_string());
        }

        self.mark_dirty();
        Ok(())
    }

    pub fn render_tree(&self, state: &serde_json::Value) -> Result<UiNode> {
        let inner = self.inner.read();
        let globals = inner.lua.globals();
        let render_fn: Function = globals.get("render")?;

        let lua_state = inner.lua.to_value(state)?;
        let result_tbl: Table = render_fn.call(lua_state)?;

        let parser = NodeParser::new(&inner.lua, &self.custom_registry);
        parser.parse_ui_node(&result_tbl)
    }

    pub fn trigger_event(&self, event_name: &str, payload: &serde_json::Value) -> Result<()> {
        self.mark_dirty();
        let inner = self.inner.read();
        let globals = inner.lua.globals();
        if let Ok(handler) = globals.get::<Function>(event_name) {
            let lua_payload = inner.lua.to_value(payload)?;
            handler.call::<()>(lua_payload)?;
        }
        Ok(())
    }

    pub fn with_lua<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&Lua) -> R,
    {
        let inner = self.inner.read();
        f(&inner.lua)
    }
}
