use crate::assets::AssetManager;
use crate::tree::{Color, ComputedLayout, ElementKind, UiNode};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, FillRect,
    GetStockObject, RoundRect, SelectObject, SetBkMode, SetTextColor, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DEFAULT_QUALITY, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    FW_BOLD, FW_NORMAL, HDC, HFONT, HGDIOBJ, NULL_PEN, OUT_DEFAULT_PRECIS, TRANSPARENT,
};

#[derive(Default)]
pub struct FontCache {
    // Храним сырой адрес (usize) для потокобезопасности Send+Sync
    loaded_memory_fonts: HashMap<String, usize>,
    gdi_fonts: HashMap<(String, i32, bool), usize>,
}

unsafe impl Send for FontCache {}
unsafe impl Sync for FontCache {}

impl FontCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_create_font(
        &mut self,
        assets: &AssetManager,
        font_path: Option<&str>,
        size: f32,
        bold: bool,
    ) -> HFONT {
        let size_px = -(size.max(8.0) as i32);
        let weight = if bold { FW_BOLD } else { FW_NORMAL };

        let face_name = if let Some(path) = font_path {
            if !self.loaded_memory_fonts.contains_key(path) {
                // ПРОВЕРКА СУЩЕСТВОВАНИЯ ФАЙЛА ШРИФТА:
                if let Some(font_bytes) = assets.load(path) {
                    let mut num_fonts: u32 = 0;
                    unsafe {
                        let handle = AddFontMemResourceEx(
                            font_bytes.as_ptr() as *const _,
                            font_bytes.len() as u32,
                            None,
                            &mut num_fonts,
                        );
                        if !handle.is_invalid() {
                            self.loaded_memory_fonts.insert(path.to_string(), handle.0 as usize);
                            log::info!("[FontCache] Успешно загружен кастомный шрифт: {}", path);
                        } else {
                            log::warn!("[FontCache] Ошибка регистрации шрифта: {}", path);
                        }
                    }
                } else {
                    log::warn!("[FontCache] Шрифт '{}' не найден в ассетах! Fallback на Segoe UI.", path);
                }
            }
            Self::extract_family_name(path)
        } else {
            "Segoe UI".to_string()
        };

        let key = (face_name.clone(), size_px, bold);
        if let Some(&hfont_addr) = self.gdi_fonts.get(&key) {
            return HFONT(hfont_addr as *mut core::ffi::c_void);
        }

        let wide_face: Vec<u16> = face_name.encode_utf16().chain(std::iter::once(0)).collect();
        let hfont = unsafe {
            CreateFontW(
                size_px,
                0,
                0,
                0,
                weight.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                DEFAULT_QUALITY,
                DEFAULT_PITCH.0 as u32,
                windows::core::PCWSTR(wide_face.as_ptr()),
            )
        };

        self.gdi_fonts.insert(key, hfont.0 as usize);
        hfont
    }

    fn extract_family_name(path: &str) -> String {
        let filename = path.split('/').last().unwrap_or(path);
        let name = filename.split('.').next().unwrap_or(filename);
        let family = name.split('-').next().unwrap_or(name);
        if family.is_empty() {
            "Segoe UI".to_string()
        } else {
            family.to_string()
        }
    }
}

#[derive(Clone)]
pub struct Win32GdiRenderer {
    pub font_cache: Arc<RwLock<FontCache>>,
}

unsafe impl Send for Win32GdiRenderer {}
unsafe impl Sync for Win32GdiRenderer {}

impl Win32GdiRenderer {
    pub fn new() -> Self {
        Self {
            font_cache: Arc::new(RwLock::new(FontCache::new())),
        }
    }

    pub fn render_tree(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        node: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) {
        if let Some(layout) = layouts.get(&node.id) {
            let left = layout.x as i32;
            let top = layout.y as i32;
            let right = (layout.x + layout.width) as i32;
            let bottom = (layout.y + layout.height) as i32;
            let rect = RECT { left, top, right, bottom };

            // Скругление (border-radius)
            let radius = (node.style.border_radius * 2.0) as i32;

            // 1. Отрисовка фона (с поддержкой скругления border-radius)
            if let Some(bg) = &node.style.background_color {
                let color_ref = Self::color_to_colorref(bg);
                unsafe {
                    let brush = CreateSolidBrush(color_ref);
                    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));

                    if radius > 0 {
                        let null_pen = GetStockObject(NULL_PEN);
                        let old_pen = SelectObject(hdc, null_pen);

                        let _ = RoundRect(hdc, left, top, right + 1, bottom + 1, radius, radius);

                        SelectObject(hdc, old_pen);
                    } else {
                        FillRect(hdc, &rect, brush);
                    }

                    SelectObject(hdc, old_brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }
            }

            // 2. Отрисовка контента элемента
            match &node.kind {
                ElementKind::Text { text, font_size, color, font } => unsafe {
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, Self::color_to_colorref(color));

                    let hfont = self.font_cache.write().get_or_create_font(
                        assets,
                        font.as_deref().or(node.style.font_family.as_deref()),
                        *font_size,
                        false,
                    );
                    let old_font = SelectObject(hdc, HGDIOBJ(hfont.0));

                    let mut wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
                    let mut draw_rect = rect;
                    let len = wide_text.len();
                    if len > 1 {
                        DrawTextW(
                            hdc,
                            &mut wide_text[..len - 1],
                            &mut draw_rect,
                            DT_VCENTER | DT_SINGLELINE,
                        );
                    }

                    SelectObject(hdc, old_font);
                },
                ElementKind::Button { label, font, .. } => unsafe {
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, COLORREF(0x00FFFFFF));

                    let hfont = self.font_cache.write().get_or_create_font(
                        assets,
                        font.as_deref().or(node.style.font_family.as_deref()),
                        14.0,
                        true,
                    );
                    let old_font = SelectObject(hdc, HGDIOBJ(hfont.0));

                    let mut wide_text: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
                    let mut draw_rect = rect;
                    let len = wide_text.len();
                    if len > 1 {
                        DrawTextW(
                            hdc,
                            &mut wide_text[..len - 1],
                            &mut draw_rect,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }

                    SelectObject(hdc, old_font);
                },
                _ => {}
            }
        }

        // Рендерим дочерние элементы
        for child in &node.children {
            self.render_tree(hdc, assets, child, layouts);
        }
    }

    fn color_to_colorref(c: &Color) -> COLORREF {
        let r = (c.r.clamp(0.0, 1.0) * 255.0) as u32;
        let g = (c.g.clamp(0.0, 1.0) * 255.0) as u32;
        let b = (c.b.clamp(0.0, 1.0) * 255.0) as u32;
        COLORREF(r | (g << 8) | (b << 16))
    }
}
