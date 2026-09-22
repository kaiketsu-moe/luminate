#[cfg(windows)]
pub mod dx11;
#[cfg(windows)]
pub mod dx12;
pub mod gdi;
#[cfg(windows)]
pub mod opengl;
#[cfg(windows)]
pub mod vulkan;

#[cfg(windows)]
pub use dx11::{Dx11DeviceContext, DxDrawCall, DxMesh, DxVertex, Win32Dx11Renderer};
#[cfg(windows)]
pub use dx12::{Dx12DeviceContext, Win32Dx12Renderer};
pub use gdi::Win32GdiRenderer;
#[cfg(windows)]
pub use opengl::Win32OpenGLRenderer;
#[cfg(windows)]
pub use vulkan::Win32VulkanRenderer;
