use crate::assets::AssetManager;
use crate::custom::CustomElementRegistry;
use crate::draw_list::DrawList;
use crate::draw_list_builder::DrawListBuilder;
use crate::input::{InputState, UiAction};
use crate::layout::LayoutEngine;
#[cfg(windows)]
use crate::pointer::win32::apply_win32_cursor;
use crate::script::ScriptEngine;
use crate::tree::{ComputedLayout, UiNode};
#[cfg(windows)]
use crate::Win32GdiRenderer;
use std::collections::HashMap;
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{InvalidateRect, HDC};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_SETCURSOR,
};

/// Единый координатор и контекст GUI
pub struct GuiContext {
    pub script_engine: ScriptEngine,
    pub layout_engine: LayoutEngine,
    pub input_state: InputState,
    #[cfg(windows)]
    pub renderer: Win32GdiRenderer,
    pub assets: AssetManager,
    pub current_tree: Option<UiNode>,
    pub current_draw_list: DrawList,
    pub layouts: HashMap<String, ComputedLayout>,
    pub width: f32,
    pub height: f32,
}

impl GuiContext {
    pub fn new(assets: AssetManager) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_custom(assets, CustomElementRegistry::new())
    }

    pub fn with_custom(
        assets: AssetManager,
        custom_registry: CustomElementRegistry,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let script_engine =
            ScriptEngine::with_assets_and_custom(assets.clone(), custom_registry.clone())?;
        #[cfg(windows)]
        let renderer = Win32GdiRenderer::with_custom_registry(custom_registry);

        Ok(Self {
            script_engine,
            layout_engine: LayoutEngine::new(),
            input_state: InputState::new(),
            #[cfg(windows)]
            renderer,
            assets,
            current_tree: None,
            current_draw_list: DrawList::new(),
            layouts: HashMap::new(),
            width: 800.0,
            height: 600.0,
        })
    }

    /// Обновление интерфейса: вызов Lua скрипта `render(state)` и вычисление Flexbox геометрии
    pub fn update(&mut self, state: &serde_json::Value, width: f32, height: f32) -> bool {
        self.width = width;
        self.height = height;

        if let Ok(tree) = self.script_engine.render_tree(state) {
            let _ = self.layout_engine.compute(&tree, width, height);
            self.layouts = self.layout_engine.layouts().clone();
            self.current_draw_list = DrawListBuilder::build(&tree, &self.layouts);
            self.current_tree = Some(tree);
            true
        } else {
            false
        }
    }

    /// Отрисовка скомпилированного DrawList в целевой HDC
    #[cfg(windows)]
    pub fn render(&self, hdc: HDC) {
        if let Some(tree) = &self.current_tree {
            self.renderer.render_draw_list(hdc, &self.assets, &self.current_draw_list);
            self.renderer
                .render_color_picker_popup_if_open(hdc, &self.assets, tree, &self.layouts);
        }
    }

    /// Отрисовка кастомного DrawList (например, оверлея ESP поверх игры)
    #[cfg(windows)]
    pub fn render_custom_draw_list(&self, hdc: HDC, custom_draw_list: &DrawList) {
        self.renderer.render_draw_list(hdc, &self.assets, custom_draw_list);
    }

    /// Обработка сообщений Windows (Win32 WndProc dispatcher)
    #[cfg(windows)]
    pub fn handle_win32_message(
        &mut self,
        hwnd: HWND,
        msg: u32,
        _wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match msg {
            WM_ERASEBKGND => Some(LRESULT(1)),
            WM_SETCURSOR => {
                let mut pt = windows::Win32::Foundation::POINT::default();
                let mut wnd_rect = RECT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                    let _ = GetWindowRect(hwnd, &mut wnd_rect);
                }
                let mx = (pt.x - wnd_rect.left) as f32;
                let my = (pt.y - wnd_rect.top) as f32;

                let shape = if let Some(tree) = &self.current_tree {
                    self.input_state.resolve_cursor(tree, &self.layouts, mx, my)
                } else {
                    crate::pointer::PointerShape::Default
                };

                apply_win32_cursor(shape);
                Some(LRESULT(1))
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                if let Some(tree) = &self.current_tree {
                    let actions = self.input_state.handle_mouse_down(x, y, tree, &self.layouts);
                    self.execute_ui_actions(hwnd, actions);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                let actions = self.input_state.handle_mouse_move(x, y, &self.layouts);
                self.execute_ui_actions(hwnd, actions);
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let actions = self.input_state.handle_mouse_up();
                self.execute_ui_actions(hwnd, actions);
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    #[cfg(windows)]
    fn execute_ui_actions(&self, hwnd: HWND, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::TriggerEvent { event, payload } => {
                    let _ = self.script_engine.trigger_event(&event, &payload);
                }
                UiAction::StartDrag(_) => {}
                UiAction::CaptureMouse => unsafe {
                    SetCapture(hwnd);
                },
                UiAction::ReleaseMouse => unsafe {
                    let _ = ReleaseCapture();
                },
                UiAction::Repaint => unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                },
            }
        }
    }
}
