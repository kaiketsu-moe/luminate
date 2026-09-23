#![allow(unsafe_op_in_unsafe_fn)]

use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use crate::render::gpu::{GpuFontAtlasData, GpuMesh, GpuVertex};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use std::mem::size_of;
use std::num::NonZeroIsize;
use windows::Win32::Foundation::HWND;

pub struct WgpuRenderer {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub render_pipeline: wgpu::RenderPipeline,
    pub vertex_buffer: Option<wgpu::Buffer>,
    pub vertex_capacity: usize,
    pub index_buffer: Option<wgpu::Buffer>,
    pub index_capacity: usize,
    pub uniform_buffer: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    pub font_texture: wgpu::Texture,
    pub font_atlas: GpuFontAtlasData,
    pub mesh: GpuMesh,
    pub vsync_enabled: bool,
    clip_stack: Vec<[f32; 4]>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct WgpuUniforms {
    u_scale: [f32; 2],
    u_translate: [f32; 2],
}

const WGSL_SHADER: &str = r#"
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: u32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct Uniforms {
    u_scale: vec2<f32>,
    u_translate: vec2<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var t_diffuse: texture_2d<f32>;
@group(0) @binding(2) var s_diffuse: sampler;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = vec4<f32>(in.position * uniforms.u_scale + uniforms.u_translate, 0.0, 1.0);
    out.uv = in.uv;

    let r = f32(in.color & 0xFFu) / 255.0;
    let g = f32((in.color >> 8u) & 0xFFu) / 255.0;
    let b = f32((in.color >> 16u) & 0xFFu) / 255.0;
    let a = f32((in.color >> 24u) & 0xFFu) / 255.0;
    out.color = vec4<f32>(r, g, b, a);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color * textureSample(t_diffuse, s_diffuse, in.uv);
}
"#;

impl WgpuRenderer {
    pub unsafe fn new_for_hwnd_transparent(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_for_hwnd_internal(hwnd, width, height, assets, true)
    }

    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_for_hwnd_internal(hwnd, width, height, assets, false)
    }

    unsafe fn new_for_hwnd_internal(
        hwnd: HWND,
        width: u32,
        height: u32,
        assets: &AssetManager,
        transparent: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let instance = wgpu::Instance::default();

        let win_handle = RawWindowHandle::Win32(Win32WindowHandle::new(
            NonZeroIsize::new(hwnd.0 as isize).unwrap(),
        ));
        let disp_handle = RawDisplayHandle::Windows(WindowsDisplayHandle::new());
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: disp_handle,
            raw_window_handle: win_handle,
        };

        let surface = unsafe { instance.create_surface_unsafe(target)? };

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or("Failed to find suitable WGPU adapter")?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Luminate WGPU Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))?;

        let surface_caps = surface.get_capabilities(&adapter);
        // Предпочитаем линейный/не-sRGB формат для точного совпадения цветов UI без искажения кривой гаммы
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        // Для прозрачных оверлеев используем PreMultiplied/PostMultiplied; для обычных окон — Opaque
        let alpha_mode = if transparent {
            surface_caps
                .alpha_modes
                .iter()
                .copied()
                .find(|&a| a == wgpu::CompositeAlphaMode::PreMultiplied)
                .or_else(|| {
                    surface_caps
                        .alpha_modes
                        .iter()
                        .copied()
                        .find(|&a| a == wgpu::CompositeAlphaMode::PostMultiplied)
                })
                .or_else(|| {
                    surface_caps
                        .alpha_modes
                        .iter()
                        .copied()
                        .find(|&a| a == wgpu::CompositeAlphaMode::Inherit)
                })
                .unwrap_or(surface_caps.alpha_modes[0])
        } else {
            surface_caps
                .alpha_modes
                .iter()
                .copied()
                .find(|&a| a == wgpu::CompositeAlphaMode::Opaque)
                .unwrap_or(wgpu::CompositeAlphaMode::Auto)
        };
        log::info!("WGPU Surface Alpha Mode (transparent={}): {:?}", transparent, alpha_mode);

        let w = width.max(1);
        let h = height.max(1);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Шейдер
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Luminate 2D WGSL Shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_SHADER.into()),
        });

        // Константный буфер проекции
        let uniforms = WgpuUniforms {
            u_scale: [2.0 / w as f32, -2.0 / h as f32],
            u_translate: [-1.0, 1.0],
        };
        use wgpu::util::DeviceExt;
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Luminate Uniform Buffer"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Шрифтовой атлас и упаковка картинок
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

        let texture_size = wgpu::Extent3d {
            width: font_atlas.width,
            height: font_atlas.height,
            depth_or_array_layers: 1,
        };
        let font_texture = device.create_texture(&wgpu::TextureDescriptor {
            size: texture_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            label: Some("Font Atlas Texture"),
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &font_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &font_atlas.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * font_atlas.width),
                rows_per_image: Some(font_atlas.height),
            },
            texture_size,
        );

        let font_view = font_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let font_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
            label: Some("Luminate Bind Group Layout"),
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&font_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&font_sampler),
                },
            ],
            label: Some("Luminate Bind Group"),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Luminate Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let vertex_buffer_layout = wgpu::VertexBufferLayout {
            array_stride: size_of::<GpuVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Uint32,
                },
            ],
        };

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Luminate WGPU Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[vertex_buffer_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            render_pipeline,
            vertex_buffer: None,
            vertex_capacity: 0,
            index_buffer: None,
            index_capacity: 0,
            uniform_buffer,
            bind_group,
            font_texture,
            font_atlas,
            mesh: GpuMesh::new(),
            vsync_enabled: true,
            clip_stack: Vec::new(),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 && (self.config.width != width || self.config.height != height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        self.vsync_enabled = enabled;
        self.config.present_mode = if enabled {
            wgpu::PresentMode::Fifo
        } else {
            wgpu::PresentMode::Immediate
        };
        self.surface.configure(&self.device, &self.config);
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
                DrawCmd::Circle { center, radius, fill, .. } => {
                    if let Some(c) = fill {
                        self.mesh.add_circle_filled(center, *radius, c);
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
                _ => {}
            }
        }
    }

    pub fn render(
        &mut self,
        width: f32,
        height: f32,
        clear_color: Option<Color>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let output = match self.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Outdated) | Err(wgpu::SurfaceError::Lost) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(e) => return Err(format!("Surface error: {:?}", e).into()),
        };

        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let w = width.max(1.0);
        let h = height.max(1.0);

        // Обновляем матрицу проекции
        let uniforms = WgpuUniforms {
            u_scale: [2.0 / w, -2.0 / h],
            u_translate: [-1.0, 1.0],
        };
        self.queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        // Vertex / Index buffers upload
        let vtx_count = self.mesh.vertices.len();
        let idx_count = self.mesh.indices.len();

        if vtx_count > 0 && idx_count > 0 {
            if self.vertex_buffer.is_none() || self.vertex_capacity < vtx_count {
                self.vertex_capacity = (vtx_count + 1024).next_power_of_two();
                let vb = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Luminate Vertex Buffer"),
                    size: (self.vertex_capacity * size_of::<GpuVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.vertex_buffer = Some(vb);
            }

            if let Some(ref vb) = self.vertex_buffer {
                let vtx_slice = bytemuck::cast_slice(&self.mesh.vertices);
                self.queue.write_buffer(vb, 0, vtx_slice);
            }

            if self.index_buffer.is_none() || self.index_capacity < idx_count {
                self.index_capacity = (idx_count + 2048).next_power_of_two();
                let ib = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Luminate Index Buffer"),
                    size: (self.index_capacity * size_of::<u32>()) as u64,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.index_buffer = Some(ib);
            }

            if let Some(ref ib) = self.index_buffer {
                let idx_slice = bytemuck::cast_slice(&self.mesh.indices);
                self.queue.write_buffer(ib, 0, idx_slice);
            }
        }

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Luminate Render Encoder"),
        });

        let clear_wgpu = match clear_color {
            Some(c) => wgpu::Color {
                r: c.r as f64,
                g: c.g as f64,
                b: c.b as f64,
                a: c.a as f64,
            },
            None => wgpu::Color::TRANSPARENT,
        };

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Luminate Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_wgpu),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            rpass.set_pipeline(&self.render_pipeline);
            rpass.set_bind_group(0, &self.bind_group, &[]);

            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                rpass.set_vertex_buffer(0, vb.slice(..));
                rpass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);

                for call in &self.mesh.draw_calls {
                    if call.index_count == 0 {
                        continue;
                    }

                    let sx = call.clip_rect[0].max(0.0) as u32;
                    let sy = call.clip_rect[1].max(0.0) as u32;
                    let sw = (call.clip_rect[2] as u32).min(self.config.width.saturating_sub(sx));
                    let sh = (call.clip_rect[3] as u32).min(self.config.height.saturating_sub(sy));

                    if sw > 0 && sh > 0 {
                        rpass.set_scissor_rect(sx, sy, sw, sh);
                        rpass.draw_indexed(
                            call.index_offset..(call.index_offset + call.index_count),
                            0,
                            0..1,
                        );
                    }
                }
            }
        }

        self.queue.submit(Some(encoder.finish()));
        output.present();

        Ok(())
    }
}
