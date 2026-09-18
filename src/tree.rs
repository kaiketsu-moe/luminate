use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::pointer::PointerShape;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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

    pub fn to_hex(&self) -> String {
        let r = (self.r.clamp(0.0, 1.0) * 255.0) as u32;
        let g = (self.g.clamp(0.0, 1.0) * 255.0) as u32;
        let b = (self.b.clamp(0.0, 1.0) * 255.0) as u32;
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    }

    pub fn to_hsv(&self) -> (f32, f32, f32) {
        let r = self.r.clamp(0.0, 1.0);
        let g = self.g.clamp(0.0, 1.0);
        let b = self.b.clamp(0.0, 1.0);

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let v = max;
        let s = if max == 0.0 { 0.0 } else { delta / max };

        let h = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };

        let h = if h < 0.0 { h + 360.0 } else { h };
        (h, s, v)
    }

    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = (h % 360.0 + 360.0) % 360.0;
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (r1, g1, b1) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        Self {
            r: r1 + m,
            g: g1 + m,
            b: b1 + m,
            a: 1.0,
        }
    }
}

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

pub trait CustomRenderHandler: Send + Sync {
    fn render(
        &self,
        hdc: usize,
        layout: &ComputedLayout,
        style: &NodeStyle,
        custom_data: &serde_json::Value,
    );
}

/// Базовая конфигурация для любого всплывающего/модального окна (Popup / Modal / Dropdown / Tooltip)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PopupConfig {
    pub is_open: bool,
    pub title: Option<String>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: f32,
    pub height: f32,
    pub draggable: bool,
    pub close_on_click_outside: bool,
    pub on_close: Option<String>,
    pub on_move: Option<String>,
}

impl Default for PopupConfig {
    fn default() -> Self {
        Self {
            is_open: false,
            title: None,
            x: None,
            y: None,
            width: 240.0,
            height: 200.0,
            draggable: true,
            close_on_click_outside: true,
            on_close: None,
            on_move: None,
        }
    }
}

/// Элемент дерева TreeView
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TreeNodeItem {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub is_expanded: bool,
    pub is_selected: bool,
    pub children: Vec<TreeNodeItem>,
}

#[derive(Clone)]
pub enum ElementKind {
    Container,
    Text {
        text: String,
        font_size: f32,
        color: Color,
        font: Option<String>,
        stroke: Option<TextStroke>,
    },
    Button {
        label: String,
        on_click: Option<String>,
        font: Option<String>,
    },
    Checkbox {
        label: String,
        checked: bool,
        on_change: Option<String>,
    },
    Slider {
        label: String,
        min: f32,
        max: f32,
        value: f32,
        on_change: Option<String>,
    },
    ColorPicker {
        label: String,
        color: Color,
        popup: PopupConfig,
        on_change: Option<String>,
        on_toggle: Option<String>,
    },
    Popup(PopupConfig),
    ScrollPanel {
        scroll_y: f32,
        content_height: f32,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Custom {
        type_name: String,
        payload: serde_json::Value,
        renderer: Option<Arc<dyn CustomRenderHandler>>,
    },

    // --- Новые ImGui элементы ---
    ComboBox {
        label: String,
        items: Vec<String>,
        selected_index: usize,
        is_open: bool,
        on_select: Option<String>,
        on_toggle: Option<String>,
    },
    SelectableList {
        items: Vec<String>,
        selected_index: Option<usize>,
        on_select: Option<String>,
    },
    ListBox {
        label: String,
        items: Vec<String>,
        selected_index: Option<usize>,
        visible_items: usize,
        on_select: Option<String>,
    },
    Tooltip {
        text: String,
        is_visible: bool,
    },
    TreeView {
        items: Vec<TreeNodeItem>,
        on_toggle: Option<String>,
        on_select: Option<String>,
    },
    InputText {
        label: String,
        value: String,
        placeholder: String,
        is_focused: bool,
        on_change: Option<String>,
    },
    InputNumber {
        label: String,
        value: f64,
        step: f64,
        min: Option<f64>,
        max: Option<f64>,
        format: String,
        on_change: Option<String>,
    },
    RadioButton {
        label: String,
        selected: bool,
        group: Option<String>,
        on_select: Option<String>,
    },
    Separator {
        label: Option<String>,
    },
}

#[derive(Clone)]
pub struct UiNode {
    pub id: String,
    pub class_name: Option<String>,
    pub draggable: bool,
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
            style: NodeStyle::default(),
            kind,
            children: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ComputedLayout {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
