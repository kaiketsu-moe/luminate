#![allow(unsafe_op_in_unsafe_fn)]

use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::backends::dx11::device::Dx11DeviceContext;
use crate::render::backends::dx11::font_atlas::DxFontAtlas;
use crate::render::backends::dx11::mesh::DxMesh;
use crate::render::backends::dx11::shaders::{compile_shader, DxConstantBuffer, HLSL_2D_SHADER};
use crate::render::backends::dx11::state::Dx11StateGuard;
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use std::mem::size_of;
use windows::core::PCSTR;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11InputLayout,
    ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER,
    D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BLEND_SRC_ALPHA, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_CPU_ACCESS_WRITE, D3D11_CULL_NONE, D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD,
    D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32_FLOAT;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;

pub struct Win32Dx11Renderer {
    pub device_ctx: Dx11DeviceContext,
    pub mesh: DxMesh,
    pub font_atlas: DxFontAtlas,
    pub vertex_buffer: Option<ID3D11Buffer>,
    pub vertex_buffer_capacity: usize,
    pub index_buffer: Option<ID3D11Buffer>,
    pub index_buffer_capacity: usize,
    pub constant_buffer: Option<ID3D11Buffer>,
    pub vertex_shader: Option<ID3D11VertexShader>,
    pub pixel_shader: Option<ID3D11PixelShader>,
    pub input_layout: Option<ID3D11InputLayout>,
    pub blend_state: Option<ID3D11BlendState>,
    pub rasterizer_state: Option<ID3D11RasterizerState>,
    pub sampler_state: Option<ID3D11SamplerState>,
    pub vsync_enabled: bool,
    clip_stack: Vec<[f32; 4]>,
}

impl Win32Dx11Renderer {
    /// Создание DX11-рендерера с собственным SwapChain для окна HWND
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device_ctx = Dx11DeviceContext::new_for_hwnd(hwnd, width, height)?;
        Self::init_with_context(device_ctx, assets)
    }

    /// Инициализация DX11-рендерера поверх существующего устройства (для хуков Present в играх)
    pub unsafe fn from_existing(
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device_ctx = Dx11DeviceContext::from_existing(device, context);
        Self::init_with_context(device_ctx, assets)
    }

    /// Инициализация DX11-рендерера напрямую из существующего SwapChain (для хуков Present в играх)
    pub unsafe fn from_swap_chain(
        swap_chain: &IDXGISwapChain,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device_ctx = Dx11DeviceContext::from_swap_chain(swap_chain)?;
        Self::init_with_context(device_ctx, assets)
    }

    /// Сброс кэшированного RenderTargetView.
    /// ОБЯЗАТЕЛЬНО вызывать перед `swap_chain.ResizeBuffers(...)` в хуках изменения разрешения игры,
    /// чтобы не вызывать ошибку DXGI_ERROR_INVALID_CALL.
    pub fn release_render_target(&mut self) {
        self.device_ctx.release_render_target();
    }

    /// Ресайз SwapChain и RenderTargetView при изменении размера окна
    pub unsafe fn resize(&mut self, width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
        self.device_ctx.resize(width, height)
    }

    unsafe fn init_with_context(
        device_ctx: Dx11DeviceContext,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device = &device_ctx.device;

        // 1. Компиляция 2D шейдеров (HLSL)
        let vs_blob = compile_shader(HLSL_2D_SHADER, "VSMain", "vs_4_0")?;
        let ps_blob = compile_shader(HLSL_2D_SHADER, "PSMain", "ps_4_0")?;

        let mut vs: Option<ID3D11VertexShader> = None;
        let mut ps: Option<ID3D11PixelShader> = None;

        device.CreateVertexShader(
            std::slice::from_raw_parts(vs_blob.GetBufferPointer() as *const u8, vs_blob.GetBufferSize()),
            None,
            Some(&mut vs),
        )?;
        device.CreatePixelShader(
            std::slice::from_raw_parts(ps_blob.GetBufferPointer() as *const u8, ps_blob.GetBufferSize()),
            None,
            Some(&mut ps),
        )?;

        // 2. Input Layout для структуры DxVertex { pos: [f32; 2], uv: [f32; 2], col: u32 }
        let input_elements = [
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"POSITION\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 0,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"TEXCOORD\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 8,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"COLOR\0".as_ptr()),
                SemanticIndex: 0,
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
                InputSlot: 0,
                AlignedByteOffset: 16,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
        ];

        let mut layout: Option<ID3D11InputLayout> = None;
        device.CreateInputLayout(
            &input_elements,
            std::slice::from_raw_parts(vs_blob.GetBufferPointer() as *const u8, vs_blob.GetBufferSize()),
            Some(&mut layout),
        )?;

        // 3. Константный буфер для ортографической проекции
        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<DxConstantBuffer>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut cb: Option<ID3D11Buffer> = None;
        device.CreateBuffer(&cb_desc, None, Some(&mut cb))?;

        // 4. Blend State (стандартная альфа-прозрачность)
        let rt_blend = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: windows::core::BOOL(1),
            SrcBlend: D3D11_BLEND_SRC_ALPHA,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let blend_desc = D3D11_BLEND_DESC {
            AlphaToCoverageEnable: windows::core::BOOL(0),
            IndependentBlendEnable: windows::core::BOOL(0),
            RenderTarget: [rt_blend; 8],
        };
        let mut blend_state: Option<ID3D11BlendState> = None;
        device.CreateBlendState(&blend_desc, Some(&mut blend_state))?;

        // 5. Rasterizer State (без отсечения граней + включение ножниц Scissor)
        let rs_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            ScissorEnable: windows::core::BOOL(1),
            DepthClipEnable: windows::core::BOOL(1),
            ..Default::default()
        };
        let mut rs: Option<ID3D11RasterizerState> = None;
        device.CreateRasterizerState(&rs_desc, Some(&mut rs))?;

        // 6. Sampler State для текстур (Linear + Clamp)
        let sampler_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: windows::Win32::Graphics::Direct3D11::D3D11_COMPARISON_ALWAYS,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler: Option<ID3D11SamplerState> = None;
        device.CreateSamplerState(&sampler_desc, Some(&mut sampler))?;

        // 7. Инициализация шрифтового атласа и упаковка изображений
        let font_bytes = assets
            .load("assets/fonts/Inter-Regular.ttf")
            .or_else(|| assets.load("fonts/Inter-Regular.ttf"))
            .unwrap_or_else(|| {
                // Вшитый базовый TTF шрифт Segoe UI из Windows
                std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
                    .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"))
                    .unwrap_or_default()
            });

        let mut atlas_data = crate::render::gpu::GpuFontAtlasData::new(&font_bytes, 24.0)?;
        if let Some(logo_bytes) = assets.load("assets/logo.png").or_else(|| assets.load("logo.png")) {
            atlas_data.pack_image("assets/logo.png", &logo_bytes);
        }

        let font_atlas = DxFontAtlas::new(atlas_data, device)?;

        Ok(Self {
            device_ctx,
            mesh: DxMesh::new(),
            font_atlas,
            vertex_buffer: None,
            vertex_buffer_capacity: 0,
            index_buffer: None,
            index_buffer_capacity: 0,
            constant_buffer: cb,
            vertex_shader: vs,
            pixel_shader: ps,
            input_layout: layout,
            blend_state,
            rasterizer_state: rs,
            sampler_state: sampler,
            vsync_enabled: true,
            clip_stack: Vec::new(),
        })
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        self.vsync_enabled = enabled;
    }

    /// Компиляция плоского потока DrawList в вершины и индексы сетки DxMesh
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
                    let scale = *font_size / self.font_atlas.font_size();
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
                            cur_x += self.font_atlas.font_size() * 0.5 * scale;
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

    /// Выполнение аппаратного рендера на GPU через Direct3D 11 в собственное окно HWND (с вызовом Present)
    pub unsafe fn render(
        &mut self,
        width: f32,
        height: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let context = &self.device_ctx.context;
        let w = width.max(1.0);
        let h = height.max(1.0);

        // 1. Установка вьюпорта
        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: w,
            Height: h,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        context.RSSetViewports(Some(&[vp]));

        // 2. Очистка цели рендера (если задан цвет и есть RTV)
        let rtv = self.device_ctx.render_target_view.as_ref().ok_or("Dx11 render: render_target_view is None")?;
        if let Some(ref cc) = clear_color {
            let clear_rgba = [cc.r, cc.g, cc.b, cc.a];
            context.ClearRenderTargetView(rtv, &clear_rgba);
        }
        context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);

        // 3. Отрисовка геометрии
        self.draw_mesh(w, h)?;

        // 4. Present (аппаратный VSync)
        let sync_interval = if self.vsync_enabled { 1 } else { 0 };
        self.device_ctx.present(sync_interval);

        Ok(())
    }

    /// Отрисовка оверлея непосредственно в существующий `IDXGISwapChain` (для вызова внутри хука `Present`).
    ///
    /// Особенности:
    /// - Автоматически сохраняет и восстанавливает всё состояние конвейера хост-игры (`Dx11StateGuard`).
    /// - Создает и кэширует `ID3D11RenderTargetView` на буфер SwapChain.
    /// - Автоматически определяет ширину и высоту кадра из BackBuffer.
    /// - Не очищает экран игры (сохраняет кадр игры под меню).
    /// - **НЕ** вызывает `swap_chain.Present()`.
    pub unsafe fn render_to_swap_chain(
        &mut self,
        swap_chain: &IDXGISwapChain,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let _guard = Dx11StateGuard::capture(&self.device_ctx.context);

        let (rtv, w, h) = self.device_ctx.ensure_rtv(swap_chain)?;
        let rtv_clone = rtv.clone();
        let width = w as f32;
        let height = h as f32;

        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width,
            Height: height,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        self.device_ctx.context.RSSetViewports(Some(&[vp]));
        self.device_ctx.context.OMSetRenderTargets(Some(&[Some(rtv_clone)]), None);

        self.draw_mesh(width, height)?;

        Ok(())
    }

    /// Отрисовка оверлея в произвольный существующий `ID3D11RenderTargetView`.
    ///
    /// Сохраняет и восстанавливает стейт конвейера хоста (`Dx11StateGuard`), не очищает буфер
    /// и не вызывает `Present`.
    pub unsafe fn render_to_rtv(
        &mut self,
        rtv: &ID3D11RenderTargetView,
        width: f32,
        height: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let _guard = Dx11StateGuard::capture(&self.device_ctx.context);

        let w = width.max(1.0);
        let h = height.max(1.0);

        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: w,
            Height: h,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        self.device_ctx.context.RSSetViewports(Some(&[vp]));
        self.device_ctx.context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);

        self.draw_mesh(w, h)?;

        Ok(())
    }

    /// Внутренний низкоуровневый пайплайн отрисовки геометрии Luminate
    unsafe fn draw_mesh(&mut self, width: f32, height: f32) -> Result<(), Box<dyn std::error::Error>> {
        let context = &self.device_ctx.context;
        let device = &self.device_ctx.device;
        let w = width.max(1.0);
        let h = height.max(1.0);

        // 1. Установка состояний OM, RS, шейдеров и семплера
        let blend_factor = [0.0f32; 4];
        context.OMSetBlendState(self.blend_state.as_ref(), Some(&blend_factor), 0xFFFFFFFF);
        context.RSSetState(self.rasterizer_state.as_ref());
        context.VSSetShader(self.vertex_shader.as_ref(), None);
        context.PSSetShader(self.pixel_shader.as_ref(), None);
        context.IASetInputLayout(self.input_layout.as_ref());
        context.PSSetSamplers(0, Some(&[self.sampler_state.clone()]));

        // 2. Обновление константного буфера проекции
        if let Some(ref cb) = self.constant_buffer {
            let cb_data = DxConstantBuffer::orthographic(w, h);
            let mut mapped = windows::Win32::Graphics::Direct3D11::D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(
                &cb_data as *const _ as *const u8,
                mapped.pData as *mut u8,
                size_of::<DxConstantBuffer>(),
            );
            context.Unmap(cb, 0);
            context.VSSetConstantBuffers(0, Some(&[Some(cb.clone())]));
        }

        if self.mesh.vertices.is_empty() || self.mesh.indices.is_empty() {
            return Ok(());
        }

        // 3. Загрузка вершин в динамический VertexBuffer (с реаллокацией при росте объема)
        let vtx_count = self.mesh.vertices.len();
        if self.vertex_buffer.is_none() || self.vertex_buffer_capacity < vtx_count {
            self.vertex_buffer_capacity = (vtx_count + 1024).next_power_of_two();
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (self.vertex_buffer_capacity * size_of::<crate::render::backends::dx11::mesh::DxVertex>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut vb: Option<ID3D11Buffer> = None;
            device.CreateBuffer(&desc, None, Some(&mut vb))?;
            self.vertex_buffer = vb;
        }

        if let Some(ref vb) = self.vertex_buffer {
            let mut mapped = windows::Win32::Graphics::Direct3D11::D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(
                self.mesh.vertices.as_ptr() as *const u8,
                mapped.pData as *mut u8,
                vtx_count * size_of::<crate::render::backends::dx11::mesh::DxVertex>(),
            );
            context.Unmap(vb, 0);

            let stride = size_of::<crate::render::backends::dx11::mesh::DxVertex>() as u32;
            let offset = 0u32;
            context.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&stride), Some(&offset));
        }

        // 4. Загрузка индексов в динамический IndexBuffer
        let idx_count = self.mesh.indices.len();
        if self.index_buffer.is_none() || self.index_buffer_capacity < idx_count {
            self.index_buffer_capacity = (idx_count + 2048).next_power_of_two();
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (self.index_buffer_capacity * size_of::<u32>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut ib: Option<ID3D11Buffer> = None;
            device.CreateBuffer(&desc, None, Some(&mut ib))?;
            self.index_buffer = ib;
        }

        if let Some(ref ib) = self.index_buffer {
            let mut mapped = windows::Win32::Graphics::Direct3D11::D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(ib, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(
                self.mesh.indices.as_ptr() as *const u8,
                mapped.pData as *mut u8,
                idx_count * size_of::<u32>(),
            );
            context.Unmap(ib, 0);
            context.IASetIndexBuffer(ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);
        }

        // Примитив: список треугольников
        context.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

        // Привязка текстуры шрифтового атласа
        if let Some(ref srv) = self.font_atlas.srv {
            context.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
        }

        // 5. Исполнение батчей отрисовки
        for call in &self.mesh.draw_calls {
            if call.index_count == 0 {
                continue;
            }

            // Установка ножниц Scissor Rect
            let sx1 = call.clip_rect[0].max(0.0) as i32;
            let sy1 = call.clip_rect[1].max(0.0) as i32;
            let sx2 = (call.clip_rect[0] + call.clip_rect[2]).min(w) as i32;
            let sy2 = (call.clip_rect[1] + call.clip_rect[3]).min(h) as i32;

            if sx2 > sx1 && sy2 > sy1 {
                let rect = RECT {
                    left: sx1,
                    top: sy1,
                    right: sx2,
                    bottom: sy2,
                };
                context.RSSetScissorRects(Some(&[rect]));

                context.DrawIndexed(call.index_count, call.index_offset, 0);
            }
        }

        Ok(())
    }
}
