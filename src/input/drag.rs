use crate::core::geom::{ComputedLayout, ResizeEdge};

#[derive(Debug, Clone)]
pub enum ActiveDrag {
    Window,
    ResizeWindow {
        node_id: String,
        edge: ResizeEdge,
        on_resize_event: String,
        min_width: f32,
        min_height: f32,
        initial_layout: ComputedLayout,
        start_x: f32,
        start_y: f32,
    },
    GenericPopup { on_move_event: String },
    Slider { node_id: String, on_change: String, min: f32, max: f32 },
    ColorPickerSV { on_change: String, h: f32, sv_x: f32, sv_y: f32, sv_w: f32, sv_h: f32 },
    ColorPickerHue { on_change: String, s: f32, v: f32, hue_y: f32, hue_h: f32 },
}

#[derive(Debug, Default)]
pub struct DragManager {
    pub active: Option<ActiveDrag>,
    pub start_x: f32,
    pub start_y: f32,
    pub last_x: f32,
    pub last_y: f32,
}

impl DragManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self, drag: ActiveDrag, x: f32, y: f32) {
        self.active = Some(drag);
        self.start_x = x;
        self.start_y = y;
        self.last_x = x;
        self.last_y = y;
    }

    pub fn stop(&mut self) -> Option<ActiveDrag> {
        self.active.take()
    }

    pub fn is_dragging(&self) -> bool {
        self.active.is_some()
    }
}
