#[path = "../common/demo_window.rs"]
mod demo_window;
use demo_window::FpsMeterWidget;

use luminate::{
    AssetManager, Color, CustomElementRegistry, GuiContext, NativeDx12Renderer,
};
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW,
    PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, PM_REMOVE, SW_SHOW, WM_DESTROY, WM_LBUTTONUP,
    WM_PAINT, WM_SIZE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

#[allow(dead_code)]
struct SharedState {
    gui: Mutex<GuiContext>,
    renderer: Mutex<Option<NativeDx12Renderer>>,
    running: AtomicBool,
    width: u32,
    height: u32,
}

impl SharedState {
    fn render_frame(&self, w: f32, h: f32) {
        let mut gui_lock = self.gui.lock();
        let _ = gui_lock.update(&json!({}), w, h);
        let mut rend_lock = self.renderer.lock();
        if let Some(ref mut renderer) = *rend_lock {
            renderer.compile_draw_list_to_mesh(&gui_lock.current_draw_list);
            drop(gui_lock);
            let clear_color = Color::rgba(0.06, 0.07, 0.09, 1.0);
            unsafe {
                let _ = renderer.render(w, h, Some(clear_color));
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
    let state_ptr = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const SharedState;
    if !state_ptr.is_null() {
        let shared = unsafe { &*state_ptr };

        if msg == WM_LBUTTONUP {
            let res = {
                let mut gui_lock = shared.gui.lock();
                gui_lock.handle_win32_message(hwnd, msg, wparam, lparam)
            };
            unsafe {
                if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == hwnd {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                }
            }
            if let Some(r) = res {
                return r;
            }
        } else if msg == windows::Win32::UI::WindowsAndMessaging::WM_CAPTURECHANGED {
            if let Some(mut gui_lock) = shared.gui.try_lock() {
                let res = gui_lock.handle_win32_message(hwnd, msg, wparam, lparam);
                if let Some(r) = res {
                    return r;
                }
            }
            return LRESULT(0);
        } else if let Some(res) = shared.gui.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
            return res;
        }

        match msg {
            WM_SIZE => {
                let w = (lparam.0 & 0xFFFF) as u32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                if w > 0 && h > 0 {
                    shared.gui.lock().mark_dirty();
                    if let Some(ref mut r) = *shared.renderer.lock() {
                        let _ = unsafe { r.resize(w, h) };
                    }
                    shared.render_frame(w as f32, h as f32);
                }
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let _ = BeginPaint(hwnd, &mut ps);
                }
                let mut client_rect = windows::Win32::Foundation::RECT::default();
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client_rect);
                }
                let cur_w = (client_rect.right - client_rect.left).max(1) as f32;
                let cur_h = (client_rect.bottom - client_rect.top).max(1) as f32;
                shared.render_frame(cur_w, cur_h);
                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                shared.running.store(false, Ordering::Relaxed);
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

    println!("=== Luminate DirectX 12 (C++ Native Backend) - Demo Window (Lua Scripting) ===");

    let width = 1000u32;
    let height = 720u32;

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("LuminateDx12NativeLuaDemoClass");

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

    let title = w!("Luminate - DirectX 12 C++ Native Backend (Lua Demo Menu)");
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
    assets.add_search_dir(".");
    assets.add_search_dir("scripts");

    let custom_registry = CustomElementRegistry::new();
    custom_registry.register_widget("fps_meter", FpsMeterWidget);

    let gui = GuiContext::with_custom(assets.clone(), custom_registry)?;

    if let Some(main_script) = assets.load_text("scripts/main.lua") {
        gui.script_engine.load_script(&main_script)?;
        println!("[Engine] scripts/main.lua успешно загружен!");
    } else {
        eprintln!("[Warning] scripts/main.lua не найден, используем запасной шаблон.");
    }

    let dx12_renderer = unsafe { NativeDx12Renderer::new_for_hwnd(hwnd, client_w, client_h, &assets)? };

    let shared = Arc::new(SharedState {
        gui: Mutex::new(gui),
        renderer: Mutex::new(Some(dx12_renderer)),
        running: AtomicBool::new(true),
        width: client_w,
        height: client_h,
    });

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&shared) as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    let mut msg = MSG::default();

    while shared.running.load(Ordering::Relaxed) {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let mut client_rect = windows::Win32::Foundation::RECT::default();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client_rect);
        }
        let cur_w = (client_rect.right - client_rect.left).max(1) as f32;
        let cur_h = (client_rect.bottom - client_rect.top).max(1) as f32;

        shared.render_frame(cur_w, cur_h);
    }

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }

    Ok(())
}
