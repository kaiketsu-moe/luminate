#![allow(unsafe_op_in_unsafe_fn)]

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11BlendState, ID3D11Buffer, ID3D11ComputeShader,
    ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11DeviceContext,
    ID3D11DomainShader, ID3D11GeometryShader, ID3D11HullShader, ID3D11InputLayout,
    ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11ShaderResourceView, ID3D11VertexShader, D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT,
    D3D11_VIEWPORT, D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

/// RAII-защитник состояния графического конвейера Direct3D 11.
///
/// При захвате (`capture`) сохраняет текущие настройки конвейера игры или хост-приложения,
/// отключает конфликтующие шейдерные стадии (Geometry, Hull, Domain),
/// а при уничтожении (`Drop` или явном `restore`) полностью возвращает конвейер в исходное состояние.
/// Это критически важно при отрисовке оверлея в хуке `Present`, чтобы не вызывать артефактов и сбоев у хоста.
pub struct Dx11StateGuard {
    context: ID3D11DeviceContext,

    // 1. Viewports & Scissor Rects
    viewports: [D3D11_VIEWPORT; D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE as usize],
    viewport_count: u32,
    scissor_rects: [RECT; D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE as usize],
    scissor_rect_count: u32,

    // 2. Rasterizer, Blend, Depth-Stencil
    rasterizer_state: Option<ID3D11RasterizerState>,
    blend_state: Option<ID3D11BlendState>,
    blend_factor: [f32; 4],
    sample_mask: u32,
    depth_stencil_state: Option<ID3D11DepthStencilState>,
    stencil_ref: u32,

    // 3. Render Targets & DSV
    render_target_views: [Option<ID3D11RenderTargetView>; D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT as usize],
    depth_stencil_view: Option<ID3D11DepthStencilView>,

    // 4. Input Assembler
    input_layout: Option<ID3D11InputLayout>,
    primitive_topology: D3D_PRIMITIVE_TOPOLOGY,
    vertex_buffer: Option<ID3D11Buffer>,
    vertex_stride: u32,
    vertex_offset: u32,
    index_buffer: Option<ID3D11Buffer>,
    index_format: DXGI_FORMAT,
    index_offset: u32,

    // 5. Shader stages & Resources
    vs: Option<ID3D11VertexShader>,
    vs_constant_buffer: Option<ID3D11Buffer>,

    ps: Option<ID3D11PixelShader>,
    ps_constant_buffer: Option<ID3D11Buffer>,
    ps_srv: Option<ID3D11ShaderResourceView>,
    ps_sampler: Option<ID3D11SamplerState>,

    gs: Option<ID3D11GeometryShader>,
    hs: Option<ID3D11HullShader>,
    ds: Option<ID3D11DomainShader>,
    cs: Option<ID3D11ComputeShader>,
}

impl Dx11StateGuard {
    pub unsafe fn capture(context: &ID3D11DeviceContext) -> Self {
        let context = context.clone();

        // 1. Viewports & Scissor
        let mut viewports = [D3D11_VIEWPORT::default(); D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE as usize];
        let mut viewport_count = D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE;
        context.RSGetViewports(&mut viewport_count, Some(viewports.as_mut_ptr()));

        let mut scissor_rects = [RECT::default(); D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE as usize];
        let mut scissor_rect_count = D3D11_VIEWPORT_AND_SCISSORRECT_OBJECT_COUNT_PER_PIPELINE;
        context.RSGetScissorRects(&mut scissor_rect_count, Some(scissor_rects.as_mut_ptr()));

        // 2. States
        let rasterizer_state = context.RSGetState().ok();

        let mut blend_state = None;
        let mut blend_factor = [0.0f32; 4];
        let mut sample_mask = 0u32;
        context.OMGetBlendState(Some(&mut blend_state), Some(&mut blend_factor), Some(&mut sample_mask));

        let mut depth_stencil_state = None;
        let mut stencil_ref = 0u32;
        context.OMGetDepthStencilState(Some(&mut depth_stencil_state), Some(&mut stencil_ref));

        // 3. Render Targets
        let mut render_target_views: [Option<ID3D11RenderTargetView>; D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT as usize] = Default::default();
        let mut depth_stencil_view = None;
        context.OMGetRenderTargets(Some(&mut render_target_views), Some(&mut depth_stencil_view));

        // 4. Input Assembler
        let input_layout = context.IAGetInputLayout().ok();
        let primitive_topology = context.IAGetPrimitiveTopology();

        let mut vertex_buffer: [Option<ID3D11Buffer>; 1] = [None];
        let mut vertex_stride = 0u32;
        let mut vertex_offset = 0u32;
        context.IAGetVertexBuffers(0, 1, Some(vertex_buffer.as_mut_ptr()), Some(&mut vertex_stride), Some(&mut vertex_offset));

        let mut index_buffer = None;
        let mut index_format = DXGI_FORMAT(0);
        let mut index_offset = 0u32;
        context.IAGetIndexBuffer(Some(&mut index_buffer), Some(&mut index_format), Some(&mut index_offset));

        // 5. Shaders & Resources
        let mut vs = None;
        context.VSGetShader(&mut vs, None, None);

        let mut vs_constant_buffer: [Option<ID3D11Buffer>; 1] = [None];
        context.VSGetConstantBuffers(0, Some(&mut vs_constant_buffer));

        let mut ps = None;
        context.PSGetShader(&mut ps, None, None);

        let mut ps_constant_buffer: [Option<ID3D11Buffer>; 1] = [None];
        context.PSGetConstantBuffers(0, Some(&mut ps_constant_buffer));

        let mut ps_srv: [Option<ID3D11ShaderResourceView>; 1] = [None];
        context.PSGetShaderResources(0, Some(&mut ps_srv));

        let mut ps_sampler: [Option<ID3D11SamplerState>; 1] = [None];
        context.PSGetSamplers(0, Some(&mut ps_sampler));

        // Stages that must be temporarily disabled for 2D UI pipeline
        let mut gs = None;
        context.GSGetShader(&mut gs, None, None);

        let mut hs = None;
        context.HSGetShader(&mut hs, None, None);

        let mut ds = None;
        context.DSGetShader(&mut ds, None, None);

        let mut cs = None;
        context.CSGetShader(&mut cs, None, None);

        // Отключаем несовместимые с нашим 2D шейдером стадии геометрии/тесселяции/вычислений
        if gs.is_some() {
            context.GSSetShader(None, None);
        }
        if hs.is_some() {
            context.HSSetShader(None, None);
        }
        if ds.is_some() {
            context.DSSetShader(None, None);
        }

        Self {
            context,
            viewports,
            viewport_count,
            scissor_rects,
            scissor_rect_count,
            rasterizer_state,
            blend_state,
            blend_factor,
            sample_mask,
            depth_stencil_state,
            stencil_ref,
            render_target_views,
            depth_stencil_view,
            input_layout,
            primitive_topology,
            vertex_buffer: vertex_buffer[0].take(),
            vertex_stride,
            vertex_offset,
            index_buffer,
            index_format,
            index_offset,
            vs,
            vs_constant_buffer: vs_constant_buffer[0].take(),
            ps,
            ps_constant_buffer: ps_constant_buffer[0].take(),
            ps_srv: ps_srv[0].take(),
            ps_sampler: ps_sampler[0].take(),
            gs,
            hs,
            ds,
            cs,
        }
    }

    pub unsafe fn restore(&mut self) {
        let ctx = &self.context;

        // 1. Viewports & Scissor Rects
        if self.viewport_count > 0 {
            ctx.RSSetViewports(Some(&self.viewports[..self.viewport_count as usize]));
        }
        if self.scissor_rect_count > 0 {
            ctx.RSSetScissorRects(Some(&self.scissor_rects[..self.scissor_rect_count as usize]));
        }

        // 2. States
        ctx.RSSetState(self.rasterizer_state.as_ref());
        ctx.OMSetBlendState(self.blend_state.as_ref(), Some(&self.blend_factor), self.sample_mask);
        ctx.OMSetDepthStencilState(self.depth_stencil_state.as_ref(), self.stencil_ref);

        // 3. Render Targets
        ctx.OMSetRenderTargets(
            Some(&self.render_target_views),
            self.depth_stencil_view.as_ref(),
        );

        // 4. Input Assembler
        ctx.IASetInputLayout(self.input_layout.as_ref());
        ctx.IASetPrimitiveTopology(self.primitive_topology);

        if let Some(ref vb) = self.vertex_buffer {
            let stride = self.vertex_stride;
            let offset = self.vertex_offset;
            ctx.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&stride), Some(&offset));
        } else {
            let null_vb: Option<ID3D11Buffer> = None;
            let zero = 0u32;
            ctx.IASetVertexBuffers(0, 1, Some(&null_vb), Some(&zero), Some(&zero));
        }

        if let Some(ref ib) = self.index_buffer {
            ctx.IASetIndexBuffer(ib, self.index_format, self.index_offset);
        } else {
            ctx.IASetIndexBuffer(None, DXGI_FORMAT(0), 0);
        }

        // 5. Shaders & Resources
        ctx.VSSetShader(self.vs.as_ref(), None);
        let vs_cb = [self.vs_constant_buffer.clone()];
        ctx.VSSetConstantBuffers(0, Some(&vs_cb));

        ctx.PSSetShader(self.ps.as_ref(), None);
        let ps_cb = [self.ps_constant_buffer.clone()];
        ctx.PSSetConstantBuffers(0, Some(&ps_cb));
        let ps_srv = [self.ps_srv.clone()];
        ctx.PSSetShaderResources(0, Some(&ps_srv));
        let ps_samp = [self.ps_sampler.clone()];
        ctx.PSSetSamplers(0, Some(&ps_samp));

        // Restore GS, HS, DS, CS
        ctx.GSSetShader(self.gs.as_ref(), None);
        ctx.HSSetShader(self.hs.as_ref(), None);
        ctx.DSSetShader(self.ds.as_ref(), None);
        ctx.CSSetShader(self.cs.as_ref(), None);
    }
}

impl Drop for Dx11StateGuard {
    fn drop(&mut self) {
        unsafe {
            self.restore();
        }
    }
}
