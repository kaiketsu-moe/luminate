use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Default)]
pub struct GlyphInfo {
    pub uv: [f32; 4], // [u1, v1, u2, v2]
    pub width: f32,
    pub height: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub advance_width: f32,
}

pub struct GpuFontAtlasData {
    pub glyphs: HashMap<char, GlyphInfo>,
    pub image_uvs: HashMap<String, [f32; 4]>,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>, // RGBA8
    pub font_size: f32,
    next_x: u32,
    next_y: u32,
    max_row_height: u32,
}

impl GpuFontAtlasData {
    pub fn new(font_bytes: &[u8], font_size: f32) -> Result<Self, Box<dyn std::error::Error>> {
        let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
            .map_err(|e| format!("Failed to parse font: {}", e))?;

        let atlas_w = 1024u32;
        let atlas_h = 1024u32;
        let mut pixels = vec![0u8; (atlas_w * atlas_h * 4) as usize];

        // Трюк ImGui: Пиксели в точке (0, 0) .. (3, 3) заливаем сплошным белым цветом
        for y in 0..4 {
            for x in 0..4 {
                let idx = ((y * atlas_w + x) * 4) as usize;
                pixels[idx] = 255;
                pixels[idx + 1] = 255;
                pixels[idx + 2] = 255;
                pixels[idx + 3] = 255;
            }
        }

        let mut current_x = 8;
        let mut current_y = 8;
        let mut max_row_height = 0;
        let mut glyphs = HashMap::new();

        let mut chars_to_rasterize = Vec::with_capacity(300);
        for c in 32u8..=126u8 {
            chars_to_rasterize.push(c as char);
        }
        for code in 0x0400u32..=0x045Fu32 {
            if let Some(c) = char::from_u32(code) {
                chars_to_rasterize.push(c);
            }
        }

        for c in chars_to_rasterize {
            let (metrics, bitmap) = font.rasterize(c, font_size);
            let glyph_w = metrics.width as u32;
            let glyph_h = metrics.height as u32;

            if current_x + glyph_w + 2 >= atlas_w {
                current_x = 8;
                current_y += max_row_height + 4;
                max_row_height = 0;
            }

            if current_y + glyph_h + 2 >= atlas_h {
                break;
            }

            for gy in 0..glyph_h {
                for gx in 0..glyph_w {
                    let alpha = bitmap[(gy * glyph_w + gx) as usize];
                    if alpha > 0 {
                        let dst_x = current_x + gx;
                        let dst_y = current_y + gy;
                        let dst_idx = ((dst_y * atlas_w + dst_x) * 4) as usize;
                        pixels[dst_idx] = 255;     // R
                        pixels[dst_idx + 1] = 255; // G
                        pixels[dst_idx + 2] = 255; // B
                        pixels[dst_idx + 3] = alpha; // A
                    }
                }
            }

            let u1 = current_x as f32 / atlas_w as f32;
            let v1 = current_y as f32 / atlas_h as f32;
            let u2 = (current_x + glyph_w) as f32 / atlas_w as f32;
            let v2 = (current_y + glyph_h) as f32 / atlas_h as f32;

            glyphs.insert(
                c,
                GlyphInfo {
                    uv: [u1, v1, u2, v2],
                    width: glyph_w as f32,
                    height: glyph_h as f32,
                    offset_x: metrics.xmin as f32,
                    offset_y: -metrics.ymin as f32 - glyph_h as f32 + font_size * 0.8,
                    advance_width: metrics.advance_width,
                },
            );

            current_x += glyph_w + 4;
            max_row_height = max_row_height.max(glyph_h);
        }

        Ok(Self {
            glyphs,
            image_uvs: HashMap::new(),
            width: atlas_w,
            height: atlas_h,
            pixels,
            font_size,
            next_x: current_x,
            next_y: current_y,
            max_row_height,
        })
    }

    /// Упаковка растрового изображения (PNG/JPEG) напрямую в текстурный атлас GPU
    pub fn pack_image(&mut self, key: &str, img_bytes: &[u8]) -> Option<[f32; 4]> {
        let dyn_img = image::load_from_memory(img_bytes).ok()?;
        let rgba = dyn_img.to_rgba8();
        let (iw, ih) = rgba.dimensions();

        if self.next_x + iw + 2 >= self.width {
            self.next_x = 8;
            self.next_y += self.max_row_height + 4;
            self.max_row_height = 0;
        }

        if self.next_y + ih + 2 >= self.height {
            return None;
        }

        for iy in 0..ih {
            for ix in 0..iw {
                let px = rgba.get_pixel(ix, iy);
                let dst_x = self.next_x + ix;
                let dst_y = self.next_y + iy;
                let dst_idx = ((dst_y * self.width + dst_x) * 4) as usize;
                self.pixels[dst_idx] = px[0];
                self.pixels[dst_idx + 1] = px[1];
                self.pixels[dst_idx + 2] = px[2];
                self.pixels[dst_idx + 3] = px[3];
            }
        }

        let u1 = self.next_x as f32 / self.width as f32;
        let v1 = self.next_y as f32 / self.height as f32;
        let u2 = (self.next_x + iw) as f32 / self.width as f32;
        let v2 = (self.next_y + ih) as f32 / self.height as f32;
        let uv = [u1, v1, u2, v2];

        self.next_x += iw + 4;
        self.max_row_height = self.max_row_height.max(ih);

        self.image_uvs.insert(key.to_string(), uv);
        // Также регистрируем без префикса для удобного поиска
        let simple_key = key.split('/').last().unwrap_or(key).to_string();
        self.image_uvs.insert(simple_key, uv);

        Some(uv)
    }

    pub fn get_image_uv(&self, key: &str) -> Option<[f32; 4]> {
        self.image_uvs.get(key).copied().or_else(|| {
            let simple_key = key.split('/').last().unwrap_or(key);
            self.image_uvs.get(simple_key).copied()
        })
    }

    pub fn get_glyph(&self, c: char) -> Option<&GlyphInfo> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?'))
    }

    pub fn measure_text(&self, text: &str, target_size: f32) -> (f32, f32) {
        let scale = target_size / self.font_size;
        let mut width = 0.0f32;
        let height = target_size * 1.2;

        for c in text.chars() {
            if let Some(g) = self.get_glyph(c) {
                width += g.advance_width * scale;
            } else {
                width += self.font_size * 0.5 * scale;
            }
        }

        (width, height)
    }
}
