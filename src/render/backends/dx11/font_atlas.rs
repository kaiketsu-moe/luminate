#![allow(unsafe_op_in_unsafe_fn)]

use crate::render::gpu::{GlyphInfo, GpuFontAtlasData};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE,
    D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};

pub struct DxFontAtlas {
    pub data: GpuFontAtlasData,
    pub texture: Option<ID3D11Texture2D>,
    pub srv: Option<ID3D11ShaderResourceView>,
}

impl DxFontAtlas {
    pub fn new(data: GpuFontAtlasData, device: &ID3D11Device) -> Result<Self, Box<dyn std::error::Error>> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: data.width,
            Height: data.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };

        let sub_data = D3D11_SUBRESOURCE_DATA {
            pSysMem: data.pixels.as_ptr() as *const _,
            SysMemPitch: data.width * 4,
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

        Ok(Self {
            data,
            texture: Some(texture),
            srv,
        })
    }

    pub fn get_glyph(&self, c: char) -> Option<&GlyphInfo> {
        self.data.get_glyph(c)
    }

    pub fn get_image_uv(&self, key: &str) -> Option<[f32; 4]> {
        self.data.get_image_uv(key)
    }

    pub fn measure_text(&self, text: &str, target_size: f32) -> (f32, f32) {
        self.data.measure_text(text, target_size)
    }

    pub fn font_size(&self) -> f32 {
        self.data.font_size
    }
}
