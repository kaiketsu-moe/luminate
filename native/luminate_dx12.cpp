#ifndef NOMINMAX
#define NOMINMAX
#endif

#include "luminate_dx12.h"
#include <d3d12.h>
#include <dxgi1_4.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <vector>
#include <cstring>
#include <algorithm>

using Microsoft::WRL::ComPtr;

static const UINT FRAME_COUNT = 3;
static const UINT MAX_SRV_COUNT = 256;

// HLSL Shaders for DirectX 12 2D rendering
static const char* g_hlsl_dx12 = R"(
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

struct FrameContext
{
    ComPtr<ID3D12CommandAllocator> CommandAllocator;
    ComPtr<ID3D12Resource> RenderTarget;
    D3D12_CPU_DESCRIPTOR_HANDLE RtvHandle = {};
    UINT64 FenceValue = 0;

    ComPtr<ID3D12Resource> VertexBuffer;
    UINT VertexBufferCapacity = 0;
    void* VertexBufferMapped = nullptr;

    ComPtr<ID3D12Resource> IndexBuffer;
    UINT IndexBufferCapacity = 0;
    void* IndexBufferMapped = nullptr;
};

struct TextureSlot
{
    bool InUse = false;
    ComPtr<ID3D12Resource> Resource;
};

struct LuminateDx12Backend
{
    HWND Hwnd = nullptr;
    ComPtr<ID3D12Device> Device;
    ComPtr<ID3D12CommandQueue> CommandQueue;
    ComPtr<IDXGISwapChain3> SwapChain;
    ComPtr<ID3D12GraphicsCommandList> CommandList;

    ComPtr<ID3D12DescriptorHeap> RtvDescHeap;
    UINT RtvDescriptorSize = 0;

    ComPtr<ID3D12DescriptorHeap> SrvDescHeap;
    UINT SrvDescriptorSize = 0;

    ComPtr<ID3D12RootSignature> RootSignature;
    ComPtr<ID3D12PipelineState> PipelineState;

    ComPtr<ID3D12Fence> Fence;
    HANDLE FenceEvent = nullptr;
    UINT64 CurrentFenceValue = 0;

    FrameContext Frames[FRAME_COUNT];
    UINT FrameIndex = 0;

    TextureSlot Textures[MAX_SRV_COUNT];

    ~LuminateDx12Backend()
    {
        WaitForGpu();
        if (FenceEvent)
        {
            CloseHandle(FenceEvent);
            FenceEvent = nullptr;
        }
        for (UINT i = 0; i < FRAME_COUNT; ++i)
        {
            if (Frames[i].VertexBuffer && Frames[i].VertexBufferMapped)
                Frames[i].VertexBuffer->Unmap(0, nullptr);
            if (Frames[i].IndexBuffer && Frames[i].IndexBufferMapped)
                Frames[i].IndexBuffer->Unmap(0, nullptr);
        }
    }

    void WaitForGpu()
    {
        if (!CommandQueue || !Fence || !FenceEvent) return;
        CurrentFenceValue++;
        if (SUCCEEDED(CommandQueue->Signal(Fence.Get(), CurrentFenceValue)))
        {
            if (Fence->GetCompletedValue() < CurrentFenceValue)
            {
                Fence->SetEventOnCompletion(CurrentFenceValue, FenceEvent);
                WaitForSingleObject(FenceEvent, INFINITE);
            }
        }
    }

    bool InitPipeline()
    {
        // 1. Root Signature
        // Param 0: 32-bit constants for Projection Matrix (16 floats)
        // Param 1: Descriptor Table with 1 SRV range
        D3D12_ROOT_PARAMETER root_params[2] = {};

        root_params[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        root_params[0].Constants.ShaderRegister = 0;
        root_params[0].Constants.RegisterSpace = 0;
        root_params[0].Constants.Num32BitValues = 16;
        root_params[0].ShaderVisibility = D3D12_SHADER_VISIBILITY_VERTEX;

        D3D12_DESCRIPTOR_RANGE desc_range = {};
        desc_range.RangeType = D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        desc_range.NumDescriptors = 1;
        desc_range.BaseShaderRegister = 0;
        desc_range.RegisterSpace = 0;
        desc_range.OffsetInDescriptorsFromTableStart = D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND;

        root_params[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        root_params[1].DescriptorTable.NumDescriptorRanges = 1;
        root_params[1].DescriptorTable.pDescriptorRanges = &desc_range;
        root_params[1].ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;

        D3D12_STATIC_SAMPLER_DESC sampler = {};
        sampler.Filter = D3D12_FILTER_MIN_MAG_MIP_LINEAR;
        sampler.AddressU = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        sampler.AddressV = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        sampler.AddressW = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        sampler.ShaderRegister = 0;
        sampler.RegisterSpace = 0;
        sampler.ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;

        D3D12_ROOT_SIGNATURE_DESC rs_desc = {};
        rs_desc.NumParameters = 2;
        rs_desc.pParameters = root_params;
        rs_desc.NumStaticSamplers = 1;
        rs_desc.pStaticSamplers = &sampler;
        rs_desc.Flags = D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;

        ComPtr<ID3DBlob> signature_blob;
        ComPtr<ID3DBlob> error_blob;
        HRESULT hr = D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, signature_blob.GetAddressOf(), error_blob.GetAddressOf());
        if (FAILED(hr)) return false;

        hr = Device->CreateRootSignature(0, signature_blob->GetBufferPointer(), signature_blob->GetBufferSize(), IID_PPV_ARGS(RootSignature.GetAddressOf()));
        if (FAILED(hr)) return false;

        // 2. Compile Shaders
        ComPtr<ID3DBlob> vs_blob;
        ComPtr<ID3DBlob> ps_blob;
        hr = D3DCompile(g_hlsl_dx12, strlen(g_hlsl_dx12), nullptr, nullptr, nullptr, "VSMain", "vs_5_0", 0, 0, vs_blob.GetAddressOf(), error_blob.GetAddressOf());
        if (FAILED(hr)) return false;

        hr = D3DCompile(g_hlsl_dx12, strlen(g_hlsl_dx12), nullptr, nullptr, nullptr, "PSMain", "ps_5_0", 0, 0, ps_blob.GetAddressOf(), error_blob.GetAddressOf());
        if (FAILED(hr)) return false;

        // 3. Pipeline State Object
        D3D12_INPUT_ELEMENT_DESC input_elements[] = {
            { "POSITION", 0, DXGI_FORMAT_R32G32_FLOAT,   0, (UINT)offsetof(LuminateVertex, pos), D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0 },
            { "TEXCOORD", 0, DXGI_FORMAT_R32G32_FLOAT,   0, (UINT)offsetof(LuminateVertex, uv),  D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0 },
            { "COLOR",    0, DXGI_FORMAT_R8G8B8A8_UNORM, 0, (UINT)offsetof(LuminateVertex, col), D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0 },
        };

        D3D12_GRAPHICS_PIPELINE_STATE_DESC pso_desc = {};
        pso_desc.pRootSignature = RootSignature.Get();
        pso_desc.VS = { vs_blob->GetBufferPointer(), vs_blob->GetBufferSize() };
        pso_desc.PS = { ps_blob->GetBufferPointer(), ps_blob->GetBufferSize() };
        pso_desc.InputLayout = { input_elements, 3 };
        pso_desc.PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        pso_desc.NumRenderTargets = 1;
        pso_desc.RTVFormats[0] = DXGI_FORMAT_R8G8B8A8_UNORM;
        pso_desc.SampleDesc.Count = 1;
        pso_desc.SampleMask = UINT_MAX;

        // Alpha Blend
        pso_desc.BlendState.RenderTarget[0].BlendEnable = TRUE;
        pso_desc.BlendState.RenderTarget[0].SrcBlend = D3D12_BLEND_SRC_ALPHA;
        pso_desc.BlendState.RenderTarget[0].DestBlend = D3D12_BLEND_INV_SRC_ALPHA;
        pso_desc.BlendState.RenderTarget[0].BlendOp = D3D12_BLEND_OP_ADD;
        pso_desc.BlendState.RenderTarget[0].SrcBlendAlpha = D3D12_BLEND_ONE;
        pso_desc.BlendState.RenderTarget[0].DestBlendAlpha = D3D12_BLEND_INV_SRC_ALPHA;
        pso_desc.BlendState.RenderTarget[0].BlendOpAlpha = D3D12_BLEND_OP_ADD;
        pso_desc.BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL;

        // Rasterizer
        pso_desc.RasterizerState.FillMode = D3D12_FILL_MODE_SOLID;
        pso_desc.RasterizerState.CullMode = D3D12_CULL_MODE_NONE;
        pso_desc.RasterizerState.DepthClipEnable = FALSE;

        hr = Device->CreateGraphicsPipelineState(&pso_desc, IID_PPV_ARGS(PipelineState.GetAddressOf()));
        if (FAILED(hr)) return false;

        // 4. SRV Descriptor Heap
        D3D12_DESCRIPTOR_HEAP_DESC srv_heap_desc = {};
        srv_heap_desc.Type = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        srv_heap_desc.NumDescriptors = MAX_SRV_COUNT;
        srv_heap_desc.Flags = D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        hr = Device->CreateDescriptorHeap(&srv_heap_desc, IID_PPV_ARGS(SrvDescHeap.GetAddressOf()));
        if (FAILED(hr)) return false;

        SrvDescriptorSize = Device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);

        // 5. Create 1x1 White Fallback Texture at Slot 0
        uint32_t white_pixel = 0xFFFFFFFF;
        CreateTextureInternal(0, &white_pixel, 1, 1);

        return true;
    }

    bool CreateRtvForSwapchain()
    {
        D3D12_CPU_DESCRIPTOR_HANDLE rtv_handle = RtvDescHeap->GetCPUDescriptorHandleForHeapStart();
        for (UINT i = 0; i < FRAME_COUNT; ++i)
        {
            Frames[i].RenderTarget.Reset();
            HRESULT hr = SwapChain->GetBuffer(i, IID_PPV_ARGS(Frames[i].RenderTarget.GetAddressOf()));
            if (FAILED(hr)) return false;

            Device->CreateRenderTargetView(Frames[i].RenderTarget.Get(), nullptr, rtv_handle);
            Frames[i].RtvHandle = rtv_handle;
            rtv_handle.ptr += RtvDescriptorSize;
        }
        return true;
    }

    void EnsureBuffers(FrameContext& frame, UINT vtx_count, UINT idx_count)
    {
        if (!frame.VertexBuffer || frame.VertexBufferCapacity < vtx_count)
        {
            if (frame.VertexBuffer && frame.VertexBufferMapped)
            {
                frame.VertexBuffer->Unmap(0, nullptr);
                frame.VertexBufferMapped = nullptr;
            }
            frame.VertexBuffer.Reset();
            frame.VertexBufferCapacity = (vtx_count + 1024 + 15) & ~15;

            D3D12_HEAP_PROPERTIES heap_props = {};
            heap_props.Type = D3D12_HEAP_TYPE_UPLOAD;

            D3D12_RESOURCE_DESC res_desc = {};
            res_desc.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
            res_desc.Width = frame.VertexBufferCapacity * sizeof(LuminateVertex);
            res_desc.Height = 1;
            res_desc.DepthOrArraySize = 1;
            res_desc.MipLevels = 1;
            res_desc.SampleDesc.Count = 1;
            res_desc.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;

            Device->CreateCommittedResource(&heap_props, D3D12_HEAP_FLAG_NONE, &res_desc, D3D12_RESOURCE_STATE_GENERIC_READ, nullptr, IID_PPV_ARGS(frame.VertexBuffer.GetAddressOf()));
            D3D12_RANGE read_range = { 0, 0 };
            frame.VertexBuffer->Map(0, &read_range, &frame.VertexBufferMapped);
        }

        if (!frame.IndexBuffer || frame.IndexBufferCapacity < idx_count)
        {
            if (frame.IndexBuffer && frame.IndexBufferMapped)
            {
                frame.IndexBuffer->Unmap(0, nullptr);
                frame.IndexBufferMapped = nullptr;
            }
            frame.IndexBuffer.Reset();
            frame.IndexBufferCapacity = (idx_count + 2048 + 15) & ~15;

            D3D12_HEAP_PROPERTIES heap_props = {};
            heap_props.Type = D3D12_HEAP_TYPE_UPLOAD;

            D3D12_RESOURCE_DESC res_desc = {};
            res_desc.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
            res_desc.Width = frame.IndexBufferCapacity * sizeof(uint32_t);
            res_desc.Height = 1;
            res_desc.DepthOrArraySize = 1;
            res_desc.MipLevels = 1;
            res_desc.SampleDesc.Count = 1;
            res_desc.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;

            Device->CreateCommittedResource(&heap_props, D3D12_HEAP_FLAG_NONE, &res_desc, D3D12_RESOURCE_STATE_GENERIC_READ, nullptr, IID_PPV_ARGS(frame.IndexBuffer.GetAddressOf()));
            D3D12_RANGE read_range = { 0, 0 };
            frame.IndexBuffer->Map(0, &read_range, &frame.IndexBufferMapped);
        }
    }

    bool CreateTextureInternal(UINT slot, const void* pixels, UINT width, UINT height)
    {
        if (slot >= MAX_SRV_COUNT || !pixels || width == 0 || height == 0) return false;

        D3D12_HEAP_PROPERTIES heap_props = {};
        heap_props.Type = D3D12_HEAP_TYPE_DEFAULT;

        D3D12_RESOURCE_DESC desc = {};
        desc.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
        desc.Width = width;
        desc.Height = height;
        desc.DepthOrArraySize = 1;
        desc.MipLevels = 1;
        desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
        desc.SampleDesc.Count = 1;
        desc.Layout = D3D12_TEXTURE_LAYOUT_UNKNOWN;

        ComPtr<ID3D12Resource> texture;
        HRESULT hr = Device->CreateCommittedResource(
            &heap_props,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATE_COPY_DEST,
            nullptr,
            IID_PPV_ARGS(texture.GetAddressOf())
        );
        if (FAILED(hr)) return false;

        // Upload buffer
        UINT row_pitch = (width * 4 + D3D12_TEXTURE_DATA_PITCH_ALIGNMENT - 1) & ~(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT - 1);
        UINT upload_size = row_pitch * height;

        D3D12_HEAP_PROPERTIES upload_heap = {};
        upload_heap.Type = D3D12_HEAP_TYPE_UPLOAD;

        D3D12_RESOURCE_DESC upload_desc = {};
        upload_desc.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
        upload_desc.Width = upload_size;
        upload_desc.Height = 1;
        upload_desc.DepthOrArraySize = 1;
        upload_desc.MipLevels = 1;
        upload_desc.SampleDesc.Count = 1;
        upload_desc.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;

        ComPtr<ID3D12Resource> upload_res;
        hr = Device->CreateCommittedResource(
            &upload_heap,
            D3D12_HEAP_FLAG_NONE,
            &upload_desc,
            D3D12_RESOURCE_STATE_GENERIC_READ,
            nullptr,
            IID_PPV_ARGS(upload_res.GetAddressOf())
        );
        if (FAILED(hr)) return false;

        void* mapped = nullptr;
        D3D12_RANGE read_range = { 0, 0 };
        upload_res->Map(0, &read_range, &mapped);
        for (UINT y = 0; y < height; ++y)
        {
            memcpy((uint8_t*)mapped + y * row_pitch, (const uint8_t*)pixels + y * width * 4, width * 4);
        }
        upload_res->Unmap(0, nullptr);

        // Copy via command list
        ComPtr<ID3D12CommandAllocator> cmd_alloc;
        Device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(cmd_alloc.GetAddressOf()));
        ComPtr<ID3D12GraphicsCommandList> cmd_list;
        Device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, cmd_alloc.Get(), nullptr, IID_PPV_ARGS(cmd_list.GetAddressOf()));

        D3D12_TEXTURE_COPY_LOCATION src_loc = {};
        src_loc.pResource = upload_res.Get();
        src_loc.Type = D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
        src_loc.PlacedFootprint.Footprint.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
        src_loc.PlacedFootprint.Footprint.Width = width;
        src_loc.PlacedFootprint.Footprint.Height = height;
        src_loc.PlacedFootprint.Footprint.Depth = 1;
        src_loc.PlacedFootprint.Footprint.RowPitch = row_pitch;

        D3D12_TEXTURE_COPY_LOCATION dst_loc = {};
        dst_loc.pResource = texture.Get();
        dst_loc.Type = D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
        dst_loc.SubresourceIndex = 0;

        cmd_list->CopyTextureRegion(&dst_loc, 0, 0, 0, &src_loc, nullptr);

        D3D12_RESOURCE_BARRIER barrier = {};
        barrier.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        barrier.Transition.pResource = texture.Get();
        barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_COPY_DEST;
        barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        barrier.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        cmd_list->ResourceBarrier(1, &barrier);

        cmd_list->Close();
        ID3D12CommandList* lists[] = { cmd_list.Get() };
        CommandQueue->ExecuteCommandLists(1, lists);
        WaitForGpu();

        // Create SRV in SrvDescHeap at slot
        D3D12_CPU_DESCRIPTOR_HANDLE cpu_handle = SrvDescHeap->GetCPUDescriptorHandleForHeapStart();
        cpu_handle.ptr += slot * SrvDescriptorSize;

        D3D12_SHADER_RESOURCE_VIEW_DESC srv_desc = {};
        srv_desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
        srv_desc.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2D;
        srv_desc.Shader4ComponentMapping = D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        srv_desc.Texture2D.MipLevels = 1;
        Device->CreateShaderResourceView(texture.Get(), &srv_desc, cpu_handle);

        Textures[slot].InUse = true;
        Textures[slot].Resource = texture;
        return true;
    }

    void RenderDrawDataInternal(ID3D12GraphicsCommandList* cmd_list, const LuminateDrawData* draw_data, FrameContext& frame, float width, float height)
    {
        if (!draw_data || draw_data->vtx_count == 0 || draw_data->idx_count == 0) return;

        EnsureBuffers(frame, draw_data->vtx_count, draw_data->idx_count);
        if (!frame.VertexBufferMapped || !frame.IndexBufferMapped) return;

        // Copy vertices and indices
        memcpy(frame.VertexBufferMapped, draw_data->vtx_buffer, draw_data->vtx_count * sizeof(LuminateVertex));
        memcpy(frame.IndexBufferMapped, draw_data->idx_buffer, draw_data->idx_count * sizeof(uint32_t));

        // Projection Matrix
        float L = 0.0f;
        float R = width;
        float T = 0.0f;
        float B = height;
        float mvp[4][4] = {};
        mvp[0][0] = 2.0f / (R - L);
        mvp[1][1] = 2.0f / (T - B);
        mvp[2][2] = 0.5f;
        mvp[3][3] = 1.0f;
        mvp[3][0] = (R + L) / (L - R);
        mvp[3][1] = (T + B) / (B - T);
        mvp[3][2] = 0.5f;

        // Setup Pipeline
        cmd_list->SetGraphicsRootSignature(RootSignature.Get());
        cmd_list->SetPipelineState(PipelineState.Get());

        ID3D12DescriptorHeap* heaps[] = { SrvDescHeap.Get() };
        cmd_list->SetDescriptorHeaps(1, heaps);
        cmd_list->SetGraphicsRoot32BitConstants(0, 16, mvp, 0);

        D3D12_VERTEX_BUFFER_VIEW vbv = {};
        vbv.BufferLocation = frame.VertexBuffer->GetGPUVirtualAddress();
        vbv.SizeInBytes = draw_data->vtx_count * sizeof(LuminateVertex);
        vbv.StrideInBytes = sizeof(LuminateVertex);
        cmd_list->IASetVertexBuffers(0, 1, &vbv);

        D3D12_INDEX_BUFFER_VIEW ibv = {};
        ibv.BufferLocation = frame.IndexBuffer->GetGPUVirtualAddress();
        ibv.SizeInBytes = draw_data->idx_count * sizeof(uint32_t);
        ibv.Format = DXGI_FORMAT_R32_UINT;
        cmd_list->IASetIndexBuffer(&ibv);

        cmd_list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

        D3D12_VIEWPORT vp = { 0.0f, 0.0f, width, height, 0.0f, 1.0f };
        cmd_list->RSSetViewports(1, &vp);

        D3D12_GPU_DESCRIPTOR_HANDLE gpu_handle_base = SrvDescHeap->GetGPUDescriptorHandleForHeapStart();

        for (uint32_t i = 0; i < draw_data->cmd_count; ++i)
        {
            const LuminateDrawCmd& cmd = draw_data->cmd_buffer[i];
            if (cmd.elem_count == 0) continue;

            D3D12_RECT r;
            r.left   = (LONG)std::max(0.0f, cmd.clip_rect[0]);
            r.top    = (LONG)std::max(0.0f, cmd.clip_rect[1]);
            r.right  = (LONG)std::min(width,  cmd.clip_rect[0] + cmd.clip_rect[2]);
            r.bottom = (LONG)std::min(height, cmd.clip_rect[1] + cmd.clip_rect[3]);

            if (r.right <= r.left || r.bottom <= r.top) continue;

            cmd_list->RSSetScissorRects(1, &r);

            UINT slot = (UINT)cmd.texture_id;
            if (slot >= MAX_SRV_COUNT || !Textures[slot].InUse) slot = 0;

            D3D12_GPU_DESCRIPTOR_HANDLE tex_handle = gpu_handle_base;
            tex_handle.ptr += slot * SrvDescriptorSize;
            cmd_list->SetGraphicsRootDescriptorTable(1, tex_handle);

            cmd_list->DrawIndexedInstanced(cmd.elem_count, 1, cmd.idx_offset, cmd.vtx_offset, 0);
        }
    }
};

extern "C" {

LuminateDx12Backend* luminate_dx12_create_for_hwnd(HWND hwnd, uint32_t width, uint32_t height)
{
    if (!hwnd) return nullptr;

    auto backend = new LuminateDx12Backend();
    backend->Hwnd = hwnd;

    // 1. Create Device
    HRESULT hr = D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(backend->Device.GetAddressOf()));
    if (FAILED(hr))
    {
        delete backend;
        return nullptr;
    }

    // 2. Command Queue
    D3D12_COMMAND_QUEUE_DESC queue_desc = {};
    queue_desc.Type = D3D12_COMMAND_LIST_TYPE_DIRECT;
    queue_desc.Flags = D3D12_COMMAND_QUEUE_FLAG_NONE;
    hr = backend->Device->CreateCommandQueue(&queue_desc, IID_PPV_ARGS(backend->CommandQueue.GetAddressOf()));
    if (FAILED(hr))
    {
        delete backend;
        return nullptr;
    }

    // 3. SwapChain
    ComPtr<IDXGIFactory4> factory;
    CreateDXGIFactory1(IID_PPV_ARGS(factory.GetAddressOf()));

    DXGI_SWAP_CHAIN_DESC1 sd = {};
    sd.BufferCount = FRAME_COUNT;
    sd.Width = width > 0 ? width : 800;
    sd.Height = height > 0 ? height : 600;
    sd.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.Flags = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.SampleDesc.Count = 1;
    sd.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;

    ComPtr<IDXGISwapChain1> sc1;
    hr = factory->CreateSwapChainForHwnd(backend->CommandQueue.Get(), hwnd, &sd, nullptr, nullptr, sc1.GetAddressOf());
    if (FAILED(hr))
    {
        delete backend;
        return nullptr;
    }
    sc1.As(&backend->SwapChain);
    backend->FrameIndex = backend->SwapChain->GetCurrentBackBufferIndex();

    // 4. RTV Heap
    D3D12_DESCRIPTOR_HEAP_DESC rtv_desc = {};
    rtv_desc.Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
    rtv_desc.NumDescriptors = FRAME_COUNT;
    hr = backend->Device->CreateDescriptorHeap(&rtv_desc, IID_PPV_ARGS(backend->RtvDescHeap.GetAddressOf()));
    if (FAILED(hr))
    {
        delete backend;
        return nullptr;
    }
    backend->RtvDescriptorSize = backend->Device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);

    // 5. Frame Resources & Command Allocators
    if (!backend->CreateRtvForSwapchain())
    {
        delete backend;
        return nullptr;
    }

    for (UINT i = 0; i < FRAME_COUNT; ++i)
    {
        backend->Device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(backend->Frames[i].CommandAllocator.GetAddressOf()));
    }

    // 6. Command List
    backend->Device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, backend->Frames[0].CommandAllocator.Get(), nullptr, IID_PPV_ARGS(backend->CommandList.GetAddressOf()));
    backend->CommandList->Close();

    // 7. Fence
    backend->Device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(backend->Fence.GetAddressOf()));
    backend->FenceEvent = CreateEvent(nullptr, FALSE, FALSE, nullptr);

    // 8. Pipeline & Fallback texture
    if (!backend->InitPipeline())
    {
        delete backend;
        return nullptr;
    }

    return backend;
}

LuminateDx12Backend* luminate_dx12_create_from_device(void* d3d12_device, void* d3d12_command_queue)
{
    if (!d3d12_device || !d3d12_command_queue) return nullptr;

    auto backend = new LuminateDx12Backend();
    backend->Device = (ID3D12Device*)d3d12_device;
    backend->CommandQueue = (ID3D12CommandQueue*)d3d12_command_queue;

    backend->Device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(backend->Fence.GetAddressOf()));
    backend->FenceEvent = CreateEvent(nullptr, FALSE, FALSE, nullptr);

    for (UINT i = 0; i < FRAME_COUNT; ++i)
    {
        backend->Device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(backend->Frames[i].CommandAllocator.GetAddressOf()));
    }

    if (!backend->InitPipeline())
    {
        delete backend;
        return nullptr;
    }

    return backend;
}

LuminateDx12Backend* luminate_dx12_create_from_swapchain(void* dxgi_swapchain, void* d3d12_command_queue)
{
    if (!dxgi_swapchain || !d3d12_command_queue) return nullptr;

    auto backend = new LuminateDx12Backend();
    backend->CommandQueue = (ID3D12CommandQueue*)d3d12_command_queue;

    ComPtr<IUnknown> unk = (IUnknown*)dxgi_swapchain;
    if (FAILED(unk.As(&backend->SwapChain)))
    {
        delete backend;
        return nullptr;
    }

    if (FAILED(backend->SwapChain->GetDevice(IID_PPV_ARGS(backend->Device.GetAddressOf()))))
    {
        delete backend;
        return nullptr;
    }

    // RTV Heap
    D3D12_DESCRIPTOR_HEAP_DESC rtv_desc = {};
    rtv_desc.Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
    rtv_desc.NumDescriptors = FRAME_COUNT;
    if (FAILED(backend->Device->CreateDescriptorHeap(&rtv_desc, IID_PPV_ARGS(backend->RtvDescHeap.GetAddressOf()))))
    {
        delete backend;
        return nullptr;
    }
    backend->RtvDescriptorSize = backend->Device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);

    // Frame Resources & Allocators
    if (!backend->CreateRtvForSwapchain())
    {
        delete backend;
        return nullptr;
    }

    for (UINT i = 0; i < FRAME_COUNT; ++i)
    {
        backend->Device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(backend->Frames[i].CommandAllocator.GetAddressOf()));
    }

    // Command List
    backend->Device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, backend->Frames[0].CommandAllocator.Get(), nullptr, IID_PPV_ARGS(backend->CommandList.GetAddressOf()));
    backend->CommandList->Close();

    // Fence
    backend->Device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(backend->Fence.GetAddressOf()));
    backend->FenceEvent = CreateEvent(nullptr, FALSE, FALSE, nullptr);

    // Pipeline
    if (!backend->InitPipeline())
    {
        delete backend;
        return nullptr;
    }

    return backend;
}

void luminate_dx12_release_render_targets(LuminateDx12Backend* backend)
{
    if (!backend) return;
    backend->WaitForGpu();
    for (UINT i = 0; i < FRAME_COUNT; ++i)
    {
        backend->Frames[i].RenderTarget.Reset();
    }
}

void luminate_dx12_destroy(LuminateDx12Backend* backend)
{
    if (backend)
    {
        delete backend;
    }
}

bool luminate_dx12_resize(LuminateDx12Backend* backend, uint32_t width, uint32_t height)
{
    if (!backend || !backend->SwapChain) return false;

    backend->WaitForGpu();

    for (UINT i = 0; i < FRAME_COUNT; ++i)
    {
        backend->Frames[i].RenderTarget.Reset();
    }

    HRESULT hr = backend->SwapChain->ResizeBuffers(
        FRAME_COUNT,
        width,
        height,
        DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT
    );
    if (FAILED(hr)) return false;

    backend->FrameIndex = backend->SwapChain->GetCurrentBackBufferIndex();
    return backend->CreateRtvForSwapchain();
}

uint64_t luminate_dx12_create_texture(LuminateDx12Backend* backend, const void* pixels_rgba32, uint32_t width, uint32_t height)
{
    if (!backend) return 0;

    for (UINT i = 1; i < MAX_SRV_COUNT; ++i)
    {
        if (!backend->Textures[i].InUse)
        {
            if (backend->CreateTextureInternal(i, pixels_rgba32, width, height))
            {
                return (uint64_t)i;
            }
            return 0;
        }
    }
    return 0;
}

void luminate_dx12_destroy_texture(LuminateDx12Backend* backend, uint64_t texture_id)
{
    if (!backend || texture_id >= MAX_SRV_COUNT || texture_id == 0) return;

    backend->WaitForGpu();
    backend->Textures[texture_id].Resource.Reset();
    backend->Textures[texture_id].InUse = false;
}

bool luminate_dx12_render(
    LuminateDx12Backend* backend,
    const LuminateDrawData* draw_data,
    float clear_r, float clear_g, float clear_b, float clear_a,
    bool do_clear,
    bool vsync
)
{
    if (!backend || !backend->SwapChain) return false;

    FrameContext& frame = backend->Frames[backend->FrameIndex];

    // Wait for frame fence
    if (frame.FenceValue != 0 && backend->Fence->GetCompletedValue() < frame.FenceValue)
    {
        backend->Fence->SetEventOnCompletion(frame.FenceValue, backend->FenceEvent);
        WaitForSingleObject(backend->FenceEvent, INFINITE);
    }

    frame.CommandAllocator->Reset();
    backend->CommandList->Reset(frame.CommandAllocator.Get(), nullptr);

    // Transition back buffer: PRESENT -> RENDER_TARGET
    D3D12_RESOURCE_BARRIER barrier = {};
    barrier.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    barrier.Transition.pResource = frame.RenderTarget.Get();
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_PRESENT;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    backend->CommandList->ResourceBarrier(1, &barrier);

    if (do_clear)
    {
        const float clear_color[4] = { clear_r, clear_g, clear_b, clear_a };
        backend->CommandList->ClearRenderTargetView(frame.RtvHandle, clear_color, 0, nullptr);
    }

    backend->CommandList->OMSetRenderTargets(1, &frame.RtvHandle, FALSE, nullptr);

    float w = draw_data ? draw_data->display_size[0] : 800.0f;
    float h = draw_data ? draw_data->display_size[1] : 600.0f;

    backend->RenderDrawDataInternal(backend->CommandList.Get(), draw_data, frame, w, h);

    // Transition back buffer: RENDER_TARGET -> PRESENT
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_PRESENT;
    backend->CommandList->ResourceBarrier(1, &barrier);

    backend->CommandList->Close();

    ID3D12CommandList* lists[] = { backend->CommandList.Get() };
    backend->CommandQueue->ExecuteCommandLists(1, lists);

    backend->SwapChain->Present(vsync ? 1 : 0, 0);

    backend->CurrentFenceValue++;
    backend->CommandQueue->Signal(backend->Fence.Get(), backend->CurrentFenceValue);
    frame.FenceValue = backend->CurrentFenceValue;

    backend->FrameIndex = backend->SwapChain->GetCurrentBackBufferIndex();
    return true;
}

bool luminate_dx12_render_command_list(
    LuminateDx12Backend* backend,
    void* d3d12_cmd_list,
    const LuminateDrawData* draw_data
)
{
    if (!backend || !d3d12_cmd_list || !draw_data) return false;

    ID3D12GraphicsCommandList* cmd_list = (ID3D12GraphicsCommandList*)d3d12_cmd_list;
    FrameContext& frame = backend->Frames[backend->FrameIndex];

    float w = draw_data->display_size[0];
    float h = draw_data->display_size[1];

    backend->RenderDrawDataInternal(cmd_list, draw_data, frame, w, h);
    return true;
}

bool luminate_dx12_render_to_swapchain(
    LuminateDx12Backend* backend,
    void* dxgi_swapchain,
    const LuminateDrawData* draw_data
)
{
    if (!backend || !backend->Device || !backend->CommandQueue || !dxgi_swapchain || !draw_data) return false;

    if (!backend->SwapChain || backend->SwapChain.Get() != (IDXGISwapChain3*)dxgi_swapchain)
    {
        ComPtr<IUnknown> unk = (IUnknown*)dxgi_swapchain;
        if (FAILED(unk.As(&backend->SwapChain))) return false;
    }

    if (!backend->Frames[0].RenderTarget)
    {
        if (!backend->CreateRtvForSwapchain()) return false;
    }

    UINT frame_index = backend->SwapChain->GetCurrentBackBufferIndex();
    if (frame_index >= FRAME_COUNT) frame_index = FRAME_COUNT - 1;

    FrameContext& frame = backend->Frames[frame_index];

    if (frame.FenceValue != 0 && backend->Fence->GetCompletedValue() < frame.FenceValue)
    {
        backend->Fence->SetEventOnCompletion(frame.FenceValue, backend->FenceEvent);
        WaitForSingleObject(backend->FenceEvent, 500);
    }

    frame.CommandAllocator->Reset();
    backend->CommandList->Reset(frame.CommandAllocator.Get(), nullptr);

    // Transition back buffer: PRESENT -> RENDER_TARGET
    D3D12_RESOURCE_BARRIER barrier = {};
    barrier.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    barrier.Transition.pResource = frame.RenderTarget.Get();
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_PRESENT;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    backend->CommandList->ResourceBarrier(1, &barrier);

    backend->CommandList->OMSetRenderTargets(1, &frame.RtvHandle, FALSE, nullptr);

    float w = draw_data->display_size[0];
    float h = draw_data->display_size[1];
    backend->RenderDrawDataInternal(backend->CommandList.Get(), draw_data, frame, w, h);

    // Transition back buffer: RENDER_TARGET -> PRESENT
    barrier.Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    barrier.Transition.StateAfter = D3D12_RESOURCE_STATE_PRESENT;
    backend->CommandList->ResourceBarrier(1, &barrier);

    backend->CommandList->Close();

    ID3D12CommandList* lists[] = { backend->CommandList.Get() };
    backend->CommandQueue->ExecuteCommandLists(1, lists);

    backend->CurrentFenceValue++;
    backend->CommandQueue->Signal(backend->Fence.Get(), backend->CurrentFenceValue);
    frame.FenceValue = backend->CurrentFenceValue;

    return true;
}

} // extern "C"
