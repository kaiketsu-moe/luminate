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

#[derive(Clone)]
pub struct UiNode {
    pub id: String,
    pub class_name: Option<String>,
    pub draggable: bool,
    pub resizable: bool,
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
            min_width: 80.0,
            min_height: 60.0,
            on_resize: None,
            style: NodeStyle::default(),
            kind,
            children: Vec::new(),
        }
    }
}
