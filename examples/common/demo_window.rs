#![allow(dead_code)]

use luminate::{Color, DrawList, DrawRect, DrawVec2};

#[derive(Debug, Clone)]
pub struct DemoState {
    pub win_x: f32,
    pub win_y: f32,
    pub win_w: f32,
    pub win_h: f32,
    pub active_tab: usize, // 0 = Visuals, 1 = Aimbot, 2 = Misc, 3 = Settings

    // ESP
    pub esp_box: bool,
    pub esp_skeleton: bool,
    pub esp_lines: bool,
    pub esp_health: bool,
    pub esp_distance: f32,

    // Aimbot
    pub aim_enabled: bool,
    pub aim_silent: bool,
    pub aim_fov: f32,
    pub aim_smooth: f32,

    // Misc
    pub misc_bhop: bool,
    pub misc_strafe: bool,

    // Interaction state
    pub is_dragging: bool,
    pub drag_start_x: f32,
    pub drag_start_y: f32,
    pub active_slider: Option<u32>,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            win_x: 30.0,
            win_y: 30.0,
            win_w: 480.0,
            win_h: 460.0,
            active_tab: 0,
            esp_box: true,
            esp_skeleton: true,
            esp_lines: false,
            esp_health: true,
            esp_distance: 120.0,
            aim_enabled: true,
            aim_silent: false,
            aim_fov: 45.0,
            aim_smooth: 6.5,
            misc_bhop: true,
            misc_strafe: true,
            is_dragging: false,
            drag_start_x: 0.0,
            drag_start_y: 0.0,
            active_slider: None,
        }
    }
}

impl DemoState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle_mouse_down(&mut self, mx: f32, my: f32) -> bool {
        // 1. Проверка клика по шапке для перетаскивания (заголовок: y .. y + 36)
        if mx >= self.win_x && mx <= self.win_x + self.win_w && my >= self.win_y && my <= self.win_y + 36.0 {
            self.is_dragging = true;
            self.drag_start_x = mx - self.win_x;
            self.drag_start_y = my - self.win_y;
            return true;
        }

        // 2. Вкладки (y = win_y + 44 .. win_y + 72)
        let tab_y = self.win_y + 44.0;
        let tab_w = (self.win_w - 32.0 - 18.0) / 4.0;
        let tabs = ["VISUALS", "AIMBOT", "MISC", "SETTINGS"];
        for (i, _) in tabs.iter().enumerate() {
            let tx = self.win_x + 16.0 + i as f32 * (tab_w + 6.0);
            if mx >= tx && mx <= tx + tab_w && my >= tab_y && my <= tab_y + 28.0 {
                self.active_tab = i;
                return true;
            }
        }

        // 3. Интерактивные элементы внутри активной вкладки
        let content_y = self.win_y + 85.0;
        let cx = self.win_x + 24.0;

        match self.active_tab {
            0 => {
                // Visuals (ESP)
                // Checkbox 1: esp_box
                if mx >= cx && mx <= cx + 220.0 && my >= content_y && my <= content_y + 24.0 {
                    self.esp_box = !self.esp_box;
                    return true;
                }
                // Checkbox 2: esp_skeleton
                let y2 = content_y + 30.0;
                if mx >= cx && mx <= cx + 220.0 && my >= y2 && my <= y2 + 24.0 {
                    self.esp_skeleton = !self.esp_skeleton;
                    return true;
                }
                // Checkbox 3: esp_lines
                let y3 = content_y + 60.0;
                if mx >= cx && mx <= cx + 220.0 && my >= y3 && my <= y3 + 24.0 {
                    self.esp_lines = !self.esp_lines;
                    return true;
                }
                // Checkbox 4: esp_health
                let y4 = content_y + 90.0;
                if mx >= cx && mx <= cx + 220.0 && my >= y4 && my <= y4 + 24.0 {
                    self.esp_health = !self.esp_health;
                    return true;
                }
                // Slider: distance
                let s_y = content_y + 130.0;
                let s_w = self.win_w - 48.0;
                if mx >= cx && mx <= cx + s_w && my >= s_y && my <= s_y + 32.0 {
                    let ratio = ((mx - cx) / s_w).clamp(0.0, 1.0);
                    self.esp_distance = 20.0 + ratio * (300.0 - 20.0);
                    self.active_slider = Some(1);
                    return true;
                }
            }
            1 => {
                // Aimbot
                if mx >= cx && mx <= cx + 220.0 && my >= content_y && my <= content_y + 24.0 {
                    self.aim_enabled = !self.aim_enabled;
                    return true;
                }
                let y2 = content_y + 30.0;
                if mx >= cx && mx <= cx + 220.0 && my >= y2 && my <= y2 + 24.0 {
                    self.aim_silent = !self.aim_silent;
                    return true;
                }
                // Slider: FOV
                let s1_y = content_y + 70.0;
                let s_w = self.win_w - 48.0;
                if mx >= cx && mx <= cx + s_w && my >= s1_y && my <= s1_y + 32.0 {
                    let ratio = ((mx - cx) / s_w).clamp(0.0, 1.0);
                    self.aim_fov = 5.0 + ratio * 120.0;
                    self.active_slider = Some(2);
                    return true;
                }
                // Slider: Smooth
                let s2_y = content_y + 115.0;
                if mx >= cx && mx <= cx + s_w && my >= s2_y && my <= s2_y + 32.0 {
                    let ratio = ((mx - cx) / s_w).clamp(0.0, 1.0);
                    self.aim_smooth = 1.0 + ratio * 20.0;
                    self.active_slider = Some(3);
                    return true;
                }
            }
            2 => {
                // Misc
                if mx >= cx && mx <= cx + 220.0 && my >= content_y && my <= content_y + 24.0 {
                    self.misc_bhop = !self.misc_bhop;
                    return true;
                }
                let y2 = content_y + 30.0;
                if mx >= cx && mx <= cx + 220.0 && my >= y2 && my <= y2 + 24.0 {
                    self.misc_strafe = !self.misc_strafe;
                    return true;
                }
            }
            3 => {
                // Settings buttons
                let b1_y = content_y + 20.0;
                let bw = (self.win_w - 60.0) / 2.0;
                if mx >= cx && mx <= cx + bw && my >= b1_y && my <= b1_y + 32.0 {
                    println!("[Rust Core] Preset saved!");
                    return true;
                }
                let b2_x = cx + bw + 12.0;
                if mx >= b2_x && mx <= b2_x + bw && my >= b1_y && my <= b1_y + 32.0 {
                    println!("[Rust Core] Preset loaded!");
                    return true;
                }
            }
            _ => {}
        }

        false
    }

    pub fn handle_mouse_move(&mut self, mx: f32, my: f32) -> bool {
        if self.is_dragging {
            self.win_x = (mx - self.drag_start_x).max(0.0);
            self.win_y = (my - self.drag_start_y).max(0.0);
            return true;
        }

        if let Some(slider_id) = self.active_slider {
            let cx = self.win_x + 24.0;
            let s_w = (self.win_w - 48.0).max(1.0);
            let ratio = ((mx - cx) / s_w).clamp(0.0, 1.0);

            match slider_id {
                1 => self.esp_distance = 20.0 + ratio * 280.0,
                2 => self.aim_fov = 5.0 + ratio * 120.0,
                3 => self.aim_smooth = 1.0 + ratio * 20.0,
                _ => {}
            }
            return true;
        }

        false
    }

    pub fn handle_mouse_up(&mut self) -> bool {
        let changed = self.is_dragging || self.active_slider.is_some();
        self.is_dragging = false;
        self.active_slider = None;
        changed
    }

    /// Построение команд DrawList для меню и высоконагруженного ESP
    pub fn build_draw_list(
        &self,
        dl: &mut DrawList,
        screen_w: f32,
        screen_h: f32,
        elapsed: f32,
        fps: f32,
        backend_name: &str,
    ) {
        dl.clear();

        // =========================================================================
        // 1. ESP на фоне (стресс-тест линий, боксов, скелетов)
        // =========================================================================
        let esp_center_x = (screen_w * 0.72).max(self.win_x + self.win_w + 100.0);
        let esp_center_y = screen_h * 0.5;

        // Радар / FOV круг
        if self.aim_enabled {
            dl.add_circle(
                DrawVec2::new(esp_center_x, esp_center_y),
                self.aim_fov * 2.5,
                None,
                Some(Color::rgba(0.941, 0.443, 0.522, 0.35)),
                1.5,
            );
        }

        // Анимированные лучи / кости скелета (1000 линий)
        if self.esp_skeleton {
            let num_lines = 800;
            for i in 0..num_lines {
                let angle = (i as f32 / num_lines as f32) * std::f32::consts::TAU + elapsed * 0.6;
                let len = 140.0 + (angle * 5.0 + elapsed * 2.5).sin() * 90.0;
                let p1 = DrawVec2::new(esp_center_x, esp_center_y);
                let p2 = DrawVec2::new(esp_center_x + angle.cos() * len, esp_center_y + angle.sin() * len);
                let hue = (i as f32 / num_lines as f32) * 360.0;
                let col = Color::from_hsv(hue, 0.85, 0.95);
                dl.add_line(p1, p2, col, 1.2);
            }
        }

        // 8 игроков (боксы, HP-бары, имена, snaplines)
        for b in 0..8 {
            let offset_x = esp_center_x - 220.0 + (b as f32 % 4.0) * 115.0;
            let offset_y = 110.0 + (b as f32 / 4.0).floor() * 240.0;
            let box_rect = DrawRect::new(offset_x, offset_y, 60.0, 140.0);

            if self.esp_box {
                dl.add_rect(box_rect, 2.0, None, Some(Color::rgba(0.941, 0.443, 0.522, 1.0)), 1.5);
            }

            if self.esp_health {
                // Фон полоски
                dl.add_rect(DrawRect::new(offset_x - 6.0, offset_y, 3.0, 140.0), 0.0, Some(Color::rgba(0.1, 0.1, 0.1, 0.8)), None, 0.0);
                // Заполненная шкала
                let hp_ratio = (0.3 + (b as f32 * 0.1)).clamp(0.0, 1.0);
                let fill_h = 140.0 * hp_ratio;
                dl.add_rect(
                    DrawRect::new(offset_x - 6.0, offset_y + (140.0 - fill_h), 3.0, fill_h),
                    0.0,
                    Some(Color::rgba(0.2, 0.9, 0.3, 1.0)),
                    None,
                    0.0,
                );
            }

            if self.esp_lines {
                let crosshair = DrawVec2::new(esp_center_x, screen_h * 0.95);
                let target = DrawVec2::new(offset_x + 30.0, offset_y + 140.0);
                dl.add_line(crosshair, target, Color::rgba(0.4, 0.8, 1.0, 0.5), 1.0);
            }

            let name = format!("Player_{} [{}m]", b + 1, (self.esp_distance * (0.5 + b as f32 * 0.1)) as u32);
            dl.add_text(&name, DrawRect::new(offset_x - 20.0, offset_y - 18.0, 100.0, 16.0), None, 11.0, Color::WHITE, None, true, true);
        }

        // =========================================================================
        // 2. Окно интерфейса меню (Luminate Demo Window)
        // =========================================================================
        let win = DrawRect::new(self.win_x, self.win_y, self.win_w, self.win_h);

        // Основной фон меню (темный графит)
        dl.add_rect(win, 8.0, Some(Color::rgba(0.10, 0.11, 0.13, 0.96)), Some(Color::rgba(0.22, 0.23, 0.28, 1.0)), 1.5);

        // Шапка окна (Header)
        let header_rect = DrawRect::new(self.win_x, self.win_y, self.win_w, 36.0);
        dl.add_rect(header_rect, 8.0, Some(Color::rgba(0.14, 0.15, 0.18, 1.0)), None, 0.0);
        dl.add_text("Luminate Demo Window", DrawRect::new(self.win_x + 16.0, self.win_y + 8.0, 240.0, 20.0), None, 13.5, Color::WHITE, None, false, true);

        let sub_text = format!("{} • 144+ FPS READY", backend_name);
        dl.add_text(&sub_text, DrawRect::new(self.win_x + 220.0, self.win_y + 10.0, 240.0, 18.0), None, 10.5, Color::rgba(0.6, 0.6, 0.65, 1.0), None, false, false);

        // Навигация по вкладкам (Tabs)
        let tab_y = self.win_y + 44.0;
        let tab_w = (self.win_w - 32.0 - 18.0) / 4.0;
        let tabs = ["VISUALS", "AIMBOT", "MISC", "SETTINGS"];

        for (i, name) in tabs.iter().enumerate() {
            let tx = self.win_x + 16.0 + i as f32 * (tab_w + 6.0);
            let tab_rect = DrawRect::new(tx, tab_y, tab_w, 28.0);
            let is_active = self.active_tab == i;

            let (bg, fg) = if is_active {
                (Color::rgba(0.941, 0.443, 0.522, 1.0), Color::WHITE)
            } else {
                (Color::rgba(0.14, 0.15, 0.18, 1.0), Color::rgba(0.7, 0.7, 0.75, 1.0))
            };

            dl.add_rect(tab_rect, 4.0, Some(bg), None, 0.0);
            dl.add_text(*name, tab_rect, None, 11.5, fg, None, true, is_active);
        }

        // Подложка контента вкладки (Card)
        let card_rect = DrawRect::new(self.win_x + 16.0, self.win_y + 80.0, self.win_w - 32.0, self.win_h - 124.0);
        dl.add_rect(card_rect, 6.0, Some(Color::rgba(0.12, 0.13, 0.16, 1.0)), Some(Color::rgba(0.18, 0.19, 0.23, 1.0)), 1.0);

        // Отрисовка контента активной вкладки
        let cx = self.win_x + 28.0;
        let cy = self.win_y + 92.0;

        match self.active_tab {
            0 => {
                // Visuals
                Self::draw_checkbox(dl, cx, cy, "2D Bounding Boxes", self.esp_box);
                Self::draw_checkbox(dl, cx, cy + 30.0, "Skeleton Bone Mesh (1000 Lines)", self.esp_skeleton);
                Self::draw_checkbox(dl, cx, cy + 60.0, "Snaplines (Crosshair to Target)", self.esp_lines);
                Self::draw_checkbox(dl, cx, cy + 90.0, "Health Bar & Distance Tags", self.esp_health);

                let dist_label = format!("Max Render Distance: {:.0} m", self.esp_distance);
                let ratio = (self.esp_distance - 20.0) / 280.0;
                Self::draw_slider(dl, cx, cy + 130.0, self.win_w - 56.0, &dist_label, ratio);
            }
            1 => {
                // Aimbot
                Self::draw_checkbox(dl, cx, cy, "Enable Aimbot Core", self.aim_enabled);
                Self::draw_checkbox(dl, cx, cy + 30.0, "Silent Aim (Silent Target Lock)", self.aim_silent);

                let fov_label = format!("Field of View (FOV): {:.1}°", self.aim_fov);
                let fov_ratio = (self.aim_fov - 5.0) / 120.0;
                Self::draw_slider(dl, cx, cy + 70.0, self.win_w - 56.0, &fov_label, fov_ratio);

                let smooth_label = format!("Aim Smoothing Factor: {:.1}", self.aim_smooth);
                let smooth_ratio = (self.aim_smooth - 1.0) / 20.0;
                Self::draw_slider(dl, cx, cy + 115.0, self.win_w - 56.0, &smooth_label, smooth_ratio);
            }
            2 => {
                // Misc
                Self::draw_checkbox(dl, cx, cy, "Auto BunnyHop (Space)", self.misc_bhop);
                Self::draw_checkbox(dl, cx, cy + 30.0, "Auto Strafe Engine", self.misc_strafe);
                dl.add_text("Дополнительные системные твики и хуки активированы.", DrawRect::new(cx, cy + 70.0, 380.0, 20.0), None, 11.5, Color::rgba(0.6, 0.8, 0.6, 1.0), None, false, false);
            }
            3 => {
                // Settings
                let bw = (self.win_w - 68.0) / 2.0;
                let b1 = DrawRect::new(cx, cy + 20.0, bw, 32.0);
                dl.add_rect(b1, 4.0, Some(Color::rgba(0.25, 0.55, 0.95, 1.0)), None, 0.0);
                dl.add_text("Сохранить конфиг", b1, None, 12.0, Color::WHITE, None, true, true);

                let b2 = DrawRect::new(cx + bw + 12.0, cy + 20.0, bw, 32.0);
                dl.add_rect(b2, 4.0, Some(Color::rgba(0.18, 0.20, 0.24, 1.0)), Some(Color::rgba(0.28, 0.30, 0.35, 1.0)), 1.0);
                dl.add_text("Загрузить конфиг", b2, None, 12.0, Color::WHITE, None, true, false);

                let info = format!("Графический драйвер: {}\nFPS: {:.1}\nРежим синхронизации: VSync ON (Hardware)", backend_name, fps);
                dl.add_text(&info, DrawRect::new(cx, cy + 70.0, 380.0, 60.0), None, 11.5, Color::rgba(0.7, 0.7, 0.75, 1.0), None, false, false);
            }
            _ => {}
        }

        // Нижний колонтитул (Footer)
        let footer_y = self.win_y + self.win_h - 36.0;
        let fps_badge = format!("FPS: {:.1} | Status: Hook Active & Rendered on GPU", fps);
        dl.add_text(&fps_badge, DrawRect::new(self.win_x + 18.0, footer_y + 8.0, self.win_w - 36.0, 20.0), None, 11.5, Color::rgba(0.4, 0.9, 0.5, 1.0), None, false, true);
    }

    fn draw_checkbox(dl: &mut DrawList, x: f32, y: f32, label: &str, checked: bool) {
        let box_rect = DrawRect::new(x, y + 2.0, 18.0, 18.0);
        let fill = if checked {
            Color::rgba(0.941, 0.443, 0.522, 1.0)
        } else {
            Color::rgba(0.14, 0.15, 0.18, 1.0)
        };
        dl.add_rect(box_rect, 3.0, Some(fill), Some(Color::rgba(0.25, 0.26, 0.30, 1.0)), 1.0);

        if checked {
            dl.add_text("v", DrawRect::new(x + 4.0, y + 3.0, 12.0, 16.0), None, 11.0, Color::WHITE, None, true, true);
        }

        dl.add_text(label, DrawRect::new(x + 28.0, y + 3.0, 300.0, 18.0), None, 12.5, Color::rgba(0.9, 0.9, 0.92, 1.0), None, false, false);
    }

    fn draw_slider(dl: &mut DrawList, x: f32, y: f32, w: f32, label: &str, ratio: f32) {
        dl.add_text(label, DrawRect::new(x, y, w, 16.0), None, 11.5, Color::rgba(0.85, 0.85, 0.88, 1.0), None, false, false);

        let track_y = y + 18.0;
        let track_h = 8.0;
        dl.add_rect(DrawRect::new(x, track_y, w, track_h), 4.0, Some(Color::rgba(0.14, 0.15, 0.18, 1.0)), Some(Color::rgba(0.24, 0.25, 0.30, 1.0)), 1.0);

        let fill_w = w * ratio.clamp(0.0, 1.0);
        if fill_w > 0.0 {
            dl.add_rect(DrawRect::new(x, track_y, fill_w, track_h), 4.0, Some(Color::rgba(0.941, 0.443, 0.522, 1.0)), None, 0.0);
        }
    }
}

pub struct FpsMeterWidget;

impl luminate::Widget for FpsMeterWidget {
    fn type_name(&self) -> &str {
        "fps_meter"
    }

    fn compute_size(&self, _style: &luminate::NodeStyle) -> (Option<f32>, Option<f32>) {
        (Some(230.0), Some(22.0))
    }

    fn compile(&self, _node: &luminate::UiNode, layout: &luminate::ComputedLayout, dl: &mut DrawList) {
        let r = DrawRect::new(layout.x, layout.y, layout.width, layout.height);
        dl.add_rect(
            r,
            4.0,
            Some(Color::rgba(0.12, 0.13, 0.16, 1.0)),
            Some(Color::rgba(0.24, 0.25, 0.30, 1.0)),
            1.0,
        );
        dl.add_text(
            "[GPU Native] 144+ FPS | 12ms",
            r,
            None,
            11.0,
            Color::rgba(0.941, 0.443, 0.522, 1.0),
            None,
            true,
            true,
        );
    }
}
