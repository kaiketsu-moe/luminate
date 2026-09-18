use lua_gui::{
    AssetManager, ComputedLayout, LayoutEngine, PointerShape, ScriptEngine, UiNode, Win32GdiRenderer,
};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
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
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, PeekMessageW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, PM_REMOVE,
    SW_SHOW, WM_DESTROY, WM_ERASEBKGND, WM_PAINT, WM_SETCURSOR, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct DesignerShared {
    tree: Mutex<Option<UiNode>>,
    layouts: Mutex<HashMap<String, ComputedLayout>>,
    renderer: Win32GdiRenderer,
    assets: AssetManager,
    running: AtomicBool,
}

fn hit_test_cursor(
    node: &UiNode,
    layouts: &HashMap<String, ComputedLayout>,
    mx: f32,
    my: f32,
) -> Option<PointerShape> {
    if let Some(layout) = layouts.get(&node.id) {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            for child in &node.children {
                if let Some(shape) = hit_test_cursor(child, layouts, mx, my) {
                    return Some(shape);
                }
            }

            if let Some(explicit) = node.style.cursor {
                return Some(explicit);
            }

            match &node.kind {
                lua_gui::ElementKind::Button { .. }
                | lua_gui::ElementKind::Checkbox { .. }
                | lua_gui::ElementKind::RadioButton { .. }
                | lua_gui::ElementKind::Slider { .. }
                | lua_gui::ElementKind::ColorPicker { .. }
                | lua_gui::ElementKind::ComboBox { .. }
                | lua_gui::ElementKind::SelectableList { .. }
                | lua_gui::ElementKind::ListBox { .. }
                | lua_gui::ElementKind::TreeView { .. } => {
                    return Some(PointerShape::Hand);
                }
                lua_gui::ElementKind::InputText { .. } => {
                    return Some(PointerShape::Text);
                }
                lua_gui::ElementKind::InputNumber { .. } => {
                    return Some(PointerShape::Hand);
                }
                _ => {}
            }

            if node.draggable {
                return Some(PointerShape::SizeAll);
            }
        }
    }
    None
}

unsafe extern "system" fn designer_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DesignerShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
                let mut pt = windows::Win32::Foundation::POINT::default();
                let mut wnd_rect = RECT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                    let _ = GetWindowRect(hwnd, &mut wnd_rect);
                }

                // Координаты относительно окна
                let mx = (pt.x - wnd_rect.left) as f32;
                let my = (pt.y - wnd_rect.top) as f32;

                let tree_lock = shared.tree.lock();
                let layouts_lock = shared.layouts.lock();

                let cursor_shape = if let Some(tree) = &*tree_lock {
                    hit_test_cursor(tree, &layouts_lock, mx, my).unwrap_or(PointerShape::Default)
                } else {
                    PointerShape::Default
                };

                lua_gui::pointer::win32::apply_win32_cursor(cursor_shape);
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_PAINT => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DesignerShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
                let mut ps = PAINTSTRUCT::default();
                let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

                // Фон рабочего пространства (Canvas)
                let brush = unsafe { CreateSolidBrush(COLORREF(0x00161413)) };
                let mut client_rect = RECT::default();
                unsafe {
                    let _ = GetClientRect(hwnd, &mut client_rect);
                    FillRect(hdc, &client_rect, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }

                let tree_lock = shared.tree.lock();
                let layouts_lock = shared.layouts.lock();
                if let Some(tree) = &*tree_lock {
                    shared.renderer.render_tree(hdc, &shared.assets, tree, &layouts_lock);
                }

                unsafe {
                    let _ = EndPaint(hwnd, &ps);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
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
    println!("=== Lua GUI Live Designer & Preview Tool ===");

    let assets_dir = resolve_assets_dir();
    let display_assets = fs::canonicalize(&assets_dir).unwrap_or(assets_dir.clone());
    println!("Assets directory: {:?}", display_assets);

    let assets = AssetManager::new();
    assets.add_search_dir(&assets_dir);

    let script_path = resolve_script_path();
    let display_path = fs::canonicalize(&script_path).unwrap_or(script_path.clone());
    println!("Watching script: {:?}", display_path);

    let shared = Arc::new(DesignerShared {
        tree: Mutex::new(None),
        layouts: Mutex::new(HashMap::new()),
        renderer: Win32GdiRenderer::new(),
        assets: assets.clone(),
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
        let mut script_engine = match ScriptEngine::with_assets(assets_worker.clone()) {
            Ok(e) => e,
            Err(err) => {
                eprintln!("Failed to init ScriptEngine: {:?}", err);
                return;
            }
        };

        let mut layout_engine = LayoutEngine::new();
        let mut last_modified: Option<SystemTime> = None;

        while shared_worker.running.load(Ordering::Relaxed) {
            if let Ok(metadata) = fs::metadata(&path_clone) {
                if let Ok(mod_time) = metadata.modified() {
                    if last_modified != Some(mod_time) {
                        last_modified = Some(mod_time);
                        if let Ok(content) = fs::read_to_string(&path_clone) {
                            println!("[HotReload] Reloading {:?} ...", path_clone);
                            if let Ok(new_engine) = ScriptEngine::with_assets(assets_worker.clone()) {
                                if let Err(e) = new_engine.load_script(&content) {
                                    eprintln!("[Lua Error] {:?}", e);
                                } else {
                                    script_engine = new_engine;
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

            if let Ok(tree) = script_engine.render_tree(&json!({})) {
                let _ = layout_engine.compute(&tree, w, h);
                *shared_worker.layouts.lock() = layout_engine.layouts().clone();
                *shared_worker.tree.lock() = Some(tree);

                unsafe {
                    let _ = InvalidateRect(Some(hwnd_local), None, false);
                }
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
