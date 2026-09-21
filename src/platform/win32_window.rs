use crate::context::GuiContext;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, SelectObject, HGDIOBJ, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, SW_SHOW,
    WM_CHAR, WM_DESTROY, WM_KEYDOWN, WM_PAINT, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

pub struct Win32WindowApp {
    pub gui: Arc<Mutex<GuiContext>>,
    pub running: Arc<AtomicBool>,
    pub hwnd: HWND,
}

impl Win32WindowApp {
    pub fn new(
        title: &str,
        width: i32,
        height: i32,
        gui: GuiContext,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        crate::platform::dpi::enable_dpi_awareness();

        let running = Arc::new(AtomicBool::new(true));
        let gui_arc = Arc::new(Mutex::new(gui));

        let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }?;
        let class_name = w!("LuaGuiWindowClass");

        let wnd_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(Self::wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };

        unsafe {
            let _ = RegisterClassExW(&wnd_class);
        }

        let mut wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();

        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                class_name,
                windows::core::PCWSTR(wide_title.as_mut_ptr()),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                width,
                height,
                None,
                None,
                Some(HINSTANCE(hinstance.0)),
                None,
            )?
        };

        let dpi_scale = crate::platform::dpi::get_dpi_scale_for_window(hwnd);
        gui_arc.lock().set_dpi_scale(dpi_scale);

        let app = Self {
            gui: gui_arc.clone(),
            running: running.clone(),
            hwnd,
        };

        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&gui_arc) as isize);
            let _ = ShowWindow(hwnd, SW_SHOW);
        }

        Ok(app)
    }

    pub fn run_message_loop(&self) {
        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        self.running.store(false, Ordering::Relaxed);
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Mutex<GuiContext>;
        if !state_ptr.is_null() {
            let gui_mutex = unsafe { &*state_ptr };

            // 1. Диспетчеризация через GuiContext (WM_SETCURSOR, клики, мышь, репаинт)
            if msg == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP {
                let res = gui_mutex.lock().handle_win32_message(hwnd, msg, wparam, lparam);
                unsafe {
                    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == hwnd {
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                    }
                }
                if let Some(r) = res {
                    return r;
                }
            } else if let Some(res) = gui_mutex.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
                return res;
            }

            // 2. Обработка клавиатурного ввода
            if msg == WM_CHAR {
                if let Some(c) = char::from_u32(wparam.0 as u32) {
                    gui_mutex.lock().handle_char(hwnd, c);
                }
                return LRESULT(0);
            }
            if msg == WM_KEYDOWN {
                gui_mutex.lock().handle_key_down(hwnd, wparam.0 as u32);
                return LRESULT(0);
            }

            // 4. Double-Buffering рендеринг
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
                    unsafe {
                        let mem_dc = CreateCompatibleDC(Some(hdc));
                        let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
                        let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));

                        let brush = CreateSolidBrush(COLORREF(0x00161413));
                        FillRect(mem_dc, &client_rect, brush);
                        let _ = DeleteObject(HGDIOBJ(brush.0));

                        gui_mutex.lock().render(mem_dc);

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

            if msg == WM_DESTROY {
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
        }

        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}
