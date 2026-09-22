use crate::core::Color;
use crate::render::draw_list::{DrawRect, DrawVec2};

/// Универсальная структура вершины для 2D GPU-рендеринга (DirectX 11/12, OpenGL, Vulkan).
/// Размер: 24 байта, выравнивание по 4 байтам.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuVertex {
    pub pos: [f32; 2], // 2D координаты на экране (X, Y)
    pub uv: [f32; 2],  // Текстурные координаты (U, V)
    pub col: u32,      // RGBA цвет (0xAABBGGRR)
}

// Псевдоним для обратной совместимости с кодом DX11
pub type DxVertex = GpuVertex;

/// Пакет отрисовки для GPU. Все примитивы с одинаковыми ножницами и текстурой объединяются.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuDrawCall {
    pub index_offset: u32,
    pub index_count: u32,
    pub clip_rect: [f32; 4], // [x, y, width, height]
    pub texture_id: usize,   // 0 = White pixel (solid color), 1 = Font Atlas, 2+ = Custom images
}

pub type DxDrawCall = GpuDrawCall;

/// Универсальная сетка вершин и индексов для загрузки в GPU-буферы
#[derive(Debug, Default)]
pub struct GpuMesh {
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub draw_calls: Vec<GpuDrawCall>,
    current_clip_rect: [f32; 4],
    current_texture_id: usize,
}

pub type DxMesh = GpuMesh;

impl GpuMesh {
    pub fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(4096),
            indices: Vec::with_capacity(8192),
            draw_calls: Vec::with_capacity(128),
            current_clip_rect: [0.0, 0.0, 65535.0, 65535.0],
            current_texture_id: 0,
        }
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.draw_calls.clear();
        self.current_clip_rect = [0.0, 0.0, 65535.0, 65535.0];
        self.current_texture_id = 0;
    }

    pub fn set_clip_rect(&mut self, rect: [f32; 4]) {
        self.current_clip_rect = rect;
    }

    pub fn set_texture(&mut self, texture_id: usize) {
        self.current_texture_id = texture_id;
    }

    fn ensure_draw_call(&mut self) -> usize {
        let needs_new = match self.draw_calls.last() {
            Some(last) => {
                last.clip_rect != self.current_clip_rect || last.texture_id != self.current_texture_id
            }
            None => true,
        };

        if needs_new {
            let offset = self.indices.len() as u32;
            self.draw_calls.push(GpuDrawCall {
                index_offset: offset,
                index_count: 0,
                clip_rect: self.current_clip_rect,
                texture_id: self.current_texture_id,
            });
        }

        self.draw_calls.len() - 1
    }

    pub fn color_to_rgba_u32(c: &Color) -> u32 {
        let r = (c.r.clamp(0.0, 1.0) * 255.0) as u32;
        let g = (c.g.clamp(0.0, 1.0) * 255.0) as u32;
        let b = (c.b.clamp(0.0, 1.0) * 255.0) as u32;
        let a = (c.a.clamp(0.0, 1.0) * 255.0) as u32;
        (a << 24) | (b << 16) | (g << 8) | r
    }

    /// Добавление сплошного прямоугольника (2 треугольника)
    pub fn add_rect_filled(&mut self, rect: &DrawRect, col: &Color) {
        let call_idx = self.ensure_draw_call();
        let c = Self::color_to_rgba_u32(col);
        let base = self.vertices.len() as u32;

        let x1 = rect.x;
        let y1 = rect.y;
        let x2 = rect.right();
        let y2 = rect.bottom();

        self.vertices.push(GpuVertex { pos: [x1, y1], uv: [0.0, 0.0], col: c });
        self.vertices.push(GpuVertex { pos: [x2, y1], uv: [0.0, 0.0], col: c });
        self.vertices.push(GpuVertex { pos: [x2, y2], uv: [0.0, 0.0], col: c });
        self.vertices.push(GpuVertex { pos: [x1, y2], uv: [0.0, 0.0], col: c });

        self.indices.extend_from_slice(&[
            base, base + 1, base + 2,
            base, base + 2, base + 3,
        ]);

        self.draw_calls[call_idx].index_count += 6;
    }

    /// Добавление текстурированного прямоугольника (для символов шрифта и картинок)
    pub fn add_rect_textured(&mut self, rect: &DrawRect, uv: [f32; 4], col: &Color, texture_id: usize) {
        self.set_texture(texture_id);
        let call_idx = self.ensure_draw_call();
        let c = Self::color_to_rgba_u32(col);
        let base = self.vertices.len() as u32;

        let x1 = rect.x;
        let y1 = rect.y;
        let x2 = rect.right();
        let y2 = rect.bottom();

        let u1 = uv[0];
        let v1 = uv[1];
        let u2 = uv[2];
        let v2 = uv[3];

        self.vertices.push(GpuVertex { pos: [x1, y1], uv: [u1, v1], col: c });
        self.vertices.push(GpuVertex { pos: [x2, y1], uv: [u2, v1], col: c });
        self.vertices.push(GpuVertex { pos: [x2, y2], uv: [u2, v2], col: c });
        self.vertices.push(GpuVertex { pos: [x1, y2], uv: [u1, v2], col: c });

        self.indices.extend_from_slice(&[
            base, base + 1, base + 2,
            base, base + 2, base + 3,
        ]);

        self.draw_calls[call_idx].index_count += 6;
        self.set_texture(0);
    }

    /// Добавление скругленного прямоугольника
    pub fn add_rect_rounded_filled(&mut self, rect: &DrawRect, radius: f32, col: &Color) {
        if radius <= 1.0 {
            self.add_rect_filled(rect, col);
            return;
        }

        let r = radius.min(rect.width * 0.5).min(rect.height * 0.5);
        let c = Self::color_to_rgba_u32(col);

        let call_idx = self.ensure_draw_call();
        let center_idx = self.vertices.len() as u32;

        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        self.vertices.push(GpuVertex { pos: [cx, cy], uv: [0.0, 0.0], col: c });

        let segments = 4;
        let corners = [
            (rect.right() - r, rect.bottom() - r, 0.0),
            (rect.x + r, rect.bottom() - r, std::f32::consts::FRAC_PI_2),
            (rect.x + r, rect.y + r, std::f32::consts::PI),
            (rect.right() - r, rect.y + r, std::f32::consts::PI * 1.5),
        ];

        let start_idx = self.vertices.len() as u32;
        for (corner_x, corner_y, base_angle) in corners {
            for i in 0..=segments {
                let angle = base_angle + (i as f32 / segments as f32) * std::f32::consts::FRAC_PI_2;
                let px = corner_x + angle.cos() * r;
                let py = corner_y + angle.sin() * r;
                self.vertices.push(GpuVertex { pos: [px, py], uv: [0.0, 0.0], col: c });
            }
        }

        let total_perimeter = self.vertices.len() as u32 - start_idx;
        for i in 0..total_perimeter {
            let next = (i + 1) % total_perimeter;
            self.indices.extend_from_slice(&[center_idx, start_idx + i, start_idx + next]);
            self.draw_calls[call_idx].index_count += 3;
        }
    }

    /// Отрисовка контура прямоугольника
    pub fn add_rect_border(&mut self, rect: &DrawRect, border_width: f32, col: &Color) {
        let bw = border_width.max(1.0);
        let x = rect.x;
        let y = rect.y;
        let w = rect.width;
        let h = rect.height;

        self.add_rect_filled(&DrawRect::new(x, y, w, bw), col);
        self.add_rect_filled(&DrawRect::new(x, y + h - bw, w, bw), col);
        self.add_rect_filled(&DrawRect::new(x, y + bw, bw, (h - bw * 2.0).max(0.0)), col);
        self.add_rect_filled(&DrawRect::new(x + w - bw, y + bw, bw, (h - bw * 2.0).max(0.0)), col);
    }

    /// Добавление линии через нормаль
    pub fn add_line(&mut self, p1: &DrawVec2, p2: &DrawVec2, thickness: f32, col: &Color) {
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 0.0001 {
            return;
        }

        let half_thick = thickness.max(1.0) * 0.5;
        let nx = -dy / len * half_thick;
        let ny = dx / len * half_thick;

        let call_idx = self.ensure_draw_call();
        let c = Self::color_to_rgba_u32(col);
        let base = self.vertices.len() as u32;

        self.vertices.push(GpuVertex { pos: [p1.x + nx, p1.y + ny], uv: [0.0, 0.0], col: c });
        self.vertices.push(GpuVertex { pos: [p2.x + nx, p2.y + ny], uv: [0.0, 0.0], col: c });
        self.vertices.push(GpuVertex { pos: [p2.x - nx, p2.y - ny], uv: [0.0, 0.0], col: c });
        self.vertices.push(GpuVertex { pos: [p1.x - nx, p1.y - ny], uv: [0.0, 0.0], col: c });

        self.indices.extend_from_slice(&[
            base, base + 1, base + 2,
            base, base + 2, base + 3,
        ]);

        self.draw_calls[call_idx].index_count += 6;
    }

    /// Добавление круга (веер треугольников)
    pub fn add_circle_filled(&mut self, center: &DrawVec2, radius: f32, col: &Color) {
        if radius <= 0.0 {
            return;
        }

        let call_idx = self.ensure_draw_call();
        let c = Self::color_to_rgba_u32(col);
        let center_idx = self.vertices.len() as u32;

        self.vertices.push(GpuVertex { pos: [center.x, center.y], uv: [0.0, 0.0], col: c });

        let segments = 24;
        let start_idx = self.vertices.len() as u32;

        for i in 0..segments {
            let angle = (i as f32 / segments as f32) * std::f32::consts::TAU;
            let px = center.x + angle.cos() * radius;
            let py = center.y + angle.sin() * radius;
            self.vertices.push(GpuVertex { pos: [px, py], uv: [0.0, 0.0], col: c });
        }

        for i in 0..segments {
            let next = (i + 1) % segments;
            self.indices.extend_from_slice(&[center_idx, start_idx + i as u32, start_idx + next as u32]);
            self.draw_calls[call_idx].index_count += 3;
        }
    }
}
