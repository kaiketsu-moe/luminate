use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn hex(hex: u32) -> Self {
        let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
        let b = (hex & 0xFF) as f32 / 255.0;
        Self { r, g, b, a: 1.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeStyle {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub flex_direction: FlexDirection,
    pub padding: f32,
    pub margin: f32,
    pub gap: f32,
    pub background_color: Option<Color>,
    pub border_radius: f32,
    pub font_family: Option<String>,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            flex_direction: FlexDirection::Column,
            padding: 0.0,
            margin: 0.0,
            gap: 0.0,
            background_color: None,
            border_radius: 0.0,
            font_family: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ElementKind {
    Container,
    Text { text: String, font_size: f32, color: Color, font: Option<String> },
    Button { label: String, on_click: Option<String>, font: Option<String> },
    TextInput { placeholder: String, value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiNode {
    pub id: String,
    pub class_name: Option<String>,
    pub style: NodeStyle,
    pub kind: ElementKind,
    pub children: Vec<UiNode>,
}

impl UiNode {
    pub fn new(id: impl Into<String>, kind: ElementKind) -> Self {
        Self {
            id: id.into(),
            class_name: None,
            style: NodeStyle::default(),
            kind,
            children: Vec::new(),
        }
    }

    pub fn text(id: impl Into<String>, content: impl Into<String>, font_size: f32, color: Color) -> Self {
        Self::new(id, ElementKind::Text {
            text: content.into(),
            font_size,
            color,
            font: None,
        })
    }

    pub fn button(id: impl Into<String>, label: impl Into<String>, on_click: Option<String>) -> Self {
        Self::new(id, ElementKind::Button {
            label: label.into(),
            on_click,
            font: None,
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ComputedLayout {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
