#![allow(unsafe_op_in_unsafe_fn)]

use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::backends::dx11::shaders::compile_shader;
use crate::render::backends::dx12::device::{Dx12DeviceContext, FRAME_COUNT};
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use crate::render::gpu::{GpuFontAtlasData, GpuMesh, GpuVertex};
use std::mem::size_of;
use windows::core::{Interface, PCSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, RECT};
use windows::Win32::Graphics::Direct3D12::{
    ID3D12CommandQueue, ID3D12DescriptorHeap, ID3D12Fence, ID3D12PipelineState, ID3D12Resource, ID3D12RootSignature,
    D3D12_BLEND_DESC, D3D12_BLEND_INV_SRC_ALPHA, D3D12_BLEND_ONE, D3D12_BLEND_OP_ADD,
    D3D12_BLEND_SRC_ALPHA, D3D12_COLOR_WRITE_ENABLE_ALL,
    D3D12_CULL_MODE_NONE, D3D12_DESCRIPTOR_HEAP_DESC,
    D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
    D3D12_DESCRIPTOR_RANGE, D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND, D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
    D3D12_FENCE_FLAG_NONE, D3D12_FILL_MODE_SOLID, D3D12_FILTER_MIN_MAG_MIP_LINEAR,
    D3D12_GRAPHICS_PIPELINE_STATE_DESC, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_UPLOAD, D3D12_INDEX_BUFFER_VIEW, D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
    D3D12_INPUT_ELEMENT_DESC, D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D12_RASTERIZER_DESC,
    D3D12_RENDER_TARGET_BLEND_DESC, D3D12_RESOURCE_BARRIER, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
    D3D12_RESOURCE_BARRIER_FLAG_NONE, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_STATE_GENERIC_READ,
    D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_ROOT_DESCRIPTOR_TABLE,
    D3D12_ROOT_PARAMETER, D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
    D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, D3D12_ROOT_SIGNATURE_DESC,
    D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT,
    D3D12_SHADER_BYTECODE, D3D12_SHADER_VISIBILITY_ALL, D3D12_SHADER_VISIBILITY_PIXEL,
    D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK, D3D12_STATIC_SAMPLER_DESC,
    D3D12_TEXTURE_ADDRESS_MODE_CLAMP, D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
    D3D12_TEXTURE_LAYOUT_UNKNOWN, D3D12_VERTEX_BUFFER_VIEW, D3D12_VIEWPORT,
    D3D12_RESOURCE_TRANSITION_BARRIER,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::IDXGISwapChain3;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const HLSL_DX12_SHADER: &str = r#"
cbuffer ProjectionConstants : register(b0)
{
    float4x4 u_projection;
};

struct VS_INPUT
{
    float2 pos : POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

struct PS_INPUT
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

Texture2D g_texture : register(t0);
SamplerState g_sampler : register(s0);

PS_INPUT VSMain(VS_INPUT input)
{
    PS_INPUT output;
    output.pos = mul(u_projection, float4(input.pos.xy, 0.0f, 1.0f));
    output.uv  = input.uv;
    output.col = input.col;
    return output;
}

float4 PSMain(PS_INPUT input) : SV_Target
{
    float4 tex_color = g_texture.Sample(g_sampler, input.uv);
    return input.col * tex_color;
}
"#;

pub struct Win32Dx12Renderer {
    pub device_ctx: Dx12DeviceContext,
    pub mesh: GpuMesh,
    pub font_atlas: GpuFontAtlasData,
    pub root_signature: ID3D12RootSignature,
    pub pso: ID3D12PipelineState,
    pub srv_heap: ID3D12DescriptorHeap,
    pub font_texture: ID3D12Resource,
    pub font_texture_upload: Option<ID3D12Resource>,
    pub vertex_buffer: Option<ID3D12Resource>,
    pub vertex_buffer_capacity: usize,
    pub index_buffer: Option<ID3D12Resource>,
    pub index_buffer_capacity: usize,
    pub fence: ID3D12Fence,
    pub fence_event: HANDLE,
    pub fence_values: [u64; FRAME_COUNT],
    pub vsync_enabled: bool,
    clip_stack: Vec<[f32; 4]>,
}

unsafe impl Send for Win32Dx12Renderer {}
unsafe impl Sync for Win32Dx12Renderer {}

impl Win32Dx12Renderer {
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device_ctx = Dx12DeviceContext::new_for_hwnd(hwnd, width, height)?;
        Self::init_with_context(device_ctx, assets)
    }

    /// Инициализация DX12-рендерера напрямую из существующего SwapChain и очереди команд (для хуков Present в играх)
    pub unsafe fn from_swap_chain(
        swap_chain: &IDXGISwapChain3,
        command_queue: &ID3D12CommandQueue,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device_ctx = Dx12DeviceContext::from_swap_chain(swap_chain, command_queue)?;
        Self::init_with_context(device_ctx, assets)
    }

    /// Сброс ссылок на буферы кадра.
    /// ОБЯЗАТЕЛЬНО вызывать перед `swap_chain.ResizeBuffers(...)` в хуках изменения разрешения игры!
    pub fn release_render_targets(&mut self) {
        self.device_ctx.release_render_targets();
    }

    /// Ресайз SwapChain и кадровых буферов при изменении размера окна (с предварительной синхронизацией GPU)
    pub unsafe fn resize(
        &mut self,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let idx = self.device_ctx.frame_index.min(FRAME_COUNT - 1);
        let fence_val = self.fence_values[idx] + 1;
        self.device_ctx.command_queue.Signal(&self.fence, fence_val)?;
        self.fence_values[idx] = fence_val;

        if self.fence.GetCompletedValue() < fence_val {
            self.fence.SetEventOnCompletion(fence_val, self.fence_event)?;
            WaitForSingleObject(self.fence_event, windows::Win32::System::Threading::INFINITE);
        }

        self.device_ctx.resize(width, height)
    }

    unsafe fn init_with_context(
        device_ctx: Dx12DeviceContext,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device = &device_ctx.device;

        // 1. Root Signature
        let srv_range = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
        };

        let root_parameters = [
            // b0: Константы матрицы ортографической проекции (16 float = float4x4)
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
                Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_ROOT_PARAMETER_0 {
                    Constants: windows::Win32::Graphics::Direct3D12::D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: 16,
                    },
                },
            },
            // t0: Текстурный дескриптор атласа
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
                Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: 1,
                        pDescriptorRanges: &srv_range,
                    },
                },
            },
        ];

        let static_sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MipLODBias: 0.0,
            MaxAnisotropy: 0,
            ComparisonFunc: windows::Win32::Graphics::Direct3D12::D3D12_COMPARISON_FUNC_ALWAYS,
            BorderColor: D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,
            MinLOD: 0.0,
            MaxLOD: 0.0,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        };

        let root_desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: 2,
            pParameters: root_parameters.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &static_sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT,
        };

        let mut signature_blob = None;
        let mut error_blob = None;
        windows::Win32::Graphics::Direct3D12::D3D12SerializeRootSignature(
            &root_desc,
            windows::Win32::Graphics::Direct3D12::D3D_ROOT_SIGNATURE_VERSION_1,
            &mut signature_blob,
            Some(&mut error_blob),
        )?;
        let blob = signature_blob.unwrap();
        let root_signature: ID3D12RootSignature = device.CreateRootSignature(
            0,
            std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()),
        )?;

        // 2. Компиляция шейдеров
        let vs_blob = compile_shader(HLSL_DX12_SHADER, "VSMain", "vs_5_0")?;
        let ps_blob = compile_shader(HLSL_DX12_SHADER, "PSMain", "ps_5_0")?;

        // 3. Pipeline State Object (PSO)
        let input_elements = [
            D3D12_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"POSITION\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 0,
                InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D12_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"TEXCOORD\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 8,
                InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D12_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(b"COLOR\0".as_ptr()),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                InputSlot: 0,
                AlignedByteOffset: 16,
                InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
        ];

        let rt_blend = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: windows::core::BOOL(1),
            LogicOpEnable: windows::core::BOOL(0),
            SrcBlend: D3D12_BLEND_SRC_ALPHA,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: windows::Win32::Graphics::Direct3D12::D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let blend_desc = D3D12_BLEND_DESC {
            AlphaToCoverageEnable: windows::core::BOOL(0),
            IndependentBlendEnable: windows::core::BOOL(0),
            RenderTarget: [rt_blend; 8],
        };

        let rasterizer_desc = D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: D3D12_CULL_MODE_NONE,
            FrontCounterClockwise: windows::core::BOOL(0),
            DepthBias: 0,
            DepthBiasClamp: 0.0,
            SlopeScaledDepthBias: 0.0,
            DepthClipEnable: windows::core::BOOL(1),
            MultisampleEnable: windows::core::BOOL(0),
            AntialiasedLineEnable: windows::core::BOOL(0),
            ForcedSampleCount: 0,
            ConservativeRaster: windows::Win32::Graphics::Direct3D12::D3D12_CONSERVATIVE_RASTERIZATION_MODE_OFF,
        };

        let pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::ManuallyDrop::new(Some(root_signature.clone())),
            VS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: vs_blob.GetBufferPointer(),
                BytecodeLength: vs_blob.GetBufferSize(),
            },
            PS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: ps_blob.GetBufferPointer(),
                BytecodeLength: ps_blob.GetBufferSize(),
            },
            BlendState: blend_desc,
            SampleMask: u32::MAX,
            RasterizerState: rasterizer_desc,
            InputLayout: windows::Win32::Graphics::Direct3D12::D3D12_INPUT_LAYOUT_DESC {
                pInputElementDescs: input_elements.as_ptr(),
                NumElements: 3,
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            RTVFormats: {
                let mut f = [windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN; 8];
                f[0] = DXGI_FORMAT_R8G8B8A8_UNORM;
                f
            },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };

        let pso: ID3D12PipelineState = device.CreateGraphicsPipelineState(&pso_desc)?;

        // 4. SRV Descriptor Heap для текстуры шрифта
        let srv_heap_desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 1,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        };
        let srv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&srv_heap_desc)?;

        // 5. Шрифтовой атлас на GPU
        let font_bytes = assets
            .load("assets/fonts/Inter-Regular.ttf")
            .or_else(|| assets.load("fonts/Inter-Regular.ttf"))
            .unwrap_or_else(|| {
                std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
                    .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"))
                    .unwrap_or_default()
            });

        let mut font_atlas = GpuFontAtlasData::new(&font_bytes, 24.0)?;
        if let Some(logo_bytes) = assets.load("assets/logo.png").or_else(|| assets.load("logo.png")) {
            font_atlas.pack_image("assets/logo.png", &logo_bytes);
        }

        let tex_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: font_atlas.width as u64,
            Height: font_atlas.height,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_FLAG_NONE,
        };

        let default_heap_props = D3D12_HEAP_PROPERTIES {
            Type: windows::Win32::Graphics::Direct3D12::D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };

        let mut font_texture_opt = None;
        device.CreateCommittedResource(
            &default_heap_props,
            windows::Win32::Graphics::Direct3D12::D3D12_HEAP_FLAG_NONE,
            &tex_desc,
            windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COPY_DEST,
            None,
            &mut font_texture_opt,
        )?;
        let font_texture: ID3D12Resource = font_texture_opt.unwrap();

        // Создаем Upload-буфер и копируем пиксели в font_texture
        let upload_size = (font_atlas.width * font_atlas.height * 4) as u64;
        let upload_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 0,
            Width: upload_size,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_FLAG_NONE,
        };

        let upload_heap_props = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_UPLOAD,
            ..Default::default()
        };

        let mut font_upload_opt = None;
        device.CreateCommittedResource(
            &upload_heap_props,
            windows::Win32::Graphics::Direct3D12::D3D12_HEAP_FLAG_NONE,
            &upload_desc,
            D3D12_RESOURCE_STATE_GENERIC_READ,
            None,
            &mut font_upload_opt,
        )?;
        let font_texture_upload: ID3D12Resource = font_upload_opt.unwrap();

        let mut mapped_ptr = std::ptr::null_mut();
        font_texture_upload.Map(0, None, Some(&mut mapped_ptr))?;
        std::ptr::copy_nonoverlapping(font_atlas.pixels.as_ptr(), mapped_ptr as *mut u8, upload_size as usize);
        font_texture_upload.Unmap(0, None);

        // Копируем через CommandList
        let cmd_alloc = device_ctx.command_allocators[0].as_ref().unwrap();
        let cmd_list = device_ctx.command_list.as_ref().unwrap();
        cmd_alloc.Reset()?;
        cmd_list.Reset(cmd_alloc, None)?;

        let dst_loc = windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(font_texture.clone())),
            Type: windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };

        let src_loc = windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::ManuallyDrop::new(Some(font_texture_upload.clone())),
            Type: windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: windows::Win32::Graphics::Direct3D12::D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: windows::Win32::Graphics::Direct3D12::D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        Width: font_atlas.width,
                        Height: font_atlas.height,
                        Depth: 1,
                        RowPitch: font_atlas.width * 4,
                    },
                },
            },
        };

        cmd_list.CopyTextureRegion(&dst_loc, 0, 0, 0, &src_loc, None);

        // Переводим font_texture: COPY_DEST -> PIXEL_SHADER_RESOURCE
        let barrier = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: std::mem::ManuallyDrop::new(Some(font_texture.clone())),
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_COPY_DEST,
                    StateAfter: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                }),
            },
        };
        cmd_list.ResourceBarrier(&[barrier]);
        cmd_list.Close()?;

        device_ctx.command_queue.ExecuteCommandLists(&[Some(cmd_list.cast()?)]);

        // 6. Fence для синхронизации GPU кадров
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let fence_event = CreateEventW(None, false, false, None)?;
        device_ctx.command_queue.Signal(&fence, 1)?;
        fence.SetEventOnCompletion(1, fence_event)?;
        WaitForSingleObject(fence_event, windows::Win32::System::Threading::INFINITE);

        // SRV в кучу дескрипторов
        device.CreateShaderResourceView(
            &font_texture,
            None,
            srv_heap.GetCPUDescriptorHandleForHeapStart(),
        );

        Ok(Self {
            device_ctx,
            mesh: GpuMesh::new(),
            font_atlas,
            root_signature,
            pso,
            srv_heap,
            font_texture,
            font_texture_upload: None,
            vertex_buffer: None,
            vertex_buffer_capacity: 0,
            index_buffer: None,
            index_buffer_capacity: 0,
            fence,
            fence_event,
            fence_values: [0; FRAME_COUNT],
            vsync_enabled: true,
            clip_stack: Vec::new(),
        })
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        self.vsync_enabled = enabled;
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
                    let clip = self.clip_stack.last().copied().unwrap_or([0.0, 0.0, 65535.0, 65535.0]);
                    self.mesh.set_clip_rect(clip);
                }
                DrawCmd::Rect { rect, radius, fill, border, border_width } => {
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
                DrawCmd::Circle { center, radius, fill, .. } => {
                    if let Some(c) = fill {
                        self.mesh.add_circle_filled(center, *radius, c);
                    }
                }
                DrawCmd::Text { text, rect, font_size, color, center, .. } => {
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
                _ => {}
            }
        }
    }

    pub unsafe fn render(
        &mut self,
        width: f32,
        height: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let frame_index = self.device_ctx.frame_index;
        let w = width.max(1.0);
        let h = height.max(1.0);

        self.execute_render_pass(frame_index, w, h, clear_color)?;

        if let Some(ref swap_chain) = self.device_ctx.swap_chain {
            let sync = if self.vsync_enabled { 1 } else { 0 };
            let _ = swap_chain.Present(sync, windows::Win32::Graphics::Dxgi::DXGI_PRESENT(0));
            self.device_ctx.frame_index = swap_chain.GetCurrentBackBufferIndex() as usize;
        }

        Ok(())
    }

    /// Отрисовка оверлея непосредственно в SwapChain Direct3D 12 (для вызова внутри хука `Present`).
    ///
    /// Особенности:
    /// - Автоматически обеспечивает валидность RTV для текущего кадра.
    /// - Переводит барьер ресурса: PRESENT -> RENDER_TARGET.
    /// - Отрисовывает интерфейс без очистки кадра игры (сохраняет графику игры под меню).
    /// - Переводит барьер обратно: RENDER_TARGET -> PRESENT.
    /// - Отправляет команды в очередь команд игры (`command_queue.ExecuteCommandLists`).
    /// - **НЕ** вызывает `swap_chain.Present()`.
    pub unsafe fn render_to_swap_chain(
        &mut self,
        swap_chain: &IDXGISwapChain3,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.device_ctx.ensure_render_targets(swap_chain)?;
        let frame_index = swap_chain.GetCurrentBackBufferIndex() as usize;

        let w = self.device_ctx.width.max(1) as f32;
        let h = self.device_ctx.height.max(1) as f32;

        self.execute_render_pass(frame_index, w, h, None)?;

        Ok(())
    }

    /// Внутреннее исполнение командного листа рендера DX12 (барьеры, вьюпорт, батчи, сабмит, фенс)
    unsafe fn execute_render_pass(
        &mut self,
        frame_index: usize,
        w: f32,
        h: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let device = &self.device_ctx.device;
        let command_queue = &self.device_ctx.command_queue;

        let idx = frame_index.min(self.device_ctx.buffer_count.saturating_sub(1));
        let allocator = match self.device_ctx.command_allocators[idx].as_ref() {
            Some(a) => a,
            None => return Ok(()),
        };

        let prev_fence = self.fence_values[idx];
        if prev_fence > 0 && self.fence.GetCompletedValue() < prev_fence {
            self.fence.SetEventOnCompletion(prev_fence, self.fence_event)?;
            WaitForSingleObject(self.fence_event, 500);
        }

        allocator.Reset()?;

        let cmd_list = self.device_ctx.command_list.as_ref().unwrap();
        cmd_list.Reset(allocator, &self.pso)?;

        // Viewport и Scissor
        let vp = D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: w,
            Height: h,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        cmd_list.RSSetViewports(&[vp]);

        // Transition: RenderTarget
        if let Some(ref rt) = self.device_ctx.render_targets[idx] {
            let barrier = D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::ManuallyDrop::new(Some(rt.clone())),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: D3D12_RESOURCE_STATE_PRESENT,
                        StateAfter: D3D12_RESOURCE_STATE_RENDER_TARGET,
                    }),
                },
            };
            let mut barriers = [barrier];
            cmd_list.ResourceBarrier(&barriers);
            std::mem::ManuallyDrop::drop(&mut (*barriers[0].Anonymous.Transition).pResource);

            let mut rtv_handle = self.device_ctx.rtv_heap.as_ref().unwrap().GetCPUDescriptorHandleForHeapStart();
            rtv_handle.ptr += idx * self.device_ctx.rtv_descriptor_size;

            if let Some(cc) = clear_color {
                let rgba = [cc.r, cc.g, cc.b, cc.a];
                cmd_list.ClearRenderTargetView(rtv_handle, &rgba, None);
            }

            cmd_list.OMSetRenderTargets(1, Some(&rtv_handle), false, None);
        }

        cmd_list.SetGraphicsRootSignature(&self.root_signature);
        cmd_list.SetDescriptorHeaps(&[Some(self.srv_heap.clone())]);

        // Матрица ортографической проекции в Root Constants
        let proj = [
            2.0 / w, 0.0, 0.0, 0.0,
            0.0, -2.0 / h, 0.0, 0.0,
            0.0, 0.0, 0.5, 0.0,
            -1.0, 1.0, 0.5, 1.0,
        ];
        cmd_list.SetGraphicsRoot32BitConstants(0, 16, proj.as_ptr() as *const _, 0);
        cmd_list.SetGraphicsRootDescriptorTable(1, self.srv_heap.GetGPUDescriptorHandleForHeapStart());

        // Upload Dynamic Vertex / Index Buffers
        let vtx_count = self.mesh.vertices.len();
        let idx_count = self.mesh.indices.len();

        if vtx_count > 0 && idx_count > 0 {
            let upload_props = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_UPLOAD,
                ..Default::default()
            };

            // Vertex Buffer
            if self.vertex_buffer.is_none() || self.vertex_buffer_capacity < vtx_count {
                self.vertex_buffer_capacity = (vtx_count + 1024).next_power_of_two();
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: (self.vertex_buffer_capacity * size_of::<GpuVertex>()) as u64,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                };
                let mut vb = None;
                device.CreateCommittedResource(
                    &upload_props,
                    windows::Win32::Graphics::Direct3D12::D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_GENERIC_READ,
                    None,
                    &mut vb,
                )?;
                self.vertex_buffer = vb;
            }

            if let Some(ref vb) = self.vertex_buffer {
                let mut mapped_ptr = std::ptr::null_mut();
                vb.Map(0, None, Some(&mut mapped_ptr))?;
                std::ptr::copy_nonoverlapping(
                    self.mesh.vertices.as_ptr() as *const u8,
                    mapped_ptr as *mut u8,
                    vtx_count * size_of::<GpuVertex>(),
                );
                vb.Unmap(0, None);

                let vb_view = D3D12_VERTEX_BUFFER_VIEW {
                    BufferLocation: vb.GetGPUVirtualAddress(),
                    SizeInBytes: (vtx_count * size_of::<GpuVertex>()) as u32,
                    StrideInBytes: size_of::<GpuVertex>() as u32,
                };
                cmd_list.IASetVertexBuffers(0, Some(&[vb_view]));
            }

            // Index Buffer
            if self.index_buffer.is_none() || self.index_buffer_capacity < idx_count {
                self.index_buffer_capacity = (idx_count + 2048).next_power_of_two();
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: (self.index_buffer_capacity * size_of::<u32>()) as u64,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                };
                let mut ib = None;
                device.CreateCommittedResource(
                    &upload_props,
                    windows::Win32::Graphics::Direct3D12::D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_GENERIC_READ,
                    None,
                    &mut ib,
                )?;
                self.index_buffer = ib;
            }

            if let Some(ref ib) = self.index_buffer {
                let mut mapped_ptr = std::ptr::null_mut();
                ib.Map(0, None, Some(&mut mapped_ptr))?;
                std::ptr::copy_nonoverlapping(
                    self.mesh.indices.as_ptr() as *const u8,
                    mapped_ptr as *mut u8,
                    idx_count * size_of::<u32>(),
                );
                ib.Unmap(0, None);

                let ib_view = D3D12_INDEX_BUFFER_VIEW {
                    BufferLocation: ib.GetGPUVirtualAddress(),
                    SizeInBytes: (idx_count * size_of::<u32>()) as u32,
                    Format: DXGI_FORMAT_R32_UINT,
                };
                cmd_list.IASetIndexBuffer(Some(&ib_view));
            }

            cmd_list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

            // Отрисовка батчей
            for call in &self.mesh.draw_calls {
                if call.index_count == 0 {
                    continue;
                }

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
                    cmd_list.RSSetScissorRects(&[rect]);
                    cmd_list.DrawIndexedInstanced(call.index_count, 1, call.index_offset, 0, 0);
                }
            }
        }

        // Transition: Present
        if let Some(ref rt) = self.device_ctx.render_targets[idx] {
            let barrier = D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::ManuallyDrop::new(Some(rt.clone())),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: D3D12_RESOURCE_STATE_RENDER_TARGET,
                        StateAfter: D3D12_RESOURCE_STATE_PRESENT,
                    }),
                },
            };
            let mut barriers = [barrier];
            cmd_list.ResourceBarrier(&barriers);
            std::mem::ManuallyDrop::drop(&mut (*barriers[0].Anonymous.Transition).pResource);
        }

        cmd_list.Close()?;
        command_queue.ExecuteCommandLists(&[Some(cmd_list.cast()?)]);

        // Асинхронный сигнал fence (без синхронной блокировки CPU в Present!)
        let next_fence = self.fence_values.iter().copied().max().unwrap_or(0) + 1;
        command_queue.Signal(&self.fence, next_fence)?;
        self.fence_values[idx] = next_fence;

        Ok(())
    }
}

impl Drop for Win32Dx12Renderer {
    fn drop(&mut self) {
        if !self.fence_event.is_invalid() {
            let _ = unsafe { CloseHandle(self.fence_event) };
        }
    }
}
