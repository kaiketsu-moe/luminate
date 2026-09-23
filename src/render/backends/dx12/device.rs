#![allow(unsafe_op_in_unsafe_fn)]

use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::{
    D3D12CreateDevice, ID3D12CommandAllocator, ID3D12CommandQueue, ID3D12DescriptorHeap,
    ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource, D3D12_COMMAND_LIST_TYPE_DIRECT,
    D3D12_COMMAND_QUEUE_DESC, D3D12_DESCRIPTOR_HEAP_DESC, D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
    D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory4, IDXGISwapChain3, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

pub const MAX_BUFFERS: usize = 8;
pub const FRAME_COUNT: usize = MAX_BUFFERS;

pub struct Dx12DeviceContext {
    pub device: ID3D12Device,
    pub command_queue: ID3D12CommandQueue,
    pub swap_chain: Option<IDXGISwapChain3>,
    pub rtv_heap: Option<ID3D12DescriptorHeap>,
    pub rtv_descriptor_size: usize,
    pub render_targets: [Option<ID3D12Resource>; MAX_BUFFERS],
    pub command_allocators: [Option<ID3D12CommandAllocator>; MAX_BUFFERS],
    pub command_list: Option<ID3D12GraphicsCommandList>,
    pub buffer_count: usize,
    pub frame_index: usize,
    pub width: u32,
    pub height: u32,
}

impl Dx12DeviceContext {
    pub unsafe fn new_for_hwnd(
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let w = width.max(1);
        let h = height.max(1);

        // 1. DXGI Factory
        let factory: IDXGIFactory4 = CreateDXGIFactory1()?;

        // 2. Direct3D 12 Device
        let mut device_opt: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device_opt)?;
        let device = device_opt.ok_or_else(|| "Failed to create ID3D12Device")?;

        // 3. Command Queue
        let queue_desc = D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            ..Default::default()
        };
        let command_queue: ID3D12CommandQueue = device.CreateCommandQueue(&queue_desc)?;

        // 4. SwapChain для HWND
        let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: FRAME_COUNT as u32,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            ..Default::default()
        };

        let swap_chain_1 = factory.CreateSwapChainForHwnd(&command_queue, hwnd, &swap_desc, None, None)?;
        let swap_chain: IDXGISwapChain3 = swap_chain_1.cast()?;
        let frame_index = swap_chain.GetCurrentBackBufferIndex() as usize;

        // 5. RTV Descriptor Heap
        let rtv_desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: FRAME_COUNT as u32,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
            NodeMask: 0,
        };
        let rtv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&rtv_desc)?;
        let rtv_descriptor_size = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;

        // 6. RTV дескрипторы для кадровых буферов
        let mut rtv_handle = rtv_heap.GetCPUDescriptorHandleForHeapStart();
        let mut render_targets: [Option<ID3D12Resource>; MAX_BUFFERS] = [const { None }; MAX_BUFFERS];

        for n in 0..FRAME_COUNT {
            let buffer: ID3D12Resource = swap_chain.GetBuffer(n as u32)?;
            device.CreateRenderTargetView(&buffer, None, rtv_handle);
            render_targets[n] = Some(buffer);
            rtv_handle.ptr += rtv_descriptor_size;
        }

        // 7. Command Allocators и Command List
        let mut allocators: [Option<ID3D12CommandAllocator>; MAX_BUFFERS] = [const { None }; MAX_BUFFERS];
        for n in 0..FRAME_COUNT {
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            allocators[n] = Some(alloc);
        }

        let cmd_list: ID3D12GraphicsCommandList = device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            allocators[frame_index].as_ref().unwrap(),
            None,
        )?;
        cmd_list.Close()?;

        Ok(Self {
            device,
            command_queue,
            swap_chain: Some(swap_chain),
            rtv_heap: Some(rtv_heap),
            rtv_descriptor_size,
            render_targets,
            command_allocators: allocators,
            command_list: Some(cmd_list),
            buffer_count: FRAME_COUNT,
            frame_index,
            width: w,
            height: h,
        })
    }

    pub fn from_existing(
        device: ID3D12Device,
        command_queue: ID3D12CommandQueue,
        command_list: ID3D12GraphicsCommandList,
    ) -> Self {
        Self {
            device,
            command_queue,
            swap_chain: None,
            rtv_heap: None,
            rtv_descriptor_size: 0,
            render_targets: [const { None }; MAX_BUFFERS],
            command_allocators: [const { None }; MAX_BUFFERS],
            command_list: Some(command_list),
            buffer_count: 2,
            frame_index: 0,
            width: 0,
            height: 0,
        }
    }

    /// Инициализация контекста напрямую из существующего `IDXGISwapChain3` и очереди команд (для хуков Present в играх)
    pub unsafe fn from_swap_chain(
        swap_chain: &IDXGISwapChain3,
        command_queue: &ID3D12CommandQueue,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let device: ID3D12Device = swap_chain.GetDevice()?;
        let frame_index = swap_chain.GetCurrentBackBufferIndex() as usize;

        let buffer_count = match swap_chain.GetDesc() {
            Ok(desc) => (desc.BufferCount as usize).clamp(1, MAX_BUFFERS),
            Err(_) => 2,
        };

        // RTV Heap
        let rtv_desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: MAX_BUFFERS as u32,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
            NodeMask: 0,
        };
        let rtv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&rtv_desc)?;
        let rtv_descriptor_size = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;

        let mut rtv_handle = rtv_heap.GetCPUDescriptorHandleForHeapStart();
        let mut render_targets: [Option<ID3D12Resource>; MAX_BUFFERS] = [const { None }; MAX_BUFFERS];

        let mut width = 0u32;
        let mut height = 0u32;

        for n in 0..buffer_count {
            let buffer: ID3D12Resource = swap_chain.GetBuffer(n as u32)?;
            if n == 0 {
                let desc = buffer.GetDesc();
                width = desc.Width as u32;
                height = desc.Height;
            }
            device.CreateRenderTargetView(&buffer, None, rtv_handle);
            render_targets[n] = Some(buffer);
            rtv_handle.ptr += rtv_descriptor_size;
        }

        // Command Allocators и Command List
        let mut allocators: [Option<ID3D12CommandAllocator>; MAX_BUFFERS] = [const { None }; MAX_BUFFERS];
        for n in 0..buffer_count {
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            allocators[n] = Some(alloc);
        }

        let cmd_list: ID3D12GraphicsCommandList = device.CreateCommandList(
            0,
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            allocators[frame_index.min(buffer_count - 1)].as_ref().unwrap(),
            None,
        )?;
        cmd_list.Close()?;

        Ok(Self {
            device,
            command_queue: command_queue.clone(),
            swap_chain: Some(swap_chain.clone()),
            rtv_heap: Some(rtv_heap),
            rtv_descriptor_size,
            render_targets,
            command_allocators: allocators,
            command_list: Some(cmd_list),
            buffer_count,
            frame_index,
            width,
            height,
        })
    }

    /// Обеспечение валидных RTV для заданного SwapChain.
    /// Пересоздает RTV-дескрипторы буферов, если они были сброшены перед `ResizeBuffers`.
    pub unsafe fn ensure_render_targets(
        &mut self,
        swap_chain: &IDXGISwapChain3,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let buffer_count = match swap_chain.GetDesc() {
            Ok(desc) => (desc.BufferCount as usize).clamp(1, MAX_BUFFERS),
            Err(_) => self.buffer_count.max(2),
        };
        self.buffer_count = buffer_count;

        if self.render_targets[0].is_none() {
            if self.rtv_heap.is_none() {
                let rtv_desc = D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                    NumDescriptors: MAX_BUFFERS as u32,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
                    NodeMask: 0,
                };
                let rtv_heap: ID3D12DescriptorHeap = self.device.CreateDescriptorHeap(&rtv_desc)?;
                self.rtv_descriptor_size = self.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
                self.rtv_heap = Some(rtv_heap);
            }

            let rtv_heap = self.rtv_heap.as_ref().unwrap();
            let mut rtv_handle = rtv_heap.GetCPUDescriptorHandleForHeapStart();

            for n in 0..buffer_count {
                let buffer: ID3D12Resource = swap_chain.GetBuffer(n as u32)?;
                if n == 0 {
                    let desc = buffer.GetDesc();
                    self.width = desc.Width as u32;
                    self.height = desc.Height;
                }
                self.device.CreateRenderTargetView(&buffer, None, rtv_handle);
                self.render_targets[n] = Some(buffer);
                rtv_handle.ptr += self.rtv_descriptor_size;
            }
        }
        self.frame_index = swap_chain.GetCurrentBackBufferIndex() as usize;
        Ok(())
    }

    /// Сброс ссылок на буферы SwapChain.
    /// ОБЯЗАТЕЛЬНО вызывать перед `swap_chain.ResizeBuffers(...)` в хуках игры!
    pub fn release_render_targets(&mut self) {
        self.render_targets = [const { None }; MAX_BUFFERS];
    }

    /// Ресайз SwapChain и пересоздание RenderTargetViews
    pub unsafe fn resize(
        &mut self,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h {
            return Ok(());
        }

        if self.swap_chain.is_some() {
            // 1. Освобождаем все ссылки на старые back buffers
            self.release_render_targets();

            let swap_chain = self.swap_chain.as_ref().unwrap();

            // 2. Ресайзим SwapChain буферы
            swap_chain.ResizeBuffers(
                0,
                w,
                h,
                DXGI_FORMAT_R8G8B8A8_UNORM,
                windows::Win32::Graphics::Dxgi::DXGI_SWAP_CHAIN_FLAG(0),
            )?;

            self.frame_index = swap_chain.GetCurrentBackBufferIndex() as usize;

            let buffer_count = match swap_chain.GetDesc() {
                Ok(desc) => (desc.BufferCount as usize).clamp(1, MAX_BUFFERS),
                Err(_) => self.buffer_count.max(2),
            };
            self.buffer_count = buffer_count;

            // 3. Пересоздаем RTV-дескрипторы для новых буферов
            if let Some(ref rtv_heap) = self.rtv_heap {
                let mut rtv_handle = rtv_heap.GetCPUDescriptorHandleForHeapStart();
                for n in 0..buffer_count {
                    let buffer: ID3D12Resource = swap_chain.GetBuffer(n as u32)?;
                    self.device.CreateRenderTargetView(&buffer, None, rtv_handle);
                    self.render_targets[n] = Some(buffer);
                    rtv_handle.ptr += self.rtv_descriptor_size;
                }
            }

            self.width = w;
            self.height = h;
        }
        Ok(())
    }
}
