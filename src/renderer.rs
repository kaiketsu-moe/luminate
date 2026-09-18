use crate::assets::AssetManager;
use crate::custom::CustomElementRegistry;
use crate::tree::{Color, ComputedLayout, ElementKind, TextStroke, UiNode};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, FillRect,
    SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_NORMAL,
    HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::Graphics::GdiPlus::{
    GdiplusStartup, GdiplusStartupInput, GdipAddPathArc, GdipAddPathLine, GdipClosePathFigure,
    GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush,
    GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawPath, GdipFillPath,
    GdipSetSmoothingMode, FillModeAlternate, GpBrush, GpGraphics, GpPath, GpPen,
    SmoothingModeAntiAlias, UnitPixel,
};

static GDIP_INITIALIZED: AtomicBool = AtomicBool::new(false);
static mut GDIP_TOKEN: usize = 0;

fn ensure_gdiplus() {
    if !GDIP_INITIALIZED.swap(true, Ordering::SeqCst) {
        unsafe {
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                DebugEventCallback: 0,
                SuppressBackgroundThread: windows::core::BOOL(0),
                SuppressExternalCodecs: windows::core::BOOL(0),
            };
            let mut token: usize = 0;
            let status = GdiplusStartup(&mut token, &input, std::ptr::null_mut());
            if status.0 == 0 {
                GDIP_TOKEN = token;
            }
        }
    }
}

#[derive(Default)]
pub struct FontCache {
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
                        }
                    }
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
                CLEARTYPE_QUALITY,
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
    pub custom_registry: CustomElementRegistry,
}

unsafe impl Send for Win32GdiRenderer {}
unsafe impl Sync for Win32GdiRenderer {}

impl Win32GdiRenderer {
    pub fn new() -> Self {
        ensure_gdiplus();
        Self {
            font_cache: Arc::new(RwLock::new(FontCache::new())),
            custom_registry: CustomElementRegistry::new(),
        }
    }

    pub fn with_custom_registry(registry: CustomElementRegistry) -> Self {
        ensure_gdiplus();
        Self {
            font_cache: Arc::new(RwLock::new(FontCache::new())),
            custom_registry: registry,
        }
    }

    pub fn render_tree(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        root: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) {
        // Проход 1: Основные элементы интерфейса
        self.render_node(hdc, assets, root, layouts);

        // Проход 2 (Overlay / Topmost Z-Index): Всплывающие модальные окна и popup (ColorPicker и т.д.)
        // Это гарантирует, что popup ВСЕГДА рисуется ПОВЕРХ слайдеров, кнопок и других блоков
        self.render_popups_topmost(hdc, assets, root, layouts);
    }

    fn render_popups_topmost(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        node: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) {
        if let Some(layout) = layouts.get(&node.id) {
            match &node.kind {
                ElementKind::ColorPicker { color, popup, .. } if popup.is_open => {
                    let px = popup.x.unwrap_or(layout.x);
                    let py = popup.y.unwrap_or(layout.y + layout.height + 4.0);
                    self.render_color_picker_popup(hdc, assets, px, py, color);
                }
                ElementKind::Popup(cfg) if cfg.is_open => {
                    let px = cfg.x.unwrap_or(layout.x);
                    let py = cfg.y.unwrap_or(layout.y + layout.height + 4.0);
                    // Рендерим базовый модальный контейнер
                    Self::render_box(
                        hdc,
                        px,
                        py,
                        cfg.width,
                        cfg.height,
                        6.0,
                        Some(&Color::rgba(0.09, 0.095, 0.11, 1.0)),
                        Some(&Color::rgba(0.24, 0.25, 0.30, 1.0)),
                        1.5,
                    );
                    if let Some(title) = &cfg.title {
                        let header_rect = RECT {
                            left: (px + 12.0) as i32,
                            top: (py + 8.0) as i32,
                            right: (px + cfg.width - 12.0) as i32,
                            bottom: (py + 26.0) as i32,
                        };
                        self.render_text_with_stroke(
                            hdc,
                            assets,
                            title,
                            &header_rect,
                            None,
                            13.0,
                            &Color::rgba(0.95, 0.50, 0.58, 1.0),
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
            self.render_popups_topmost(hdc, assets, child, layouts);
        }
    }

    fn render_node(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        node: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) {
        if let Some(layout) = layouts.get(&node.id) {
            let left = layout.x;
            let top = layout.y;
            let width = layout.width;
            let height = layout.height;
            let radius = node.style.border_radius;

            let rect = RECT {
                left: left as i32,
                top: top as i32,
                right: (left + width) as i32,
                bottom: (top + height) as i32,
            };

            // 1. Отрисовка фона и обводки элемента
            if node.style.background_color.is_some() || node.style.border_color.is_some() {
                Self::render_box(
                    hdc,
                    left,
                    top,
                    width,
                    height,
                    radius,
                    node.style.background_color.as_ref(),
                    node.style.border_color.as_ref(),
                    node.style.border_width,
                );
            }

            // 2. Отрисовка элементов
            match &node.kind {
                ElementKind::Text { text, font_size, color, font, stroke } => {
                    self.render_text_with_stroke(
                        hdc,
                        assets,
                        text,
                        &rect,
                        font.as_deref().or(node.style.font_family.as_deref()),
                        *font_size,
                        color,
                        stroke.as_ref().or(node.style.text_stroke.as_ref()),
                        false,
                        false,
                    );
                }
                ElementKind::Button { label, font, .. } => {
                    self.render_text_with_stroke(
                        hdc,
                        assets,
                        label,
                        &rect,
                        font.as_deref().or(node.style.font_family.as_deref()),
                        13.0,
                        &Color::WHITE,
                        node.style.text_stroke.as_ref(),
                        true,
                        true,
                    );
                }
                ElementKind::Checkbox { label, checked, .. } => {
                    let box_size = 18.0;
                    let box_top = top + (height - box_size) / 2.0;
                    let check_color = if *checked {
                        Color::rgba(0.94, 0.44, 0.52, 1.0)
                    } else {
                        Color::rgba(0.13, 0.14, 0.16, 1.0)
                    };
                    Self::render_box(
                        hdc,
                        left,
                        box_top,
                        box_size,
                        box_size,
                        3.0,
                        Some(&check_color),
                        Some(&Color::rgba(0.24, 0.25, 0.29, 1.0)),
                        1.0,
                    );

                    if *checked {
                        let text_rect = RECT {
                            left: left as i32,
                            top: box_top as i32,
                            right: (left + box_size) as i32,
                            bottom: (box_top + box_size) as i32,
                        };
                        self.render_text_with_stroke(
                            hdc,
                            assets,
                            "X",
                            &text_rect,
                            None,
                            11.0,
                            &Color::WHITE,
                            None,
                            true,
                            true,
                        );
                    }

                    let label_rect = RECT {
                        left: (left + box_size + 8.0) as i32,
                        top: top as i32,
                        right: (left + width) as i32,
                        bottom: (top + height) as i32,
                    };
                    self.render_text_with_stroke(
                        hdc,
                        assets,
                        label,
                        &label_rect,
                        node.style.font_family.as_deref(),
                        13.0,
                        &Color::rgba(0.92, 0.92, 0.94, 1.0),
                        node.style.text_stroke.as_ref(),
                        false,
                        false,
                    );
                }
                ElementKind::Slider { label, min, max, value, .. } => {
                    let header_text = format!("{}: {:.1}", label, value);
                    let label_rect = RECT {
                        left: left as i32,
                        top: top as i32,
                        right: (left + width) as i32,
                        bottom: (top + 14.0) as i32,
                    };
                    self.render_text_with_stroke(
                        hdc,
                        assets,
                        &header_text,
                        &label_rect,
                        node.style.font_family.as_deref(),
                        11.0,
                        &Color::rgba(0.85, 0.86, 0.89, 1.0),
                        None,
                        false,
                        false,
                    );

                    let track_top = top + 16.0;
                    let track_height = 8.0;
                    Self::render_box(
                        hdc,
                        left,
                        track_top,
                        width,
                        track_height,
                        4.0,
                        Some(&Color::rgba(0.12, 0.13, 0.15, 1.0)),
                        Some(&Color::rgba(0.20, 0.21, 0.25, 1.0)),
                        1.0,
                    );

                    let ratio = ((*value - *min) / (*max - *min).max(0.001)).clamp(0.0, 1.0);
                    let fill_w = (width * ratio).max(6.0);
                    Self::render_box(
                        hdc,
                        left,
                        track_top,
                        fill_w,
                        track_height,
                        4.0,
                        Some(&Color::rgba(0.94, 0.44, 0.52, 1.0)),
                        None,
                        0.0,
                    );
                }
                ElementKind::ColorPicker { label, color, .. } => {
                    let box_w = 32.0;
                    let box_h = 18.0;
                    let box_top = top + (height - box_h) / 2.0;

                    Self::render_box(
                        hdc,
                        left,
                        box_top,
                        box_w,
                        box_h,
                        3.0,
                        Some(color),
                        Some(&Color::WHITE),
                        1.0,
                    );

                    let label_rect = RECT {
                        left: (left + box_w + 8.0) as i32,
                        top: top as i32,
                        right: (left + width) as i32,
                        bottom: (top + height) as i32,
                    };
                    self.render_text_with_stroke(
                        hdc,
                        assets,
                        label,
                        &label_rect,
                        node.style.font_family.as_deref(),
                        12.0,
                        &Color::rgba(0.9, 0.9, 0.9, 1.0),
                        None,
                        false,
                        false,
                    );
                }
                ElementKind::Table { headers, rows } => {
                    let col_w = width / headers.len().max(1) as f32;
                    let mut curr_y = top;

                    Self::render_box(
                        hdc,
                        left,
                        curr_y,
                        width,
                        22.0,
                        3.0,
                        Some(&Color::rgba(0.14, 0.15, 0.17, 1.0)),
                        Some(&Color::rgba(0.22, 0.23, 0.27, 1.0)),
                        1.0,
                    );

                    for (i, h) in headers.iter().enumerate() {
                        let cell_rect = RECT {
                            left: (left + i as f32 * col_w) as i32,
                            top: curr_y as i32,
                            right: (left + (i + 1) as f32 * col_w) as i32,
                            bottom: (curr_y + 22.0) as i32,
                        };
                        self.render_text_with_stroke(
                            hdc,
                            assets,
                            h,
                            &cell_rect,
                            None,
                            11.0,
                            &Color::rgba(0.95, 0.50, 0.58, 1.0),
                            None,
                            true,
                            true,
                        );
                    }
                    curr_y += 24.0;

                    for (row_idx, row) in rows.iter().enumerate() {
                        let bg = if row_idx % 2 == 0 {
                            Color::rgba(0.11, 0.115, 0.13, 1.0)
                        } else {
                            Color::rgba(0.09, 0.095, 0.11, 1.0)
                        };
                        Self::render_box(hdc, left, curr_y, width, 20.0, 0.0, Some(&bg), None, 0.0);

                        for (i, cell) in row.iter().enumerate() {
                            let cell_rect = RECT {
                                left: (left + i as f32 * col_w + 4.0) as i32,
                                top: curr_y as i32,
                                right: (left + (i + 1) as f32 * col_w - 4.0) as i32,
                                bottom: (curr_y + 20.0) as i32,
                            };
                            self.render_text_with_stroke(
                                hdc,
                                assets,
                                cell,
                                &cell_rect,
                                None,
                                11.0,
                                &Color::WHITE,
                                None,
                                false,
                                false,
                            );
                        }
                        curr_y += 21.0;
                    }
                }
                ElementKind::Custom { type_name, payload, renderer } => {
                    if let Some(r) = renderer {
                        r.render(hdc.0 as usize, layout, &node.style, payload);
                    } else if let Some(r) = self.custom_registry.get(type_name) {
                        r.render(hdc.0 as usize, layout, &node.style, payload);
                    }
                }
                _ => {}
            }
        }

        // Рендерим дочерние элементы
        for child in &node.children {
            self.render_node(hdc, assets, child, layouts);
        }
    }

    pub(crate) fn render_text_with_stroke(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        text: &str,
        rect: &RECT,
        font: Option<&str>,
        font_size: f32,
        color: &Color,
        stroke: Option<&TextStroke>,
        center: bool,
        bold: bool,
    ) {
        unsafe {
            SetBkMode(hdc, TRANSPARENT);
            let hfont = self.font_cache.write().get_or_create_font(assets, font, font_size, bold);
            let old_font = SelectObject(hdc, HGDIOBJ(hfont.0));

            let mut wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let len = wide_text.len();
            if len > 1 {
                let format = DT_VCENTER | DT_SINGLELINE | (if center { DT_CENTER } else { windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(0) });

                if let Some(s) = stroke {
                    SetTextColor(hdc, Self::color_to_colorref(&s.color));
                    let offsets = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)];
                    for (ox, oy) in offsets {
                        let mut stroke_rect = RECT {
                            left: rect.left + ox,
                            top: rect.top + oy,
                            right: rect.right + ox,
                            bottom: rect.bottom + oy,
                        };
                        DrawTextW(hdc, &mut wide_text[..len - 1], &mut stroke_rect, format);
                    }
                }

                SetTextColor(hdc, Self::color_to_colorref(color));
                let mut draw_rect = *rect;
                DrawTextW(hdc, &mut wide_text[..len - 1], &mut draw_rect, format);
            }

            SelectObject(hdc, old_font);
        }
    }

    pub(crate) fn render_box(
        hdc: HDC,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        bg: Option<&Color>,
        border: Option<&Color>,
        border_width: f32,
    ) {
        if r > 1.0 || border.is_some() {
            let r = r.min(w / 2.0).min(h / 2.0);
            let d = r * 2.0;

            unsafe {
                let mut graphics: *mut GpGraphics = std::ptr::null_mut();
                if GdipCreateFromHDC(hdc, &mut graphics).0 != 0 {
                    return;
                }

                let _ = GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);

                let mut path: *mut GpPath = std::ptr::null_mut();
                if GdipCreatePath(FillModeAlternate, &mut path).0 != 0 {
                    let _ = GdipDeleteGraphics(graphics);
                    return;
                }

                if r > 1.0 {
                    let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                    let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                    let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                    let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                } else {
                    let _ = GdipAddPathLine(path, x, y, x + w, y);
                    let _ = GdipAddPathLine(path, x + w, y, x + w, y + h);
                    let _ = GdipAddPathLine(path, x + w, y + h, x, y + h);
                }
                let _ = GdipClosePathFigure(path);

                if let Some(c) = bg {
                    let argb = Self::color_to_argb(c);
                    let mut brush: *mut GpBrush = std::ptr::null_mut();
                    if GdipCreateSolidFill(argb, &mut brush as *mut _ as *mut *mut _).0 == 0 {
                        let _ = GdipFillPath(graphics, brush, path);
                        let _ = GdipDeleteBrush(brush);
                    }
                }

                if let Some(bc) = border {
                    let argb = Self::color_to_argb(bc);
                    let bw = border_width.max(1.0);
                    let mut pen: *mut GpPen = std::ptr::null_mut();
                    if GdipCreatePen1(argb, bw, UnitPixel, &mut pen as *mut _ as *mut *mut _).0 == 0 {
                        let _ = GdipDrawPath(graphics, pen, path);
                        let _ = GdipDeletePen(pen);
                    }
                }

                let _ = GdipDeletePath(path);
                let _ = GdipDeleteGraphics(graphics);
            }
        } else if let Some(c) = bg {
            let color_ref = Self::color_to_colorref(c);
            let rect = RECT {
                left: x as i32,
                top: y as i32,
                right: (x + w) as i32,
                bottom: (y + h) as i32,
            };
            unsafe {
                let brush = CreateSolidBrush(color_ref);
                FillRect(hdc, &rect, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
        }
    }

    fn color_to_argb(c: &Color) -> u32 {
        let a = (c.a.clamp(0.0, 1.0) * 255.0) as u32;
        let r = (c.r.clamp(0.0, 1.0) * 255.0) as u32;
        let g = (c.g.clamp(0.0, 1.0) * 255.0) as u32;
        let b = (c.b.clamp(0.0, 1.0) * 255.0) as u32;
        (a << 24) | (r << 16) | (g << 8) | b
    }

    pub(crate) fn color_to_colorref(c: &Color) -> COLORREF {
        let r = (c.r.clamp(0.0, 1.0) * 255.0) as u32;
        let g = (c.g.clamp(0.0, 1.0) * 255.0) as u32;
        let b = (c.b.clamp(0.0, 1.0) * 255.0) as u32;
        COLORREF(r | (g << 8) | (b << 16))
    }
}
