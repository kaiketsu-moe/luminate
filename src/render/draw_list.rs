use crate::core::Color;
use crate::tree::node::TextStroke;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrawRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DrawRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrawVec2 {
    pub x: f32,
    pub y: f32,
}

impl DrawVec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone)]
pub enum DrawCmd {
    PushClipRect(DrawRect),
    PopClipRect,
    Rect {
        rect: DrawRect,
        radius: f32,
        fill: Option<Color>,
        border: Option<Color>,
        border_width: f32,
    },
    Line {
        p1: DrawVec2,
        p2: DrawVec2,
        color: Color,
        thickness: f32,
    },
    Circle {
        center: DrawVec2,
        radius: f32,
        fill: Option<Color>,
        border: Option<Color>,
        border_width: f32,
    },
    Text {
        text: String,
        rect: DrawRect,
        font: Option<String>,
        font_size: f32,
        color: Color,
        stroke: Option<TextStroke>,
        center: bool,
        bold: bool,
    },
    Custom {
        layout: DrawRect,
        type_name: String,
        payload: serde_json::Value,
    },
    Image {
        src: String,
        rect: DrawRect,
        tint: Option<Color>,
        border_radius: f32,
    },
}

#[derive(Debug, Default, Clone)]
pub struct DrawList {
    pub commands: Vec<DrawCmd>,
}

impl DrawList {
    pub fn new() -> Self {
        Self {
            commands: Vec::with_capacity(256),
        }
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }

    pub fn push(&mut self, cmd: DrawCmd) {
        self.commands.push(cmd);
    }

    pub fn add_rect(
        &mut self,
        rect: DrawRect,
        radius: f32,
        fill: Option<Color>,
        border: Option<Color>,
        border_width: f32,
    ) {
        self.commands.push(DrawCmd::Rect {
            rect,
            radius,
            fill,
            border,
            border_width,
        });
    }

    pub fn add_line(&mut self, p1: DrawVec2, p2: DrawVec2, color: Color, thickness: f32) {
        self.commands.push(DrawCmd::Line {
            p1,
            p2,
            color,
            thickness,
        });
    }

    pub fn add_circle(
        &mut self,
        center: DrawVec2,
        radius: f32,
        fill: Option<Color>,
        border: Option<Color>,
        border_width: f32,
    ) {
        self.commands.push(DrawCmd::Circle {
            center,
            radius,
            fill,
            border,
            border_width,
        });
    }

    pub fn add_text(
        &mut self,
        text: impl Into<String>,
        rect: DrawRect,
        font: Option<String>,
        font_size: f32,
        color: Color,
        stroke: Option<TextStroke>,
        center: bool,
        bold: bool,
    ) {
        self.commands.push(DrawCmd::Text {
            text: text.into(),
            rect,
            font,
            font_size,
            color,
            stroke,
            center,
            bold,
        });
    }

    pub fn add_image(
        &mut self,
        src: impl Into<String>,
        rect: DrawRect,
        tint: Option<Color>,
        border_radius: f32,
    ) {
        self.commands.push(DrawCmd::Image {
            src: src.into(),
            rect,
            tint,
            border_radius,
        });
    }

    pub fn push_clip_rect(&mut self, rect: DrawRect) {
        self.commands.push(DrawCmd::PushClipRect(rect));
    }

    pub fn pop_clip_rect(&mut self) {
        self.commands.push(DrawCmd::PopClipRect);
    }
}
