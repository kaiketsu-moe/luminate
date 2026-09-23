#![allow(unsafe_op_in_unsafe_fn)]

use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::backends::native::ffi::*;
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use crate::render::gpu::{GpuFontAtlasData, GpuMesh};
use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

pub struct NativeDx11Renderer {
    raw: *mut LuminateDx11Backend,
    pub mesh: GpuMesh,
    pub font_atlas: GpuFontAtlasData,
    pub font_texture_srv: *mut c_void,
    pub vsync_enabled: bool,
    cmd_buffer: Vec<LuminateDrawCmd>,
    clip_stack: Vec<[f32; 4]>,
}

impl NativeDx11Renderer {
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let raw = luminate_dx11_create_for_hwnd(hwnd.0 as *mut c_void, width, height);
        if raw.is_null() {
            return Err("Failed to create C++ DirectX 11 backend for HWND".into());
        }

        Self::init_with_backend(raw, assets)
    }

    pub unsafe fn from_existing(
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let raw = luminate_dx11_create_from_device(device.as_raw(), context.as_raw());
        if raw.is_null() {
            return Err("Failed to create C++ DirectX 11 backend from existing device/context".into());
        }

        Self::init_with_backend(raw, assets)
    }

    pub unsafe fn from_swap_chain(
        swap_chain: &IDXGISwapChain,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let raw = luminate_dx11_create_from_swapchain(swap_chain.as_raw());
        if raw.is_null() {
            return Err("Failed to create C++ DirectX 11 backend from swap chain".into());
        }

        Self::init_with_backend(raw, assets)
    }

    unsafe fn init_with_backend(
        raw: *mut LuminateDx11Backend,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let font_bytes = assets
            .load("assets/fonts/Inter-Regular.ttf")
            .or_else(|| assets.load("fonts/Inter-Regular.ttf"))
            .unwrap_or_else(|| {
                std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
                    .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"))
                    .unwrap_or_default()
            });

        let mut atlas_data = GpuFontAtlasData::new(&font_bytes, 24.0)?;
        if let Some(logo_bytes) = assets.load("assets/logo.png").or_else(|| assets.load("logo.png")) {
            atlas_data.pack_image("assets/logo.png", &logo_bytes);
        }

        let font_texture_srv = luminate_dx11_create_texture(
            raw,
            atlas_data.pixels.as_ptr() as *const c_void,
            atlas_data.width,
            atlas_data.height,
        );

        if font_texture_srv.is_null() {
            luminate_dx11_destroy(raw);
            return Err("Failed to upload font atlas texture to DirectX 11 GPU".into());
        }

        Ok(Self {
            raw,
            mesh: GpuMesh::new(),
            font_atlas: atlas_data,
            font_texture_srv,
            vsync_enabled: true,
            cmd_buffer: Vec::with_capacity(128),
            clip_stack: Vec::with_capacity(16),
        })
    }

    pub fn release_render_target(&mut self) {
        if !self.raw.is_null() {
            unsafe { luminate_dx11_release_render_target(self.raw); }
        }
    }

    pub unsafe fn resize(&mut self, width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
        if self.raw.is_null() {
            return Err("NativeDx11Renderer is uninitialized".into());
        }
        let ok = luminate_dx11_resize(self.raw, width, height);
        if !ok {
            return Err("Failed to resize DirectX 11 C++ swap chain".into());
        }
        Ok(())
    }

    pub fn create_texture(&mut self, pixels_rgba32: &[u8], width: u32, height: u32) -> *mut c_void {
        if self.raw.is_null() || pixels_rgba32.is_empty() || width == 0 || height == 0 {
            return std::ptr::null_mut();
        }
        unsafe {
            luminate_dx11_create_texture(self.raw, pixels_rgba32.as_ptr() as *const c_void, width, height)
        }
    }

    pub fn destroy_texture(&mut self, texture_srv: *mut c_void) {
        if !self.raw.is_null() && !texture_srv.is_null() {
            unsafe { luminate_dx11_destroy_texture(self.raw, texture_srv); }
        }
    }

    pub fn compile_draw_list_to_mesh(&mut self, draw_list: &DrawList) {
        self.mesh.clear();
        self.clip_stack.clear();

        for cmd in &draw_list.commands {
            match cmd {
                DrawCmd::PushClipRect(rect) => {
                    let clip = [rect.x, rect.y, rect.width, rect.height];
                    self.clip_stack.push(clip);
                    self.mesh.set_clip_rect(clip);
                }
                DrawCmd::PopClipRect => {
                    self.clip_stack.pop();
                    let clip = self
                        .clip_stack
                        .last()
                        .copied()
                        .unwrap_or([0.0, 0.0, 65535.0, 65535.0]);
                    self.mesh.set_clip_rect(clip);
                }
                DrawCmd::Rect {
                    rect,
                    radius,
                    fill,
                    border,
                    border_width,
                } => {
                    if let Some(bg) = fill {
                        if *radius > 1.0 {
                            self.mesh.add_rect_rounded_filled(rect, *radius, bg);
                        } else {
                            self.mesh.add_rect_filled(rect, bg);
                        }
                    }
                    if let Some(bc) = border {
                        self.mesh.add_rect_border(rect, *border_width, bc);
                    }
                }
                DrawCmd::Line { p1, p2, color, thickness } => {
                    self.mesh.add_line(p1, p2, *thickness, color);
                }
                DrawCmd::Circle {
                    center,
                    radius,
                    fill,
                    border,
                    border_width,
                } => {
                    if let Some(c) = fill {
                        self.mesh.add_circle_filled(center, *radius, c);
                    }
                    if let Some(bc) = border {
                        let _ = bc;
                        let _ = border_width;
                    }
                }
                DrawCmd::Text {
                    text,
                    rect,
                    font_size,
                    color,
                    center,
                    ..
                } => {
                    let scale = *font_size / self.font_atlas.font_size;
                    let (measured_w, measured_h) = self.font_atlas.measure_text(text, *font_size);

                    let start_x = if *center {
                        rect.x + (rect.width - measured_w) * 0.5
                    } else {
                        rect.x
                    };
                    let start_y = rect.y + (rect.height - measured_h) * 0.5;

                    let mut cur_x = start_x;
                    for c in text.chars() {
                        if let Some(glyph) = self.font_atlas.get_glyph(c) {
                            if glyph.width > 0.0 && glyph.height > 0.0 {
                                let gx = cur_x + glyph.offset_x * scale;
                                let gy = start_y + glyph.offset_y * scale;
                                let gw = glyph.width * scale;
                                let gh = glyph.height * scale;

                                let char_rect = DrawRect::new(gx, gy, gw, gh);
                                self.mesh.add_rect_textured(&char_rect, glyph.uv, color, 1);
                            }
                            cur_x += glyph.advance_width * scale;
                        } else {
                            cur_x += self.font_atlas.font_size * 0.5 * scale;
                        }
                    }
                }
                DrawCmd::Image { src, rect, tint, .. } => {
                    let uv = self.font_atlas.get_image_uv(src).unwrap_or([0.0, 0.0, 0.0, 0.0]);
                    let color = tint.clone().unwrap_or(Color::WHITE);
                    self.mesh.add_rect_textured(rect, uv, &color, 1);
                }
                DrawCmd::Custom { .. } => {}
            }
        }
    }

    fn prepare_draw_data(&mut self, width: f32, height: f32) -> LuminateDrawData {
        self.cmd_buffer.clear();

        for call in &self.mesh.draw_calls {
            if call.index_count == 0 {
                continue;
            }

            let texture_id = if call.texture_id == 1 {
                self.font_texture_srv as u64
            } else if call.texture_id >= 2 {
                call.texture_id as u64
            } else {
                0
            };

            self.cmd_buffer.push(LuminateDrawCmd {
                elem_count: call.index_count,
                idx_offset: call.index_offset,
                vtx_offset: 0,
                clip_rect: call.clip_rect,
                texture_id,
            });
        }

        LuminateDrawData {
            vtx_buffer: self.mesh.vertices.as_ptr() as *const LuminateVertex,
            vtx_count: self.mesh.vertices.len() as u32,
            idx_buffer: self.mesh.indices.as_ptr(),
            idx_count: self.mesh.indices.len() as u32,
            cmd_buffer: self.cmd_buffer.as_ptr(),
            cmd_count: self.cmd_buffer.len() as u32,
            display_size: [width, height],
        }
    }

    pub unsafe fn render(
        &mut self,
        width: f32,
        height: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.raw.is_null() {
            return Err("NativeDx11Renderer is uninitialized".into());
        }

        let draw_data = self.prepare_draw_data(width, height);
        let (cr, cg, cb, ca, do_clear) = match clear_color {
            Some(c) => (c.r, c.g, c.b, c.a, true),
            None => (0.0, 0.0, 0.0, 1.0, false),
        };

        let ok = luminate_dx11_render(
            self.raw,
            &draw_data,
            cr, cg, cb, ca,
            do_clear,
            self.vsync_enabled,
        );

        if !ok {
            return Err("Native DX11 render failed".into());
        }

        Ok(())
    }

    pub unsafe fn render_to_swap_chain(
        &mut self,
        swap_chain: &IDXGISwapChain,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.raw.is_null() {
            return Err("NativeDx11Renderer is uninitialized".into());
        }

        let desc = swap_chain.GetDesc()?;
        let width = desc.BufferDesc.Width as f32;
        let height = desc.BufferDesc.Height as f32;

        let draw_data = self.prepare_draw_data(width, height);
        let ok = luminate_dx11_render_to_swapchain(
            self.raw,
            swap_chain.as_raw(),
            &draw_data,
        );

        if !ok {
            return Err("Native DX11 render_to_swapchain failed".into());
        }

        Ok(())
    }

    pub unsafe fn render_to_rtv(
        &mut self,
        rtv: &ID3D11RenderTargetView,
        width: f32,
        height: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.raw.is_null() {
            return Err("NativeDx11Renderer is uninitialized".into());
        }

        let draw_data = self.prepare_draw_data(width, height);
        let ok = luminate_dx11_render_to_rtv(
            self.raw,
            rtv.as_raw(),
            &draw_data,
            width,
            height,
        );

        if !ok {
            return Err("Native DX11 render_to_rtv failed".into());
        }

        Ok(())
    }
}

impl Drop for NativeDx11Renderer {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            if !self.font_texture_srv.is_null() {
                unsafe { luminate_dx11_destroy_texture(self.raw, self.font_texture_srv); }
                self.font_texture_srv = std::ptr::null_mut();
            }
            unsafe { luminate_dx11_destroy(self.raw); }
            self.raw = std::ptr::null_mut();
        }
    }
}

unsafe impl Send for NativeDx11Renderer {}
unsafe impl Sync for NativeDx11Renderer {}
