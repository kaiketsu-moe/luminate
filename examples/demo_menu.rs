use lua_gui::{
    AssetManager, Color, ComputedLayout, CustomElementRegistry, CustomRenderHandler, ElementKind,
    LayoutEngine, NodeStyle, PointerShape, ScriptEngine, UiNode, Win32GdiRenderer,
};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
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
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, SW_SHOW,
    WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR,
    WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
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
            SetTextColor(hdc, COLORREF(0x008571F0)); // Soft Coral Pink (#f07185 in 0x00BBGGRR)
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

enum ActiveDrag {
    Window,
    GenericPopup { on_move_event: String },
    Slider { node_id: String, on_change: String, min: f32, max: f32 },
    ColorPickerSV { on_change: String, h: f32, sv_x: f32, sv_y: f32, sv_w: f32, sv_h: f32 },
    ColorPickerHue { on_change: String, s: f32, v: f32, hue_y: f32, hue_h: f32 },
}

struct DragState {
    active: Option<ActiveDrag>,
    last_mouse_x: f32,
    last_mouse_y: f32,
}

struct DemoShared {
    tree: Mutex<Option<UiNode>>,
    layouts: Mutex<HashMap<String, ComputedLayout>>,
    renderer: Win32GdiRenderer,
    assets: AssetManager,
    script_engine: Mutex<ScriptEngine>,
    drag: Mutex<DragState>,
    running: AtomicBool,
}

enum ClickAction {
    Button(String),
    ToggleCheckbox(String),
    SliderStart { node_id: String, on_change: String, min: f32, max: f32, val: f32 },
    ColorPickerToggle(String),
    ColorPickerSVStart { on_change: String, h: f32, sv_x: f32, sv_y: f32, sv_w: f32, sv_h: f32, s: f32, v: f32 },
    ColorPickerHueStart { on_change: String, s: f32, v: f32, hue_y: f32, hue_h: f32, h: f32 },
    PopupDragStart { on_move: String },
    ComboBoxToggle { on_toggle: String },
    ComboBoxItemSelect { on_select: String, index: usize },
    SelectableItemSelect { on_select: String, index: usize },
    ListBoxItemSelect { on_select: String, index: usize },
    InputNumberStep { on_change: String, new_val: f64 },
    InputTextFocus { on_change: Option<String> },
    RadioButtonSelect { on_select: String },
    TreeViewToggle { on_toggle: String, node_id: String },
    DraggableWindow,
}

// ЕДИНЫЙ HIT-TESTING: сначала опрашиваются открытые popup и dropdown (наивысший z-index), затем ноды
fn hit_test(
    root: &UiNode,
    layouts: &HashMap<String, ComputedLayout>,
    mx: f32,
    my: f32,
) -> Option<ClickAction> {
    if let Some(action) = hit_test_popups(root, layouts, mx, my) {
        return Some(action);
    }
    hit_test_node(root, layouts, mx, my)
}

fn hit_test_popups(
    node: &UiNode,
    layouts: &HashMap<String, ComputedLayout>,
    mx: f32,
    my: f32,
) -> Option<ClickAction> {
    if let Some(layout) = layouts.get(&node.id) {
        match &node.kind {
            ElementKind::ColorPicker { color, popup, on_change: Some(change_fn), .. } if popup.is_open => {
                let px = popup.x.unwrap_or(layout.x);
                let py = popup.y.unwrap_or(layout.y + layout.height + 4.0);
                let pw = popup.width;
                let ph = popup.height;

                if mx >= px && mx <= px + pw && my >= py && my <= py + ph {
                    let sv_x = px + 12.0;
                    let sv_y = py + 12.0;
                    let sv_w = 160.0;
                    let sv_h = 130.0;
                    let (h, s, v) = color.to_hsv();

                    // 1. SV градиент
                    if mx >= sv_x && mx <= sv_x + sv_w && my >= sv_y && my <= sv_y + sv_h {
                        let new_s = ((mx - sv_x) / sv_w).clamp(0.0, 1.0);
                        let new_v = (1.0 - (my - sv_y) / sv_h).clamp(0.0, 1.0);
                        return Some(ClickAction::ColorPickerSVStart {
                            on_change: change_fn.clone(),
                            h,
                            sv_x,
                            sv_y,
                            sv_w,
                            sv_h,
                            s: new_s,
                            v: new_v,
                        });
                    }

                    // 2. Hue слайдер
                    let hue_x = px + 184.0;
                    let hue_w = 28.0;
                    if mx >= hue_x && mx <= hue_x + hue_w && my >= sv_y && my <= sv_y + sv_h {
                        let new_h = (((my - sv_y) / sv_h).clamp(0.0, 1.0) * 360.0).min(359.9);
                        return Some(ClickAction::ColorPickerHueStart {
                            on_change: change_fn.clone(),
                            s,
                            v,
                            hue_y: sv_y,
                            hue_h: sv_h,
                            h: new_h,
                        });
                    }

                    // 3. Базовое перетаскивание popup за любую свободную часть
                    if popup.draggable {
                        let move_event = popup.on_move.clone().unwrap_or_else(|| "move_color_picker".to_string());
                        return Some(ClickAction::PopupDragStart { on_move: move_event });
                    }
                }
            }
            ElementKind::ComboBox { items, is_open: true, on_select: Some(sel_fn), .. } => {
                let px = layout.x;
                let py = layout.y + layout.height + 2.0;
                let pw = layout.width;
                let item_h = 24.0;
                let ph = (items.len() as f32 * item_h + 4.0).max(item_h + 4.0);

                if mx >= px && mx <= px + pw && my >= py && my <= py + ph {
                    let clicked_idx = ((my - py - 2.0) / item_h).floor() as usize;
                    if clicked_idx < items.len() {
                        return Some(ClickAction::ComboBoxItemSelect {
                            on_select: sel_fn.clone(),
                            index: clicked_idx + 1, // Lua 1-based indexing
                        });
                    }
                }
            }
            ElementKind::Popup(cfg) if cfg.is_open => {
                let px = cfg.x.unwrap_or(layout.x);
                let py = cfg.y.unwrap_or(layout.y + layout.height + 4.0);
                if mx >= px && mx <= px + cfg.width && my >= py && my <= py + cfg.height {
                    if cfg.draggable {
                        let move_event = cfg.on_move.clone().unwrap_or_else(|| "move_popup".to_string());
                        return Some(ClickAction::PopupDragStart { on_move: move_event });
                    }
                }
            }
            _ => {}
        }
    }

    for child in &node.children {
        if let Some(res) = hit_test_popups(child, layouts, mx, my) {
            return Some(res);
        }
    }

    None
}

fn hit_test_node(
    node: &UiNode,
    layouts: &HashMap<String, ComputedLayout>,
    mx: f32,
    my: f32,
) -> Option<ClickAction> {
    if let Some(layout) = layouts.get(&node.id) {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            for child in &node.children {
                if let Some(res) = hit_test_node(child, layouts, mx, my) {
                    return Some(res);
                }
            }

            match &node.kind {
                ElementKind::Button { on_click: Some(handler), .. } => {
                    return Some(ClickAction::Button(handler.clone()));
                }
                ElementKind::Checkbox { on_change: Some(handler), .. } => {
                    return Some(ClickAction::ToggleCheckbox(handler.clone()));
                }
                ElementKind::RadioButton { on_select: Some(handler), .. } => {
                    return Some(ClickAction::RadioButtonSelect { on_select: handler.clone() });
                }
                ElementKind::Slider { min, max, on_change: Some(handler), .. } => {
                    let ratio = ((mx - layout.x) / layout.width.max(1.0)).clamp(0.0, 1.0);
                    let val = min + ratio * (max - min);
                    return Some(ClickAction::SliderStart {
                        node_id: node.id.clone(),
                        on_change: handler.clone(),
                        min: *min,
                        max: *max,
                        val,
                    });
                }
                ElementKind::ColorPicker { on_toggle: Some(handler), .. } => {
                    return Some(ClickAction::ColorPickerToggle(handler.clone()));
                }
                ElementKind::ComboBox { on_toggle: Some(handler), .. } => {
                    return Some(ClickAction::ComboBoxToggle { on_toggle: handler.clone() });
                }
                ElementKind::SelectableList { items, on_select: Some(handler), .. } => {
                    let item_h = 22.0;
                    let clicked_idx = ((my - layout.y) / item_h).floor() as usize;
                    if clicked_idx < items.len() {
                        return Some(ClickAction::SelectableItemSelect {
                            on_select: handler.clone(),
                            index: clicked_idx + 1,
                        });
                    }
                }
                ElementKind::ListBox { items, visible_items, on_select: Some(handler), .. } => {
                    let box_top = layout.y + 18.0;
                    let item_h = 22.0;
                    if my >= box_top && my <= box_top + *visible_items as f32 * item_h {
                        let clicked_idx = ((my - box_top) / item_h).floor() as usize;
                        if clicked_idx < items.len() && clicked_idx < *visible_items {
                            return Some(ClickAction::ListBoxItemSelect {
                                on_select: handler.clone(),
                                index: clicked_idx + 1,
                            });
                        }
                    }
                }
                ElementKind::InputNumber { value, step, min, max, on_change: Some(handler), .. } => {
                    let btn_w = 20.0;
                    let right = layout.x + layout.width;
                    if mx >= right - btn_w * 2.0 && mx <= right - btn_w {
                        let mut new_v = value - step;
                        if let Some(m) = min { new_v = new_v.max(*m); }
                        return Some(ClickAction::InputNumberStep { on_change: handler.clone(), new_val: new_v });
                    } else if mx >= right - btn_w && mx <= right {
                        let mut new_v = value + step;
                        if let Some(m) = max { new_v = new_v.min(*m); }
                        return Some(ClickAction::InputNumberStep { on_change: handler.clone(), new_val: new_v });
                    }
                }
                ElementKind::InputText { on_change, .. } => {
                    return Some(ClickAction::InputTextFocus { on_change: on_change.clone() });
                }
                ElementKind::TreeView { items, on_toggle: Some(handler), .. } => {
                    let mut curr_y = layout.y;
                    if let Some(node_id) = hit_test_tree_view(items, layout.x, &mut curr_y, layout.width, mx, my) {
                        return Some(ClickAction::TreeViewToggle { on_toggle: handler.clone(), node_id });
                    }
                }
                _ => {}
            }

            if node.draggable {
                return Some(ClickAction::DraggableWindow);
            }
        }
    }
    None
}

fn hit_test_tree_view(
    items: &[lua_gui::TreeNodeItem],
    _base_x: f32,
    curr_y: &mut f32,
    _width: f32,
    _mx: f32,
    my: f32,
) -> Option<String> {
    let item_h = 22.0;
    for item in items {
        let iy = *curr_y;
        if my >= iy && my <= iy + item_h {
            return Some(item.id.clone());
        }
        *curr_y += item_h;
        if item.is_expanded && !item.children.is_empty() {
            if let Some(id) = hit_test_tree_view(&item.children, _base_x, curr_y, _width, _mx, my) {
                return Some(id);
            }
        }
    }
    None
}

// Определение формы курсора мыши над деревом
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
                ElementKind::Button { .. }
                | ElementKind::Checkbox { .. }
                | ElementKind::RadioButton { .. }
                | ElementKind::Slider { .. }
                | ElementKind::ColorPicker { .. }
                | ElementKind::ComboBox { .. }
                | ElementKind::SelectableList { .. }
                | ElementKind::ListBox { .. }
                | ElementKind::TreeView { .. } => {
                    return Some(PointerShape::Hand);
                }
                ElementKind::InputText { .. } => {
                    return Some(PointerShape::Text);
                }
                ElementKind::InputNumber { .. } => {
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

unsafe extern "system" fn demo_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            // Обработка WM_SETCURSOR: гарантирует, что курсор мыши
            // всегда возвращается в дефолтное состояние или в нужный вид (Hand, Text, SizeAll и т.д.)
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DemoShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
                let mut pt = windows::Win32::Foundation::POINT::default();
                let mut wnd_rect = RECT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                    let _ = GetWindowRect(hwnd, &mut wnd_rect);
                }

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
        WM_LBUTTONDOWN => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DemoShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                let tree_lock = shared.tree.lock();
                let layouts_lock = shared.layouts.lock();

                if let Some(tree) = &*tree_lock {
                    match hit_test(tree, &layouts_lock, x, y) {
                        Some(ClickAction::Button(handler)) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&handler, &json!({}));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::ToggleCheckbox(handler)) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&handler, &json!({}));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::RadioButtonSelect { on_select }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_select, &json!({}));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::ComboBoxToggle { on_toggle }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_toggle, &json!({}));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::ComboBoxItemSelect { on_select, index }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_select, &json!(index));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::SelectableItemSelect { on_select, index }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_select, &json!(index));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::ListBoxItemSelect { on_select, index }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_select, &json!(index));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::InputNumberStep { on_change, new_val }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_change, &json!(new_val));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::InputTextFocus { on_change }) => {
                            if let Some(ch) = on_change {
                                let engine = shared.script_engine.lock();
                                let _ = engine.trigger_event(&ch, &json!("TypedText"));
                                unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                            }
                        }
                        Some(ClickAction::TreeViewToggle { on_toggle, node_id }) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_toggle, &json!(node_id));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::ColorPickerToggle(handler)) => {
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&handler, &json!({}));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                        Some(ClickAction::ColorPickerSVStart { on_change, h, sv_x, sv_y, sv_w, sv_h, s, v }) => {
                            let mut drag = shared.drag.lock();
                            drag.active = Some(ActiveDrag::ColorPickerSV { on_change: on_change.clone(), h, sv_x, sv_y, sv_w, sv_h });
                            drop(drag);

                            let new_c = Color::from_hsv(h, s, v);
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_change, &json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }));
                            unsafe {
                                SetCapture(hwnd);
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            };
                        }
                        Some(ClickAction::ColorPickerHueStart { on_change, s, v, hue_y, hue_h, h }) => {
                            let mut drag = shared.drag.lock();
                            drag.active = Some(ActiveDrag::ColorPickerHue { on_change: on_change.clone(), s, v, hue_y, hue_h });
                            drop(drag);

                            let new_c = Color::from_hsv(h, s, v);
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_change, &json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }));
                            unsafe {
                                SetCapture(hwnd);
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            };
                        }
                        Some(ClickAction::PopupDragStart { on_move }) => {
                            let mut drag = shared.drag.lock();
                            drag.active = Some(ActiveDrag::GenericPopup { on_move_event: on_move });
                            drag.last_mouse_x = x;
                            drag.last_mouse_y = y;
                            unsafe { SetCapture(hwnd) };
                        }
                        Some(ClickAction::SliderStart { node_id, on_change, min, max, val }) => {
                            let mut drag = shared.drag.lock();
                            drag.active = Some(ActiveDrag::Slider { node_id, on_change: on_change.clone(), min, max });
                            drop(drag);

                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_change, &json!(val));
                            unsafe {
                                SetCapture(hwnd);
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            };
                        }
                        Some(ClickAction::DraggableWindow) => {
                            let mut drag = shared.drag.lock();
                            drag.active = Some(ActiveDrag::Window);
                            drag.last_mouse_x = x;
                            drag.last_mouse_y = y;
                            unsafe { SetCapture(hwnd) };
                        }
                        None => {}
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DemoShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
                let x = (lparam.0 & 0xFFFF) as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;

                let mut drag = shared.drag.lock();
                match &drag.active {
                    Some(ActiveDrag::Window) => {
                        let dx = x - drag.last_mouse_x;
                        let dy = y - drag.last_mouse_y;

                        drag.last_mouse_x = x;
                        drag.last_mouse_y = y;
                        drop(drag);

                        let engine = shared.script_engine.lock();
                        let _ = engine.trigger_event("move_window", &json!({ "dx": dx, "dy": dy }));
                        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                    }
                    Some(ActiveDrag::GenericPopup { on_move_event }) => {
                        let dx = x - drag.last_mouse_x;
                        let dy = y - drag.last_mouse_y;
                        let event = on_move_event.clone();

                        drag.last_mouse_x = x;
                        drag.last_mouse_y = y;
                        drop(drag);

                        let engine = shared.script_engine.lock();
                        let _ = engine.trigger_event(&event, &json!({ "dx": dx, "dy": dy }));
                        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                    }
                    Some(ActiveDrag::Slider { node_id, on_change, min, max }) => {
                        let on_change = on_change.clone();
                        let min = *min;
                        let max = *max;
                        let node_id = node_id.clone();
                        drop(drag);

                        let layouts_lock = shared.layouts.lock();
                        if let Some(layout) = layouts_lock.get(&node_id) {
                            let ratio = ((x - layout.x) / layout.width.max(1.0)).clamp(0.0, 1.0);
                            let val = min + ratio * (max - min);
                            let engine = shared.script_engine.lock();
                            let _ = engine.trigger_event(&on_change, &json!(val));
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                        }
                    }
                    Some(ActiveDrag::ColorPickerSV { on_change, h, sv_x, sv_y, sv_w, sv_h }) => {
                        let h = *h;
                        let s = ((x - sv_x) / sv_w).clamp(0.0, 1.0);
                        let v = (1.0 - (y - sv_y) / sv_h).clamp(0.0, 1.0);
                        let on_change = on_change.clone();
                        drop(drag);

                        let new_c = Color::from_hsv(h, s, v);
                        let engine = shared.script_engine.lock();
                        let _ = engine.trigger_event(&on_change, &json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }));
                        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                    }
                    Some(ActiveDrag::ColorPickerHue { on_change, s, v, hue_y, hue_h }) => {
                        let s = *s;
                        let v = *v;
                        let h = (((y - hue_y) / hue_h).clamp(0.0, 1.0) * 360.0).min(359.9);
                        let on_change = on_change.clone();
                        drop(drag);

                        let new_c = Color::from_hsv(h, s, v);
                        let engine = shared.script_engine.lock();
                        let _ = engine.trigger_event(&on_change, &json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }));
                        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); };
                    }
                    None => {}
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DemoShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
                let mut drag = shared.drag.lock();
                if drag.active.is_some() {
                    drag.active = None;
                    unsafe { let _ = ReleaseCapture(); };
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const DemoShared;
            if !state_ptr.is_null() {
                let shared = unsafe { &*state_ptr };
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

                        let brush = CreateSolidBrush(COLORREF(0x00161413)); // Graphite Canvas (0x00BBGGRR)
                        FillRect(mem_dc, &client_rect, brush);
                        let _ = DeleteObject(HGDIOBJ(brush.0));

                        {
                            let tree_lock = shared.tree.lock();
                            let layouts_lock = shared.layouts.lock();
                            if let Some(tree) = &*tree_lock {
                                shared.renderer.render_tree(mem_dc, &shared.assets, tree, &layouts_lock);
                            }
                        }

                        let _ = BitBlt(hdc, 0, 0, width, height, Some(mem_dc), 0, 0, SRCCOPY);

                        SelectObject(mem_dc, old_bmp);
                        let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
                        let _ = DeleteDC(mem_dc);
                    }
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
    println!("=== Standalone ImGui Demo Menu (Self-Contained in crates/lua-gui) ===");

    let crate_root = resolve_crate_root();
    let display_path = std::fs::canonicalize(&crate_root).unwrap_or(crate_root.clone());
    println!("Crate root directory: {:?}", display_path);

    let assets = AssetManager::new();
    assets.add_search_dir(crate_root.clone());
    assets.add_search_dir(crate_root.join("assets"));

    let custom_registry = CustomElementRegistry::new();
    custom_registry.register("fps_meter", FpsBadgeRenderer);

    let script_engine = ScriptEngine::with_assets_and_custom(assets.clone(), custom_registry.clone())?;

    script_engine.register_command("calibrate_recoil", |_| {
        println!("[Rust Core] Native command 'calibrate_recoil' executed!");
        Ok(json!({ "status": "ok" }))
    });

    let main_entrypoint = assets.load_text("scripts/main.lua")
        .expect("Не удалось загрузить scripts/main.lua из crates/lua-gui/scripts!");
    script_engine.load_script(&main_entrypoint)?;
    println!("[Engine] Точка входа 'scripts/main.lua' успешно загружена!");

    let renderer = Win32GdiRenderer::with_custom_registry(custom_registry);

    let shared = Arc::new(DemoShared {
        tree: Mutex::new(None),
        layouts: Mutex::new(HashMap::new()),
        renderer,
        assets: assets.clone(),
        script_engine: Mutex::new(script_engine),
        drag: Mutex::new(DragState {
            active: None,
            last_mouse_x: 0.0,
            last_mouse_y: 0.0,
        }),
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
            w!("Lua GUI - Advanced ImGui Native Controls Demo"),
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

    let shared_worker = shared.clone();
    let raw_hwnd = hwnd.0 as usize;

    thread::spawn(move || {
        let hwnd_local = HWND(raw_hwnd as *mut core::ffi::c_void);
        let mut layout_engine = LayoutEngine::new();

        while shared_worker.running.load(Ordering::Relaxed) {
            let mut client_rect = RECT::default();
            unsafe {
                let _ = GetClientRect(hwnd_local, &mut client_rect);
            }
            let w = (client_rect.right - client_rect.left).max(100) as f32;
            let h = (client_rect.bottom - client_rect.top).max(100) as f32;

            let engine = shared_worker.script_engine.lock();
            if let Ok(tree) = engine.render_tree(&json!({})) {
                drop(engine);
                let _ = layout_engine.compute(&tree, w, h);
                *shared_worker.layouts.lock() = layout_engine.layouts().clone();
                *shared_worker.tree.lock() = Some(tree);

                unsafe {
                    let _ = InvalidateRect(Some(hwnd_local), None, false);
                }
            } else {
                drop(engine);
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
