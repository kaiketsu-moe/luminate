#[cfg(windows)]
pub mod win32_window;

#[cfg(windows)]
pub use win32_window::Win32WindowApp;
