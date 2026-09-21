use crate::core::geom::ComputedLayout;
use crate::tree::node::{FlexDirection, NodeStyle, UiNode};
use crate::tree::widgets::{ElementKind, TreeNodeItem};
use std::collections::HashMap;
use taffy::prelude::*;

pub struct LayoutEngine {
    taffy: TaffyTree<()>,
    layouts: HashMap<String, ComputedLayout>,
}

unsafe impl Send for LayoutEngine {}
unsafe impl Sync for LayoutEngine {}

impl LayoutEngine {
    pub fn new() -> Self {
        Self {
            taffy: TaffyTree::new(),
            layouts: HashMap::new(),
        }
    }

    pub fn compute(&mut self, root: &UiNode, available_width: f32, available_height: f32) -> Result<(), taffy::TaffyError> {
        self.taffy.clear();
        self.layouts.clear();

        let root_node = self.build_taffy_node(root)?;

        self.taffy.compute_layout(
            root_node,
            Size {
                width: AvailableSpace::Definite(available_width),
                height: AvailableSpace::Definite(available_height),
            },
        )?;

        self.collect_layouts(root, root_node, 0.0, 0.0);
        Ok(())
    }

    fn build_taffy_node(&mut self, node: &UiNode) -> Result<NodeId, taffy::TaffyError> {
        let style = self.convert_style(&node.style, &node.kind);
        let mut child_ids = Vec::with_capacity(node.children.len());

        for child in &node.children {
            child_ids.push(self.build_taffy_node(child)?);
        }

        self.taffy.new_with_children(style, &child_ids)
    }

    fn count_tree_visible_items(items: &[TreeNodeItem]) -> usize {
        let mut count = 0;
        for item in items {
            count += 1;
            if item.is_expanded && !item.children.is_empty() {
                count += Self::count_tree_visible_items(&item.children);
            }
        }
        count
    }

    fn convert_style(&self, style: &NodeStyle, kind: &ElementKind) -> Style {
        let flex_dir = match style.flex_direction {
            FlexDirection::Row => taffy::style::FlexDirection::Row,
            FlexDirection::Column => taffy::style::FlexDirection::Column,
        };

        let width = match (style.width, kind) {
            (Some(w), _) => length(w),
            (None, ElementKind::Text { text, font_size, .. }) => {
                let estimated_width = (text.len() as f32 * font_size * 0.65).max(12.0);
                length(estimated_width)
            }
            (None, ElementKind::Button { label, .. }) => {
                let estimated_width = (label.len() as f32 * 14.0 * 0.7 + 16.0).max(24.0);
                length(estimated_width)
            }
            (None, ElementKind::Checkbox { label, .. }) => {
                let estimated_width = (label.len() as f32 * 13.0 * 0.65 + 32.0).max(40.0);
                length(estimated_width)
            }
            (None, ElementKind::RadioButton { label, .. }) => {
                let estimated_width = (label.len() as f32 * 13.0 * 0.65 + 32.0).max(40.0);
                length(estimated_width)
            }
            (None, ElementKind::Slider { .. }) => length(220.0),
            (None, ElementKind::ColorPicker { .. }) => length(180.0),
            (None, ElementKind::ComboBox { .. }) => length(220.0),
            (None, ElementKind::SelectableList { items, .. }) => {
                let max_len = items.iter().map(|s| s.len()).max().unwrap_or(10);
                length((max_len as f32 * 9.0 + 24.0).max(140.0))
            }
            (None, ElementKind::ListBox { .. }) => length(220.0),
            (None, ElementKind::InputText { .. }) => length(220.0),
            (None, ElementKind::InputNumber { .. }) => length(220.0),
            (None, ElementKind::Tooltip { text, .. }) => {
                let w = (text.len() as f32 * 8.0 + 20.0).max(60.0);
                length(w)
            }
            (None, ElementKind::TreeView { .. }) => length(240.0),
            (None, ElementKind::Separator { label }) => {
                let estimated_width = label.as_ref().map_or(120.0, |l| (l.len() as f32 * 11.0 * 0.7 + 24.0).max(120.0));
                length(estimated_width)
            }
            (None, ElementKind::Popup(cfg)) => length(cfg.width),
            (None, ElementKind::Widget(w)) => {
                let (cw, _) = w.compute_size(style);
                cw.map_or(auto(), length)
            }
            (None, ElementKind::Image { width: Some(w), .. }) => length(*w),
            (None, ElementKind::Image { .. }) => length(64.0),
            (None, ElementKind::Table { .. }) => auto(),
            (None, _) => auto(),
        };

        let height = match (style.height, kind) {
            (Some(h), _) => length(h),
            (None, ElementKind::Text { font_size, .. }) => length(*font_size * 1.5),
            (None, ElementKind::Button { .. }) => length(26.0),
            (None, ElementKind::Checkbox { .. }) => length(24.0),
            (None, ElementKind::RadioButton { .. }) => length(24.0),
            (None, ElementKind::Slider { .. }) => length(28.0),
            (None, ElementKind::ColorPicker { .. }) => length(24.0),
            (None, ElementKind::ComboBox { .. }) => length(26.0),
            (None, ElementKind::SelectableList { items, .. }) => {
                length((items.len() as f32 * 22.0 + 8.0).max(28.0))
            }
            (None, ElementKind::ListBox { visible_items, .. }) => {
                length((*visible_items as f32 * 22.0 + 28.0).max(50.0))
            }
            (None, ElementKind::InputText { .. }) => length(26.0),
            (None, ElementKind::InputNumber { .. }) => length(26.0),
            (None, ElementKind::Tooltip { .. }) => length(24.0),
            (None, ElementKind::TreeView { items, .. }) => {
                let count = Self::count_tree_visible_items(items);
                length((count as f32 * 22.0 + 8.0).max(28.0))
            }
            (None, ElementKind::Separator { label }) => {
                if label.is_some() {
                    length(18.0)
                } else {
                    length(8.0)
                }
            }
            (None, ElementKind::Popup(cfg)) => length(cfg.height),
            (None, ElementKind::Widget(w)) => {
                let (_, ch) = w.compute_size(style);
                ch.map_or(auto(), length)
            }
            (None, ElementKind::Image { height: Some(h), .. }) => length(*h),
            (None, ElementKind::Image { .. }) => length(64.0),
            (None, ElementKind::Table { rows, .. }) => length((rows.len() as f32 * 22.0 + 26.0).max(40.0)),
            (None, _) => auto(),
        };

        let mut style_res = Style {
            size: Size { width, height },
            flex_direction: flex_dir,
            padding: Rect {
                left: length(style.padding),
                right: length(style.padding),
                top: length(style.padding),
                bottom: length(style.padding),
            },
            margin: Rect {
                left: length(style.margin),
                right: length(style.margin),
                top: length(style.margin),
                bottom: length(style.margin),
            },
            gap: Size {
                width: length(style.gap),
                height: length(style.gap),
            },
            ..Default::default()
        };

        if style.x.is_some() || style.y.is_some() {
            style_res.position = Position::Absolute;
            if let Some(x) = style.x {
                style_res.inset.left = length(x);
            }
            if let Some(y) = style.y {
                style_res.inset.top = length(y);
            }
        }

        style_res
    }

    fn collect_layouts(&mut self, node: &UiNode, taffy_id: NodeId, parent_x: f32, parent_y: f32) {
        if let Ok(layout) = self.taffy.layout(taffy_id) {
            let abs_x = if let Some(explicit_x) = node.style.x {
                explicit_x
            } else {
                parent_x + layout.location.x
            };

            let abs_y = if let Some(explicit_y) = node.style.y {
                explicit_y
            } else {
                parent_y + layout.location.y
            };

            self.layouts.insert(
                node.id.clone(),
                ComputedLayout {
                    x: abs_x,
                    y: abs_y,
                    width: layout.size.width,
                    height: layout.size.height,
                },
            );

            if let Ok(children) = self.taffy.children(taffy_id) {
                for (child_node, &child_taffy_id) in node.children.iter().zip(children.iter()) {
                    self.collect_layouts(child_node, child_taffy_id, abs_x, abs_y);
                }
            }
        }
    }

    pub fn get_layout(&self, id: &str) -> Option<ComputedLayout> {
        self.layouts.get(id).copied()
    }

    pub fn layouts(&self) -> &HashMap<String, ComputedLayout> {
        &self.layouts
    }

    pub fn layouts_mut(&mut self) -> &mut HashMap<String, ComputedLayout> {
        &mut self.layouts
    }
}
