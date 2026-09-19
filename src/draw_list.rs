use crate::tree::{Color, TextStroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= (self.x + self.width) && py >= self.y && py <= (self.y + self.height)
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Атомарная команда рендеринга (Draw Command)
#[derive(Debug, Clone)]
pub enum DrawCmd {
    /// Ограничивающий прямоугольник (Scissor Rect / Clipping)
    PushClipRect(Rect),
    PopClipRect,

    /// Прямоугольник / Прямоугольник со скруглением
    Rect {
        rect: Rect,
        radius: f32,
        fill: Option<Color>,
        border: Option<Color>,
        border_width: f32,
    },

    /// Отрезок линии (для ESP скелетов, трассеров, сепараторов)
    Line {
        p1: Vec2,
        p2: Vec2,
        color: Color,
        thickness: f32,
    },

    /// Круг / Точка (для RadioButton, суставов костей ESP)
    Circle {
        center: Vec2,
        radius: f32,
        fill: Option<Color>,
        border: Option<Color>,
        border_width: f32,
    },

    /// Текстовая надпись
    Text {
        text: String,
        rect: Rect,
        font: Option<String>,
        font_size: f32,
        color: Color,
        stroke: Option<TextStroke>,
        center: bool,
        bold: bool,
    },

    /// Пользовательская отрисовка
    Custom {
        layout: Rect,
        type_name: String,
        payload: serde_json::Value,
    },
}

/// Список команд отрисовки, генерируемый из UI-дерева или напрямую из игрового кода ESP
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
        rect: Rect,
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

    pub fn add_line(&mut self, p1: Vec2, p2: Vec2, color: Color, thickness: f32) {
        self.commands.push(DrawCmd::Line {
            p1,
            p2,
            color,
            thickness,
        });
    }

    pub fn add_circle(
        &mut self,
        center: Vec2,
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
        rect: Rect,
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

    pub fn push_clip_rect(&mut self, rect: Rect) {
        self.commands.push(DrawCmd::PushClipRect(rect));
    }

    pub fn pop_clip_rect(&mut self) {
        self.commands.push(DrawCmd::PopClipRect);
    }
}
