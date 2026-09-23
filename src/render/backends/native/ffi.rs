use std::ffi::c_void;

#[repr(C, packed(4))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuminateVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub col: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuminateDrawCmd {
    pub elem_count: u32,
    pub idx_offset: u32,
    pub vtx_offset: u32,
    pub clip_rect: [f32; 4],
    pub texture_id: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct LuminateDrawData {
    pub vtx_buffer: *const LuminateVertex,
    pub vtx_count: u32,
    pub idx_buffer: *const u32,
    pub idx_count: u32,
    pub cmd_buffer: *const LuminateDrawCmd,
    pub cmd_count: u32,
    pub display_size: [f32; 2],
}

#[repr(C)]
pub struct LuminateDx11Backend {
    _unused: [u8; 0],
}

#[repr(C)]
pub struct LuminateDx12Backend {
    _unused: [u8; 0],
}

unsafe extern "C" {
    // --- DirectX 11 C API ---
    pub fn luminate_dx11_create_for_hwnd(
        hwnd: *mut c_void,
        width: u32,
        height: u32,
    ) -> *mut LuminateDx11Backend;

    pub fn luminate_dx11_create_from_device(
        d3d11_device: *mut c_void,
        d3d11_context: *mut c_void,
    ) -> *mut LuminateDx11Backend;

    pub fn luminate_dx11_create_from_swapchain(
        dxgi_swapchain: *mut c_void,
    ) -> *mut LuminateDx11Backend;

    pub fn luminate_dx11_destroy(backend: *mut LuminateDx11Backend);

    pub fn luminate_dx11_resize(
        backend: *mut LuminateDx11Backend,
        width: u32,
        height: u32,
    ) -> bool;

    pub fn luminate_dx11_release_render_target(backend: *mut LuminateDx11Backend);

    pub fn luminate_dx11_create_texture(
        backend: *mut LuminateDx11Backend,
        pixels_rgba32: *const c_void,
        width: u32,
        height: u32,
    ) -> *mut c_void;

    pub fn luminate_dx11_destroy_texture(
        backend: *mut LuminateDx11Backend,
        texture_srv: *mut c_void,
    );

    pub fn luminate_dx11_render(
        backend: *mut LuminateDx11Backend,
        draw_data: *const LuminateDrawData,
        clear_r: f32,
        clear_g: f32,
        clear_b: f32,
        clear_a: f32,
        do_clear: bool,
        vsync: bool,
    ) -> bool;

    pub fn luminate_dx11_render_to_swapchain(
        backend: *mut LuminateDx11Backend,
        dxgi_swapchain: *mut c_void,
        draw_data: *const LuminateDrawData,
    ) -> bool;

    pub fn luminate_dx11_render_to_rtv(
        backend: *mut LuminateDx11Backend,
        d3d11_rtv: *mut c_void,
        draw_data: *const LuminateDrawData,
        width: f32,
        height: f32,
    ) -> bool;

    // --- DirectX 12 C API ---
    pub fn luminate_dx12_create_for_hwnd(
        hwnd: *mut c_void,
        width: u32,
        height: u32,
    ) -> *mut LuminateDx12Backend;

    pub fn luminate_dx12_create_from_device(
        d3d12_device: *mut c_void,
        d3d12_command_queue: *mut c_void,
    ) -> *mut LuminateDx12Backend;

    pub fn luminate_dx12_create_from_swapchain(
        dxgi_swapchain: *mut c_void,
        d3d12_command_queue: *mut c_void,
    ) -> *mut LuminateDx12Backend;

    pub fn luminate_dx12_destroy(backend: *mut LuminateDx12Backend);

    pub fn luminate_dx12_resize(
        backend: *mut LuminateDx12Backend,
        width: u32,
        height: u32,
    ) -> bool;

    pub fn luminate_dx12_release_render_targets(backend: *mut LuminateDx12Backend);

    pub fn luminate_dx12_create_texture(
        backend: *mut LuminateDx12Backend,
        pixels_rgba32: *const c_void,
        width: u32,
        height: u32,
    ) -> u64;

    pub fn luminate_dx12_destroy_texture(
        backend: *mut LuminateDx12Backend,
        texture_id: u64,
    );

    pub fn luminate_dx12_render(
        backend: *mut LuminateDx12Backend,
        draw_data: *const LuminateDrawData,
        clear_r: f32,
        clear_g: f32,
        clear_b: f32,
        clear_a: f32,
        do_clear: bool,
        vsync: bool,
    ) -> bool;

    pub fn luminate_dx12_render_command_list(
        backend: *mut LuminateDx12Backend,
        d3d12_cmd_list: *mut c_void,
        draw_data: *const LuminateDrawData,
    ) -> bool;

    pub fn luminate_dx12_render_to_swapchain(
        backend: *mut LuminateDx12Backend,
        dxgi_swapchain: *mut c_void,
        draw_data: *const LuminateDrawData,
    ) -> bool;
}
