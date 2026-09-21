#[cfg(windows)]
pub mod dpi;
#[cfg(windows)]
pub mod win32_window;

#[cfg(windows)]
pub use dpi::{enable_dpi_awareness, get_dpi_scale_for_window, get_window_dpi};
#[cfg(windows)]
pub use win32_window::Win32WindowApp;
