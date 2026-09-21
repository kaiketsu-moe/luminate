use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

/// Включает Per-Monitor DPI Awareness v2 для устранения размытия на High-DPI экранах (125%, 150%, 200%).
pub fn enable_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Получить DPI для окна Windows (96 = 100%).
pub fn get_window_dpi(hwnd: HWND) -> u32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            96
        } else {
            dpi
        }
    }
}

/// Получить масштабный коэффициент DPI для окна (1.0 = 100%, 1.25 = 125%, 1.5 = 150%).
pub fn get_dpi_scale_for_window(hwnd: HWND) -> f32 {
    let dpi = get_window_dpi(hwnd);
    dpi as f32 / 96.0
}
