use crate::pointer::PointerShape;
use crate::tree::{Color, ComputedLayout, ElementKind, UiNode};
use serde_json::json;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum ActiveDrag {
    Window,
    GenericPopup { on_move_event: String },
    Slider { node_id: String, on_change: String, min: f32, max: f32 },
    ColorPickerSV { on_change: String, h: f32, sv_x: f32, sv_y: f32, sv_w: f32, sv_h: f32 },
    ColorPickerHue { on_change: String, s: f32, v: f32, hue_y: f32, hue_h: f32 },
}

#[derive(Debug, Clone)]
pub enum UiAction {
    TriggerEvent { event: String, payload: serde_json::Value },
    StartDrag(ActiveDrag),
    CaptureMouse,
    ReleaseMouse,
    Repaint,
}

#[derive(Debug, Default)]
pub struct InputState {
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub active_drag: Option<ActiveDrag>,
    pub focused_node: Option<String>,
}

impl InputState {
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

        if let Some(action) = hit_test(root, layouts, x, y) {
            match action {
                HitAction::Button(handler) => {
                    actions.push(UiAction::TriggerEvent {
                        event: handler,
                        payload: json!({}),
                    });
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
                HitAction::InputTextFocus { on_change, node_id } => {
                    self.focused_node = Some(node_id);
                    if let Some(ch) = on_change {
                        actions.push(UiAction::TriggerEvent {
                            event: ch,
                            payload: json!("TypedText"),
                        });
                    }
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
                    self.active_drag = Some(drag.clone());
                    let new_c = Color::from_hsv(h, s, v);
                    actions.push(UiAction::StartDrag(drag));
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
                    self.active_drag = Some(drag.clone());
                    let new_c = Color::from_hsv(h, s, v);
                    actions.push(UiAction::StartDrag(drag));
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
                    self.active_drag = Some(drag.clone());
                    actions.push(UiAction::StartDrag(drag));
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
                    self.active_drag = Some(drag.clone());
                    actions.push(UiAction::StartDrag(drag));
                    actions.push(UiAction::CaptureMouse);
                }
                HitAction::DraggableWindow => {
                    let drag = ActiveDrag::Window;
                    self.active_drag = Some(drag.clone());
                    actions.push(UiAction::StartDrag(drag));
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
        if let Some(drag) = &self.active_drag {
            match drag {
                ActiveDrag::Window => {
                    actions.push(UiAction::TriggerEvent {
                        event: "move_window".to_string(),
                        payload: json!({ "dx": dx, "dy": dy }),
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
        if self.active_drag.is_some() {
            self.active_drag = None;
            actions.push(UiAction::ReleaseMouse);
        }
        actions
    }

    pub fn resolve_cursor(
        &self,
        root: &UiNode,
        layouts: &HashMap<String, ComputedLayout>,
        mx: f32,
        my: f32,
    ) -> PointerShape {
        hit_test_cursor(root, layouts, mx, my).unwrap_or(PointerShape::Default)
    }
}

pub enum HitAction {
    Button(String),
    ToggleCheckbox(String),
    RadioButtonSelect(String),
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
    InputTextFocus { on_change: Option<String>, node_id: String },
    TreeViewToggle { on_toggle: String, node_id: String },
    DraggableWindow,
}

pub fn hit_test(
    root: &UiNode,
    layouts: &HashMap<String, ComputedLayout>,
    mx: f32,
    my: f32,
) -> Option<HitAction> {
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
) -> Option<HitAction> {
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

                    if mx >= sv_x && mx <= sv_x + sv_w && my >= sv_y && my <= sv_y + sv_h {
                        let new_s = ((mx - sv_x) / sv_w).clamp(0.0, 1.0);
                        let new_v = (1.0 - (my - sv_y) / sv_h).clamp(0.0, 1.0);
                        return Some(HitAction::ColorPickerSVStart {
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

                    let hue_x = px + 184.0;
                    let hue_w = 28.0;
                    if mx >= hue_x && mx <= hue_x + hue_w && my >= sv_y && my <= sv_y + sv_h {
                        let new_h = (((my - sv_y) / sv_h).clamp(0.0, 1.0) * 360.0).min(359.9);
                        return Some(HitAction::ColorPickerHueStart {
                            on_change: change_fn.clone(),
                            s,
                            v,
                            hue_y: sv_y,
                            hue_h: sv_h,
                            h: new_h,
                        });
                    }

                    if popup.draggable {
                        let move_event = popup.on_move.clone().unwrap_or_else(|| "move_color_picker".to_string());
                        return Some(HitAction::PopupDragStart { on_move: move_event });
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
                        return Some(HitAction::ComboBoxItemSelect {
                            on_select: sel_fn.clone(),
                            index: clicked_idx + 1,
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
                        return Some(HitAction::PopupDragStart { on_move: move_event });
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
) -> Option<HitAction> {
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
                    return Some(HitAction::Button(handler.clone()));
                }
                ElementKind::Checkbox { on_change: Some(handler), .. } => {
                    return Some(HitAction::ToggleCheckbox(handler.clone()));
                }
                ElementKind::RadioButton { on_select: Some(handler), .. } => {
                    return Some(HitAction::RadioButtonSelect(handler.clone()));
                }
                ElementKind::Slider { min, max, on_change: Some(handler), .. } => {
                    let ratio = ((mx - layout.x) / layout.width.max(1.0)).clamp(0.0, 1.0);
                    let val = min + ratio * (max - min);
                    return Some(HitAction::SliderStart {
                        node_id: node.id.clone(),
                        on_change: handler.clone(),
                        min: *min,
                        max: *max,
                        val,
                    });
                }
                ElementKind::ColorPicker { on_toggle: Some(handler), .. } => {
                    return Some(HitAction::ColorPickerToggle(handler.clone()));
                }
                ElementKind::ComboBox { on_toggle: Some(handler), .. } => {
                    return Some(HitAction::ComboBoxToggle { on_toggle: handler.clone() });
                }
                ElementKind::SelectableList { items, on_select: Some(handler), .. } => {
                    let item_h = 22.0;
                    let clicked_idx = ((my - layout.y) / item_h).floor() as usize;
                    if clicked_idx < items.len() {
                        return Some(HitAction::SelectableItemSelect {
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
                            return Some(HitAction::ListBoxItemSelect {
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
                        return Some(HitAction::InputNumberStep { on_change: handler.clone(), new_val: new_v });
                    } else if mx >= right - btn_w && mx <= right {
                        let mut new_v = value + step;
                        if let Some(m) = max { new_v = new_v.min(*m); }
                        return Some(HitAction::InputNumberStep { on_change: handler.clone(), new_val: new_v });
                    }
                }
                ElementKind::InputText { on_change, .. } => {
                    return Some(HitAction::InputTextFocus {
                        on_change: on_change.clone(),
                        node_id: node.id.clone(),
                    });
                }
                ElementKind::TreeView { items, on_toggle: Some(handler), .. } => {
                    let mut curr_y = layout.y;
                    if let Some(node_id) = hit_test_tree_view(items, layout.x, &mut curr_y, layout.width, mx, my) {
                        return Some(HitAction::TreeViewToggle { on_toggle: handler.clone(), node_id });
                    }
                }
                _ => {}
            }

            if node.draggable {
                return Some(HitAction::DraggableWindow);
            }
        }
    }
    None
}

fn hit_test_tree_view(
    items: &[crate::tree::TreeNodeItem],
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

pub fn hit_test_cursor(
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
