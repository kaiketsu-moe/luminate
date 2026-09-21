use luminate::{
    AssetManager, ComputedLayout, CustomElementRegistry, CustomRenderHandler, GuiContext,
    NodeStyle,
};
use parking_lot::Mutex;
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect, SelectObject, SetBkMode,
    SetTextColor, DT_CENTER, DT_VCENTER, HDC, HGDIOBJ, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, SW_SHOW,
    WM_CAPTURECHANGED, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_SETCURSOR, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct FpsBadgeRenderer;

impl CustomRenderHandler for FpsBadgeRenderer {
    fn render(
        &self,
        hdc_raw: usize,
        layout: &ComputedLayout,
        _style: &NodeStyle,
        payload: &serde_json::Value,
    ) {
        let hdc = HDC(hdc_raw as *mut core::ffi::c_void);
        let fps = payload["fps"].as_i64().unwrap_or(60);
        let ping = payload["ping"].as_i64().unwrap_or(15);
        let text = format!("[Plugin] Core: {} FPS | Latency: {} ms", fps, ping);

        let rect = RECT {
            left: layout.x as i32,
            top: layout.y as i32,
            right: (layout.x + layout.width) as i32,
            bottom: (layout.y + layout.height) as i32,
        };

        unsafe {
            let brush = CreateSolidBrush(COLORREF(0x00181714));
            FillRect(hdc, &rect, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));

            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x008571F0)); // Soft Coral Pink (#f07185)
            let mut wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let mut draw_rect = rect;
            let len = wide_text.len();
            if len > 1 {
                DrawTextW(
                    hdc,
                    &mut wide_text[..len - 1],
                    &mut draw_rect,
                    DT_CENTER | DT_VCENTER,
                );
            }
        }
    }
}

struct DemoShared {
    gui: Mutex<GuiContext>,
    running: AtomicBool,
}

unsafe extern "system" fn demo_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DemoShared;
    if !state_ptr.is_null() {
        let shared = unsafe { &*state_ptr };

        match msg {
            WM_SETCURSOR => {
                // Не логируем WM_SETCURSOR, чтобы не спамить в консоль
                if let Some(res) = shared.gui.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
                    return res;
                }
            }
            WM_LBUTTONDOWN => {
                println!("[Trace:WndProc] -> WM_LBUTTONDOWN (Acquiring lock)...");
                let mut gui_lock = shared.gui.lock();
                println!("[Trace:WndProc]    WM_LBUTTONDOWN locked, handling message...");
                let res = gui_lock.handle_win32_message(hwnd, msg, wparam, lparam);
                drop(gui_lock);
                println!("[Trace:WndProc] <- WM_LBUTTONDOWN processed, lock released.");
                if let Some(r) = res {
                    return r;
                }
            }
            WM_MOUSEMOVE => {
                // Если есть активный перетаскиваемый объект, логируем
                let mut gui_lock = shared.gui.lock();
                let is_drag = gui_lock.input.drag.is_dragging();
                if is_drag {
                    println!("[Trace:WndProc] -> WM_MOUSEMOVE during active drag...");
                }
                let res = gui_lock.handle_win32_message(hwnd, msg, wparam, lparam);
                drop(gui_lock);
                if is_drag {
                    println!("[Trace:WndProc] <- WM_MOUSEMOVE drag processed.");
                }
                if let Some(r) = res {
                    return r;
                }
            }
            WM_LBUTTONUP => {
                println!("[Trace:WndProc] -> WM_LBUTTONUP (Acquiring lock)...");
                let res = {
                    let mut gui_lock = shared.gui.lock();
                    println!("[Trace:WndProc]    WM_LBUTTONUP locked, handling message...");
                    let r = gui_lock.handle_win32_message(hwnd, msg, wparam, lparam);
                    println!("[Trace:WndProc]    Dropping gui_lock inside WM_LBUTTONUP...");
                    r
                };
                println!("[Trace:WndProc] <- WM_LBUTTONUP processed, lock fully released.");
                
                // Освобождаем захват мыши СТРОГО ПОСЛЕ отпускания лока мьютекса!
                unsafe {
                    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == hwnd {
                        println!("[Trace:WndProc] Releasing capture outside mutex lock...");
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                        println!("[Trace:WndProc] ReleaseCapture outside lock completed.");
                    }
                }

                if let Some(r) = res {
                    return r;
                }
            }
            WM_CAPTURECHANGED => {
                println!("[Trace:WndProc] -> WM_CAPTURECHANGED (Acquiring lock)...");
                let mut gui_lock = shared.gui.lock();
                let res = gui_lock.handle_win32_message(hwnd, msg, wparam, lparam);
                drop(gui_lock);
                println!("[Trace:WndProc] <- WM_CAPTURECHANGED processed, lock released.");
                if let Some(r) = res {
                    return r;
                }
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

                let mut client_rect = RECT::default();
                unsafe {
                    let _ = GetClientRect(hwnd, &mut client_rect);
                }
                let width = client_rect.right - client_rect.left;
                let height = client_rect.bottom - client_rect.top;

                if width > 0 && height > 0 {
                    unsafe {
                        let mem_dc = CreateCompatibleDC(Some(hdc));
                        let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
                        let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));

                        let brush = CreateSolidBrush(COLORREF(0x00161413)); // Graphite Canvas
                        FillRect(mem_dc, &client_rect, brush);
                        let _ = DeleteObject(HGDIOBJ(brush.0));

                        let gui_lock = shared.gui.lock();
                        gui_lock.render(mem_dc);
                        drop(gui_lock);

                        let _ = BitBlt(hdc, 0, 0, width, height, Some(mem_dc), 0, 0, SRCCOPY);

                        SelectObject(mem_dc, old_bmp);
                        let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
                        let _ = DeleteDC(mem_dc);
                    }
                }

                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                println!("[Trace:WndProc] -> WM_DESTROY");
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            _ => {
                if let Some(res) = shared.gui.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
                    return res;
                }
            }
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn resolve_crate_root() -> PathBuf {
    let candidates = [
        PathBuf::from("."),
        PathBuf::from("crates/lua-gui"),
        PathBuf::from("../.."),
    ];

    for candidate in &candidates {
        if candidate.join("scripts/main.lua").is_file() {
            return candidate.clone();
        }
    }

    PathBuf::from(".")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    luminate::platform::enable_dpi_awareness();

    println!("=== Standalone ImGui Demo Menu (Refactored GuiContext & DrawList) ===");

    let crate_root = resolve_crate_root();
    let display_path = std::fs::canonicalize(&crate_root).unwrap_or(crate_root.clone());
    println!("Crate root directory: {:?}", display_path);

    let assets = AssetManager::new();
    assets.add_search_dir(crate_root.clone());
    assets.add_search_dir(crate_root.join("assets"));

    let custom_registry = CustomElementRegistry::new();
    custom_registry.register("fps_meter", FpsBadgeRenderer);

    let mut gui = GuiContext::with_custom(assets.clone(), custom_registry)?;

    gui.script_engine.register_command("calibrate_recoil", |_| {
        println!("[Rust Core] Native command 'calibrate_recoil' executed!");
        Ok(json!({ "status": "ok" }))
    });

    let main_path = crate_root.join("scripts/main.lua");
    if main_path.exists() {
        gui.load_script_file(&main_path)?;
    } else {
        let main_entrypoint = assets
            .load_text("scripts/main.lua")
            .expect("Не удалось загрузить scripts/main.lua из crates/lua-gui/scripts!");
        gui.script_engine.load_script(&main_entrypoint)?;
    }
    println!("[Engine] Точка входа 'scripts/main.lua' успешно загружена!");

    if gui.mode().is_debug() {
        if let Err(e) = gui.enable_hmr() {
            eprintln!("[HMR] Предупреждение: не удалось включить HMR: {:?}", e);
        } else {
            println!("[HMR] Live Hot-Reloading активирован для Demo Menu!");
        }
    }

    let shared = Arc::new(DemoShared {
        gui: Mutex::new(gui),
        running: AtomicBool::new(true),
    });

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("ImGuiDemoWindowClass");

    let wnd_class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(demo_wnd_proc),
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
            w!("Lua GUI - Advanced ImGui Native Controls Demo (GuiContext)"),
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
            let updated = gui_lock.update(&json!({}), w, h);
            drop(gui_lock);

            if updated {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd_local), None, false);
                }
            }

            thread::sleep(Duration::from_millis(16));
        }
    });

    let mut msg = MSG::default();
    println!("[Trace:MainLoop] Starting GetMessage loop...");
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    println!("[Trace:MainLoop] GetMessage loop finished.");

    shared.running.store(false, Ordering::Relaxed);
    Ok(())
}
