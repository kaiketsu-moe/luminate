#![allow(unsafe_op_in_unsafe_fn)]

use std::collections::HashMap;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE,
    D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};

#[derive(Debug, Clone, Copy, Default)]
pub struct GlyphInfo {
    pub uv: [f32; 4], // [u1, v1, u2, v2]
    pub width: f32,
    pub height: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub advance_width: f32,
}

pub struct DxFontAtlas {
    pub glyphs: HashMap<char, GlyphInfo>,
    pub atlas_width: u32,
    pub atlas_height: u32,
    pub texture: Option<ID3D11Texture2D>,
    pub srv: Option<ID3D11ShaderResourceView>,
    pub font_size: f32,
}

impl DxFontAtlas {
    pub fn new() -> Self {
        Self {
            glyphs: HashMap::new(),
            atlas_width: 1024,
            atlas_height: 1024,
            texture: None,
            srv: None,
            font_size: 24.0,
        }
    }

    /// Инициализация атласа шрифта из байт TTF/OTF шрифта и загрузка текстуры в Direct3D 11
    pub unsafe fn init_from_bytes(
        &mut self,
        device: &ID3D11Device,
        font_bytes: &[u8],
        font_size: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.font_size = font_size;
        let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
            .map_err(|e| format!("Failed to parse font: {}", e))?;

        let atlas_w = self.atlas_width;
        let atlas_h = self.atlas_height;
        let mut pixels = vec![0u8; (atlas_w * atlas_h * 4) as usize];

        // Трюк ImGui: Пиксели в точке (0, 0) .. (3, 3) заливаем сплошным белым цветом!
        // Это позволяет использовать текстуру атласа для рисования любых сплошных примитивов
        // без переключения текстуры (нулевой оверхед)!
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

        // Растеризуем базовый набор: ASCII (32..127) + Кириллица (0x0400..0x045F)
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
                // Атлас полон
                break;
            }

            // Копируем байты глифа в RGBA пиксели атласа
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

            self.glyphs.insert(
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

        // Создаем текстуру Direct3D 11
        let desc = D3D11_TEXTURE2D_DESC {
            Width: atlas_w,
            Height: atlas_h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };

        let sub_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: pixels.as_ptr() as *const _,
            SysMemPitch: atlas_w * 4,
            SysMemSlicePitch: 0,
        };

        let mut tex: Option<ID3D11Texture2D> = None;
        unsafe {
            device.CreateTexture2D(&desc, Some(&sub_data), Some(&mut tex))?;
        }
        let texture = tex.unwrap();

        let mut srv: Option<ID3D11ShaderResourceView> = None;
        unsafe {
            device.CreateShaderResourceView(&texture, None, Some(&mut srv))?;
        }

        self.texture = Some(texture);
        self.srv = srv;

        Ok(())
    }

    pub fn get_glyph(&self, c: char) -> Option<&GlyphInfo> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?'))
    }

    /// Измерение ширины строки текста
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
