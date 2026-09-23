use crate::assets::AssetManager;
use crate::core::geom::ComputedLayout;
use crate::core::mode::EngineMode;
use crate::custom::CustomElementRegistry;
use crate::hmr::HmrWatcher;
use crate::input::context::{InputContext, UiAction};
use crate::input::pointer::PointerShape;
use crate::layout::LayoutEngine;
use crate::render::draw_list::{DrawList, DrawRect};
use crate::render::Win32GdiRenderer;
use crate::script::ScriptEngine;
use crate::tree::node::UiNode;
use crate::tree::widgets::{ElementKind, TreeNodeItem};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use crate::input::win32::apply_win32_cursor;
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{ScreenToClient, HDC};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, SetCapture};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HTCLIENT, WM_CAPTURECHANGED, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_SETCURSOR,
};

/// Единый координатор и контекст GUI
pub struct GuiContext {
    pub script_engine: ScriptEngine,
    pub layout_engine: LayoutEngine,
    pub input: InputContext,
    #[cfg(windows)]
    pub renderer: Win32GdiRenderer,
    pub assets: AssetManager,
    pub current_tree: Option<UiNode>,
    pub current_draw_list: DrawList,
    pub layouts: HashMap<String, ComputedLayout>,
    pub width: f32,
    pub height: f32,
    pub mode: EngineMode,
    pub entrypoint_path: Option<PathBuf>,
    pub hmr_watcher: Option<HmrWatcher>,
    pub dpi_scale: f32,
    pub is_dirty: bool,
    pub last_state: Option<serde_json::Value>,
}

impl GuiContext {
    pub fn new(assets: AssetManager) -> Result<Self, Box<dyn std::error::Error>> {
        let mode = assets.mode();
        Self::with_options(assets, CustomElementRegistry::new(), mode)
    }

    pub fn with_custom(
        assets: AssetManager,
        custom_registry: CustomElementRegistry,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mode = assets.mode();
        Self::with_options(assets, custom_registry, mode)
    }

    pub fn with_script_engine(script_engine: ScriptEngine, assets: AssetManager) -> Self {
        #[cfg(windows)]
        let renderer = Win32GdiRenderer::new();
        let mode = assets.mode();

        Self {
            script_engine,
            layout_engine: LayoutEngine::new(),
            input: InputContext::new(),
            #[cfg(windows)]
            renderer,
            assets,
            current_tree: None,
            current_draw_list: DrawList::new(),
            layouts: HashMap::new(),
            width: 800.0,
            height: 600.0,
            mode,
            entrypoint_path: None,
            hmr_watcher: None,
            dpi_scale: 1.0,
            is_dirty: true,
            last_state: None,
        }
    }

    pub fn with_options(
        assets: AssetManager,
        custom_registry: CustomElementRegistry,
        mode: EngineMode,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let script_engine =
            ScriptEngine::with_options(assets.clone(), custom_registry.clone(), mode)?;
        #[cfg(windows)]
        let renderer = Win32GdiRenderer::with_custom_registry(custom_registry);

        Ok(Self {
            script_engine,
            layout_engine: LayoutEngine::new(),
            input: InputContext::new(),
            #[cfg(windows)]
            renderer,
            assets,
            current_tree: None,
            current_draw_list: DrawList::new(),
            layouts: HashMap::new(),
            width: 800.0,
            height: 600.0,
            mode,
            entrypoint_path: None,
            hmr_watcher: None,
            dpi_scale: 1.0,
            is_dirty: true,
            last_state: None,
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.is_dirty || self.script_engine.is_dirty()
    }

    pub fn mark_dirty(&mut self) {
        self.is_dirty = true;
        self.script_engine.mark_dirty();
    }

    pub fn dpi_scale(&self) -> f32 {
        self.dpi_scale
    }

    pub fn set_dpi_scale(&mut self, scale: f32) {
        let valid = scale.max(0.5);
        self.dpi_scale = valid;
        #[cfg(windows)]
        self.renderer.set_dpi_scale(valid);
        self.script_engine.set_dpi_scale(valid);
    }

    pub fn mode(&self) -> EngineMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: EngineMode) {
        self.mode = mode;
        self.script_engine.set_mode(mode);
        self.assets.set_mode(mode);
        if mode.is_release() {
            self.hmr_watcher = None;
        }
    }

    /// Включение HMR (Hot Module Reload) для отслеживания скриптов и ассетов.
    pub fn enable_hmr(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.mode.is_release() {
            return Ok(());
        }
        let mut watcher = HmrWatcher::new()?;
        let _ = watcher.watch_asset_manager(&self.assets);
        if let Some(ref entry) = self.entrypoint_path {
            let _ = watcher.watch_file(entry);
            if let Some(parent) = entry.parent() {
                let _ = watcher.watch_dir(parent);
            }
        }
        self.hmr_watcher = Some(watcher);
        Ok(())
    }

    /// Добавить путь или директорию для отслеживания HMR.
    pub fn watch_path(&mut self, path: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(ref mut watcher) = self.hmr_watcher {
            let p = path.as_ref();
            if p.is_dir() {
                watcher.watch_dir(p)?;
            } else if p.exists() {
                watcher.watch_file(p)?;
            }
        }
        Ok(())
    }

    /// Загрузить скрипт из файла и сохранить путь для автоматического HMR.
    pub fn load_script_file(&mut self, path: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error>> {
        let path_buf = path.as_ref().to_path_buf();
        let content = fs::read_to_string(&path_buf)?;
        self.script_engine.load_script(&content)?;

        if let Some(ref mut watcher) = self.hmr_watcher {
            let _ = watcher.watch_file(&path_buf);
            if let Some(parent) = path_buf.parent() {
                let _ = watcher.watch_dir(parent);
            }
        }
        self.entrypoint_path = Some(path_buf);
        Ok(())
    }

    /// Проверить наличие изменений в файлах и выполнить HMR при необходимости.
    /// Возвращает true, если произошла успешная перезагрузка.
    pub fn poll_hmr(&mut self) -> bool {
        if self.mode.is_release() {
            return false;
        }

        let changed_paths = if let Some(ref mut watcher) = self.hmr_watcher {
            watcher.poll_changed()
        } else {
            Vec::new()
        };

        if changed_paths.is_empty() {
            return false;
        }

        println!("[HMR] Изменения обнаружены: {:?}. Перезагрузка модулей Lua...", changed_paths);

        // Инвалидируем кэш ассетов и изображений
        for p in &changed_paths {
            self.assets.invalidate(p);
            #[cfg(windows)]
            self.renderer.image_cache.write().invalidate(&p.to_string_lossy());
        }
        self.assets.clear_cache();
        #[cfg(windows)]
        self.renderer.image_cache.write().clear();

        // Перезагружаем Lua скрипт с сохранением стейта
        let res = if let Some(ref entry) = self.entrypoint_path {
            if let Ok(content) = fs::read_to_string(entry) {
                self.script_engine.reload_script(&content)
            } else {
                self.script_engine.reload()
            }
        } else {
            self.script_engine.reload()
        };

        match res {
            Ok(_) => {
                println!("[HMR] Успешная горячая перезагрузка! Состояние сохранено.");
                true
            }
            Err(e) => {
                eprintln!("[HMR:Ошибка] Не удалось перезагрузить скрипт: {:?}", e);
                false
            }
        }
    }

    /// Обновление интерфейса: опрос HMR, вызов Lua скрипта `render(state)` и вычисление Flexbox геометрии.
    /// Возвращает `true`, если интерфейс действительно изменился и требует перерисовки (`WM_PAINT`).
    pub fn update(&mut self, state: &serde_json::Value, width: f32, height: f32) -> bool {
        let hmr_reloaded = self.poll_hmr();
        let size_changed = (self.width - width).abs() > 0.001 || (self.height - height).abs() > 0.001;
        let state_changed = match &self.last_state {
            Some(last) => last != state,
            None => true,
        };
        let script_dirty = self.script_engine.is_dirty();

        if !self.is_dirty && !script_dirty && !hmr_reloaded && !size_changed && !state_changed {
            return false;
        }

        self.width = width;
        self.height = height;
        self.last_state = Some(state.clone());
        self.is_dirty = false;
        self.script_engine.clear_dirty();

        let mut props = state.clone();
        if let Some(obj) = props.as_object_mut() {
            obj.entry("width").or_insert_with(|| serde_json::json!(width));
            obj.entry("height").or_insert_with(|| serde_json::json!(height));
        }

        match self.script_engine.render_tree(&props) {
            Ok(tree) => {
                let _ = self.layout_engine.compute(&tree, width, height);
                std::mem::swap(&mut self.layouts, self.layout_engine.layouts_mut());
                self.current_draw_list = self.compile_draw_list(&tree);
                self.current_tree = Some(tree);
                true
            }
            Err(e) => {
                log::error!("[GuiContext] render_tree error: {:?}", e);
                eprintln!("[GuiContext] render_tree error: {:?}", e);
                hmr_reloaded
            }
        }
    }

    /// Компиляция виртуального UI-дерева в плоский DrawList
    pub fn compile_draw_list(&self, root: &UiNode) -> DrawList {
        let mut dl = DrawList::new();
        self.compile_node(root, &mut dl);
        self.compile_popups_topmost(root, &mut dl);
        dl
    }

    fn compile_node(&self, node: &UiNode, dl: &mut DrawList) {
        if let Some(layout) = self.layouts.get(&node.id) {
            let rect = DrawRect::new(layout.x, layout.y, layout.width, layout.height);
            let radius = node.style.border_radius;

            if node.style.background_color.is_some() || node.style.border_color.is_some() {
                dl.add_rect(
                    rect,
                    radius,
                    node.style.background_color.clone(),
                    node.style.border_color.clone(),
                    node.style.border_width,
                );
            }

            match &node.kind {
                ElementKind::Widget(w) => {
                    w.compile(node, layout, dl);
                }
                ElementKind::Image { src, tint, .. } => {
                    dl.add_image(src.clone(), rect, tint.clone(), radius);
                }
                ElementKind::Text {
                    text,
                    font_size,
                    color,
                    font,
                    stroke,
                } => {
                    dl.add_text(
                        text,
                        rect,
                        font.clone().or(node.style.font_family.clone()),
                        *font_size,
                        color.clone(),
                        stroke.clone().or(node.style.text_stroke.clone()),
                        false,
                        false,
                    );
                }
                ElementKind::Button { label, font, .. } => {
                    dl.add_text(
                        label,
                        rect,
                        font.clone().or(node.style.font_family.clone()),
                        13.0,
                        crate::core::Color::WHITE,
                        node.style.text_stroke.clone(),
                        true,
                        true,
                    );
                }
                ElementKind::Checkbox { label, checked, .. } => {
                    let box_size = 18.0;
                    let box_top = rect.y + (rect.height - box_size) / 2.0;
                    let check_color = if *checked {
                        crate::core::Color::rgba(0.941, 0.443, 0.522, 1.0)
                    } else {
                        crate::core::Color::rgba(0.13, 0.14, 0.16, 1.0)
                    };
                    dl.add_rect(
                        DrawRect::new(rect.x, box_top, box_size, box_size),
                        3.0,
                        Some(check_color),
                        Some(crate::core::Color::rgba(0.24, 0.25, 0.29, 1.0)),
                        1.0,
                    );

                    if *checked {
                        dl.add_text(
                            "X",
                            DrawRect::new(rect.x, box_top, box_size, box_size),
                            None,
                            11.0,
                            crate::core::Color::WHITE,
                            None,
                            true,
                            true,
                        );
                    }

                    let label_rect = DrawRect::new(
                        rect.x + box_size + 8.0,
                        rect.y,
                        rect.width - box_size - 8.0,
                        rect.height,
                    );
                    dl.add_text(
                        label,
                        label_rect,
                        node.style.font_family.clone(),
                        13.0,
                        crate::core::Color::rgba(0.92, 0.92, 0.94, 1.0),
                        node.style.text_stroke.clone(),
                        false,
                        false,
                    );
                }
                ElementKind::RadioButton { label, selected, .. } => {
                    let circle_size = 16.0;
                    let circle_top = rect.y + (rect.height - circle_size) / 2.0;
                    let center = crate::render::DrawVec2::new(
                        rect.x + circle_size / 2.0,
                        circle_top + circle_size / 2.0,
                    );

                    dl.add_circle(
                        center,
                        circle_size / 2.0,
                        Some(crate::core::Color::rgba(0.13, 0.14, 0.16, 1.0)),
                        Some(crate::core::Color::rgba(0.35, 0.36, 0.42, 1.0)),
                        1.0,
                    );

                    if *selected {
                        dl.add_circle(
                            center,
                            4.0,
                            Some(crate::core::Color::rgba(0.941, 0.443, 0.522, 1.0)),
                            None,
                            0.0,
                        );
                    }

                    let label_rect = DrawRect::new(
                        rect.x + circle_size + 8.0,
                        rect.y,
                        rect.width - circle_size - 8.0,
                        rect.height,
                    );
                    dl.add_text(
                        label,
                        label_rect,
                        node.style.font_family.clone(),
                        13.0,
                        crate::core::Color::rgba(0.92, 0.92, 0.94, 1.0),
                        node.style.text_stroke.clone(),
                        false,
                        false,
                    );
                }
                ElementKind::Slider { label, min, max, value, .. } => {
                    let header_text = format!("{}: {:.1}", label, value);
                    let label_rect = DrawRect::new(rect.x, rect.y, rect.width, 14.0);
                    dl.add_text(
                        header_text,
                        label_rect,
                        node.style.font_family.clone(),
                        11.0,
                        crate::core::Color::rgba(0.85, 0.86, 0.89, 1.0),
                        None,
                        false,
                        false,
                    );

                    let track_top = rect.y + 16.0;
                    let track_height = 8.0;
                    dl.add_rect(
                        DrawRect::new(rect.x, track_top, rect.width, track_height),
                        4.0,
                        Some(crate::core::Color::rgba(0.12, 0.13, 0.15, 1.0)),
                        Some(crate::core::Color::rgba(0.20, 0.21, 0.25, 1.0)),
                        1.0,
                    );

                    let ratio = ((*value - *min) / (*max - *min).max(0.001)).clamp(0.0, 1.0);
                    let fill_w = (rect.width * ratio).max(6.0);
                    dl.add_rect(
                        DrawRect::new(rect.x, track_top, fill_w, track_height),
                        4.0,
                        Some(crate::core::Color::rgba(0.941, 0.443, 0.522, 1.0)),
                        None,
                        0.0,
                    );
                }
                ElementKind::ColorPicker { label, color, .. } => {
                    let box_w = 32.0;
                    let box_h = 18.0;
                    let box_top = rect.y + (rect.height - box_h) / 2.0;
                    dl.add_rect(
                        DrawRect::new(rect.x, box_top, box_w, box_h),
                        3.0,
                        Some(color.clone()),
                        Some(crate::core::Color::WHITE),
                        1.0,
                    );

                    let label_rect = DrawRect::new(
                        rect.x + box_w + 8.0,
                        rect.y,
                        rect.width - box_w - 8.0,
                        rect.height,
                    );
                    dl.add_text(
                        label,
                        label_rect,
                        node.style.font_family.clone(),
                        12.0,
                        crate::core::Color::rgba(0.9, 0.9, 0.9, 1.0),
                        None,
                        false,
                        false,
                    );
                }
                ElementKind::ComboBox { label, items, selected_index, .. } => {
                    let selected_text = items
                        .get(*selected_index)
                        .cloned()
                        .unwrap_or_else(|| "Select...".to_string());
                    dl.add_rect(
                        rect,
                        4.0,
                        Some(crate::core::Color::rgba(0.14, 0.15, 0.18, 1.0)),
                        Some(crate::core::Color::rgba(0.26, 0.28, 0.34, 1.0)),
                        1.0,
                    );

                    let arrow_rect = DrawRect::new(rect.x + rect.width - 20.0, rect.y, 16.0, rect.height);
                    dl.add_text(
                        "v",
                        arrow_rect,
                        None,
                        10.0,
                        crate::core::Color::rgba(0.7, 0.72, 0.78, 1.0),
                        None,
                        true,
                        false,
                    );

                    let val_rect = DrawRect::new(rect.x + 8.0, rect.y, rect.width - 32.0, rect.height);
                    let display_val = if label.is_empty() {
                        selected_text
                    } else {
                        format!("{}: {}", label, selected_text)
                    };
                    dl.add_text(
                        display_val,
                        val_rect,
                        None,
                        12.0,
                        crate::core::Color::rgba(0.95, 0.95, 0.96, 1.0),
                        None,
                        false,
                        false,
                    );
                }
                ElementKind::SelectableList { items, selected_index, .. } => {
                    let item_h = 22.0;
                    for (i, item) in items.iter().enumerate() {
                        let iy = rect.y + i as f32 * item_h;
                        let is_sel = selected_index.map_or(false, |idx| idx == i);
                        let bg = if is_sel {
                            Some(crate::core::Color::rgba(0.941, 0.443, 0.522, 0.35))
                        } else if i % 2 == 0 {
                            Some(crate::core::Color::rgba(0.12, 0.13, 0.15, 1.0))
                        } else {
                            Some(crate::core::Color::rgba(0.10, 0.10, 0.12, 1.0))
                        };
                        dl.add_rect(DrawRect::new(rect.x, iy, rect.width, item_h), 2.0, bg, None, 0.0);
                        let text_rect = DrawRect::new(rect.x + 6.0, iy, rect.width - 12.0, item_h);
                        let col = if is_sel {
                            crate::core::Color::rgba(0.98, 0.75, 0.80, 1.0)
                        } else {
                            crate::core::Color::rgba(0.85, 0.85, 0.88, 1.0)
                        };
                        dl.add_text(item, text_rect, None, 11.5, col, None, false, is_sel);
                    }
                }
                ElementKind::ListBox { label, items, selected_index, visible_items, .. } => {
                    let title_rect = DrawRect::new(rect.x, rect.y, rect.width, 16.0);
                    dl.add_text(
                        label,
                        title_rect,
                        None,
                        11.0,
                        crate::core::Color::rgba(0.85, 0.85, 0.88, 1.0),
                        None,
                        false,
                        false,
                    );

                    let box_top = rect.y + 18.0;
                    let item_h = 22.0;
                    let box_h = *visible_items as f32 * item_h;
                    dl.add_rect(
                        DrawRect::new(rect.x, box_top, rect.width, box_h),
                        4.0,
                        Some(crate::core::Color::rgba(0.11, 0.115, 0.14, 1.0)),
                        Some(crate::core::Color::rgba(0.24, 0.26, 0.32, 1.0)),
                        1.0,
                    );

                    // Scissor Rect / Clipping для ListBox
                    dl.push_clip_rect(DrawRect::new(rect.x, box_top, rect.width, box_h));

                    for (i, item) in items.iter().take(*visible_items).enumerate() {
                        let iy = box_top + i as f32 * item_h;
                        let is_sel = selected_index.map_or(false, |idx| idx == i);
                        if is_sel {
                            dl.add_rect(
                                DrawRect::new(rect.x + 2.0, iy + 1.0, rect.width - 4.0, item_h - 2.0),
                                2.0,
                                Some(crate::core::Color::rgba(0.941, 0.443, 0.522, 0.4)),
                                None,
                                0.0,
                            );
                        }
                        let text_rect = DrawRect::new(rect.x + 8.0, iy, rect.width - 16.0, item_h);
                        let col = if is_sel {
                            crate::core::Color::rgba(0.98, 0.75, 0.80, 1.0)
                        } else {
                            crate::core::Color::rgba(0.86, 0.86, 0.89, 1.0)
                        };
                        dl.add_text(item, text_rect, None, 11.5, col, None, false, is_sel);
                    }

                    dl.pop_clip_rect();
                }
                ElementKind::InputText { label, value, placeholder, is_focused, .. } => {
                    let has_focus = self.input.focused_text.as_ref().map_or(*is_focused, |f| f.node_id == node.id);
                    let border_c = if has_focus {
                        crate::core::Color::rgba(0.941, 0.443, 0.522, 1.0)
                    } else {
                        crate::core::Color::rgba(0.25, 0.27, 0.32, 1.0)
                    };
                    dl.add_rect(
                        rect,
                        4.0,
                        Some(crate::core::Color::rgba(0.12, 0.13, 0.15, 1.0)),
                        Some(border_c),
                        1.0,
                    );

                    let current_text = if let Some(focus) = &self.input.focused_text {
                        if focus.node_id == node.id {
                            &focus.text
                        } else {
                            value
                        }
                    } else {
                        value
                    };

                    let text_rect = DrawRect::new(rect.x + 8.0, rect.y, rect.width - 16.0, rect.height);
                    if current_text.is_empty() && !has_focus {
                        let ph = if label.is_empty() {
                            placeholder.clone()
                        } else {
                            format!("{}: {}", label, placeholder)
                        };
                        dl.add_text(
                            ph,
                            text_rect,
                            None,
                            12.0,
                            crate::core::Color::rgba(0.45, 0.46, 0.52, 1.0),
                            None,
                            false,
                            false,
                        );
                    } else {
                        let mut display_text = if label.is_empty() {
                            current_text.clone()
                        } else {
                            format!("{}: {}", label, current_text)
                        };
                        if has_focus {
                            display_text.push('|'); // Мигающая каретка ввода
                        }
                        dl.add_text(
                            display_text,
                            text_rect,
                            None,
                            12.0,
                            crate::core::Color::rgba(0.95, 0.95, 0.96, 1.0),
                            None,
                            false,
                            false,
                        );
                    }
                }
                ElementKind::InputNumber { label, value, format, .. } => {
                    dl.add_rect(
                        rect,
                        4.0,
                        Some(crate::core::Color::rgba(0.12, 0.13, 0.15, 1.0)),
                        Some(crate::core::Color::rgba(0.25, 0.27, 0.32, 1.0)),
                        1.0,
                    );

                    let btn_w = 20.0;
                    let minus_rect = DrawRect::new(rect.x + rect.width - btn_w * 2.0, rect.y, btn_w, rect.height);
                    dl.add_text(
                        "-",
                        minus_rect,
                        None,
                        13.0,
                        crate::core::Color::rgba(0.7, 0.72, 0.78, 1.0),
                        None,
                        true,
                        true,
                    );

                    let plus_rect = DrawRect::new(rect.x + rect.width - btn_w, rect.y, btn_w, rect.height);
                    dl.add_text(
                        "+",
                        plus_rect,
                        None,
                        13.0,
                        crate::core::Color::rgba(0.7, 0.72, 0.78, 1.0),
                        None,
                        true,
                        true,
                    );

                    let val_str = if format.contains("%.") {
                        format!("{:.2}", value)
                    } else {
                        format!("{:.0}", value)
                    };
                    let text_rect = DrawRect::new(rect.x + 8.0, rect.y, rect.width - btn_w * 2.0 - 4.0, rect.height);
                    let display_val = if label.is_empty() {
                        val_str
                    } else {
                        format!("{}: {}", label, val_str)
                    };
                    dl.add_text(
                        display_val,
                        text_rect,
                        None,
                        12.0,
                        crate::core::Color::rgba(0.95, 0.95, 0.96, 1.0),
                        None,
                        false,
                        false,
                    );
                }
                ElementKind::Separator { label } => {
                    let line_y = rect.y + rect.height / 2.0;
                    if let Some(lbl) = label {
                        let text_rect = DrawRect::new(rect.x + 4.0, rect.y, rect.width - 8.0, rect.height);
                        dl.add_text(
                            lbl,
                            text_rect,
                            None,
                            11.0,
                            crate::core::Color::rgba(0.941, 0.443, 0.522, 1.0),
                            None,
                            false,
                            true,
                        );
                    } else {
                        dl.add_line(
                            crate::render::DrawVec2::new(rect.x, line_y),
                            crate::render::DrawVec2::new(rect.x + rect.width, line_y),
                            crate::core::Color::rgba(0.22, 0.23, 0.27, 1.0),
                            1.0,
                        );
                    }
                }
                ElementKind::TreeView { items, .. } => {
                    let mut curr_y = rect.y;
                    self.compile_tree_view_items(items, rect.x, &mut curr_y, rect.width, 0, dl);
                }
                ElementKind::Table { headers, rows } => {
                    let col_w = rect.width / headers.len().max(1) as f32;
                    let mut curr_y = rect.y;

                    dl.add_rect(
                        DrawRect::new(rect.x, curr_y, rect.width, 22.0),
                        3.0,
                        Some(crate::core::Color::rgba(0.14, 0.15, 0.17, 1.0)),
                        Some(crate::core::Color::rgba(0.22, 0.23, 0.27, 1.0)),
                        1.0,
                    );

                    for (i, h) in headers.iter().enumerate() {
                        let cell_rect = DrawRect::new(rect.x + i as f32 * col_w, curr_y, col_w, 22.0);
                        dl.add_text(
                            h,
                            cell_rect,
                            None,
                            11.0,
                            crate::core::Color::rgba(0.95, 0.50, 0.58, 1.0),
                            None,
                            true,
                            true,
                        );
                    }
                    curr_y += 24.0;

                    for (row_idx, row) in rows.iter().enumerate() {
                        let bg = if row_idx % 2 == 0 {
                            crate::core::Color::rgba(0.11, 0.115, 0.13, 1.0)
                        } else {
                            crate::core::Color::rgba(0.09, 0.095, 0.11, 1.0)
                        };
                        dl.add_rect(DrawRect::new(rect.x, curr_y, rect.width, 20.0), 0.0, Some(bg), None, 0.0);

                        for (i, cell) in row.iter().enumerate() {
                            let cell_rect = DrawRect::new(rect.x + i as f32 * col_w + 4.0, curr_y, col_w - 8.0, 20.0);
                            dl.add_text(
                                cell,
                                cell_rect,
                                None,
                                11.0,
                                crate::core::Color::WHITE,
                                None,
                                false,
                                false,
                            );
                        }
                        curr_y += 21.0;
                    }
                }
                ElementKind::Custom { type_name, payload, .. } => {
                    dl.push(crate::render::DrawCmd::Custom {
                        layout: rect,
                        type_name: type_name.clone(),
                        payload: payload.clone(),
                    });
                }
                _ => {}
            }
        }

        for child in &node.children {
            self.compile_node(child, dl);
        }
    }

    fn compile_tree_view_items(
        &self,
        items: &[TreeNodeItem],
        base_x: f32,
        curr_y: &mut f32,
        width: f32,
        depth: usize,
        dl: &mut DrawList,
    ) {
        let item_h = 22.0;
        let indent = depth as f32 * 14.0;

        for item in items {
            let iy = *curr_y;
            let has_children = !item.children.is_empty();

            if item.is_selected {
                dl.add_rect(
                    DrawRect::new(base_x + indent, iy, width - indent, item_h),
                    2.0,
                    Some(crate::core::Color::rgba(0.941, 0.443, 0.522, 0.35)),
                    None,
                    0.0,
                );
            }

            let arrow_icon = if has_children {
                if item.is_expanded { "v " } else { "> " }
            } else {
                "• "
            };

            let label_rect = DrawRect::new(base_x + indent + 4.0, iy, width - indent - 4.0, item_h);
            let text_to_draw = format!("{}{}", arrow_icon, item.label);
            let color = if item.is_selected {
                crate::core::Color::rgba(0.98, 0.75, 0.80, 1.0)
            } else {
                crate::core::Color::rgba(0.88, 0.88, 0.91, 1.0)
            };

            dl.add_text(text_to_draw, label_rect, None, 11.5, color, None, false, item.is_selected);
            *curr_y += item_h;

            if item.is_expanded && has_children {
                self.compile_tree_view_items(&item.children, base_x, curr_y, width, depth + 1, dl);
            }
        }
    }

    fn compile_popups_topmost(&self, node: &UiNode, dl: &mut DrawList) {
        if let Some(layout) = self.layouts.get(&node.id) {
            match &node.kind {
                ElementKind::ComboBox { items, selected_index, is_open: true, .. } => {
                    let px = layout.x;
                    let py = layout.y + layout.height + 2.0;
                    let pw = layout.width;
                    let item_h = 24.0;
                    let ph = (items.len() as f32 * item_h + 4.0).max(item_h + 4.0);

                    dl.add_rect(
                        DrawRect::new(px, py, pw, ph),
                        4.0,
                        Some(crate::core::Color::rgba(0.12, 0.13, 0.16, 1.0)),
                        Some(crate::core::Color::rgba(0.28, 0.30, 0.36, 1.0)),
                        1.0,
                    );

                    for (i, item) in items.iter().enumerate() {
                        let iy = py + 2.0 + i as f32 * item_h;
                        let is_sel = i == *selected_index;
                        if is_sel {
                            dl.add_rect(
                                DrawRect::new(px + 2.0, iy, pw - 4.0, item_h),
                                2.0,
                                Some(crate::core::Color::rgba(0.941, 0.443, 0.522, 0.35)),
                                None,
                                0.0,
                            );
                        }
                        let text_rect = DrawRect::new(px + 8.0, iy, pw - 16.0, item_h);
                        let col = if is_sel {
                            crate::core::Color::rgba(0.96, 0.70, 0.75, 1.0)
                        } else {
                            crate::core::Color::rgba(0.88, 0.88, 0.90, 1.0)
                        };
                        dl.add_text(item, text_rect, None, 12.0, col, None, false, is_sel);
                    }
                }
                ElementKind::Tooltip { text, is_visible: true } => {
                    let px = layout.x;
                    let py = layout.y - 28.0;
                    let pw = layout.width.max(60.0);
                    let ph = 24.0;
                    dl.add_rect(
                        DrawRect::new(px, py, pw, ph),
                        4.0,
                        Some(crate::core::Color::rgba(0.08, 0.08, 0.10, 0.95)),
                        Some(crate::core::Color::rgba(0.35, 0.36, 0.42, 1.0)),
                        1.0,
                    );
                    let text_rect = DrawRect::new(px + 6.0, py, pw - 12.0, ph);
                    dl.add_text(text, text_rect, None, 11.0, crate::core::Color::rgba(0.95, 0.95, 0.96, 1.0), None, true, false);
                }
                ElementKind::Popup(cfg) if cfg.is_open => {
                    let px = cfg.x.unwrap_or(layout.x);
                    let py = cfg.y.unwrap_or(layout.y + layout.height + 4.0);
                    dl.add_rect(
                        DrawRect::new(px, py, cfg.width, cfg.height),
                        6.0,
                        Some(crate::core::Color::rgba(0.09, 0.095, 0.11, 1.0)),
                        Some(crate::core::Color::rgba(0.24, 0.25, 0.30, 1.0)),
                        1.5,
                    );
                    if let Some(title) = &cfg.title {
                        let header_rect = DrawRect::new(px + 12.0, py + 8.0, cfg.width - 24.0, 18.0);
                        dl.add_text(
                            title,
                            header_rect,
                            None,
                            13.0,
                            crate::core::Color::rgba(0.95, 0.50, 0.58, 1.0),
                            None,
                            false,
                            true,
                        );
                    }
                }
                _ => {}
            }
        }

        for child in &node.children {
            self.compile_popups_topmost(child, dl);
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

    #[cfg(windows)]
    pub fn handle_char(&mut self, hwnd: HWND, c: char) {
        let actions = self.input.handle_char(c);
        self.execute_ui_actions(hwnd, actions);
    }

    #[cfg(windows)]
    pub fn handle_key_down(&mut self, hwnd: HWND, vk_code: u32) {
        let actions = self.input.handle_key_down(vk_code);
        self.execute_ui_actions(hwnd, actions);
    }

    /// Обработка сообщений Windows (Win32 WndProc dispatcher)
    #[cfg(windows)]
    pub fn handle_win32_message(
        &mut self,
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match msg {
            windows::Win32::UI::WindowsAndMessaging::WM_DPICHANGED => {
                let new_dpi_x = (wparam.0 & 0xFFFF) as u32;
                let new_scale = new_dpi_x as f32 / 96.0;
                self.set_dpi_scale(new_scale);

                let rect_ptr = lparam.0 as *const windows::Win32::Foundation::RECT;
                if !rect_ptr.is_null() {
                    let r = unsafe { &*rect_ptr };
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                            hwnd,
                            None,
                            r.left,
                            r.top,
                            r.right - r.left,
                            r.bottom - r.top,
                            windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                                | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                        );
                    }
                }
                Some(LRESULT(0))
            }
            WM_ERASEBKGND => Some(LRESULT(1)),
            WM_SETCURSOR => {
                // lparam LOWORD - это hit-test код (HTCLIENT, HTLEFT, HTRIGHT, HTCAPTION и т.д.)
                let hit_test_code = (lparam.0 & 0xFFFF) as u32;

                // Если курсор над неклиентской областью (рамка ресайза, системный заголовок, кнопки окна),
                // МЫ НЕ ТРОГАЕМ ЕГО и отдаем в DefWindowProcW для правильного отображения стрелок ресайза!
                if hit_test_code != HTCLIENT {
                    return None;
                }

                let mut pt = windows::Win32::Foundation::POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                    let _ = ScreenToClient(hwnd, &mut pt);
                }
                let mx = pt.x as f32;
                let my = pt.y as f32;

                let shape = if let Some(tree) = &self.current_tree {
                    self.input.resolve_cursor(tree, &self.layouts, mx, my)
                } else {
                    PointerShape::Default
                };

                apply_win32_cursor(shape);
                Some(LRESULT(1))
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                if let Some(tree) = &self.current_tree {
                    let actions = self.input.handle_mouse_down(x, y, tree, &self.layouts);
                    self.execute_ui_actions(hwnd, actions);
                }
                None
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                let actions = self.input.handle_mouse_move(x, y, &self.layouts);
                self.execute_ui_actions(hwnd, actions);
                None
            }
            WM_LBUTTONUP => {
                let actions = self.input.handle_mouse_up();
                self.execute_ui_actions(hwnd, actions);
                None
            }
            WM_CAPTURECHANGED => {
                let current_capture = unsafe { GetCapture() };
                if current_capture != hwnd {
                    self.input.drag.stop();
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    #[cfg(windows)]
    fn execute_ui_actions(&mut self, hwnd: HWND, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::TriggerEvent { event, payload } => {
                    self.is_dirty = true;
                    let _ = self.script_engine.trigger_event(&event, &payload);
                    unsafe {
                        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
                    }
                }
                UiAction::CaptureMouse => unsafe {
                    if GetCapture() != hwnd {
                        SetCapture(hwnd);
                    }
                },
                UiAction::ReleaseMouse => {
                    // ReleaseCapture нельзя вызывать здесь напрямую, так как GuiContext удерживается мьютексом.
                    // Освобождение захвата мыши безопасно выполняется оконным циклом снаружи блокировки.
                },
                UiAction::Repaint => {
                    self.is_dirty = true;
                    unsafe {
                        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
                    }
                }
            }
        }
    }
}
