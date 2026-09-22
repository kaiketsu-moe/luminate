use luminate::{AssetManager, EngineMode, GdiBackbuffer, GuiContext};
use parking_lot::Mutex;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, HGDIOBJ,
    PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, SW_SHOW,
    WM_DESTROY, WM_PAINT, WM_SIZE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct DesignerShared {
    gui: Mutex<GuiContext>,
    running: AtomicBool,
    backbuffer: Mutex<GdiBackbuffer>,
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

        if msg == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP {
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

        if msg == WM_SIZE {
            shared.gui.lock().mark_dirty();
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }

        if msg == WM_PAINT {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

            let mut client_rect = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd, &mut client_rect);
            }
            let width = client_rect.right - client_rect.left;
            let height = client_rect.bottom - client_rect.top;

            if width > 0 && height > 0 {
                let mut bb_lock = shared.backbuffer.lock();
                let mem_dc = bb_lock.prepare(hdc, width, height);

                let brush = unsafe { CreateSolidBrush(COLORREF(0x00161413)) };
                unsafe {
                    FillRect(mem_dc, &client_rect, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }

                let gui_lock = shared.gui.lock();
                gui_lock.render(mem_dc);
                drop(gui_lock);

                bb_lock.present(hdc, width, height);
            }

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
        PathBuf::from("scripts/main.lua"),
        PathBuf::from("crates/lua-gui/scripts/main.lua"),
        PathBuf::from("../../crates/lua-gui/scripts/main.lua"),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return candidate.clone();
        }
    }

    PathBuf::from("app.lua")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    luminate::platform::enable_dpi_awareness();

    println!("=== Live UI Designer & Preview Tool ===");

    let assets_dir = resolve_assets_dir();
    let script_path = resolve_script_path();

    println!("Assets directory: {:?}", assets_dir);
    println!("Script entrypoint: {:?}", script_path);

    let assets = AssetManager::new();
    assets.add_search_dir(&assets_dir);
    if let Some(parent) = script_path.parent() {
        assets.add_search_dir(parent);
    }

    let mut gui = GuiContext::new(assets)?;
    gui.set_mode(EngineMode::Debug);

    let fallback_template = r#"
        function render()
            return ui.Window {
                id = "designer_window",
                title = "UI Designer",
                children = {
                    ui.Text { text = "Добро пожаловать в Luminate Designer!" },
                    ui.Button { label = "Кликни меня", on_click = "btn_click" }
                }
            }
        end

        function btn_click()
            print("Кнопка нажата в дизайнере!")
        end
    "#;

    if script_path.exists() {
        println!("[Designer] Загрузка скрипта из {:?}", script_path);
        gui.load_script_file(&script_path)?;
    } else {
        println!("[Designer] Файл {:?} не найден, создаем шаблон...", script_path);
        let _ = fs::write(&script_path, fallback_template);
        gui.load_script_file(&script_path)?;
    }

    if let Err(e) = gui.enable_hmr() {
        eprintln!("[HMR] Не удалось включить автоперезагрузку: {:?}", e);
    } else {
        println!("[HMR] Live Hot-Reloading активирован!");
    }

    let shared = Arc::new(DesignerShared {
        gui: Mutex::new(gui),
        running: AtomicBool::new(true),
        backbuffer: Mutex::new(GdiBackbuffer::new()),
    });

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("LuaGuiDesignerWindowClass");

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
            w!("Lua GUI - Live Designer & Preview (HMR Active)"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            860,
            720,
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

    #[cfg(windows)]
    {
        let dpi_scale = luminate::platform::get_dpi_scale_for_window(hwnd);
        println!("[DPI] Initial scale: {:.2} ({:.0}%)", dpi_scale, dpi_scale * 100.0);
        shared.gui.lock().set_dpi_scale(dpi_scale);
    }

    let shared_worker = shared.clone();
    let raw_hwnd = hwnd.0 as usize;

    thread::spawn(move || {
        let hwnd_local = HWND(raw_hwnd as *mut core::ffi::c_void);

        while shared_worker.running.load(Ordering::Relaxed) {
            let mut client_rect = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd_local, &mut client_rect);
            }
            let w = (client_rect.right - client_rect.left).max(100) as f32;
            let h = (client_rect.bottom - client_rect.top).max(100) as f32;

            let mut gui_lock = shared_worker.gui.lock();
            let needs_redraw = gui_lock.update(&json!({}), w, h);
            drop(gui_lock);

            if needs_redraw {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd_local), None, false);
                }
            }

            thread::sleep(Duration::from_millis(16));
        }
    });

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    shared.running.store(false, Ordering::Relaxed);
    Ok(())
}
