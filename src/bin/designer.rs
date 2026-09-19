use lua_gui::{AssetManager, GuiContext};
use parking_lot::Mutex;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, HGDIOBJ,
    PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetWindowLongPtrW,
    PeekMessageW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, PM_REMOVE,
    SW_SHOW, WM_DESTROY, WM_PAINT, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct DesignerShared {
    gui: Mutex<GuiContext>,
    running: AtomicBool,
}

unsafe extern "system" fn designer_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DesignerShared;
    if !state_ptr.is_null() {
        let shared = unsafe { &*state_ptr };

        if let Some(res) = shared.gui.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
            return res;
        }

        if msg == WM_PAINT {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

            let brush = unsafe { CreateSolidBrush(COLORREF(0x00161413)) };
            let mut client_rect = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut client_rect);
                FillRect(hdc, &client_rect, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }

            shared.gui.lock().render(hdc);

            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            return LRESULT(0);
        }

        if msg == WM_DESTROY {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn resolve_assets_dir() -> PathBuf {
    let candidates = [
        PathBuf::from("assets"),
        PathBuf::from("../../assets"),
        PathBuf::from("../assets"),
    ];

    for candidate in &candidates {
        if candidate.is_dir() {
            return candidate.clone();
        }
    }

    PathBuf::from("assets")
}

fn resolve_script_path() -> PathBuf {
    let candidates = [
        PathBuf::from("app.lua"),
        PathBuf::from("../../app.lua"),
        PathBuf::from("../app.lua"),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return candidate.clone();
        }
    }

    PathBuf::from("app.lua")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Lua GUI Live Designer & Preview Tool (GuiContext) ===");

    let assets_dir = resolve_assets_dir();
    let display_assets = fs::canonicalize(&assets_dir).unwrap_or(assets_dir.clone());
    println!("Assets directory: {:?}", display_assets);

    let assets = AssetManager::new();
    assets.add_search_dir(&assets_dir);

    let script_path = resolve_script_path();
    let display_path = fs::canonicalize(&script_path).unwrap_or(script_path.clone());
    println!("Watching script: {:?}", display_path);

    let gui = GuiContext::new(assets.clone())?;

    let shared = Arc::new(DesignerShared {
        gui: Mutex::new(gui),
        running: AtomicBool::new(true),
    });

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("LuaGuiDesignerClass");

    let wnd_class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(designer_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..Default::default()
    };

    unsafe {
        let _ = RegisterClassExW(&wnd_class);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            w!("Lua GUI - Live Designer & Preview"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            640,
            480,
            None,
            None,
            Some(HINSTANCE(hinstance.0)),
            None,
        )?
    };

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&shared) as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    let shared_worker = shared.clone();
    let raw_hwnd = hwnd.0 as usize;
    let path_clone = script_path.clone();
    let assets_worker = assets.clone();

    thread::spawn(move || {
        let hwnd_local = HWND(raw_hwnd as *mut core::ffi::c_void);
        let mut last_modified: Option<SystemTime> = None;

        while shared_worker.running.load(Ordering::Relaxed) {
            if let Ok(metadata) = fs::metadata(&path_clone) {
                if let Ok(mod_time) = metadata.modified() {
                    if last_modified != Some(mod_time) {
                        last_modified = Some(mod_time);
                        if let Ok(content) = fs::read_to_string(&path_clone) {
                            println!("[HotReload] Reloading {:?} ...", path_clone);
                            if let Ok(new_gui) = GuiContext::new(assets_worker.clone()) {
                                if let Err(e) = new_gui.script_engine.load_script(&content) {
                                    eprintln!("[Lua Error] {:?}", e);
                                } else {
                                    *shared_worker.gui.lock() = new_gui;
                                    println!("[HotReload] Successfully reloaded!");
                                }
                            }
                        }
                    }
                }
            }

            let mut client_rect = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd_local, &mut client_rect);
            }
            let w = (client_rect.right - client_rect.left).max(100) as f32;
            let h = (client_rect.bottom - client_rect.top).max(100) as f32;

            let mut gui_lock = shared_worker.gui.lock();
            if gui_lock.update(&json!({}), w, h) {
                drop(gui_lock);
                unsafe {
                    let _ = InvalidateRect(Some(hwnd_local), None, false);
                }
            } else {
                drop(gui_lock);
            }

            thread::sleep(Duration::from_millis(16));
        }
    });

    let mut msg = MSG::default();
    while shared.running.load(Ordering::Relaxed) {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    shared.running.store(false, Ordering::Relaxed);
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        thread::sleep(Duration::from_millis(5));
    }

    Ok(())
}
