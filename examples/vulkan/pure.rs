use luminate::{
    AssetManager, Color, DrawList, DrawRect, DrawVec2, Win32VulkanRenderer,
};
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW,
    PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, PM_REMOVE, SW_SHOW, WM_DESTROY, WM_SIZE,
    WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

struct AppState {
    renderer: Option<Win32VulkanRenderer>,
    running: bool,
    width: u32,
    height: u32,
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
            WM_SIZE => {
                let w = (lparam.0 & 0xFFFF) as u32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                if w > 0 && h > 0 {
                    state.width = w;
                    state.height = h;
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

    println!("=== Luminate Pure Vulkan GPU Demo (No Lua) ===");

    let width = 960u32;
    let height = 720u32;

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
    let class_name = w!("LuminateVulkanPureDemoClass");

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

    let title = w!("Luminate - Vulkan Low-Level Cross-Platform GPU Pipeline");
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
    let vk_renderer = unsafe { Win32VulkanRenderer::new_for_hwnd(hwnd, width, height, &assets)? };

    let mut state = Box::new(AppState {
        renderer: Some(vk_renderer),
        running: true,
        width,
        height,
    });

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *state as *mut AppState as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }

    let mut frame_count = 0u64;
    let mut last_fps_time = Instant::now();
    let mut current_fps = 0.0f32;
    let start_time = Instant::now();

    let mut dl = DrawList::new();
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
        if last_fps_time.elapsed().as_secs_f32() >= 0.5 {
            current_fps = frame_count as f32 / last_fps_time.elapsed().as_secs_f32();
            frame_count = 0;
            last_fps_time = Instant::now();
        }

        dl.clear();

        // 1. Окно интерфейса меню
        let menu_rect = DrawRect::new(20.0, 20.0, 320.0, 480.0);
        dl.add_rect(
            menu_rect,
            8.0,
            Some(Color::rgba(0.10, 0.11, 0.13, 0.95)),
            Some(Color::rgba(0.24, 0.25, 0.30, 1.0)),
            1.5,
        );

        dl.add_rect(
            DrawRect::new(20.0, 20.0, 320.0, 36.0),
            8.0,
            Some(Color::rgba(0.14, 0.15, 0.18, 1.0)),
            None,
            0.0,
        );
        dl.add_text(
            "Vulkan Pipeline Renderer",
            DrawRect::new(32.0, 28.0, 300.0, 20.0),
            None,
            13.0,
            Color::WHITE,
            None,
            false,
            true,
        );

        let fps_text = format!("Vulkan | FIFO VSync: ON | FPS: {:.1}", current_fps);
        dl.add_text(
            &fps_text,
            DrawRect::new(32.0, 70.0, 300.0, 20.0),
            None,
            12.5,
            Color::rgba(0.85, 0.3, 0.3, 1.0),
            None,
            false,
            false,
        );

        // Информационная карточка
        dl.add_rect(
            DrawRect::new(32.0, 100.0, 296.0, 90.0),
            6.0,
            Some(Color::rgba(0.13, 0.14, 0.17, 1.0)),
            Some(Color::rgba(0.20, 0.22, 0.26, 1.0)),
            1.0,
        );
        dl.add_text(
            "Ash Vulkan Implementation:",
            DrawRect::new(42.0, 108.0, 280.0, 16.0),
            None,
            11.5,
            Color::rgba(0.7, 0.7, 0.75, 1.0),
            None,
            false,
            true,
        );
        dl.add_text(
            "Прямая запись SPIR-V шейдеров.\nДинамические семафоры и очереди.\nКроссплатформенная база (Windows, Linux, Android).",
            DrawRect::new(42.0, 128.0, 280.0, 56.0),
            None,
            11.0,
            Color::rgba(0.85, 0.85, 0.88, 1.0),
            None,
            false,
            false,
        );

        // 2. Высоконагруженный стресс-тест линий
        let center_x = state.width as f32 * 0.65;
        let center_y = state.height as f32 * 0.5;

        let num_lines = 1000;
        for i in 0..num_lines {
            let angle = (i as f32 / num_lines as f32) * std::f32::consts::TAU + elapsed * 0.5;
            let len = 120.0 + (angle * 4.0 + elapsed * 2.0).sin() * 80.0;

            let p1 = DrawVec2::new(center_x, center_y);
            let p2 = DrawVec2::new(center_x + angle.cos() * len, center_y + angle.sin() * len);

            let hue = (i as f32 / num_lines as f32) * 360.0;
            let col = Color::from_hsv(hue, 0.85, 0.95);
            dl.add_line(p1, p2, col, 1.2);
        }

        // 3. Боксы
        for b in 0..8 {
            let offset_x = center_x - 220.0 + (b as f32 % 4.0) * 110.0;
            let offset_y = 120.0 + (b as f32 / 4.0).floor() * 240.0;
            let box_rect = DrawRect::new(offset_x, offset_y, 60.0, 140.0);

            dl.add_rect(box_rect, 0.0, None, Some(Color::rgba(0.9, 0.3, 0.3, 1.0)), 1.5);
            dl.add_rect(
                DrawRect::new(offset_x - 6.0, offset_y, 3.0, 140.0),
                0.0,
                Some(Color::rgba(0.2, 0.9, 0.3, 1.0)),
                None,
                0.0,
            );

            let name = format!("VkEntity_{}", b + 1);
            dl.add_text(
                &name,
                DrawRect::new(offset_x, offset_y - 18.0, 60.0, 16.0),
                None,
                11.0,
                Color::WHITE,
                None,
                true,
                true,
            );
        }

        if let Some(ref mut renderer) = state.renderer {
            renderer.compile_draw_list_to_mesh(&dl);
            let clear_color = Color::rgba(0.06, 0.07, 0.09, 1.0);
            unsafe {
                let _ = renderer.render(state.width as f32, state.height as f32, Some(clear_color));
            }
        }
    }

    Ok(())
}
