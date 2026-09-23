#ifndef LUMINATE_DX12_H
#define LUMINATE_DX12_H

#include "luminate_backend.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef struct LuminateDx12Backend LuminateDx12Backend;

// Initialize DX12 backend with own SwapChain for the given HWND
LuminateDx12Backend* luminate_dx12_create_for_hwnd(HWND hwnd, uint32_t width, uint32_t height);

// Initialize DX12 backend from existing ID3D12Device and ID3D12CommandQueue (for engine/hook integration)
LuminateDx12Backend* luminate_dx12_create_from_device(void* d3d12_device, void* d3d12_command_queue);

// Initialize DX12 backend from existing IDXGISwapChain and ID3D12CommandQueue (for Present hook overlay)
LuminateDx12Backend* luminate_dx12_create_from_swapchain(void* dxgi_swapchain, void* d3d12_command_queue);

// Release all resources and destroy backend
void luminate_dx12_destroy(LuminateDx12Backend* backend);

// Release references to SwapChain backbuffers before host ResizeBuffers call
void luminate_dx12_release_render_targets(LuminateDx12Backend* backend);

// Resize SwapChain and RenderTargets on WM_SIZE
bool luminate_dx12_resize(LuminateDx12Backend* backend, uint32_t width, uint32_t height);

// Create RGBA8 2D texture and return texture descriptor index
uint64_t luminate_dx12_create_texture(LuminateDx12Backend* backend, const void* pixels_rgba32, uint32_t width, uint32_t height);

// Destroy texture resource and free its descriptor
void luminate_dx12_destroy_texture(LuminateDx12Backend* backend, uint64_t texture_id);

// Render frame to own SwapChain backbuffer with optional clear and Present
bool luminate_dx12_render(
    LuminateDx12Backend* backend,
    const LuminateDrawData* draw_data,
    float clear_r, float clear_g, float clear_b, float clear_a,
    bool do_clear,
    bool vsync
);

// Render directly into a host ID3D12GraphicsCommandList
bool luminate_dx12_render_command_list(
    LuminateDx12Backend* backend,
    void* d3d12_cmd_list,
    const LuminateDrawData* draw_data
);

// Render directly into a host IDXGISwapChain backbuffer inside Present hook
bool luminate_dx12_render_to_swapchain(
    LuminateDx12Backend* backend,
    void* dxgi_swapchain,
    const LuminateDrawData* draw_data
);

#ifdef __cplusplus
}
#endif

#endif // LUMINATE_DX12_H
