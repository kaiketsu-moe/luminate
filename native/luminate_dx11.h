#ifndef LUMINATE_DX11_H
#define LUMINATE_DX11_H

#include "luminate_backend.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef struct LuminateDx11Backend LuminateDx11Backend;

// Initialize DX11 backend with own SwapChain for the given HWND
LuminateDx11Backend* luminate_dx11_create_for_hwnd(HWND hwnd, uint32_t width, uint32_t height);

// Initialize DX11 backend from existing ID3D11Device and ID3D11DeviceContext (for Present hooks/game overlays)
LuminateDx11Backend* luminate_dx11_create_from_device(void* d3d11_device, void* d3d11_context);

// Initialize DX11 backend directly from existing IDXGISwapChain
LuminateDx11Backend* luminate_dx11_create_from_swapchain(void* dxgi_swapchain);

// Release all resources and destroy backend
void luminate_dx11_destroy(LuminateDx11Backend* backend);

// Resize SwapChain and RenderTargetView on WM_SIZE
bool luminate_dx11_resize(LuminateDx11Backend* backend, uint32_t width, uint32_t height);

// Release cached RenderTargetView before host swapchain->ResizeBuffers
void luminate_dx11_release_render_target(LuminateDx11Backend* backend);

// Create RGBA8 2D texture and return ID3D11ShaderResourceView* handle
void* luminate_dx11_create_texture(LuminateDx11Backend* backend, const void* pixels_rgba32, uint32_t width, uint32_t height);

// Destroy texture SRV
void luminate_dx11_destroy_texture(LuminateDx11Backend* backend, void* texture_srv);

// Render frame to own SwapChain backbuffer with optional clear and Present
bool luminate_dx11_render(
    LuminateDx11Backend* backend,
    const LuminateDrawData* draw_data,
    float clear_r, float clear_g, float clear_b, float clear_a,
    bool do_clear,
    bool vsync
);

// Render overlay directly into a host IDXGISwapChain (captures and restores full pipeline state, does not Present)
bool luminate_dx11_render_to_swapchain(
    LuminateDx11Backend* backend,
    void* dxgi_swapchain,
    const LuminateDrawData* draw_data
);

// Render directly to a host ID3D11RenderTargetView with full State Guard
bool luminate_dx11_render_to_rtv(
    LuminateDx11Backend* backend,
    void* d3d11_rtv,
    const LuminateDrawData* draw_data,
    float width,
    float height
);

#ifdef __cplusplus
}
#endif

#endif // LUMINATE_DX11_H
