#![allow(unsafe_op_in_unsafe_fn)]

use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::backends::opengl::gl_loader::*;
use crate::render::draw_list::{DrawCmd, DrawList, DrawRect};
use crate::render::gpu::{GpuFontAtlasData, GpuMesh, GpuVertex};
use std::ffi::CString;
use std::mem::size_of;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC, HDC};
use windows::Win32::Graphics::OpenGL::{
    glBindTexture, glBlendFunc, glClear, glClearColor, glDeleteTextures, glDisable, glEnable,
    glGenTextures, glScissor, glTexImage2D, glTexParameteri, glViewport, ChoosePixelFormat,
    SetPixelFormat, SwapBuffers, HGLRC, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_MAIN_PLANE,
    PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR, GL_COLOR_BUFFER_BIT, GL_LINEAR,
    GL_RGBA, GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_TEXTURE_MIN_FILTER,
};

pub struct Win32OpenGLRenderer {
    pub hwnd: HWND,
    pub hdc: HDC,
    pub hglrc: HGLRC,
    pub gl: GlFunctions,
    pub mesh: GpuMesh,
    pub font_atlas: GpuFontAtlasData,
    pub vao: u32,
    pub vbo: u32,
    pub ibo: u32,
    pub vbo_capacity: usize,
    pub ibo_capacity: usize,
    pub shader_program: u32,
    pub u_projection_loc: i32,
    pub u_texture_loc: i32,
    pub font_texture: u32,
    pub vsync_enabled: bool,
    clip_stack: Vec<[f32; 4]>,
}

const GLSL_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec2 aPos;
layout (location = 1) in vec2 aUV;
layout (location = 2) in vec4 aCol;

uniform mat4 uProjection;

out vec2 vUV;
out vec4 vCol;

void main() {
    gl_Position = uProjection * vec4(aPos, 0.0, 1.0);
    vUV = aUV;
    vCol = aCol;
}
"#;

const GLSL_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec2 vUV;
in vec4 vCol;

uniform sampler2D uTexture;

out vec4 FragColor;

void main() {
    FragColor = vCol * texture(uTexture, vUV);
}
"#;

impl Win32OpenGLRenderer {
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        assets: &AssetManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let hdc = GetDC(Some(hwnd));

        // 1. Настройка Win32 Pixel Format для OpenGL
        let pfd = PIXELFORMATDESCRIPTOR {
            nSize: size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            cAlphaBits: 8,
            cDepthBits: 24,
            iLayerType: PFD_MAIN_PLANE.0 as u8,
            ..Default::default()
        };

        let pixel_format = ChoosePixelFormat(hdc, &pfd);
        SetPixelFormat(hdc, pixel_format, &pfd)?;

        // 2. Создание WGL контекста и активация
        let hglrc = windows::Win32::Graphics::OpenGL::wglCreateContext(hdc)?;
        windows::Win32::Graphics::OpenGL::wglMakeCurrent(hdc, hglrc)?;

        // 3. Загрузка функций OpenGL 3.3 Core
        let gl = GlFunctions::load()?;

        // 4. Компиляция GLSL шейдеров
        let vs = Self::compile_shader_part(&gl, GL_VERTEX_SHADER, GLSL_VERTEX_SHADER)?;
        let fs = Self::compile_shader_part(&gl, GL_FRAGMENT_SHADER, GLSL_FRAGMENT_SHADER)?;

        let program = (gl.glCreateProgram)();
        (gl.glAttachShader)(program, vs);
        (gl.glAttachShader)(program, fs);
        (gl.glLinkProgram)(program);

        let mut link_status = 0;
        (gl.glGetProgramiv)(program, GL_LINK_STATUS, &mut link_status);
        if link_status == 0 {
            let mut info_log = vec![0i8; 1024];
            (gl.glGetProgramInfoLog)(program, 1024, std::ptr::null_mut(), info_log.as_mut_ptr());
            let bytes = info_log.iter().map(|&c| c as u8).collect::<Vec<u8>>();
            let err = String::from_utf8_lossy(&bytes).to_string();
            return Err(format!("GLSL program link error: {}", err).into());
        }

        (gl.glDeleteShader)(vs);
        (gl.glDeleteShader)(fs);

        let c_proj = CString::new("uProjection")?;
        let c_tex = CString::new("uTexture")?;
        let u_proj = (gl.glGetUniformLocation)(program, c_proj.as_ptr());
        let u_tex = (gl.glGetUniformLocation)(program, c_tex.as_ptr());

        // 5. Создание VAO, VBO, IBO
        let mut vao = 0u32;
        let mut vbo = 0u32;
        let mut ibo = 0u32;
        (gl.glGenVertexArrays)(1, &mut vao);
        (gl.glGenBuffers)(1, &mut vbo);
        (gl.glGenBuffers)(1, &mut ibo);

        // 6. Подготовка шрифтового атласа
        let font_bytes = assets
            .load("assets/fonts/Inter-Regular.ttf")
            .or_else(|| assets.load("fonts/Inter-Regular.ttf"))
            .unwrap_or_else(|| {
                std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
                    .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"))
                    .unwrap_or_default()
            });

        let font_atlas = GpuFontAtlasData::new(&font_bytes, 24.0)?;

        // Загрузка текстуры атласа в OpenGL
        let mut font_texture = 0u32;
        glGenTextures(1, &mut font_texture);
        glBindTexture(GL_TEXTURE_2D, font_texture);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
        glTexImage2D(
            GL_TEXTURE_2D,
            0,
            GL_RGBA as i32,
            font_atlas.width as i32,
            font_atlas.height as i32,
            0,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            font_atlas.pixels.as_ptr() as *const _,
        );

        Ok(Self {
            hwnd,
            hdc,
            hglrc,
            gl,
            mesh: GpuMesh::new(),
            font_atlas,
            vao,
            vbo,
            ibo,
            vbo_capacity: 0,
            ibo_capacity: 0,
            shader_program: program,
            u_projection_loc: u_proj,
            u_texture_loc: u_tex,
            font_texture,
            vsync_enabled: true,
            clip_stack: Vec::new(),
        })
    }

    unsafe fn compile_shader_part(gl: &GlFunctions, shader_type: u32, source: &str) -> Result<u32, Box<dyn std::error::Error>> {
        let shader = (gl.glCreateShader)(shader_type);
        let src_c = CString::new(source)?;
        let ptr = src_c.as_ptr();
        (gl.glShaderSource)(shader, 1, &ptr, std::ptr::null());
        (gl.glCompileShader)(shader);

        let mut status = 0;
        (gl.glGetShaderiv)(shader, GL_COMPILE_STATUS, &mut status);
        if status == 0 {
            let mut info_log = vec![0i8; 1024];
            (gl.glGetShaderInfoLog)(shader, 1024, std::ptr::null_mut(), info_log.as_mut_ptr());
            let bytes = info_log.iter().map(|&c| c as u8).collect::<Vec<u8>>();
            let err = String::from_utf8_lossy(&bytes).to_string();
            return Err(format!("Shader compile error: {}", err).into());
        }
        Ok(shader)
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        self.vsync_enabled = enabled;
        if let Some(swap_interval) = self.gl.wglSwapIntervalEXT {
            unsafe {
                swap_interval(if enabled { 1 } else { 0 });
            }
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
        let w = width.max(1.0);
        let h = height.max(1.0);

        glViewport(0, 0, w as i32, h as i32);

        if let Some(cc) = clear_color {
            glClearColor(cc.r, cc.g, cc.b, cc.a);
            glClear(GL_COLOR_BUFFER_BIT);
        }

        glEnable(GL_BLEND);
        glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        glEnable(GL_SCISSOR_TEST);

        (self.gl.glUseProgram)(self.shader_program);

        // Ортографическая проекция для OpenGL:
        // [0, w] -> [-1, 1], [0, h] -> [1, -1] (инвертируем Y для совпадения с экранными координатами)
        let proj = [
            2.0 / w, 0.0, 0.0, 0.0,
            0.0, -2.0 / h, 0.0, 0.0,
            0.0, 0.0, -1.0, 0.0,
            -1.0, 1.0, 0.0, 1.0,
        ];
        (self.gl.glUniformMatrix4fv)(self.u_projection_loc, 1, 0, proj.as_ptr());

        // Текстурный слот 0
        (self.gl.glActiveTexture)(GL_TEXTURE0);
        glBindTexture(GL_TEXTURE_2D, self.font_texture);
        (self.gl.glUniform1i)(self.u_texture_loc, 0);

        (self.gl.glBindVertexArray)(self.vao);

        // Загрузка вершин
        let vtx_count = self.mesh.vertices.len();
        (self.gl.glBindBuffer)(GL_ARRAY_BUFFER, self.vbo);
        if self.vbo_capacity < vtx_count {
            self.vbo_capacity = (vtx_count + 1024).next_power_of_two();
            (self.gl.glBufferData)(
                GL_ARRAY_BUFFER,
                (self.vbo_capacity * size_of::<GpuVertex>()) as isize,
                std::ptr::null(),
                GL_DYNAMIC_DRAW,
            );
        }
        (self.gl.glBufferSubData)(
            GL_ARRAY_BUFFER,
            0,
            (vtx_count * size_of::<GpuVertex>()) as isize,
            self.mesh.vertices.as_ptr() as *const _,
        );

        // Настройка атрибутов вершин
        let stride = size_of::<GpuVertex>() as i32;
        (self.gl.glEnableVertexAttribArray)(0);
        (self.gl.glVertexAttribPointer)(0, 2, GL_FLOAT, 0, stride, std::ptr::null());

        (self.gl.glEnableVertexAttribArray)(1);
        (self.gl.glVertexAttribPointer)(1, 2, GL_FLOAT, 0, stride, 8 as *const _);

        // Цвет RGBA8: конвертируем в vec4 [0..1]
        (self.gl.glEnableVertexAttribArray)(2);
        (self.gl.glVertexAttribPointer)(2, 4, GL_UNSIGNED_BYTE, 1, stride, 16 as *const _);

        // Загрузка индексов
        let idx_count = self.mesh.indices.len();
        (self.gl.glBindBuffer)(GL_ELEMENT_ARRAY_BUFFER, self.ibo);
        if self.ibo_capacity < idx_count {
            self.ibo_capacity = (idx_count + 2048).next_power_of_two();
            (self.gl.glBufferData)(
                GL_ELEMENT_ARRAY_BUFFER,
                (self.ibo_capacity * size_of::<u32>()) as isize,
                std::ptr::null(),
                GL_DYNAMIC_DRAW,
            );
        }
        (self.gl.glBufferSubData)(
            GL_ELEMENT_ARRAY_BUFFER,
            0,
            (idx_count * size_of::<u32>()) as isize,
            self.mesh.indices.as_ptr() as *const _,
        );

        // Исполнение батчей отрисовки
        for call in &self.mesh.draw_calls {
            if call.index_count == 0 {
                continue;
            }

            // Ножницы в OpenGL имеют начало (0, 0) в нижнем левом углу
            let sx = call.clip_rect[0].max(0.0) as i32;
            let sy = (h - (call.clip_rect[1] + call.clip_rect[3])).max(0.0) as i32;
            let sw = call.clip_rect[2].min(w) as i32;
            let sh = call.clip_rect[3].min(h) as i32;

            if sw > 0 && sh > 0 {
                glScissor(sx, sy, sw, sh);

                let offset_bytes = (call.index_offset as usize * size_of::<u32>()) as *const core::ffi::c_void;
                unsafe {
                    windows::Win32::Graphics::OpenGL::glDrawElements(
                        GL_TRIANGLES,
                        call.index_count as i32,
                        GL_UNSIGNED_INT,
                        offset_bytes,
                    );
                }
            }
        }

        glDisable(GL_SCISSOR_TEST);
        let _ = SwapBuffers(self.hdc);

        Ok(())
    }
}

impl Drop for Win32OpenGLRenderer {
    fn drop(&mut self) {
        unsafe {
            if self.font_texture != 0 {
                glDeleteTextures(1, &self.font_texture);
            }
            if self.vao != 0 {
                (self.gl.glDeleteVertexArrays)(1, &self.vao);
            }
            if self.vbo != 0 {
                (self.gl.glDeleteBuffers)(1, &self.vbo);
            }
            if self.ibo != 0 {
                (self.gl.glDeleteBuffers)(1, &self.ibo);
            }
            if self.shader_program != 0 {
                (self.gl.glDeleteProgram)(self.shader_program);
            }
            let _ = windows::Win32::Graphics::OpenGL::wglMakeCurrent(self.hdc, HGLRC(core::ptr::null_mut()));
            let _ = windows::Win32::Graphics::OpenGL::wglDeleteContext(self.hglrc);
            let _ = ReleaseDC(Some(self.hwnd), self.hdc);
        }
    }
}
