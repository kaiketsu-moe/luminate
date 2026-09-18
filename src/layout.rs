use std::collections::HashMap;
use taffy::prelude::*;
use crate::tree::{ComputedLayout, ElementKind, FlexDirection, NodeStyle, UiNode};

pub struct LayoutEngine {
    taffy: TaffyTree<()>,
    layouts: HashMap<String, ComputedLayout>,
}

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

    fn convert_style(&self, style: &NodeStyle, kind: &ElementKind) -> Style {
        let flex_dir = match style.flex_direction {
            FlexDirection::Row => taffy::style::FlexDirection::Row,
            FlexDirection::Column => taffy::style::FlexDirection::Column,
        };

        let width = style.width.map(length).unwrap_or(auto());
        let height = match (style.height, kind) {
            (Some(h), _) => length(h),
            (None, ElementKind::Text { font_size, .. }) => length(*font_size * 1.2),
            (None, ElementKind::Button { .. }) => length(32.0),
            (None, _) => auto(),
        };

        Style {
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
        }
    }

    fn collect_layouts(&mut self, node: &UiNode, taffy_id: NodeId, parent_x: f32, parent_y: f32) {
        if let Ok(layout) = self.taffy.layout(taffy_id) {
            let abs_x = parent_x + layout.location.x;
            let abs_y = parent_y + layout.location.y;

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
}
