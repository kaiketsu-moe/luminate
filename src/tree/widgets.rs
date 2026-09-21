use crate::core::geom::ComputedLayout;
use crate::core::Color;
use crate::tree::node::{NodeStyle, TextStroke};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub trait CustomRenderHandler: Send + Sync {
    fn render(
        &self,
        hdc: usize,
        layout: &ComputedLayout,
        style: &NodeStyle,
        custom_data: &serde_json::Value,
    );
}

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
    Widget(Arc<dyn crate::tree::base::Widget>),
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
    Image {
        src: String,
        width: Option<f32>,
        height: Option<f32>,
        tint: Option<Color>,
    },

    // --- ImGui-Style Controls ---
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
        cursor_pos: usize,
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
