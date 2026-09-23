#![allow(unsafe_op_in_unsafe_fn)]

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDeviceAndSwapChain, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView,
    ID3D11Texture2D, D3D11_CREATE_DEVICE_FLAG, D3D11_TEXTURE2D_DESC,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGISwapChain, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_EFFECT_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

pub struct Dx11DeviceContext {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub swap_chain: Option<IDXGISwapChain>,
    pub render_target_view: Option<ID3D11RenderTargetView>,
    pub width: u32,
    pub height: u32,
}

impl Dx11DeviceContext {
    /// Создание Direct3D 11 устройства, контекста и SwapChain для целевого окна HWND
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let w = width.max(1);
        let h = height.max(1);

        let swap_desc = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: 0,
                Height: 0,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                RefreshRate: windows::Win32::Graphics::Dxgi::Common::DXGI_RATIONAL {
                    Numerator: 60,
                    Denominator: 1,
                },
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            OutputWindow: hwnd,
            Windowed: windows::core::BOOL(1),
            SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
            Flags: windows::Win32::Graphics::Dxgi::DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH.0 as u32,
        };

        let feature_levels = [D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0];
        let mut feature_level = D3D_FEATURE_LEVEL(0);

        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        let mut swap_chain: Option<IDXGISwapChain> = None;

        let flags = D3D11_CREATE_DEVICE_FLAG(0);

        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            windows::Win32::Foundation::HMODULE(core::ptr::null_mut()),
            flags,
            Some(&feature_levels),
            windows::Win32::Graphics::Direct3D11::D3D11_SDK_VERSION,
            Some(&swap_desc),
            Some(&mut swap_chain),
            Some(&mut device),
            Some(&mut feature_level),
            Some(&mut context),
        )?;

        let device = device.ok_or_else(|| "Failed to create ID3D11Device")?;
        let context = context.ok_or_else(|| "Failed to create ID3D11DeviceContext")?;
        let swap_chain = swap_chain.ok_or_else(|| "Failed to create IDXGISwapChain")?;

        let rtv = Self::create_rtv(&device, &swap_chain)?;

        Ok(Self {
            device,
            context,
            swap_chain: Some(swap_chain),
            render_target_view: Some(rtv),
            width: w,
            height: h,
        })
    }

    /// Оборачивание существующего `device` и `context` (например, при хуке `Present` игры)
    pub fn from_existing(device: ID3D11Device, context: ID3D11DeviceContext) -> Self {
        Self {
            device,
            context,
            swap_chain: None,
            render_target_view: None,
            width: 0,
            height: 0,
        }
    }

    /// Создание контекста из существующего `IDXGISwapChain` (например, при первом вызове перехваченного `Present`)
    pub unsafe fn from_swap_chain(swap_chain: &IDXGISwapChain) -> Result<Self, Box<dyn std::error::Error>> {
        let device: ID3D11Device = swap_chain.GetDevice()?;
        let context: ID3D11DeviceContext = device.GetImmediateContext()?;

        let back_buffer: ID3D11Texture2D = swap_chain.GetBuffer(0)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back_buffer.GetDesc(&mut desc);

        let rtv = Self::create_rtv(&device, swap_chain)?;

        Ok(Self {
            device,
            context,
            swap_chain: Some(swap_chain.clone()),
            render_target_view: Some(rtv),
            width: desc.Width,
            height: desc.Height,
        })
    }

    /// Обеспечение валидного RenderTargetView для заданного SwapChain.
    /// Если RTV уже есть, возвращает его и размеры. Если был сброшен (например, при resize),
    /// пересоздает его из буфера SwapChain.
    pub unsafe fn ensure_rtv(
        &mut self,
        swap_chain: &IDXGISwapChain,
    ) -> Result<(&ID3D11RenderTargetView, u32, u32), Box<dyn std::error::Error>> {
        if self.render_target_view.is_none() {
            let back_buffer: ID3D11Texture2D = swap_chain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back_buffer.GetDesc(&mut desc);

            let rtv = Self::create_rtv(&self.device, swap_chain)?;
            self.render_target_view = Some(rtv);
            self.width = desc.Width;
            self.height = desc.Height;
            if self.swap_chain.is_none() {
                self.swap_chain = Some(swap_chain.clone());
            }
        }
        Ok((self.render_target_view.as_ref().unwrap(), self.width, self.height))
    }

    /// Освобождение RenderTargetView.
    /// ОБЯЗАТЕЛЬНО вызывать перед `swap_chain.ResizeBuffers(...)` в хуках изменения размера окна!
    pub fn release_render_target(&mut self) {
        unsafe {
            self.context.OMSetRenderTargets(None, None);
        }
        self.render_target_view = None;
    }

    unsafe fn create_rtv(
        device: &ID3D11Device,
        swap_chain: &IDXGISwapChain,
    ) -> Result<ID3D11RenderTargetView, Box<dyn std::error::Error>> {
        unsafe {
            let back_buffer: ID3D11Texture2D = swap_chain.GetBuffer(0)?;
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            device.CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))?;
            rtv.ok_or_else(|| "Failed to create ID3D11RenderTargetView".into())
        }
    }

    pub unsafe fn resize(&mut self, width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h && self.render_target_view.is_some() {
            return Ok(());
        }

        if self.swap_chain.is_some() {
            self.release_render_target();
            let swap_chain = self.swap_chain.as_ref().unwrap();
            unsafe {
                swap_chain.ResizeBuffers(
                    0,
                    w,
                    h,
                    DXGI_FORMAT_R8G8B8A8_UNORM,
                    windows::Win32::Graphics::Dxgi::DXGI_SWAP_CHAIN_FLAG(0),
                )?;
                let rtv = Self::create_rtv(&self.device, swap_chain)?;
                self.render_target_view = Some(rtv);
            }
            self.width = w;
            self.height = h;
        }
        Ok(())
    }

    pub unsafe fn present(&self, sync_interval: u32) {
        if let Some(ref swap_chain) = self.swap_chain {
            unsafe {
                let flags = if sync_interval == 0 {
                    windows::Win32::Graphics::Dxgi::DXGI_PRESENT_DO_NOT_WAIT
                } else {
                    windows::Win32::Graphics::Dxgi::DXGI_PRESENT(0)
                };
                let _ = swap_chain.Present(sync_interval, flags);
            }
        }
    }
}
