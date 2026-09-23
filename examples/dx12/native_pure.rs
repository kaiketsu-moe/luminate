#[path = "../common/demo_window.rs"]
mod demo_window;
use demo_window::DemoState;

use luminate::{
    AssetManager, Color, DrawList, NativeDx12Renderer,
};
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW,
    PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, PM_REMOVE, SW_SHOW, WM_DESTROY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SIZE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct AppState {
    renderer: Option<NativeDx12Renderer>,
    demo: DemoState,
    running: bool,
    width: u32,
    height: u32,
}

impl AppState {
    fn render_frame(&mut self, elapsed: f32, current_fps: f32) {
        let mut dl = DrawList::new();
        self.demo.build_draw_list(
            &mut dl,
            self.width as f32,
            self.height as f32,
            elapsed,
            current_fps,
            "DirectX 12 (C++ Native Backend)",
        );

        if let Some(ref mut renderer) = self.renderer {
            renderer.compile_draw_list_to_mesh(&dl);
            let clear_color = Color::rgba(0.06, 0.07, 0.09, 1.0);
            unsafe {
                let _ = renderer.render(self.width as f32, self.height as f32, Some(clear_color));
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;
    if !state_ptr.is_null() {
        let state = unsafe { &mut *state_ptr };

        match msg {
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                if state.demo.handle_mouse_down(x, y) {
                    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd); }
                }
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                state.demo.handle_mouse_move(x, y);
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                state.demo.handle_mouse_up();
                unsafe {
                    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == hwnd {
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                    }
                }
                return LRESULT(0);
            }
            WM_SIZE => {
                let w = (lparam.0 & 0xFFFF) as u32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                if w > 0 && h > 0 {
                    state.width = w;
                    state.height = h;
                    if let Some(ref mut r) = state.renderer {
                        let _ = unsafe { r.resize(w, h) };
                    }
                    state.render_frame(0.0, 60.0);
                }
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(hwnd, &mut ps);
                }
                state.render_frame(0.0, 60.0);
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.running = false;
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    luminate::platform::enable_dpi_awareness();

    println!("=== Luminate DirectX 12 (C++ Native Backend) - Demo Window ===");

    let width = 1100u32;
    let height = 760u32;

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("LuminateDx12NativePureDemoClass");

    let wnd_class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..Default::default()
    };

    unsafe {
        let _ = RegisterClassExW(&wnd_class);
    }

    let title = w!("Luminate - DirectX 12 (C++ Native Backend Demo Window)");
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            title,
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width as i32,
            height as i32,
            None,
            None,
            Some(HINSTANCE(hinstance.0)),
            None,
        )?
    };

    let mut client_rect = windows::Win32::Foundation::RECT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client_rect);
    }
    let client_w = (client_rect.right - client_rect.left).max(1) as u32;
    let client_h = (client_rect.bottom - client_rect.top).max(1) as u32;

    let assets = AssetManager::new();
    let dx12_renderer = unsafe { NativeDx12Renderer::new_for_hwnd(hwnd, client_w, client_h, &assets)? };

    let mut state = Box::new(AppState {
        renderer: Some(dx12_renderer),
        demo: DemoState::new(),
        running: true,
        width: client_w,
        height: client_h,
    });

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *state as *mut AppState as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    let mut frame_count = 0u64;
    let mut last_fps_time = Instant::now();
    let mut current_fps = 0.0f32;
    let start_time = Instant::now();

    let mut msg = MSG::default();

    while state.running {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let elapsed = start_time.elapsed().as_secs_f32();
        frame_count += 1;
        if last_fps_time.elapsed().as_secs_f32() >= 1.0 {
            current_fps = frame_count as f32 / last_fps_time.elapsed().as_secs_f32();
            frame_count = 0;
            last_fps_time = Instant::now();
        }

        state.render_frame(elapsed, current_fps);
    }

    Ok(())
}
