use crate::context::GuiContext;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, SelectObject, HDC, HGDIOBJ, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, SW_SHOW,
    WM_CHAR, WM_DESTROY, WM_KEYDOWN, WM_PAINT, WM_SIZE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

/// Переиспользуемый постоянный Backbuffer для предотвращения создания/удаления
/// HBITMAP и HDC на каждый вызов WM_PAINT.
pub struct GdiBackbuffer {
    pub mem_dc: HDC,
    pub mem_bmp: windows::Win32::Graphics::Gdi::HBITMAP,
    pub old_bmp: HGDIOBJ,
    pub width: i32,
    pub height: i32,
}

impl Default for GdiBackbuffer {
    fn default() -> Self {
        Self {
            mem_dc: HDC(core::ptr::null_mut()),
            mem_bmp: windows::Win32::Graphics::Gdi::HBITMAP(core::ptr::null_mut()),
            old_bmp: HGDIOBJ(core::ptr::null_mut()),
            width: 0,
            height: 0,
        }
    }
}

impl GdiBackbuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prepare(&mut self, hdc: HDC, width: i32, height: i32) -> HDC {
        if self.mem_dc.0.is_null() || self.width != width || self.height != height {
            self.destroy();
            unsafe {
                let mem_dc = CreateCompatibleDC(Some(hdc));
                let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
                let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));
                self.mem_dc = mem_dc;
                self.mem_bmp = mem_bmp;
                self.old_bmp = old_bmp;
                self.width = width;
                self.height = height;
            }
        }
        self.mem_dc
    }

    pub fn present(&self, target_hdc: HDC, width: i32, height: i32) {
        if !self.mem_dc.0.is_null() {
            unsafe {
                let _ = BitBlt(target_hdc, 0, 0, width, height, Some(self.mem_dc), 0, 0, SRCCOPY);
            }
        }
    }

    pub fn destroy(&mut self) {
        if !self.mem_dc.0.is_null() {
            unsafe {
                SelectObject(self.mem_dc, self.old_bmp);
                let _ = DeleteObject(HGDIOBJ(self.mem_bmp.0));
                let _ = DeleteDC(self.mem_dc);
            }
            self.mem_dc = HDC(core::ptr::null_mut());
            self.mem_bmp = windows::Win32::Graphics::Gdi::HBITMAP(core::ptr::null_mut());
            self.old_bmp = HGDIOBJ(core::ptr::null_mut());
            self.width = 0;
            self.height = 0;
        }
    }
}

impl Drop for GdiBackbuffer {
    fn drop(&mut self) {
        self.destroy();
    }
}

unsafe impl Send for GdiBackbuffer {}
unsafe impl Sync for GdiBackbuffer {}

pub struct Win32AppState {
    pub gui: Arc<Mutex<GuiContext>>,
    pub running: Arc<AtomicBool>,
    pub backbuffer: Mutex<GdiBackbuffer>,
}

pub struct Win32WindowApp {
    pub state: Arc<Win32AppState>,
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
        let state = Arc::new(Win32AppState {
            gui: gui_arc.clone(),
            running: running.clone(),
            backbuffer: Mutex::new(GdiBackbuffer::new()),
        });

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

        // Первоначальный расчет геометрии интерфейса
        gui_arc.lock().update(&serde_json::Value::Null, width as f32, height as f32);

        let app = Self {
            state: state.clone(),
            gui: gui_arc,
            running,
            hwnd,
        };

        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&state) as isize);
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
        let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Win32AppState;
        if !state_ptr.is_null() {
            let state = unsafe { &*state_ptr };

            // 1. Диспетчеризация через GuiContext (WM_SETCURSOR, клики, мышь, репаинт)
            if msg == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP {
                let res = {
                    let mut gui_lock = state.gui.lock();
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
                if let Some(mut gui_lock) = state.gui.try_lock() {
                    let res = gui_lock.handle_win32_message(hwnd, msg, wparam, lparam);
                    if let Some(r) = res {
                        return r;
                    }
                }
                return LRESULT(0);
            } else if let Some(res) = state.gui.lock().handle_win32_message(hwnd, msg, wparam, lparam) {
                return res;
            }

            // 2. Обработка клавиатурного ввода
            if msg == WM_CHAR {
                if let Some(c) = char::from_u32(wparam.0 as u32) {
                    state.gui.lock().handle_char(hwnd, c);
                }
                return LRESULT(0);
            }
            if msg == WM_KEYDOWN {
                state.gui.lock().handle_key_down(hwnd, wparam.0 as u32);
                return LRESULT(0);
            }

            // 3. Изменение размера окна
            if msg == WM_SIZE {
                state.gui.lock().mark_dirty();
                unsafe {
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }

            // 4. Double-Buffering рендеринг через постоянный Backbuffer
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
                    let mut gui_lock = state.gui.lock();
                    gui_lock.update(&serde_json::Value::Null, width as f32, height as f32);

                    let mut bb_lock = state.backbuffer.lock();
                    let mem_dc = bb_lock.prepare(hdc, width, height);

                    let brush = unsafe { CreateSolidBrush(COLORREF(0x00161413)) };
                    unsafe {
                        FillRect(mem_dc, &client_rect, brush);
                        let _ = DeleteObject(HGDIOBJ(brush.0));
                    }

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
}
