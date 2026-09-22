use crate::core::geom::{ComputedLayout, ResizeEdge};
use crate::input::pointer::PointerShape;
use crate::tree::node::UiNode;
use crate::tree::widgets::ElementKind;
use std::collections::HashMap;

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
    InputTextFocus { on_change: Option<String>, node_id: String, initial_text: String },
    TreeViewToggle { on_toggle: String, node_id: String },
    DraggableWindow,
    Custom { event: String, payload: serde_json::Value },
    ResizeStart {
        node_id: String,
        edge: ResizeEdge,
        on_resize: String,
        min_width: f32,
        min_height: f32,
        initial_layout: ComputedLayout,
    },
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
    // 1. Всегда проверяем дочерние элементы в обратном порядке (сверху вниз по z-order)
    for child in node.children.iter().rev() {
        if let Some(res) = hit_test_node(child, layouts, mx, my) {
            return Some(res);
        }
    }

    // 2. Если ни один дочерний элемент не перехватил клик, проверяем сам узел
    if let Some(layout) = layouts.get(&node.id) {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            match &node.kind {
                ElementKind::Widget(w) => {
                    if let Some(action) = w.hit_test(node, layout, mx, my) {
                        return Some(action);
                    }
                }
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
                ElementKind::InputText { on_change, value, .. } => {
                    return Some(HitAction::InputTextFocus {
                        on_change: on_change.clone(),
                        node_id: node.id.clone(),
                        initial_text: value.clone(),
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

            if node.is_resizable() {
                if let Some(edge) = detect_resize_edge(layout, mx, my) {
                    return Some(HitAction::ResizeStart {
                        node_id: node.id.clone(),
                        edge,
                        on_resize: node.on_resize.clone().unwrap_or_else(|| "resize_window".to_string()),
                        min_width: node.min_width,
                        min_height: node.min_height,
                        initial_layout: *layout,
                    });
                }
            }

            if node.is_draggable() {
                return Some(HitAction::DraggableWindow);
            }
        }
    }
    None
}

/// Определение края или угла ресайза по координатам мыши
pub fn detect_resize_edge(layout: &ComputedLayout, mx: f32, my: f32) -> Option<ResizeEdge> {
    const GRIP: f32 = 8.0;
    const TOL: f32 = 4.0; // допуск снаружи рамки окна

    let min_x = layout.x - TOL;
    let max_x = layout.x + layout.width + TOL;
    let min_y = layout.y - TOL;
    let max_y = layout.y + layout.height + TOL;

    if mx < min_x || mx > max_x || my < min_y || my > max_y {
        return None;
    }

    let near_left = mx <= layout.x + GRIP;
    let near_right = mx >= layout.x + layout.width - GRIP;
    let near_top = my <= layout.y + GRIP;
    let near_bottom = my >= layout.y + layout.height - GRIP;

    if near_top && near_left {
        Some(ResizeEdge::TopLeft)
    } else if near_top && near_right {
        Some(ResizeEdge::TopRight)
    } else if near_bottom && near_left {
        Some(ResizeEdge::BottomLeft)
    } else if near_bottom && near_right {
        Some(ResizeEdge::BottomRight)
    } else if near_left {
        Some(ResizeEdge::Left)
    } else if near_right {
        Some(ResizeEdge::Right)
    } else if near_top {
        Some(ResizeEdge::Top)
    } else if near_bottom {
        Some(ResizeEdge::Bottom)
    } else {
        None
    }
}

fn hit_test_tree_view(
    items: &[crate::tree::widgets::TreeNodeItem],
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
    // 1. Всегда сначала проверяем дочерние элементы в обратном порядке (сверху вниз)
    for child in node.children.iter().rev() {
        if let Some(shape) = hit_test_cursor(child, layouts, mx, my) {
            return Some(shape);
        }
    }

    // 2. Если ни один дочерний узел не перехватил курсор, проверяем текущий узел
    if let Some(layout) = layouts.get(&node.id) {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            if let Some(explicit) = node.style.cursor {
                return Some(explicit);
            }

            match &node.kind {
                ElementKind::Widget(w) => {
                    if let Some(shape) = w.cursor(node, layout, mx, my) {
                        return Some(shape);
                    }
                }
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

            if node.is_resizable() {
                if let Some(edge) = detect_resize_edge(layout, mx, my) {
                    return Some(edge.to_pointer_shape());
                }
            }

            if node.is_draggable() {
                return Some(PointerShape::SizeAll);
            }
        }
    }
    None
}
