use crate::assets::AssetManager;
use std::collections::HashMap;
use windows::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CreateFontW, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, FW_BOLD, FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS,
};

#[derive(Default)]
pub struct FontCache {
    loaded_memory_fonts: HashMap<String, usize>,
    gdi_fonts: HashMap<(String, i32, bool), usize>,
}

unsafe impl Send for FontCache {}
unsafe impl Sync for FontCache {}

impl FontCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_create_font(
        &mut self,
        assets: &AssetManager,
        font_path: Option<&str>,
        size: f32,
        bold: bool,
    ) -> HFONT {
        let size_px = -(size.max(8.0) as i32);
        let weight = if bold { FW_BOLD } else { FW_NORMAL };

        let face_name = if let Some(path) = font_path {
            if !self.loaded_memory_fonts.contains_key(path) {
                if let Some(font_bytes) = assets.load(path) {
                    let mut num_fonts: u32 = 0;
                    unsafe {
                        let handle = AddFontMemResourceEx(
                            font_bytes.as_ptr() as *const _,
                            font_bytes.len() as u32,
                            None,
                            &mut num_fonts,
                        );
                        if !handle.is_invalid() {
                            self.loaded_memory_fonts.insert(path.to_string(), handle.0 as usize);
                        }
                    }
                }
            }
            Self::extract_family_name(path)
        } else {
            "Segoe UI".to_string()
        };

        let key = (face_name.clone(), size_px, bold);
        if let Some(&hfont_addr) = self.gdi_fonts.get(&key) {
            return HFONT(hfont_addr as *mut core::ffi::c_void);
        }

        let wide_face: Vec<u16> = face_name.encode_utf16().chain(std::iter::once(0)).collect();
        let hfont = unsafe {
            CreateFontW(
                size_px,
                0,
                0,
                0,
                weight.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH.0 as u32,
                windows::core::PCWSTR(wide_face.as_ptr()),
            )
        };

        self.gdi_fonts.insert(key, hfont.0 as usize);
        hfont
    }

    fn extract_family_name(path: &str) -> String {
        let filename = path.split('/').last().unwrap_or(path);
        let name = filename.split('.').next().unwrap_or(filename);
        let family = name.split('-').next().unwrap_or(name);
        if family.is_empty() {
            "Segoe UI".to_string()
        } else {
            family.to_string()
        }
    }
}
