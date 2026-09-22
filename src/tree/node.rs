use crate::core::Color;
use crate::input::pointer::PointerShape;
use crate::tree::widgets::ElementKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextStroke {
    pub color: Color,
    pub width: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeStyle {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub flex_direction: FlexDirection,
    pub padding: f32,
    pub margin: f32,
    pub gap: f32,
    pub background_color: Option<Color>,
    pub border_color: Option<Color>,
    pub border_width: f32,
    pub border_radius: f32,
    pub font_family: Option<String>,
    pub text_stroke: Option<TextStroke>,
    pub cursor: Option<PointerShape>,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: None,
            height: None,
            flex_direction: FlexDirection::Column,
            padding: 0.0,
            margin: 0.0,
            gap: 0.0,
            background_color: None,
            border_color: None,
            border_width: 0.0,
            border_radius: 0.0,
            font_family: None,
            text_stroke: None,
            cursor: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const NONE: Self = Self(0);
    pub const NO_TITLEBAR: Self = Self(1 << 0);
    pub const NO_RESIZE: Self = Self(1 << 1);
    pub const NO_MOVE: Self = Self(1 << 2);
    pub const NO_SCROLLBAR: Self = Self(1 << 3);
    pub const NO_COLLAPSE: Self = Self(1 << 4);
    pub const ALWAYS_AUTO_RESIZE: Self = Self(1 << 5);
    pub const NO_BACKGROUND: Self = Self(1 << 6);
    pub const NO_SAVED_SETTINGS: Self = Self(1 << 7);
    pub const NO_MOUSE_INPUTS: Self = Self(1 << 8);

    pub fn contains(&self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn has_no_resize(&self) -> bool {
        self.contains(Self::NO_RESIZE)
    }

    pub fn has_no_move(&self) -> bool {
        self.contains(Self::NO_MOVE)
    }

    pub fn has_no_titlebar(&self) -> bool {
        self.contains(Self::NO_TITLEBAR)
    }

    pub fn has_no_background(&self) -> bool {
        self.contains(Self::NO_BACKGROUND)
    }
}

#[derive(Clone)]
pub struct UiNode {
    pub id: String,
    pub class_name: Option<String>,
    pub draggable: bool,
    pub resizable: bool,
    pub flags: WindowFlags,
    pub min_width: f32,
    pub min_height: f32,
    pub on_resize: Option<String>,
    pub style: NodeStyle,
    pub kind: ElementKind,
    pub children: Vec<UiNode>,
}

impl UiNode {
    pub fn new(id: impl Into<String>, kind: ElementKind) -> Self {
        Self {
            id: id.into(),
            class_name: None,
            draggable: false,
            resizable: false,
            flags: WindowFlags::NONE,
            min_width: 80.0,
            min_height: 60.0,
            on_resize: None,
            style: NodeStyle::default(),
            kind,
            children: Vec::new(),
        }
    }

    pub fn is_resizable(&self) -> bool {
        self.resizable && !self.flags.has_no_resize()
    }

    pub fn is_draggable(&self) -> bool {
        self.draggable && !self.flags.has_no_move()
    }
}
