use luminate::{
    AssetManager, Color, GuiContext, Win32Dx11Renderer,
};
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW,
    PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, PM_REMOVE, SW_SHOW, WM_DESTROY, WM_SIZE,
    WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct SharedState {
    gui: Mutex<GuiContext>,
    renderer: Mutex<Option<Win32Dx11Renderer>>,
    running: AtomicBool,
    width: u32,
    height: u32,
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

        if let Some(res) = shared.gui.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
            return res;
        }

        match msg {
            WM_SIZE => {
                let w = (lparam.0 & 0xFFFF) as u32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                if w > 0 && h > 0 {
                    shared.gui.lock().mark_dirty();
                    if let Some(ref mut r) = *shared.renderer.lock() {
                        let _ = unsafe { r.device_ctx.resize(w, h) };
                    }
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

    println!("=== Luminate DirectX 11 + Lua Scripting Demo ===");

    let width = 860u32;
    let height = 640u32;

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("LuminateDx11LuaDemoClass");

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

    let title = w!("Luminate - DirectX 11 with Declarative Lua UI");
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

    let assets = AssetManager::new();
    let gui = GuiContext::new(assets.clone())?;

    // Загружаем Lua скрипт декларативного интерфейса
    let script = r#"
        state = {
            counter = 0,
            slider_val = 65.0,
            esp_enabled = true
        }

        function render(props)
            return ui.Window {
                id = "dx11_lua_window",
                title = "DirectX 11 + Lua Interface",
                style = {
                    width = 440,
                    height = 360,
                    padding = 16,
                    gap = 12
                },
                children = {
                    ui.Text { text = "Декларативный Lua DSL на видеокарте через DX11!" },
                    ui.Text { text = "Счетчик кликов: " .. tostring(state.counter) },
                    ui.Button { label = "Увеличить счетчик", on_click = "inc_counter" },
                    ui.Slider {
                        label = "Параметр скорости",
                        min = 0.0,
                        max = 100.0,
                        value = state.slider_val,
                        on_change = "on_slider"
                    },
                    ui.Checkbox {
                        label = "Включить высоконагруженную отрисовку на GPU",
                        checked = state.esp_enabled,
                        on_change = "toggle_esp"
                    }
                }
            }
        end

        function inc_counter()
            state.counter = state.counter + 1
        end

        function on_slider(val)
            state.slider_val = val
        end

        function toggle_esp()
            state.esp_enabled = not state.esp_enabled
        end
    "#;
    gui.script_engine.load_script(script)?;

    let dx11_renderer = unsafe { Win32Dx11Renderer::new_for_hwnd(hwnd, width, height, &assets)? };

    let shared = Arc::new(SharedState {
        gui: Mutex::new(gui),
        renderer: Mutex::new(Some(dx11_renderer)),
        running: AtomicBool::new(true),
        width,
        height,
    });

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&shared) as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    println!("[Engine] DirectX 11 + Lua успешно инициализирован. Запуск оконного цикла...");

    let mut msg = MSG::default();

    while shared.running.load(Ordering::Relaxed) {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let mut gui_lock = shared.gui.lock();
        let _updated = gui_lock.update(&json!({}), shared.width as f32, shared.height as f32);

        let mut rend_lock = shared.renderer.lock();
        if let Some(ref mut renderer) = *rend_lock {
            renderer.compile_draw_list_to_mesh(&gui_lock.current_draw_list);
            drop(gui_lock);

            let clear_color = Color::rgba(0.08, 0.09, 0.12, 1.0);
            unsafe {
                let _ = renderer.render(shared.width as f32, shared.height as f32, Some(clear_color));
            }
        } else {
            drop(gui_lock);
        }
    }

    Ok(())
}
