use crate::assets::AssetManager;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

#[cfg(windows)]
use windows::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromScan0, GdipDisposeImage, GpBitmap, GpImage,
};

pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    #[cfg(windows)]
    pub bitmap: *mut GpBitmap,
}

#[cfg(windows)]
unsafe impl Send for DecodedImage {}
#[cfg(windows)]
unsafe impl Sync for DecodedImage {}

#[cfg(windows)]
impl Drop for DecodedImage {
    fn drop(&mut self) {
        if !self.bitmap.is_null() {
            unsafe {
                let _ = GdipDisposeImage(self.bitmap as *mut GpImage);
            }
            self.bitmap = std::ptr::null_mut();
        }
    }
}

#[derive(Clone, Default)]
pub struct ImageCache {
    cache: Arc<RwLock<HashMap<String, Arc<DecodedImage>>>>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&self) {
        self.cache.write().clear();
    }

    pub fn invalidate(&self, path: &str) {
        let key = path.replace('\\', "/").trim_start_matches('/').to_string();
        let mut cache = self.cache.write();
        cache.remove(&key);
        cache.retain(|k, _| !k.ends_with(&key) && !key.ends_with(k));
    }

    pub fn get_or_load(&self, path: &str, assets: &AssetManager) -> Option<Arc<DecodedImage>> {
        let key = path.replace('\\', "/").trim_start_matches('/').to_string();
        {
            let cache = self.cache.read();
            if let Some(img) = cache.get(&key) {
                return Some(img.clone());
            }
        }

        // Загружаем байты из AssetManager (с диска или из embedded bundle)
        let bytes = assets.load(path)?;
        let dyn_img = image::load_from_memory(&bytes).ok()?;
        let rgba = dyn_img.to_rgba8();
        let (width, height) = rgba.dimensions();

        let mut bgra = Vec::with_capacity((width * height * 4) as usize);
        for pixel in rgba.pixels() {
            let [r, g, b, a] = pixel.0;
            // Premultiply alpha для корректного альфа-блендинга в GDI+
            let alpha = a as f32 / 255.0;
            let pr = (r as f32 * alpha) as u8;
            let pg = (g as f32 * alpha) as u8;
            let pb = (b as f32 * alpha) as u8;
            bgra.extend_from_slice(&[pb, pg, pr, a]);
        }

        #[cfg(windows)]
        let bitmap = {
            let stride = (width * 4) as i32;
            let mut bm: *mut GpBitmap = std::ptr::null_mut();
            let status = unsafe {
                GdipCreateBitmapFromScan0(
                    width as i32,
                    height as i32,
                    stride,
                    0x000E200B, // PixelFormat32bppPARGB
                    Some(bgra.as_ptr()),
                    &mut bm,
                )
            };
            if status.0 == 0 {
                bm
            } else {
                std::ptr::null_mut()
            }
        };

        #[cfg(not(windows))]
        let bitmap = ();

        let decoded = Arc::new(DecodedImage {
            width,
            height,
            bgra,
            #[cfg(windows)]
            bitmap,
        });

        self.cache.write().insert(key, decoded.clone());
        Some(decoded)
    }
}
