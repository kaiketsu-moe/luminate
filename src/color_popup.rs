use crate::assets::AssetManager;
use crate::core::Color;
use crate::render::Win32GdiRenderer;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC, HGDIOBJ};

impl Win32GdiRenderer {
    pub fn render_color_picker_popup(
        &self,
        hdc: HDC,
        assets: &AssetManager,
        x: f32,
        y: f32,
        color: &Color,
    ) {
        let (h, s, v) = color.to_hsv();
        let panel_w = 230.0;
        let panel_h = 240.0;

        // 1. Полностью НЕПРОЗРАЧНЫЙ сплошной темный фон панели (a = 1.0)
        Self::render_box(
            hdc,
            x,
            y,
            panel_w,
            panel_h,
            6.0,
            Some(&Color::rgba(0.09, 0.095, 0.11, 1.0)),
            Some(&Color::rgba(0.24, 0.25, 0.30, 1.0)),
            1.5,
        );

        // 2. Квадратный цветовой выбор Saturation-Value (160x130)
        let sv_x = x + 12.0;
        let sv_y = y + 12.0;
        let sv_w = 160.0;
        let sv_h = 130.0;

        let pure_hue = Color::from_hsv(h, 1.0, 1.0);
        Self::render_box(hdc, sv_x, sv_y, sv_w, sv_h, 3.0, Some(&pure_hue), None, 0.0);

        let steps = 16;
        for ix in 0..steps {
            let sat = ix as f32 / steps as f32;
            let step_w = sv_w / steps as f32;
            for iy in 0..steps {
                let val = 1.0 - (iy as f32 / steps as f32);
                let step_h = sv_h / steps as f32;
                let c = Color::from_hsv(h, sat, val);
                let color_ref = Self::color_to_colorref(&c);
                let r = RECT {
                    left: (sv_x + ix as f32 * step_w) as i32,
                    top: (sv_y + iy as f32 * step_h) as i32,
                    right: (sv_x + (ix + 1) as f32 * step_w + 1.0) as i32,
                    bottom: (sv_y + (iy + 1) as f32 * step_h + 1.0) as i32,
                };
                unsafe {
                    let brush = CreateSolidBrush(color_ref);
                    FillRect(hdc, &r, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }
            }
        }
        Self::render_box(hdc, sv_x, sv_y, sv_w, sv_h, 3.0, None, Some(&Color::rgba(0.24, 0.25, 0.30, 1.0)), 1.0);

        // Маркер точки на SV-карте
        let marker_x = sv_x + s * sv_w;
        let marker_y = sv_y + (1.0 - v) * sv_h;
        Self::render_box(hdc, marker_x - 4.0, marker_y - 4.0, 8.0, 8.0, 4.0, None, Some(&Color::WHITE), 2.0);

        // 3. Вертикальный RGB Hue-слайдер (28x130)
        let hue_x = x + 184.0;
        let hue_y = sv_y;
        let hue_w = 28.0;
        let hue_h = sv_h;

        let hue_steps = 24;
        let step_h = hue_h / hue_steps as f32;
        for i in 0..hue_steps {
            let cur_h = (i as f32 / hue_steps as f32) * 360.0;
            let c = Color::from_hsv(cur_h, 1.0, 1.0);
            let color_ref = Self::color_to_colorref(&c);
            let r = RECT {
                left: hue_x as i32,
                top: (hue_y + i as f32 * step_h) as i32,
                right: (hue_x + hue_w) as i32,
                bottom: (hue_y + (i + 1) as f32 * step_h + 1.0) as i32,
            };
            unsafe {
                let brush = CreateSolidBrush(color_ref);
                FillRect(hdc, &r, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
        }
        Self::render_box(hdc, hue_x, hue_y, hue_w, hue_h, 3.0, None, Some(&Color::rgba(0.24, 0.25, 0.30, 1.0)), 1.0);

        // Маркер текущего Hue
        let hue_marker_y = hue_y + (h / 360.0) * hue_h;
        Self::render_box(hdc, hue_x - 2.0, hue_marker_y - 2.0, hue_w + 4.0, 4.0, 2.0, Some(&Color::WHITE), Some(&Color::BLACK), 1.0);

        // 4. Текстовые поля R: XXX  G: XXX  B: XXX
        let r_val = (color.r * 255.0) as u32;
        let g_val = (color.g * 255.0) as u32;
        let b_val = (color.b * 255.0) as u32;
        let rgb_str = format!("R: {:<3}  G: {:<3}  B: {:<3}", r_val, g_val, b_val);

        let rgb_rect = RECT {
            left: (x + 12.0) as i32,
            top: (y + 152.0) as i32,
            right: (x + panel_w - 12.0) as i32,
            bottom: (y + 168.0) as i32,
        };
        self.render_text_with_stroke(
            hdc,
            assets,
            &rgb_str,
            &rgb_rect,
            None,
            12.0,
            &Color::rgba(0.92, 0.92, 0.94, 1.0),
            None,
            false,
            false,
        );

        // 5. Текстовые поля H: XXX S: XX% V: XX%
        let hsv_str = format!("H: {:<3.0} S: {:<2.0}%  V: {:<2.0}%", h, s * 100.0, v * 100.0);
        let hsv_rect = RECT {
            left: (x + 12.0) as i32,
            top: (y + 172.0) as i32,
            right: (x + panel_w - 12.0) as i32,
            bottom: (y + 188.0) as i32,
        };
        self.render_text_with_stroke(
            hdc,
            assets,
            &hsv_str,
            &hsv_rect,
            None,
            12.0,
            &Color::rgba(0.60, 0.62, 0.68, 1.0),
            None,
            false,
            false,
        );

        // 6. Поле ввода #HEX цветом
        let hex_box_y = y + 196.0;
        let hex_box_h = 26.0;
        Self::render_box(
            hdc,
            x + 12.0,
            hex_box_y,
            panel_w - 24.0,
            hex_box_h,
            4.0,
            Some(&Color::rgba(0.12, 0.13, 0.15, 1.0)),
            Some(&Color::rgba(0.24, 0.25, 0.30, 1.0)),
            1.0,
        );

        let hex_text = format!("HEX: {}", color.to_hex());
        let hex_rect = RECT {
            left: (x + 20.0) as i32,
            top: hex_box_y as i32,
            right: (x + panel_w - 20.0) as i32,
            bottom: (hex_box_y + hex_box_h) as i32,
        };
        self.render_text_with_stroke(
            hdc,
            assets,
            &hex_text,
            &hex_rect,
            None,
            12.0,
            &Color::rgba(0.95, 0.50, 0.58, 1.0),
            None,
            false,
            false,
        );
    }
}
