use crate::draw_list::{DrawList, Rect, Vec2};
use crate::tree::{Color, ComputedLayout, ElementKind, TreeNodeItem, UiNode};
use std::collections::HashMap;

/// Построитель DrawList из дерева UiNode и рассчитанных Taffy лейаутов
pub struct DrawListBuilder;

impl DrawListBuilder {
    pub fn build(root: &UiNode, layouts: &HashMap<String, ComputedLayout>) -> DrawList {
        let mut draw_list = DrawList::new();
        // Проход 1: основные элементы интерфейса
        Self::build_node(root, layouts, &mut draw_list);
        // Проход 2: Topmost Z-Index всплывающие элементы (ColorPicker, ComboBox dropdown, Tooltip)
        Self::build_popups_topmost(root, layouts, &mut draw_list);
        draw_list
    }

    fn build_node(node: &UiNode, layouts: &HashMap<String, ComputedLayout>, dl: &mut DrawList) {
        if let Some(layout) = layouts.get(&node.id) {
            let rect = Rect::new(layout.x, layout.y, layout.width, layout.height);
            let radius = node.style.border_radius;

            // 1. Фон и бордер ноды
            if node.style.background_color.is_some() || node.style.border_color.is_some() {
                dl.add_rect(
                    rect,
                    radius,
                    node.style.background_color.clone(),
                    node.style.border_color.clone(),
                    node.style.border_width,
                );
            }

            // 2. Виджеты
            match &node.kind {
                ElementKind::Text {
                    text,
                    font_size,
                    color,
                    font,
                    stroke,
                } => {
                    dl.add_text(
                        text,
                        rect,
                        font.clone().or(node.style.font_family.clone()),
                        *font_size,
                        color.clone(),
                        stroke.clone().or(node.style.text_stroke.clone()),
                        false,
                        false,
                    );
                }
                ElementKind::Button { label, font, .. } => {
                    dl.add_text(
                        label,
                        rect,
                        font.clone().or(node.style.font_family.clone()),
                        13.0,
                        Color::WHITE,
                        node.style.text_stroke.clone(),
                        true,
                        true,
                    );
                }
                ElementKind::Checkbox { label, checked, .. } => {
                    let box_size = 18.0;
                    let box_top = rect.y + (rect.height - box_size) / 2.0;
                    let check_color = if *checked {
                        Color::rgba(0.941, 0.443, 0.522, 1.0)
                    } else {
                        Color::rgba(0.13, 0.14, 0.16, 1.0)
                    };
                    dl.add_rect(
                        Rect::new(rect.x, box_top, box_size, box_size),
                        3.0,
                        Some(check_color),
                        Some(Color::rgba(0.24, 0.25, 0.29, 1.0)),
                        1.0,
                    );

                    if *checked {
                        dl.add_text(
                            "X",
                            Rect::new(rect.x, box_top, box_size, box_size),
                            None,
                            11.0,
                            Color::WHITE,
                            None,
                            true,
                            true,
                        );
                    }

                    let label_rect = Rect::new(
                        rect.x + box_size + 8.0,
                        rect.y,
                        rect.width - box_size - 8.0,
                        rect.height,
                    );
                    dl.add_text(
                        label,
                        label_rect,
                        node.style.font_family.clone(),
                        13.0,
                        Color::rgba(0.92, 0.92, 0.94, 1.0),
                        node.style.text_stroke.clone(),
                        false,
                        false,
                    );
                }
                ElementKind::RadioButton { label, selected, .. } => {
                    let circle_size = 16.0;
                    let circle_top = rect.y + (rect.height - circle_size) / 2.0;
                    let center = Vec2::new(rect.x + circle_size / 2.0, circle_top + circle_size / 2.0);

                    dl.add_circle(
                        center,
                        circle_size / 2.0,
                        Some(Color::rgba(0.13, 0.14, 0.16, 1.0)),
                        Some(Color::rgba(0.35, 0.36, 0.42, 1.0)),
                        1.0,
                    );

                    if *selected {
                        dl.add_circle(
                            center,
                            4.0,
                            Some(Color::rgba(0.941, 0.443, 0.522, 1.0)),
                            None,
                            0.0,
                        );
                    }

                    let label_rect = Rect::new(
                        rect.x + circle_size + 8.0,
                        rect.y,
                        rect.width - circle_size - 8.0,
                        rect.height,
                    );
                    dl.add_text(
                        label,
                        label_rect,
                        node.style.font_family.clone(),
                        13.0,
                        Color::rgba(0.92, 0.92, 0.94, 1.0),
                        node.style.text_stroke.clone(),
                        false,
                        false,
                    );
                }
                ElementKind::Slider { label, min, max, value, .. } => {
                    let header_text = format!("{}: {:.1}", label, value);
                    let label_rect = Rect::new(rect.x, rect.y, rect.width, 14.0);
                    dl.add_text(
                        header_text,
                        label_rect,
                        node.style.font_family.clone(),
                        11.0,
                        Color::rgba(0.85, 0.86, 0.89, 1.0),
                        None,
                        false,
                        false,
                    );

                    let track_top = rect.y + 16.0;
                    let track_height = 8.0;
                    dl.add_rect(
                        Rect::new(rect.x, track_top, rect.width, track_height),
                        4.0,
                        Some(Color::rgba(0.12, 0.13, 0.15, 1.0)),
                        Some(Color::rgba(0.20, 0.21, 0.25, 1.0)),
                        1.0,
                    );

                    let ratio = ((*value - *min) / (*max - *min).max(0.001)).clamp(0.0, 1.0);
                    let fill_w = (rect.width * ratio).max(6.0);
                    dl.add_rect(
                        Rect::new(rect.x, track_top, fill_w, track_height),
                        4.0,
                        Some(Color::rgba(0.941, 0.443, 0.522, 1.0)),
                        None,
                        0.0,
                    );
                }
                ElementKind::ColorPicker { label, color, .. } => {
                    let box_w = 32.0;
                    let box_h = 18.0;
                    let box_top = rect.y + (rect.height - box_h) / 2.0;
                    dl.add_rect(
                        Rect::new(rect.x, box_top, box_w, box_h),
                        3.0,
                        Some(color.clone()),
                        Some(Color::WHITE),
                        1.0,
                    );

                    let label_rect = Rect::new(rect.x + box_w + 8.0, rect.y, rect.width - box_w - 8.0, rect.height);
                    dl.add_text(
                        label,
                        label_rect,
                        node.style.font_family.clone(),
                        12.0,
                        Color::rgba(0.9, 0.9, 0.9, 1.0),
                        None,
                        false,
                        false,
                    );
                }
                ElementKind::ComboBox { label, items, selected_index, .. } => {
                    let selected_text = items.get(*selected_index).cloned().unwrap_or_else(|| "Select...".to_string());
                    dl.add_rect(
                        rect,
                        4.0,
                        Some(Color::rgba(0.14, 0.15, 0.18, 1.0)),
                        Some(Color::rgba(0.26, 0.28, 0.34, 1.0)),
                        1.0,
                    );

                    let arrow_rect = Rect::new(rect.x + rect.width - 20.0, rect.y, 16.0, rect.height);
                    dl.add_text("v", arrow_rect, None, 10.0, Color::rgba(0.7, 0.72, 0.78, 1.0), None, true, false);

                    let val_rect = Rect::new(rect.x + 8.0, rect.y, rect.width - 32.0, rect.height);
                    let display_val = if label.is_empty() {
                        selected_text
                    } else {
                        format!("{}: {}", label, selected_text)
                    };
                    dl.add_text(display_val, val_rect, None, 12.0, Color::rgba(0.95, 0.95, 0.96, 1.0), None, false, false);
                }
                ElementKind::SelectableList { items, selected_index, .. } => {
                    let item_h = 22.0;
                    for (i, item) in items.iter().enumerate() {
                        let iy = rect.y + i as f32 * item_h;
                        let is_sel = selected_index.map_or(false, |idx| idx == i);
                        let bg = if is_sel {
                            Some(Color::rgba(0.941, 0.443, 0.522, 0.35))
                        } else if i % 2 == 0 {
                            Some(Color::rgba(0.12, 0.13, 0.15, 1.0))
                        } else {
                            Some(Color::rgba(0.10, 0.10, 0.12, 1.0))
                        };
                        dl.add_rect(Rect::new(rect.x, iy, rect.width, item_h), 2.0, bg, None, 0.0);
                        let text_rect = Rect::new(rect.x + 6.0, iy, rect.width - 12.0, item_h);
                        let col = if is_sel { Color::rgba(0.98, 0.75, 0.80, 1.0) } else { Color::rgba(0.85, 0.85, 0.88, 1.0) };
                        dl.add_text(item, text_rect, None, 11.5, col, None, false, is_sel);
                    }
                }
                ElementKind::ListBox { label, items, selected_index, visible_items, .. } => {
                    let title_rect = Rect::new(rect.x, rect.y, rect.width, 16.0);
                    dl.add_text(label, title_rect, None, 11.0, Color::rgba(0.85, 0.85, 0.88, 1.0), None, false, false);

                    let box_top = rect.y + 18.0;
                    let item_h = 22.0;
                    let box_h = *visible_items as f32 * item_h;
                    dl.add_rect(
                        Rect::new(rect.x, box_top, rect.width, box_h),
                        4.0,
                        Some(Color::rgba(0.11, 0.115, 0.14, 1.0)),
                        Some(Color::rgba(0.24, 0.26, 0.32, 1.0)),
                        1.0,
                    );

                    for (i, item) in items.iter().take(*visible_items).enumerate() {
                        let iy = box_top + i as f32 * item_h;
                        let is_sel = selected_index.map_or(false, |idx| idx == i);
                        if is_sel {
                            dl.add_rect(
                                Rect::new(rect.x + 2.0, iy + 1.0, rect.width - 4.0, item_h - 2.0),
                                2.0,
                                Some(Color::rgba(0.941, 0.443, 0.522, 0.4)),
                                None,
                                0.0,
                            );
                        }
                        let text_rect = Rect::new(rect.x + 8.0, iy, rect.width - 16.0, item_h);
                        let col = if is_sel { Color::rgba(0.98, 0.75, 0.80, 1.0) } else { Color::rgba(0.86, 0.86, 0.89, 1.0) };
                        dl.add_text(item, text_rect, None, 11.5, col, None, false, is_sel);
                    }
                }
                ElementKind::InputText { label, value, placeholder, is_focused, .. } => {
                    let border_c = if *is_focused {
                        Color::rgba(0.941, 0.443, 0.522, 1.0)
                    } else {
                        Color::rgba(0.25, 0.27, 0.32, 1.0)
                    };
                    dl.add_rect(rect, 4.0, Some(Color::rgba(0.12, 0.13, 0.15, 1.0)), Some(border_c), 1.0);

                    let text_rect = Rect::new(rect.x + 8.0, rect.y, rect.width - 16.0, rect.height);
                    if value.is_empty() {
                        let ph = if label.is_empty() { placeholder.clone() } else { format!("{}: {}", label, placeholder) };
                        dl.add_text(ph, text_rect, None, 12.0, Color::rgba(0.45, 0.46, 0.52, 1.0), None, false, false);
                    } else {
                        let txt = if label.is_empty() { value.clone() } else { format!("{}: {}", label, value) };
                        dl.add_text(txt, text_rect, None, 12.0, Color::rgba(0.95, 0.95, 0.96, 1.0), None, false, false);
                    }
                }
                ElementKind::InputNumber { label, value, format, .. } => {
                    dl.add_rect(rect, 4.0, Some(Color::rgba(0.12, 0.13, 0.15, 1.0)), Some(Color::rgba(0.25, 0.27, 0.32, 1.0)), 1.0);

                    let btn_w = 20.0;
                    let minus_rect = Rect::new(rect.x + rect.width - btn_w * 2.0, rect.y, btn_w, rect.height);
                    dl.add_text("-", minus_rect, None, 13.0, Color::rgba(0.7, 0.72, 0.78, 1.0), None, true, true);

                    let plus_rect = Rect::new(rect.x + rect.width - btn_w, rect.y, btn_w, rect.height);
                    dl.add_text("+", plus_rect, None, 13.0, Color::rgba(0.7, 0.72, 0.78, 1.0), None, true, true);

                    let val_str = if format.contains("%.") { format!("{:.2}", value) } else { format!("{:.0}", value) };
                    let text_rect = Rect::new(rect.x + 8.0, rect.y, rect.width - btn_w * 2.0 - 4.0, rect.height);
                    let display_val = if label.is_empty() { val_str } else { format!("{}: {}", label, val_str) };
                    dl.add_text(display_val, text_rect, None, 12.0, Color::rgba(0.95, 0.95, 0.96, 1.0), None, false, false);
                }
                ElementKind::Separator { label } => {
                    let line_y = rect.y + rect.height / 2.0;
                    if let Some(lbl) = label {
                        let text_rect = Rect::new(rect.x + 4.0, rect.y, rect.width - 8.0, rect.height);
                        dl.add_text(lbl, text_rect, None, 11.0, Color::rgba(0.941, 0.443, 0.522, 1.0), None, false, true);
                    } else {
                        dl.add_line(
                            Vec2::new(rect.x, line_y),
                            Vec2::new(rect.x + rect.width, line_y),
                            Color::rgba(0.22, 0.23, 0.27, 1.0),
                            1.0,
                        );
                    }
                }
                ElementKind::TreeView { items, .. } => {
                    let mut curr_y = rect.y;
                    Self::build_tree_view_items(items, rect.x, &mut curr_y, rect.width, 0, dl);
                }
                ElementKind::Table { headers, rows } => {
                    let col_w = rect.width / headers.len().max(1) as f32;
                    let mut curr_y = rect.y;

                    dl.add_rect(
                        Rect::new(rect.x, curr_y, rect.width, 22.0),
                        3.0,
                        Some(Color::rgba(0.14, 0.15, 0.17, 1.0)),
                        Some(Color::rgba(0.22, 0.23, 0.27, 1.0)),
                        1.0,
                    );

                    for (i, h) in headers.iter().enumerate() {
                        let cell_rect = Rect::new(rect.x + i as f32 * col_w, curr_y, col_w, 22.0);
                        dl.add_text(h, cell_rect, None, 11.0, Color::rgba(0.95, 0.50, 0.58, 1.0), None, true, true);
                    }
                    curr_y += 24.0;

                    for (row_idx, row) in rows.iter().enumerate() {
                        let bg = if row_idx % 2 == 0 { Color::rgba(0.11, 0.115, 0.13, 1.0) } else { Color::rgba(0.09, 0.095, 0.11, 1.0) };
                        dl.add_rect(Rect::new(rect.x, curr_y, rect.width, 20.0), 0.0, Some(bg), None, 0.0);

                        for (i, cell) in row.iter().enumerate() {
                            let cell_rect = Rect::new(rect.x + i as f32 * col_w + 4.0, curr_y, col_w - 8.0, 20.0);
                            dl.add_text(cell, cell_rect, None, 11.0, Color::WHITE, None, false, false);
                        }
                        curr_y += 21.0;
                    }
                }
                ElementKind::Custom { type_name, payload, .. } => {
                    dl.push(crate::draw_list::DrawCmd::Custom {
                        layout: rect,
                        type_name: type_name.clone(),
                        payload: payload.clone(),
                    });
                }
                _ => {}
            }
        }

        for child in &node.children {
            Self::build_node(child, layouts, dl);
        }
    }

    fn build_tree_view_items(
        items: &[TreeNodeItem],
        base_x: f32,
        curr_y: &mut f32,
        width: f32,
        depth: usize,
        dl: &mut DrawList,
    ) {
        let item_h = 22.0;
        let indent = depth as f32 * 14.0;

        for item in items {
            let iy = *curr_y;
            let has_children = !item.children.is_empty();

            if item.is_selected {
                dl.add_rect(
                    Rect::new(base_x + indent, iy, width - indent, item_h),
                    2.0,
                    Some(Color::rgba(0.941, 0.443, 0.522, 0.35)),
                    None,
                    0.0,
                );
            }

            let arrow_icon = if has_children {
                if item.is_expanded { "v " } else { "> " }
            } else {
                "• "
            };

            let label_rect = Rect::new(base_x + indent + 4.0, iy, width - indent - 4.0, item_h);
            let text_to_draw = format!("{}{}", arrow_icon, item.label);
            let color = if item.is_selected { Color::rgba(0.98, 0.75, 0.80, 1.0) } else { Color::rgba(0.88, 0.88, 0.91, 1.0) };

            dl.add_text(text_to_draw, label_rect, None, 11.5, color, None, false, item.is_selected);
            *curr_y += item_h;

            if item.is_expanded && has_children {
                Self::build_tree_view_items(&item.children, base_x, curr_y, width, depth + 1, dl);
            }
        }
    }

    fn build_popups_topmost(node: &UiNode, layouts: &HashMap<String, ComputedLayout>, dl: &mut DrawList) {
        if let Some(layout) = layouts.get(&node.id) {
            match &node.kind {
                ElementKind::ComboBox { items, selected_index, is_open: true, .. } => {
                    let px = layout.x;
                    let py = layout.y + layout.height + 2.0;
                    let pw = layout.width;
                    let item_h = 24.0;
                    let ph = (items.len() as f32 * item_h + 4.0).max(item_h + 4.0);

                    dl.add_rect(
                        Rect::new(px, py, pw, ph),
                        4.0,
                        Some(Color::rgba(0.12, 0.13, 0.16, 1.0)),
                        Some(Color::rgba(0.28, 0.30, 0.36, 1.0)),
                        1.0,
                    );

                    for (i, item) in items.iter().enumerate() {
                        let iy = py + 2.0 + i as f32 * item_h;
                        let is_sel = i == *selected_index;
                        if is_sel {
                            dl.add_rect(
                                Rect::new(px + 2.0, iy, pw - 4.0, item_h),
                                2.0,
                                Some(Color::rgba(0.941, 0.443, 0.522, 0.35)),
                                None,
                                0.0,
                            );
                        }
                        let text_rect = Rect::new(px + 8.0, iy, pw - 16.0, item_h);
                        let col = if is_sel { Color::rgba(0.96, 0.70, 0.75, 1.0) } else { Color::rgba(0.88, 0.88, 0.90, 1.0) };
                        dl.add_text(item, text_rect, None, 12.0, col, None, false, is_sel);
                    }
                }
                ElementKind::Tooltip { text, is_visible: true } => {
                    let px = layout.x;
                    let py = layout.y - 28.0;
                    let pw = layout.width.max(60.0);
                    let ph = 24.0;
                    dl.add_rect(
                        Rect::new(px, py, pw, ph),
                        4.0,
                        Some(Color::rgba(0.08, 0.08, 0.10, 0.95)),
                        Some(Color::rgba(0.35, 0.36, 0.42, 1.0)),
                        1.0,
                    );
                    let text_rect = Rect::new(px + 6.0, py, pw - 12.0, ph);
                    dl.add_text(text, text_rect, None, 11.0, Color::rgba(0.95, 0.95, 0.96, 1.0), None, true, false);
                }
                ElementKind::Popup(cfg) if cfg.is_open => {
                    let px = cfg.x.unwrap_or(layout.x);
                    let py = cfg.y.unwrap_or(layout.y + layout.height + 4.0);
                    dl.add_rect(
                        Rect::new(px, py, cfg.width, cfg.height),
                        6.0,
                        Some(Color::rgba(0.09, 0.095, 0.11, 1.0)),
                        Some(Color::rgba(0.24, 0.25, 0.30, 1.0)),
                        1.5,
                    );
                    if let Some(title) = &cfg.title {
                        let header_rect = Rect::new(px + 12.0, py + 8.0, cfg.width - 24.0, 18.0);
                        dl.add_text(title, header_rect, None, 13.0, Color::rgba(0.95, 0.50, 0.58, 1.0), None, false, true);
                    }
                }
                _ => {}
            }
        }

        for child in &node.children {
            Self::build_popups_topmost(child, layouts, dl);
        }
    }
}
