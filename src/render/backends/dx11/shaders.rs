#![allow(unsafe_op_in_unsafe_fn)]

use std::ffi::CString;
use windows::core::PCSTR;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::ID3DBlob;

pub const HLSL_2D_SHADER: &str = r#"
cbuffer ProjectionBuffer : register(b0)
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

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DxConstantBuffer {
    pub projection_matrix: [[f32; 4]; 4],
}

impl DxConstantBuffer {
    pub fn orthographic(width: f32, height: f32) -> Self {
        let w = if width > 0.0 { width } else { 800.0 };
        let h = if height > 0.0 { height } else { 600.0 };

        Self {
            projection_matrix: [
                [2.0 / w, 0.0, 0.0, 0.0],
                [0.0, -2.0 / h, 0.0, 0.0],
                [0.0, 0.0, 0.5, 0.0],
                [-1.0, 1.0, 0.5, 1.0],
            ],
        }
    }
}

pub unsafe fn compile_shader(
    source: &str,
    entry_point: &str,
    target: &str,
) -> Result<ID3DBlob, Box<dyn std::error::Error>> {
    let source_c = CString::new(source)?;
    let entry_c = CString::new(entry_point)?;
    let target_c = CString::new(target)?;

    let mut code_blob: Option<ID3DBlob> = None;
    let mut error_blob: Option<ID3DBlob> = None;

    let res = D3DCompile(
        source_c.as_ptr() as *const _,
        source.len(),
        PCSTR::null(),
        None,
        None,
        PCSTR(entry_c.as_ptr() as *const u8),
        PCSTR(target_c.as_ptr() as *const u8),
        0,
        0,
        &mut code_blob,
        Some(&mut error_blob),
    );

    if res.is_err() {
        if let Some(err) = error_blob {
            let slice = std::slice::from_raw_parts(err.GetBufferPointer() as *const u8, err.GetBufferSize());
            let err_msg = String::from_utf8_lossy(slice);
            return Err(format!("D3DCompile failed for {}: {}", entry_point, err_msg).into());
        }
        res?;
    }

    code_blob.ok_or_else(|| "D3DCompile returned no blob".into())
}
