#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "luminate_dx11.h"
#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi.h>
#include <wrl/client.h>
#include <vector>
#include <cstring>
#include <algorithm>

using Microsoft::WRL::ComPtr;

// HLSL Shaders for 2D UI rendering
static const char* g_hlsl_shader = R"(
cbuffer cbProjection : register(b0)
{
    float4x4 ProjectionMatrix;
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

PS_INPUT VSMain(VS_INPUT input)
{
    PS_INPUT output;
    output.pos = mul(ProjectionMatrix, float4(input.pos.xy, 0.0f, 1.0f));
    output.uv  = input.uv;
    output.col = input.col;
    return output;
}

Texture2D g_texture : register(t0);
SamplerState g_sampler : register(s0);

float4 PSMain(PS_INPUT input) : SV_Target
{
    return input.col * g_texture.Sample(g_sampler, input.uv);
}
)";

struct Dx11ConstantBuffer
{
    float mvp[4][4];
};

// Full DirectX 11 Pipeline State Guard (matches Dear ImGui DX11 backup/restore)
struct Dx11StateGuard
{
    UINT ScissorRectsCount;
    D3D11_RECT ScissorRects[D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE];
    UINT ViewportsCount;
    D3D11_VIEWPORT Viewports[D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE];
    ComPtr<ID3D11RasterizerState> RS;
    ComPtr<ID3D11BlendState> BlendState;
    FLOAT BlendFactor[4];
    UINT SampleMask;
    UINT StencilRef;
    ComPtr<ID3D11DepthStencilState> DepthStencilState;
    ComPtr<ID3D11ShaderResourceView> PSShaderResource;
    ComPtr<ID3D11SamplerState> PSSampler;
    ComPtr<ID3D11PixelShader> PS;
    ComPtr<ID3D11VertexShader> VS;
    ComPtr<ID3D11GeometryShader> GS;
    UINT PSInstancesCount, VSInstancesCount, GSInstancesCount;
    ComPtr<ID3D11ClassInstance> PSInstances[256], VSInstances[256], GSInstances[256];
    D3D11_PRIMITIVE_TOPOLOGY PrimitiveTopology;
    ComPtr<ID3D11Buffer> IndexBuffer, VertexBuffer, VSConstantBuffer;
    UINT IndexBufferOffset, VertexBufferStride, VertexBufferOffset;
    DXGI_FORMAT IndexBufferFormat;
    ComPtr<ID3D11InputLayout> InputLayout;
    ComPtr<ID3D11RenderTargetView> RenderTargetView;
    ComPtr<ID3D11DepthStencilView> DepthStencilView;

    void Capture(ID3D11DeviceContext* ctx)
    {
        ScissorRectsCount = ViewportsCount = D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE;
        ctx->RSGetScissorRects(&ScissorRectsCount, ScissorRects);
        ctx->RSGetViewports(&ViewportsCount, Viewports);
        ctx->RSGetState(RS.GetAddressOf());
        ctx->OMGetBlendState(BlendState.GetAddressOf(), BlendFactor, &SampleMask);
        ctx->OMGetDepthStencilState(DepthStencilState.GetAddressOf(), &StencilRef);
        ctx->PSGetShaderResources(0, 1, PSShaderResource.GetAddressOf());
        ctx->PSGetSamplers(0, 1, PSSampler.GetAddressOf());
        PSInstancesCount = VSInstancesCount = GSInstancesCount = 256;
        ID3D11ClassInstance* ps_inst[256];
        ID3D11ClassInstance* vs_inst[256];
        ID3D11ClassInstance* gs_inst[256];
        ctx->PSGetShader(PS.GetAddressOf(), ps_inst, &PSInstancesCount);
        ctx->VSGetShader(VS.GetAddressOf(), vs_inst, &VSInstancesCount);
        ctx->GSGetShader(GS.GetAddressOf(), gs_inst, &GSInstancesCount);
        for (UINT i = 0; i < PSInstancesCount; ++i) PSInstances[i].Attach(ps_inst[i]);
        for (UINT i = 0; i < VSInstancesCount; ++i) VSInstances[i].Attach(vs_inst[i]);
        for (UINT i = 0; i < GSInstancesCount; ++i) GSInstances[i].Attach(gs_inst[i]);
        ctx->IAGetPrimitiveTopology(&PrimitiveTopology);
        ctx->IAGetIndexBuffer(IndexBuffer.GetAddressOf(), &IndexBufferFormat, &IndexBufferOffset);
        ctx->IAGetVertexBuffers(0, 1, VertexBuffer.GetAddressOf(), &VertexBufferStride, &VertexBufferOffset);
        ctx->IAGetInputLayout(InputLayout.GetAddressOf());
        ctx->VSGetConstantBuffers(0, 1, VSConstantBuffer.GetAddressOf());
        ctx->OMGetRenderTargets(1, RenderTargetView.GetAddressOf(), DepthStencilView.GetAddressOf());
    }

    void Restore(ID3D11DeviceContext* ctx)
    {
        ctx->RSSetScissorRects(ScissorRectsCount, ScissorRects);
        ctx->RSSetViewports(ViewportsCount, Viewports);
        ctx->RSSetState(RS.Get());
        ctx->OMSetBlendState(BlendState.Get(), BlendFactor, SampleMask);
        ctx->OMSetDepthStencilState(DepthStencilState.Get(), StencilRef);
        ID3D11ShaderResourceView* srv = PSShaderResource.Get();
        ctx->PSSetShaderResources(0, 1, &srv);
        ID3D11SamplerState* sampler = PSSampler.Get();
        ctx->PSSetSamplers(0, 1, &sampler);
        std::vector<ID3D11ClassInstance*> ps_raw(PSInstancesCount);
        std::vector<ID3D11ClassInstance*> vs_raw(VSInstancesCount);
        std::vector<ID3D11ClassInstance*> gs_raw(GSInstancesCount);
        for (UINT i = 0; i < PSInstancesCount; ++i) ps_raw[i] = PSInstances[i].Get();
        for (UINT i = 0; i < VSInstancesCount; ++i) vs_raw[i] = VSInstances[i].Get();
        for (UINT i = 0; i < GSInstancesCount; ++i) gs_raw[i] = GSInstances[i].Get();
        ctx->PSSetShader(PS.Get(), ps_raw.data(), PSInstancesCount);
        ctx->VSSetShader(VS.Get(), vs_raw.data(), VSInstancesCount);
        ctx->GSSetShader(GS.Get(), gs_raw.data(), GSInstancesCount);
        ctx->IASetPrimitiveTopology(PrimitiveTopology);
        ctx->IASetIndexBuffer(IndexBuffer.Get(), IndexBufferFormat, IndexBufferOffset);
        ID3D11Buffer* vb = VertexBuffer.Get();
        ctx->IASetVertexBuffers(0, 1, &vb, &VertexBufferStride, &VertexBufferOffset);
        ctx->IASetInputLayout(InputLayout.Get());
        ID3D11Buffer* cb = VSConstantBuffer.Get();
        ctx->VSSetConstantBuffers(0, 1, &cb);
        ID3D11RenderTargetView* rtv = RenderTargetView.Get();
        ctx->OMSetRenderTargets(1, &rtv, DepthStencilView.Get());
    }
};

struct LuminateDx11Backend
{
    HWND Hwnd = nullptr;
    ComPtr<ID3D11Device> Device;
    ComPtr<ID3D11DeviceContext> Context;
    ComPtr<IDXGISwapChain> SwapChain;
    ComPtr<ID3D11RenderTargetView> RenderTargetView;

    ComPtr<ID3D11VertexShader> VertexShader;
    ComPtr<ID3D11PixelShader> PixelShader;
    ComPtr<ID3D11InputLayout> InputLayout;
    ComPtr<ID3D11Buffer> ConstantBuffer;
    ComPtr<ID3D11BlendState> BlendState;
    ComPtr<ID3D11RasterizerState> RasterizerState;
    ComPtr<ID3D11SamplerState> SamplerState;

    ComPtr<ID3D11Buffer> VertexBuffer;
    UINT VertexBufferCapacity = 0;
    ComPtr<ID3D11Buffer> IndexBuffer;
    UINT IndexBufferCapacity = 0;

    ComPtr<ID3D11ShaderResourceView> WhiteTextureSRV;

    bool InitPipeline()
    {
        // 1. Compile Shaders
        ComPtr<ID3DBlob> vs_blob;
        ComPtr<ID3DBlob> ps_blob;
        ComPtr<ID3DBlob> error_blob;

        HRESULT hr = D3DCompile(g_hlsl_shader, strlen(g_hlsl_shader), nullptr, nullptr, nullptr, "VSMain", "vs_4_0", 0, 0, vs_blob.GetAddressOf(), error_blob.GetAddressOf());
        if (FAILED(hr)) return false;

        hr = D3DCompile(g_hlsl_shader, strlen(g_hlsl_shader), nullptr, nullptr, nullptr, "PSMain", "ps_4_0", 0, 0, ps_blob.GetAddressOf(), error_blob.GetAddressOf());
        if (FAILED(hr)) return false;

        hr = Device->CreateVertexShader(vs_blob->GetBufferPointer(), vs_blob->GetBufferSize(), nullptr, VertexShader.GetAddressOf());
        if (FAILED(hr)) return false;

        hr = Device->CreatePixelShader(ps_blob->GetBufferPointer(), ps_blob->GetBufferSize(), nullptr, PixelShader.GetAddressOf());
        if (FAILED(hr)) return false;

        // 2. Input Layout
        D3D11_INPUT_ELEMENT_DESC layout_desc[] = {
            { "POSITION", 0, DXGI_FORMAT_R32G32_FLOAT,   0, (UINT)offsetof(LuminateVertex, pos), D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "TEXCOORD", 0, DXGI_FORMAT_R32G32_FLOAT,   0, (UINT)offsetof(LuminateVertex, uv),  D3D11_INPUT_PER_VERTEX_DATA, 0 },
            { "COLOR",    0, DXGI_FORMAT_R8G8B8A8_UNORM, 0, (UINT)offsetof(LuminateVertex, col), D3D11_INPUT_PER_VERTEX_DATA, 0 },
        };
        hr = Device->CreateInputLayout(layout_desc, 3, vs_blob->GetBufferPointer(), vs_blob->GetBufferSize(), InputLayout.GetAddressOf());
        if (FAILED(hr)) return false;

        // 3. Constant Buffer (Projection Matrix)
        D3D11_BUFFER_DESC cb_desc = {};
        cb_desc.ByteWidth = sizeof(Dx11ConstantBuffer);
        cb_desc.Usage = D3D11_USAGE_DYNAMIC;
        cb_desc.BindFlags = D3D11_BIND_CONSTANT_BUFFER;
        cb_desc.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
        hr = Device->CreateBuffer(&cb_desc, nullptr, ConstantBuffer.GetAddressOf());
        if (FAILED(hr)) return false;

        // 4. Blend State (Alpha Blending)
        D3D11_BLEND_DESC blend_desc = {};
        blend_desc.RenderTarget[0].BlendEnable = TRUE;
        blend_desc.RenderTarget[0].SrcBlend = D3D11_BLEND_SRC_ALPHA;
        blend_desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
        blend_desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
        blend_desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
        blend_desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_INV_SRC_ALPHA;
        blend_desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
        blend_desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL;
        hr = Device->CreateBlendState(&blend_desc, BlendState.GetAddressOf());
        if (FAILED(hr)) return false;

        // 5. Rasterizer State (No Culling, Scissor Enabled)
        D3D11_RASTERIZER_DESC rs_desc = {};
        rs_desc.FillMode = D3D11_FILL_SOLID;
        rs_desc.CullMode = D3D11_CULL_NONE;
        rs_desc.ScissorEnable = TRUE;
        rs_desc.DepthClipEnable = FALSE;
        hr = Device->CreateRasterizerState(&rs_desc, RasterizerState.GetAddressOf());
        if (FAILED(hr)) return false;

        // 6. Sampler State (Bilinear Clamp)
        D3D11_SAMPLER_DESC samp_desc = {};
        samp_desc.Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR;
        samp_desc.AddressU = D3D11_TEXTURE_ADDRESS_CLAMP;
        samp_desc.AddressV = D3D11_TEXTURE_ADDRESS_CLAMP;
        samp_desc.AddressW = D3D11_TEXTURE_ADDRESS_CLAMP;
        hr = Device->CreateSamplerState(&samp_desc, SamplerState.GetAddressOf());
        if (FAILED(hr)) return false;

        // 7. 1x1 White Fallback Texture
        uint32_t white_pixel = 0xFFFFFFFF;
        D3D11_TEXTURE2D_DESC tex_desc = {};
        tex_desc.Width = 1;
        tex_desc.Height = 1;
        tex_desc.MipLevels = 1;
        tex_desc.ArraySize = 1;
        tex_desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
        tex_desc.SampleDesc.Count = 1;
        tex_desc.Usage = D3D11_USAGE_IMMUTABLE;
        tex_desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;

        D3D11_SUBRESOURCE_DATA sub_data = {};
        sub_data.pSysMem = &white_pixel;
        sub_data.SysMemPitch = 4;

        ComPtr<ID3D11Texture2D> white_tex;
        hr = Device->CreateTexture2D(&tex_desc, &sub_data, white_tex.GetAddressOf());
        if (SUCCEEDED(hr)) {
            D3D11_SHADER_RESOURCE_VIEW_DESC srv_desc = {};
            srv_desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
            srv_desc.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
            srv_desc.Texture2D.MipLevels = 1;
            Device->CreateShaderResourceView(white_tex.Get(), &srv_desc, WhiteTextureSRV.GetAddressOf());
        }

        return true;
    }

    bool CreateRtvFromSwapChain()
    {
        RenderTargetView.Reset();
        if (!SwapChain) return false;

        ComPtr<ID3D11Texture2D> back_buffer;
        HRESULT hr = SwapChain->GetBuffer(0, IID_PPV_ARGS(back_buffer.GetAddressOf()));
        if (FAILED(hr)) return false;

        hr = Device->CreateRenderTargetView(back_buffer.Get(), nullptr, RenderTargetView.GetAddressOf());
        return SUCCEEDED(hr);
    }

    void EnsureBuffers(UINT vtx_count, UINT idx_count)
    {
        if (!VertexBuffer || VertexBufferCapacity < vtx_count)
        {
            VertexBuffer.Reset();
            VertexBufferCapacity = (vtx_count + 1024 + 15) & ~15;
            D3D11_BUFFER_DESC desc = {};
            desc.ByteWidth = VertexBufferCapacity * sizeof(LuminateVertex);
            desc.Usage = D3D11_USAGE_DYNAMIC;
            desc.BindFlags = D3D11_BIND_VERTEX_BUFFER;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
            Device->CreateBuffer(&desc, nullptr, VertexBuffer.GetAddressOf());
        }

        if (!IndexBuffer || IndexBufferCapacity < idx_count)
        {
            IndexBuffer.Reset();
            IndexBufferCapacity = (idx_count + 2048 + 15) & ~15;
            D3D11_BUFFER_DESC desc = {};
            desc.ByteWidth = IndexBufferCapacity * sizeof(uint32_t);
            desc.Usage = D3D11_USAGE_DYNAMIC;
            desc.BindFlags = D3D11_BIND_INDEX_BUFFER;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_WRITE;
            Device->CreateBuffer(&desc, nullptr, IndexBuffer.GetAddressOf());
        }
    }

    void RenderDrawDataInternal(const LuminateDrawData* draw_data, float width, float height)
    {
        if (!draw_data || draw_data->vtx_count == 0 || draw_data->idx_count == 0) return;

        EnsureBuffers(draw_data->vtx_count, draw_data->idx_count);
        if (!VertexBuffer || !IndexBuffer) return;

        // 1. Upload vertices
        D3D11_MAPPED_SUBRESOURCE mapped_vtx;
        if (SUCCEEDED(Context->Map(VertexBuffer.Get(), 0, D3D11_MAP_WRITE_DISCARD, 0, &mapped_vtx)))
        {
            memcpy(mapped_vtx.pData, draw_data->vtx_buffer, draw_data->vtx_count * sizeof(LuminateVertex));
            Context->Unmap(VertexBuffer.Get(), 0);
        }

        // 2. Upload indices
        D3D11_MAPPED_SUBRESOURCE mapped_idx;
        if (SUCCEEDED(Context->Map(IndexBuffer.Get(), 0, D3D11_MAP_WRITE_DISCARD, 0, &mapped_idx)))
        {
            memcpy(mapped_idx.pData, draw_data->idx_buffer, draw_data->idx_count * sizeof(uint32_t));
            Context->Unmap(IndexBuffer.Get(), 0);
        }

        // 3. Update Constant Buffer (Orthographic Projection Matrix)
        D3D11_MAPPED_SUBRESOURCE mapped_cb;
        if (SUCCEEDED(Context->Map(ConstantBuffer.Get(), 0, D3D11_MAP_WRITE_DISCARD, 0, &mapped_cb)))
        {
            Dx11ConstantBuffer* cb = (Dx11ConstantBuffer*)mapped_cb.pData;
            float L = 0.0f;
            float R = width;
            float T = 0.0f;
            float B = height;

            memset(cb, 0, sizeof(Dx11ConstantBuffer));
            cb->mvp[0][0] = 2.0f / (R - L);
            cb->mvp[1][1] = 2.0f / (T - B);
            cb->mvp[2][2] = 0.5f;
            cb->mvp[3][3] = 1.0f;
            cb->mvp[3][0] = (R + L) / (L - R);
            cb->mvp[3][1] = (T + B) / (B - T);
            cb->mvp[3][2] = 0.5f;
            Context->Unmap(ConstantBuffer.Get(), 0);
        }

        // 4. Setup Pipeline States
        UINT stride = sizeof(LuminateVertex);
        UINT offset = 0;
        ID3D11Buffer* vb = VertexBuffer.Get();
        Context->IASetVertexBuffers(0, 1, &vb, &stride, &offset);
        Context->IASetIndexBuffer(IndexBuffer.Get(), DXGI_FORMAT_R32_UINT, 0);
        Context->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        Context->IASetInputLayout(InputLayout.Get());

        ID3D11Buffer* cb = ConstantBuffer.Get();
        Context->VSSetConstantBuffers(0, 1, &cb);
        Context->VSSetShader(VertexShader.Get(), nullptr, 0);
        Context->PSSetShader(PixelShader.Get(), nullptr, 0);

        ID3D11SamplerState* samp = SamplerState.Get();
        Context->PSSetSamplers(0, 1, &samp);

        float blend_factor[4] = { 0.f, 0.f, 0.f, 0.f };
        Context->OMSetBlendState(BlendState.Get(), blend_factor, 0xFFFFFFFF);
        Context->RSSetState(RasterizerState.Get());

        // 5. Execute Draw Commands
        for (uint32_t i = 0; i < draw_data->cmd_count; ++i)
        {
            const LuminateDrawCmd& cmd = draw_data->cmd_buffer[i];
            if (cmd.elem_count == 0) continue;

            // Scissor Rect
            D3D11_RECT r;
            r.left   = (LONG)std::max(0.0f, cmd.clip_rect[0]);
            r.top    = (LONG)std::max(0.0f, cmd.clip_rect[1]);
            r.right  = (LONG)std::min(width,  cmd.clip_rect[0] + cmd.clip_rect[2]);
            r.bottom = (LONG)std::min(height, cmd.clip_rect[1] + cmd.clip_rect[3]);

            if (r.right <= r.left || r.bottom <= r.top) continue;

            Context->RSSetScissorRects(1, &r);

            // Bind Texture SRV
            ID3D11ShaderResourceView* srv = (ID3D11ShaderResourceView*)(uintptr_t)cmd.texture_id;
            if (!srv) srv = WhiteTextureSRV.Get();

            Context->PSSetShaderResources(0, 1, &srv);
            Context->DrawIndexed(cmd.elem_count, cmd.idx_offset, cmd.vtx_offset);
        }
    }
};

extern "C" {

LuminateDx11Backend* luminate_dx11_create_for_hwnd(HWND hwnd, uint32_t width, uint32_t height)
{
    if (!hwnd) return nullptr;

    auto backend = new LuminateDx11Backend();
    backend->Hwnd = hwnd;

    DXGI_SWAP_CHAIN_DESC sd = {};
    sd.BufferCount = 2;
    sd.BufferDesc.Width = width > 0 ? width : 800;
    sd.BufferDesc.Height = height > 0 ? height : 600;
    sd.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.BufferDesc.RefreshRate.Numerator = 60;
    sd.BufferDesc.RefreshRate.Denominator = 1;
    sd.Flags = DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.OutputWindow = hwnd;
    sd.SampleDesc.Count = 1;
    sd.SampleDesc.Quality = 0;
    sd.Windowed = TRUE;
    sd.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;

    UINT create_flags = 0;
#ifdef _DEBUG
    // create_flags |= D3D11_CREATE_DEVICE_DEBUG;
#endif

    D3D_FEATURE_LEVEL feature_level;
    const D3D_FEATURE_LEVEL feature_levels[] = { D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0 };

    HRESULT hr = D3D11CreateDeviceAndSwapChain(
        nullptr,
        D3D_DRIVER_TYPE_HARDWARE,
        nullptr,
        create_flags,
        feature_levels,
        2,
        D3D11_SDK_VERSION,
        &sd,
        backend->SwapChain.GetAddressOf(),
        backend->Device.GetAddressOf(),
        &feature_level,
        backend->Context.GetAddressOf()
    );

    if (FAILED(hr))
    {
        delete backend;
        return nullptr;
    }

    if (!backend->CreateRtvFromSwapChain() || !backend->InitPipeline())
    {
        delete backend;
        return nullptr;
    }

    return backend;
}

LuminateDx11Backend* luminate_dx11_create_from_device(void* d3d11_device, void* d3d11_context)
{
    if (!d3d11_device || !d3d11_context) return nullptr;

    auto backend = new LuminateDx11Backend();
    backend->Device = (ID3D11Device*)d3d11_device;
    backend->Context = (ID3D11DeviceContext*)d3d11_context;

    if (!backend->InitPipeline())
    {
        delete backend;
        return nullptr;
    }

    return backend;
}

LuminateDx11Backend* luminate_dx11_create_from_swapchain(void* dxgi_swapchain)
{
    if (!dxgi_swapchain) return nullptr;

    IDXGISwapChain* sc = (IDXGISwapChain*)dxgi_swapchain;
    ComPtr<ID3D11Device> device;
    if (FAILED(sc->GetDevice(IID_PPV_ARGS(device.GetAddressOf()))))
        return nullptr;

    ComPtr<ID3D11DeviceContext> context;
    device->GetImmediateContext(context.GetAddressOf());

    auto backend = new LuminateDx11Backend();
    backend->Device = device;
    backend->Context = context;
    backend->SwapChain = sc;

    if (!backend->CreateRtvFromSwapChain() || !backend->InitPipeline())
    {
        delete backend;
        return nullptr;
    }

    return backend;
}

void luminate_dx11_destroy(LuminateDx11Backend* backend)
{
    if (backend)
    {
        delete backend;
    }
}

bool luminate_dx11_resize(LuminateDx11Backend* backend, uint32_t width, uint32_t height)
{
    if (!backend || !backend->SwapChain) return false;

    backend->RenderTargetView.Reset();
    HRESULT hr = backend->SwapChain->ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, 0);
    if (FAILED(hr)) return false;

    return backend->CreateRtvFromSwapChain();
}

void luminate_dx11_release_render_target(LuminateDx11Backend* backend)
{
    if (backend)
    {
        backend->RenderTargetView.Reset();
    }
}

void* luminate_dx11_create_texture(LuminateDx11Backend* backend, const void* pixels_rgba32, uint32_t width, uint32_t height)
{
    if (!backend || !backend->Device || !pixels_rgba32 || width == 0 || height == 0) return nullptr;

    D3D11_TEXTURE2D_DESC desc = {};
    desc.Width = width;
    desc.Height = height;
    desc.MipLevels = 1;
    desc.ArraySize = 1;
    desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.Usage = D3D11_USAGE_DEFAULT;
    desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;

    D3D11_SUBRESOURCE_DATA init_data = {};
    init_data.pSysMem = pixels_rgba32;
    init_data.SysMemPitch = width * 4;

    ComPtr<ID3D11Texture2D> tex;
    HRESULT hr = backend->Device->CreateTexture2D(&desc, &init_data, tex.GetAddressOf());
    if (FAILED(hr)) return nullptr;

    D3D11_SHADER_RESOURCE_VIEW_DESC srv_desc = {};
    srv_desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    srv_desc.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
    srv_desc.Texture2D.MipLevels = 1;

    ID3D11ShaderResourceView* srv = nullptr;
    hr = backend->Device->CreateShaderResourceView(tex.Get(), &srv_desc, &srv);
    if (FAILED(hr)) return nullptr;

    return (void*)srv;
}

void luminate_dx11_destroy_texture(LuminateDx11Backend* backend, void* texture_srv)
{
    (void)backend;
    if (texture_srv)
    {
        ((IUnknown*)texture_srv)->Release();
    }
}

bool luminate_dx11_render(
    LuminateDx11Backend* backend,
    const LuminateDrawData* draw_data,
    float clear_r, float clear_g, float clear_b, float clear_a,
    bool do_clear,
    bool vsync
)
{
    if (!backend || !backend->Context || !backend->RenderTargetView) return false;

    float w = draw_data ? draw_data->display_size[0] : 800.0f;
    float h = draw_data ? draw_data->display_size[1] : 600.0f;

    D3D11_VIEWPORT vp = {};
    vp.Width = w;
    vp.Height = h;
    vp.MinDepth = 0.0f;
    vp.MaxDepth = 1.0f;
    backend->Context->RSSetViewports(1, &vp);

    ID3D11RenderTargetView* rtv = backend->RenderTargetView.Get();
    if (do_clear)
    {
        const float clear_color[4] = { clear_r, clear_g, clear_b, clear_a };
        backend->Context->ClearRenderTargetView(rtv, clear_color);
    }
    backend->Context->OMSetRenderTargets(1, &rtv, nullptr);

    backend->RenderDrawDataInternal(draw_data, w, h);

    if (backend->SwapChain)
    {
        backend->SwapChain->Present(vsync ? 1 : 0, 0);
    }

    return true;
}

bool luminate_dx11_render_to_swapchain(
    LuminateDx11Backend* backend,
    void* dxgi_swapchain,
    const LuminateDrawData* draw_data
)
{
    if (!backend || !backend->Context || !dxgi_swapchain || !draw_data) return false;

    IDXGISwapChain* sc = (IDXGISwapChain*)dxgi_swapchain;

    Dx11StateGuard guard;
    guard.Capture(backend->Context.Get());

    // Ensure RTV for host swapchain
    ComPtr<ID3D11Texture2D> back_buffer;
    if (FAILED(sc->GetBuffer(0, IID_PPV_ARGS(back_buffer.GetAddressOf()))))
    {
        guard.Restore(backend->Context.Get());
        return false;
    }

    D3D11_TEXTURE2D_DESC bb_desc;
    back_buffer->GetDesc(&bb_desc);

    ComPtr<ID3D11RenderTargetView> rtv;
    if (FAILED(backend->Device->CreateRenderTargetView(back_buffer.Get(), nullptr, rtv.GetAddressOf())))
    {
        guard.Restore(backend->Context.Get());
        return false;
    }

    float w = (float)bb_desc.Width;
    float h = (float)bb_desc.Height;

    D3D11_VIEWPORT vp = {};
    vp.Width = w;
    vp.Height = h;
    vp.MinDepth = 0.0f;
    vp.MaxDepth = 1.0f;
    backend->Context->RSSetViewports(1, &vp);

    ID3D11RenderTargetView* rtv_raw = rtv.Get();
    backend->Context->OMSetRenderTargets(1, &rtv_raw, nullptr);

    backend->RenderDrawDataInternal(draw_data, w, h);

    guard.Restore(backend->Context.Get());
    return true;
}

bool luminate_dx11_render_to_rtv(
    LuminateDx11Backend* backend,
    void* d3d11_rtv,
    const LuminateDrawData* draw_data,
    float width,
    float height
)
{
    if (!backend || !backend->Context || !d3d11_rtv || !draw_data) return false;

    Dx11StateGuard guard;
    guard.Capture(backend->Context.Get());

    D3D11_VIEWPORT vp = {};
    vp.Width = width;
    vp.Height = height;
    vp.MinDepth = 0.0f;
    vp.MaxDepth = 1.0f;
    backend->Context->RSSetViewports(1, &vp);

    ID3D11RenderTargetView* rtv = (ID3D11RenderTargetView*)d3d11_rtv;
    backend->Context->OMSetRenderTargets(1, &rtv, nullptr);

    backend->RenderDrawDataInternal(draw_data, width, height);

    guard.Restore(backend->Context.Get());
    return true;
}

} // extern "C"
