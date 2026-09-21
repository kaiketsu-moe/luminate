use crate::core::geom::{ComputedLayout, ResizeEdge};
use crate::core::Color;
use crate::input::drag::{ActiveDrag, DragManager};
use crate::input::hit_test::{hit_test, hit_test_cursor, HitAction};
use crate::input::pointer::PointerShape;
use crate::tree::node::UiNode;
use serde_json::json;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum UiAction {
    TriggerEvent { event: String, payload: serde_json::Value },
    CaptureMouse,
    ReleaseMouse,
    Repaint,
}

#[derive(Debug, Clone, Default)]
pub struct TextFocusState {
    pub node_id: String,
    pub text: String,
    pub cursor_pos: usize,
    pub on_change: Option<String>,
}

#[derive(Debug, Default)]
pub struct InputContext {
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub drag: DragManager,
    pub focused_text: Option<TextFocusState>,
    pub last_cursor: Option<(f32, f32, PointerShape)>,
}

impl InputContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle_mouse_down(
        &mut self,
        x: f32,
        y: f32,
        root: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
    ) -> Vec<UiAction> {
        self.mouse_x = x;
        self.mouse_y = y;
        let mut actions = Vec::new();

        let hit = hit_test(root, layouts, x, y);

        // Если кликнули не в InputText, сбрасываем текстовый фокус
        if let Some(HitAction::InputTextFocus { .. }) = hit {
            // останется активным
        } else {
            self.focused_text = None;
        }

        if let Some(action) = hit {
            match action {
                HitAction::Button(handler) => {
                    actions.push(UiAction::TriggerEvent {
                        event: handler,
                        payload: json!({}),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::Custom { event, payload } => {
                    actions.push(UiAction::TriggerEvent { event, payload });
                    actions.push(UiAction::Repaint);
                }
                HitAction::ToggleCheckbox(handler) => {
                    actions.push(UiAction::TriggerEvent {
                        event: handler,
                        payload: json!({}),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::RadioButtonSelect(handler) => {
                    actions.push(UiAction::TriggerEvent {
                        event: handler,
                        payload: json!({}),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::ComboBoxToggle { on_toggle } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_toggle,
                        payload: json!({}),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::ComboBoxItemSelect { on_select, index } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_select,
                        payload: json!(index),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::SelectableItemSelect { on_select, index } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_select,
                        payload: json!(index),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::ListBoxItemSelect { on_select, index } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_select,
                        payload: json!(index),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::InputNumberStep { on_change, new_val } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_change,
                        payload: json!(new_val),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::InputTextFocus { on_change, node_id, initial_text } => {
                    let len = initial_text.chars().count();
                    self.focused_text = Some(TextFocusState {
                        node_id,
                        text: initial_text,
                        cursor_pos: len,
                        on_change,
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::TreeViewToggle { on_toggle, node_id } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_toggle,
                        payload: json!(node_id),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::ColorPickerToggle(handler) => {
                    actions.push(UiAction::TriggerEvent {
                        event: handler,
                        payload: json!({}),
                    });
                    actions.push(UiAction::Repaint);
                }
                HitAction::ColorPickerSVStart {
                    on_change,
                    h,
                    sv_x,
                    sv_y,
                    sv_w,
                    sv_h,
                    s,
                    v,
                } => {
                    let drag = ActiveDrag::ColorPickerSV {
                        on_change: on_change.clone(),
                        h,
                        sv_x,
                        sv_y,
                        sv_w,
                        sv_h,
                    };
                    self.drag.start(drag, x, y);
                    let new_c = Color::from_hsv(h, s, v);
                    actions.push(UiAction::TriggerEvent {
                        event: on_change,
                        payload: json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }),
                    });
                    actions.push(UiAction::CaptureMouse);
                    actions.push(UiAction::Repaint);
                }
                HitAction::ColorPickerHueStart {
                    on_change,
                    s,
                    v,
                    hue_y,
                    hue_h,
                    h,
                } => {
                    let drag = ActiveDrag::ColorPickerHue {
                        on_change: on_change.clone(),
                        s,
                        v,
                        hue_y,
                        hue_h,
                    };
                    self.drag.start(drag, x, y);
                    let new_c = Color::from_hsv(h, s, v);
                    actions.push(UiAction::TriggerEvent {
                        event: on_change,
                        payload: json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }),
                    });
                    actions.push(UiAction::CaptureMouse);
                    actions.push(UiAction::Repaint);
                }
                HitAction::SliderStart {
                    node_id,
                    on_change,
                    min,
                    max,
                    val,
                } => {
                    let drag = ActiveDrag::Slider {
                        node_id,
                        on_change: on_change.clone(),
                        min,
                        max,
                    };
                    self.drag.start(drag, x, y);
                    actions.push(UiAction::TriggerEvent {
                        event: on_change,
                        payload: json!(val),
                    });
                    actions.push(UiAction::CaptureMouse);
                    actions.push(UiAction::Repaint);
                }
                HitAction::PopupDragStart { on_move } => {
                    let drag = ActiveDrag::GenericPopup {
                        on_move_event: on_move,
                    };
                    self.drag.start(drag, x, y);
                    actions.push(UiAction::CaptureMouse);
                }
                HitAction::DraggableWindow => {
                    let drag = ActiveDrag::Window;
                    self.drag.start(drag, x, y);
                    actions.push(UiAction::CaptureMouse);
                }
                HitAction::ResizeStart {
                    node_id,
                    edge,
                    on_resize,
                    min_width,
                    min_height,
                    initial_layout,
                } => {
                    let drag = ActiveDrag::ResizeWindow {
                        node_id,
                        edge,
                        on_resize_event: on_resize,
                        min_width,
                        min_height,
                        initial_layout,
                        start_x: x,
                        start_y: y,
                    };
                    self.drag.start(drag, x, y);
                    actions.push(UiAction::CaptureMouse);
                }
            }
        }
        actions
    }

    pub fn handle_mouse_move(
        &mut self,
        x: f32,
        y: f32,
        layouts: &HashMap<String, ComputedLayout>,
    ) -> Vec<UiAction> {
        let dx = x - self.mouse_x;
        let dy = y - self.mouse_y;
        self.mouse_x = x;
        self.mouse_y = y;

        let mut actions = Vec::new();
        if let Some(drag) = &self.drag.active {
            match drag {
                ActiveDrag::Window => {
                    actions.push(UiAction::TriggerEvent {
                        event: "move_window".to_string(),
                        payload: json!({ "dx": dx, "dy": dy }),
                    });
                    actions.push(UiAction::Repaint);
                }
                ActiveDrag::ResizeWindow {
                    node_id,
                    edge,
                    on_resize_event,
                    min_width,
                    min_height,
                    initial_layout,
                    start_x,
                    start_y,
                } => {
                    let total_dx = x - *start_x;
                    let total_dy = y - *start_y;

                    let mut new_x = initial_layout.x;
                    let mut new_y = initial_layout.y;
                    let mut new_w = initial_layout.width;
                    let mut new_h = initial_layout.height;

                    match edge {
                        ResizeEdge::Right | ResizeEdge::TopRight | ResizeEdge::BottomRight => {
                            new_w = (initial_layout.width + total_dx).max(*min_width);
                        }
                        ResizeEdge::Left | ResizeEdge::TopLeft | ResizeEdge::BottomLeft => {
                            let raw_w = initial_layout.width - total_dx;
                            new_w = raw_w.max(*min_width);
                            new_x = initial_layout.x + (initial_layout.width - new_w);
                        }
                        _ => {}
                    }

                    match edge {
                        ResizeEdge::Bottom | ResizeEdge::BottomLeft | ResizeEdge::BottomRight => {
                            new_h = (initial_layout.height + total_dy).max(*min_height);
                        }
                        ResizeEdge::Top | ResizeEdge::TopLeft | ResizeEdge::TopRight => {
                            let raw_h = initial_layout.height - total_dy;
                            new_h = raw_h.max(*min_height);
                            new_y = initial_layout.y + (initial_layout.height - new_h);
                        }
                        _ => {}
                    }

                    actions.push(UiAction::TriggerEvent {
                        event: on_resize_event.clone(),
                        payload: json!({
                            "node_id": node_id,
                            "x": new_x,
                            "y": new_y,
                            "width": new_w,
                            "height": new_h,
                            "w": new_w,
                            "h": new_h,
                            "dx": total_dx,
                            "dy": total_dy,
                        }),
                    });
                    actions.push(UiAction::Repaint);
                }
                ActiveDrag::GenericPopup { on_move_event } => {
                    actions.push(UiAction::TriggerEvent {
                        event: on_move_event.clone(),
                        payload: json!({ "dx": dx, "dy": dy }),
                    });
                    actions.push(UiAction::Repaint);
                }
                ActiveDrag::Slider {
                    node_id,
                    on_change,
                    min,
                    max,
                } => {
                    if let Some(layout) = layouts.get(node_id) {
                        let ratio = ((x - layout.x) / layout.width.max(1.0)).clamp(0.0, 1.0);
                        let val = *min + ratio * (*max - *min);
                        actions.push(UiAction::TriggerEvent {
                            event: on_change.clone(),
                            payload: json!(val),
                        });
                        actions.push(UiAction::Repaint);
                    }
                }
                ActiveDrag::ColorPickerSV {
                    on_change,
                    h,
                    sv_x,
                    sv_y,
                    sv_w,
                    sv_h,
                } => {
                    let s = ((x - *sv_x) / *sv_w).clamp(0.0, 1.0);
                    let v = (1.0 - (y - *sv_y) / *sv_h).clamp(0.0, 1.0);
                    let new_c = Color::from_hsv(*h, s, v);
                    actions.push(UiAction::TriggerEvent {
                        event: on_change.clone(),
                        payload: json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }),
                    });
                    actions.push(UiAction::Repaint);
                }
                ActiveDrag::ColorPickerHue {
                    on_change,
                    s,
                    v,
                    hue_y,
                    hue_h,
                } => {
                    let h = (((y - *hue_y) / *hue_h).clamp(0.0, 1.0) * 360.0).min(359.9);
                    let new_c = Color::from_hsv(h, *s, *v);
                    actions.push(UiAction::TriggerEvent {
                        event: on_change.clone(),
                        payload: json!({ "r": new_c.r, "g": new_c.g, "b": new_c.b }),
                    });
                    actions.push(UiAction::Repaint);
                }
            }
        }
        actions
    }

    pub fn handle_mouse_up(&mut self) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if self.drag.is_dragging() {
            self.drag.stop();
            actions.push(UiAction::ReleaseMouse);
        }
        actions
    }

    /// Полноценный ввод символа клавиатуры (Keyboard Char input stack)
    pub fn handle_char(&mut self, c: char) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if let Some(focus) = &mut self.focused_text {
            if !c.is_control() {
                focus.text.insert(focus.cursor_pos, c);
                focus.cursor_pos += 1;
                if let Some(ev) = &focus.on_change {
                    actions.push(UiAction::TriggerEvent {
                        event: ev.clone(),
                        payload: json!(focus.text.clone()),
                    });
                }
                actions.push(UiAction::Repaint);
            }
        }
        actions
    }

    /// Клавиатурные команды управления (Backspace, Delete, Left, Right)
    pub fn handle_key_down(&mut self, vk_code: u32) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if let Some(focus) = &mut self.focused_text {
            const VK_BACK: u32 = 0x08;
            const VK_LEFT: u32 = 0x25;
            const VK_RIGHT: u32 = 0x27;
            const VK_DELETE: u32 = 0x2E;

            match vk_code {
                VK_BACK => {
                    if focus.cursor_pos > 0 {
                        focus.cursor_pos -= 1;
                        focus.text.remove(focus.cursor_pos);
                        if let Some(ev) = &focus.on_change {
                            actions.push(UiAction::TriggerEvent {
                                event: ev.clone(),
                                payload: json!(focus.text.clone()),
                            });
                        }
                        actions.push(UiAction::Repaint);
                    }
                }
                VK_DELETE => {
                    if focus.cursor_pos < focus.text.len() {
                        focus.text.remove(focus.cursor_pos);
                        if let Some(ev) = &focus.on_change {
                            actions.push(UiAction::TriggerEvent {
                                event: ev.clone(),
                                payload: json!(focus.text.clone()),
                            });
                        }
                        actions.push(UiAction::Repaint);
                    }
                }
                VK_LEFT => {
                    if focus.cursor_pos > 0 {
                        focus.cursor_pos -= 1;
                        actions.push(UiAction::Repaint);
                    }
                }
                VK_RIGHT => {
                    if focus.cursor_pos < focus.text.len() {
                        focus.cursor_pos += 1;
                        actions.push(UiAction::Repaint);
                    }
                }
                _ => {}
            }
        }
        actions
    }

    pub fn resolve_cursor(
        &mut self,
        root: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
        mx: f32,
        my: f32,
    ) -> PointerShape {
        if let Some((last_x, last_y, shape)) = self.last_cursor {
            if (last_x - mx).abs() < 0.25 && (last_y - my).abs() < 0.25 {
                return shape;
            }
        }
        let shape = hit_test_cursor(root, layouts, mx, my).unwrap_or(PointerShape::Default);
        self.last_cursor = Some((mx, my, shape));
        shape
    }
}
