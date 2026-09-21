use crate::assets::AssetManager;
use crate::core::geom::ComputedLayout;
use crate::core::Color;
use crate::custom::CustomElementRegistry;
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use crate::render::font_cache::FontCache;
use crate::render::image_cache::ImageCache;
use crate::tree::node::{NodeStyle, TextStroke, UiNode};
use crate::tree::widgets::ElementKind;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateRectRgn, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, LineTo, MoveToEx,
    SelectClipRgn, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    HDC, HGDIOBJ, TRANSPARENT,
};
use windows::Win32::Graphics::GdiPlus::{
    GdiplusStartup, GdiplusStartupInput, GdipAddPathArc, GdipAddPathLine, GdipClosePathFigure,
    GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush,
    GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawEllipse, GdipDrawImageRectRect, GdipDrawPath, GdipFillEllipse,
    GdipFillPath, GdipResetClip, GdipSetClipPath, GdipSetInterpolationMode, GdipSetSmoothingMode, CombineModeReplace, FillModeAlternate, GpBrush, GpGraphics, GpImage, GpPath, GpPen,
    InterpolationModeHighQualityBicubic, SmoothingModeAntiAlias, UnitPixel,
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

#[derive(Clone)]
pub struct Win32GdiRenderer {
    pub font_cache: Arc<RwLock<FontCache>>,
    pub image_cache: Arc<RwLock<ImageCache>>,
    pub custom_registry: CustomElementRegistry,
    pub dpi_scale: f32,
}

unsafe impl Send for Win32GdiRenderer {}
unsafe impl Sync for Win32GdiRenderer {}

impl Win32GdiRenderer {
    pub fn new() -> Self {
        ensure_gdiplus();
        Self {
            font_cache: Arc::new(RwLock::new(FontCache::new())),
            image_cache: Arc::new(RwLock::new(ImageCache::new())),
            custom_registry: CustomElementRegistry::new(),
            dpi_scale: 1.0,
        }
    }

    pub fn with_custom_registry(registry: CustomElementRegistry) -> Self {
        ensure_gdiplus();
        Self {
            font_cache: Arc::new(RwLock::new(FontCache::new())),
            image_cache: Arc::new(RwLock::new(ImageCache::new())),
            custom_registry: registry,
            dpi_scale: 1.0,
        }
    }

    pub fn set_dpi_scale(&mut self, scale: f32) {
        self.dpi_scale = scale.max(0.5);
    }

    pub fn dpi_scale(&self) -> f32 {
        self.dpi_scale
    }

    pub fn compile_draw_list(
        &self,
        root: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) -> DrawList {
        let mut gui = crate::context::GuiContext::new(AssetManager::new()).unwrap();
        gui.layouts = layouts.clone();
        gui.compile_draw_list(root)
    }

    pub fn render_draw_list(&self, hdc: HDC, assets: &AssetManager, draw_list: &DrawList) {
        for cmd in &draw_list.commands {
            match cmd {
                DrawCmd::PushClipRect(rect) => {
                    unsafe {
                        let rgn = CreateRectRgn(
                            rect.x as i32,
                            rect.y as i32,
                            rect.right() as i32,
                            rect.bottom() as i32,
                        );
                        let _ = SelectClipRgn(hdc, Some(rgn));
                        let _ = DeleteObject(HGDIOBJ(rgn.0));
                    }
                }
                DrawCmd::PopClipRect => {
                    unsafe {
                        let _ = SelectClipRgn(hdc, None);
                    }
                }
                DrawCmd::Rect {
                    rect,
                    radius,
                    fill,
                    border,
                    border_width,
                } => {
                    Self::render_box(
                        hdc,
                        rect.x,
                        rect.y,
                        rect.width,
                        rect.height,
                        *radius,
                        fill.as_ref(),
                        border.as_ref(),
                        *border_width,
                    );
                }
                DrawCmd::Line { p1, p2, color, thickness } => {
                    Self::render_line(hdc, p1.x, p1.y, p2.x, p2.y, color, *thickness);
                }
                DrawCmd::Circle {
                    center,
                    radius,
                    fill,
                    border,
                    border_width,
                } => {
                    Self::render_circle(
                        hdc,
                        center.x,
                        center.y,
                        *radius,
                        fill.as_ref(),
                        border.as_ref(),
                        *border_width,
                    );
                }
                DrawCmd::Text {
                    text,
                    rect,
                    font,
                    font_size,
                    color,
                    stroke,
                    center,
                    bold,
                } => {
                    let r = RECT {
                        left: rect.x as i32,
                        top: rect.y as i32,
                        right: rect.right() as i32,
                        bottom: rect.bottom() as i32,
                    };
                    self.render_text_with_stroke(
                        hdc,
                        assets,
                        text,
                        &r,
                        font.as_deref(),
                        *font_size,
                        color,
                        stroke.as_ref(),
                        *center,
                        *bold,
                    );
                }
                DrawCmd::Custom { layout, type_name, payload } => {
                    if let Some(r) = self.custom_registry.get(type_name) {
                        let cl = ComputedLayout {
                            x: layout.x,
                            y: layout.y,
                            width: layout.width,
                            height: layout.height,
                        };
                        let dummy_style = NodeStyle::default();
                        r.render(hdc.0 as usize, &cl, &dummy_style, payload);
                    }
                }
                DrawCmd::Image { src, rect, border_radius, .. } => {
                    self.render_image(hdc, assets, src, rect, *border_radius);
                }
            }
        }
    }

    pub fn render_color_picker_popup_if_open(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        node: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) {
        if let Some(layout) = layouts.get(&node.id) {
            if let ElementKind::ColorPicker { color, popup, .. } = &node.kind {
                if popup.is_open {
                    let px = popup.x.unwrap_or(layout.x);
                    let py = popup.y.unwrap_or(layout.y + layout.height + 4.0);
                    self.render_color_picker_popup(hdc, assets, px, py, color);
                }
            }
        }

        for child in &node.children {
            self.render_color_picker_popup_if_open(hdc, assets, child, layouts);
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
            let scaled_font_size = (font_size * self.dpi_scale).round();
            let hfont = self.font_cache.write().get_or_create_font(assets, font, scaled_font_size, bold);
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

    pub fn render_image(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        src: &str,
        rect: &DrawRect,
        border_radius: f32,
    ) {
        let image_opt = {
            let cache = self.image_cache.read();
            cache.get_or_load(src, assets)
        };

        if let Some(img) = image_opt {
            if !img.bitmap.is_null() {
                unsafe {
                    let mut graphics: *mut GpGraphics = std::ptr::null_mut();
                    if GdipCreateFromHDC(hdc, &mut graphics).0 == 0 {
                        let _ = GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
                        let _ = GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);

                        let mut clipped = false;
                        if border_radius > 0.0 {
                            let mut path: *mut GpPath = std::ptr::null_mut();
                            if GdipCreatePath(FillModeAlternate, &mut path).0 == 0 {
                                let d = (border_radius * 2.0).min(rect.width).min(rect.height);
                                let x = rect.x;
                                let y = rect.y;
                                let w = rect.width;
                                let h = rect.height;
                                let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                                let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                                let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                                let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                                let _ = GdipClosePathFigure(path);
                                let _ = GdipSetClipPath(graphics, path, CombineModeReplace);
                                let _ = GdipDeletePath(path);
                                clipped = true;
                            }
                        }

                        let _ = GdipDrawImageRectRect(
                            graphics,
                            img.bitmap as *mut GpImage,
                            rect.x,
                            rect.y,
                            rect.width,
                            rect.height,
                            0.0,
                            0.0,
                            img.width as f32,
                            img.height as f32,
                            UnitPixel,
                            std::ptr::null(),
                            0,
                            std::ptr::null_mut(),
                        );

                        if clipped {
                            let _ = GdipResetClip(graphics);
                        }

                        let _ = GdipDeleteGraphics(graphics);
                    }
                }
            }
        }
    }

    pub(crate) fn render_line(
        hdc: HDC,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: &Color,
        thickness: f32,
    ) {
        if thickness > 1.0 {
            unsafe {
                let mut graphics: *mut GpGraphics = std::ptr::null_mut();
                if GdipCreateFromHDC(hdc, &mut graphics).0 != 0 {
                    return;
                }
                let _ = GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);

                let argb = Self::color_to_argb(color);
                let mut pen: *mut GpPen = std::ptr::null_mut();
                if GdipCreatePen1(argb, thickness, UnitPixel, &mut pen as *mut _ as *mut *mut _).0 == 0 {
                    let mut path: *mut GpPath = std::ptr::null_mut();
                    if GdipCreatePath(FillModeAlternate, &mut path).0 == 0 {
                        let _ = GdipAddPathLine(path, x1, y1, x2, y2);
                        let _ = GdipDrawPath(graphics, pen, path);
                        let _ = GdipDeletePath(path);
                    }
                    let _ = GdipDeletePen(pen);
                }
                let _ = GdipDeleteGraphics(graphics);
            }
        } else {
            unsafe {
                let brush = CreateSolidBrush(Self::color_to_colorref(color));
                let old = SelectObject(hdc, HGDIOBJ(brush.0));
                let _ = MoveToEx(hdc, x1 as i32, y1 as i32, None);
                let _ = LineTo(hdc, x2 as i32, y2 as i32);
                SelectObject(hdc, old);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
        }
    }

    pub(crate) fn render_circle(
        hdc: HDC,
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<&Color>,
        border: Option<&Color>,
        border_width: f32,
    ) {
        unsafe {
            let mut graphics: *mut GpGraphics = std::ptr::null_mut();
            if GdipCreateFromHDC(hdc, &mut graphics).0 != 0 {
                return;
            }
            let _ = GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);

            let d = r * 2.0;
            let x = cx - r;
            let y = cy - r;

            if let Some(c) = fill {
                let argb = Self::color_to_argb(c);
                let mut brush: *mut GpBrush = std::ptr::null_mut();
                if GdipCreateSolidFill(argb, &mut brush as *mut _ as *mut *mut _).0 == 0 {
                    let _ = GdipFillEllipse(graphics, brush, x, y, d, d);
                    let _ = GdipDeleteBrush(brush);
                }
            }

            if let Some(bc) = border {
                let argb = Self::color_to_argb(bc);
                let bw = border_width.max(1.0);
                let mut pen: *mut GpPen = std::ptr::null_mut();
                if GdipCreatePen1(argb, bw, UnitPixel, &mut pen as *mut _ as *mut *mut _).0 == 0 {
                    let _ = GdipDrawEllipse(graphics, pen, x, y, d, d);
                    let _ = GdipDeletePen(pen);
                }
            }

            let _ = GdipDeleteGraphics(graphics);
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
