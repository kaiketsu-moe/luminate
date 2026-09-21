use crate::core::geom::ComputedLayout;
use crate::core::Color;
use crate::input::hit_test::HitAction;
use crate::input::pointer::PointerShape;
use crate::render::draw_list::{DrawList, DrawRect};
use crate::tree::node::{NodeStyle, TextStroke, UiNode};
use std::sync::Arc;

/// Основной трейт виджета для расширения системы компонентов Luminate в Rust.
///
/// Реализуя данный трейт (напрямую или через композицию/делегирование базовым структурам
/// `BaseWidget`, `ButtonBase`, `TextBase`, `ToggleBase`, `SliderBase`, `CardBase`),
/// разработчик получает полноценный компонент, интегрированный в flexbox-компоновку,
/// компиляцию DrawList и диспетчеризацию ввода.
pub trait Widget: Send + Sync {
    /// Уникальное имя типа виджета (например, "Button", "IconButton", "Card", "Slider")
    fn type_name(&self) -> &str;

    /// Желаемые размеры (width, height) для flexbox-раскладки в Taffy.
    /// Если возвращает (None, None), размеры берутся из `node.style`.
    fn compute_size(&self, style: &NodeStyle) -> (Option<f32>, Option<f32>) {
        (style.width, style.height)
    }

    /// Отрисовка/компиляция визуальных примитивов виджета в плоский поток команд DrawList.
    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList);

    /// Обработка нажатия / взаимодействия мыши (Hit-Testing).
    fn hit_test(&self, _node: &UiNode, _layout: &ComputedLayout, _mx: f32, _my: f32) -> Option<HitAction> {
        None
    }

    /// Разрешение формы курсора при наведении мыши (Hand, Text, Default и т.д.).
    fn cursor(&self, _node: &UiNode, _layout: &ComputedLayout, _mx: f32, _my: f32) -> Option<PointerShape> {
        None
    }
}

// ---------------------------------------------------------------------------
// 1. BaseWidget: Базовый контейнер / плашка / панель
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct BaseWidget {
    pub bg_color: Option<Color>,
    pub border_color: Option<Color>,
    pub border_width: f32,
    pub border_radius: f32,
    pub cursor: Option<PointerShape>,
}

impl Default for BaseWidget {
    fn default() -> Self {
        Self {
            bg_color: None,
            border_color: None,
            border_width: 0.0,
            border_radius: 0.0,
            cursor: None,
        }
    }
}

impl BaseWidget {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_bg(mut self, color: Color) -> Self {
        self.bg_color = Some(color);
        self
    }

    pub fn with_border(mut self, color: Color, width: f32, radius: f32) -> Self {
        self.border_color = Some(color);
        self.border_width = width;
        self.border_radius = radius;
        self
    }

    /// Отрисовка базового фона и рамки с приоритетом стилей узла
    pub fn compile_background_with_style(
        &self,
        style: &NodeStyle,
        layout: &ComputedLayout,
        dl: &mut DrawList,
    ) {
        let bg = style.background_color.as_ref().or(self.bg_color.as_ref());
        let border = style.border_color.as_ref().or(self.border_color.as_ref());
        let radius = if style.border_radius > 0.0 {
            style.border_radius
        } else {
            self.border_radius
        };
        let border_width = if style.border_width > 0.0 {
            style.border_width
        } else {
            self.border_width
        };

        if bg.is_some() || border.is_some() {
            dl.add_rect(
                DrawRect::new(layout.x, layout.y, layout.width, layout.height),
                radius,
                bg.cloned(),
                border.cloned(),
                border_width,
            );
        }
    }
}

impl Widget for BaseWidget {
    fn type_name(&self) -> &str {
        "BaseWidget"
    }

    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
        self.compile_background_with_style(&node.style, layout, dl);
    }

    fn cursor(&self, node: &UiNode, _layout: &ComputedLayout, _mx: f32, _my: f32) -> Option<PointerShape> {
        node.style.cursor.or(self.cursor)
    }
}

// ---------------------------------------------------------------------------
// 2. ButtonBase: Базовый класс для кнопок, бейджей, табов и кликабельных элементов
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ButtonBase {
    pub label: String,
    pub on_click: Option<String>,
    pub font: Option<String>,
    pub font_size: f32,
    pub text_color: Color,
    pub base: BaseWidget,
}

impl ButtonBase {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            on_click: None,
            font: None,
            font_size: 13.0,
            text_color: Color::WHITE,
            base: BaseWidget::new()
                .with_bg(Color::rgba(0.25, 0.55, 0.95, 1.0))
                .with_border(Color::rgba(0.35, 0.65, 1.0, 1.0), 1.0, 4.0),
        }
    }

    pub fn with_click(mut self, on_click: impl Into<String>) -> Self {
        self.on_click = Some(on_click.into());
        self
    }

    pub fn with_colors(mut self, bg: Color, text: Color) -> Self {
        self.base.bg_color = Some(bg);
        self.text_color = text;
        self
    }
}

impl Widget for ButtonBase {
    fn type_name(&self) -> &str {
        "Button"
    }

    fn compute_size(&self, style: &NodeStyle) -> (Option<f32>, Option<f32>) {
        let w = style.width.or_else(|| {
            let estimated = self.label.len() as f32 * self.font_size * 0.7 + 24.0;
            Some(estimated.max(48.0))
        });
        let h = style.height.or(Some(32.0));
        (w, h)
    }

    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
        self.base.compile_background_with_style(&node.style, layout, dl);

        let rect = DrawRect::new(layout.x, layout.y, layout.width, layout.height);
        let font = self.font.clone().or(node.style.font_family.clone());
        dl.add_text(
            &self.label,
            rect,
            font,
            self.font_size,
            self.text_color.clone(),
            node.style.text_stroke.clone(),
            true,
            true,
        );
    }

    fn hit_test(&self, _node: &UiNode, layout: &ComputedLayout, mx: f32, my: f32) -> Option<HitAction> {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            if let Some(ref handler) = self.on_click {
                return Some(HitAction::Button(handler.clone()));
            }
        }
        None
    }

    fn cursor(&self, _node: &UiNode, _layout: &ComputedLayout, _mx: f32, _my: f32) -> Option<PointerShape> {
        Some(PointerShape::Hand)
    }
}

// ---------------------------------------------------------------------------
// 3. TextBase: Базовый класс для текста, заголовков и надписей
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct TextBase {
    pub text: String,
    pub font_size: f32,
    pub color: Color,
    pub font: Option<String>,
    pub stroke: Option<TextStroke>,
    pub center: bool,
    pub bold: bool,
}

impl TextBase {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: 14.0,
            color: Color::WHITE,
            font: None,
            stroke: None,
            center: false,
            bold: false,
        }
    }

    pub fn with_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn centered(mut self) -> Self {
        self.center = true;
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

impl Widget for TextBase {
    fn type_name(&self) -> &str {
        "Text"
    }

    fn compute_size(&self, style: &NodeStyle) -> (Option<f32>, Option<f32>) {
        let w = style.width.or_else(|| {
            let estimated = (self.text.len() as f32 * self.font_size * 0.65).max(12.0);
            Some(estimated)
        });
        let h = style.height.or_else(|| Some((self.font_size * 1.3).max(16.0)));
        (w, h)
    }

    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
        let rect = DrawRect::new(layout.x, layout.y, layout.width, layout.height);
        let font = self.font.clone().or(node.style.font_family.clone());
        let stroke = self.stroke.clone().or(node.style.text_stroke.clone());

        dl.add_text(
            &self.text,
            rect,
            font,
            self.font_size,
            self.color.clone(),
            stroke,
            self.center,
            self.bold,
        );
    }
}

// ---------------------------------------------------------------------------
// 4. ToggleBase: Базовый класс для чекбоксов, переключателей и радиокнопок
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ToggleBase {
    pub label: String,
    pub checked: bool,
    pub on_change: Option<String>,
    pub box_size: f32,
    pub active_color: Color,
    pub inactive_color: Color,
}

impl ToggleBase {
    pub fn new(label: impl Into<String>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
            on_change: None,
            box_size: 18.0,
            active_color: Color::rgba(0.941, 0.443, 0.522, 1.0),
            inactive_color: Color::rgba(0.13, 0.14, 0.16, 1.0),
        }
    }

    pub fn with_change(mut self, on_change: impl Into<String>) -> Self {
        self.on_change = Some(on_change.into());
        self
    }
}

impl Widget for ToggleBase {
    fn type_name(&self) -> &str {
        "Toggle"
    }

    fn compute_size(&self, style: &NodeStyle) -> (Option<f32>, Option<f32>) {
        let w = style.width.or_else(|| {
            let estimated = (self.label.len() as f32 * 13.0 * 0.65 + self.box_size + 14.0).max(40.0);
            Some(estimated)
        });
        let h = style.height.or(Some(24.0));
        (w, h)
    }

    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
        let box_top = layout.y + (layout.height - self.box_size) / 2.0;
        let fill = if self.checked {
            self.active_color.clone()
        } else {
            self.inactive_color.clone()
        };

        // Квадрат чекбокса
        dl.add_rect(
            DrawRect::new(layout.x, box_top, self.box_size, self.box_size),
            3.0,
            Some(fill),
            Some(Color::rgba(0.24, 0.25, 0.29, 1.0)),
            1.0,
        );

        // Метка справа
        let text_rect = DrawRect::new(
            layout.x + self.box_size + 8.0,
            layout.y,
            (layout.width - (self.box_size + 8.0)).max(0.0),
            layout.height,
        );
        dl.add_text(
            &self.label,
            text_rect,
            node.style.font_family.clone(),
            13.0,
            Color::rgba(0.9, 0.9, 0.92, 1.0),
            None,
            false,
            false,
        );
    }

    fn hit_test(&self, _node: &UiNode, layout: &ComputedLayout, mx: f32, my: f32) -> Option<HitAction> {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            if let Some(ref handler) = self.on_change {
                return Some(HitAction::ToggleCheckbox(handler.clone()));
            }
        }
        None
    }

    fn cursor(&self, _node: &UiNode, _layout: &ComputedLayout, _mx: f32, _my: f32) -> Option<PointerShape> {
        Some(PointerShape::Hand)
    }
}

// ---------------------------------------------------------------------------
// 5. SliderBase: Базовый класс для слайдеров, регуляторов и прогресс-баров
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SliderBase {
    pub label: String,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub on_change: Option<String>,
    pub track_color: Color,
    pub fill_color: Color,
}

impl SliderBase {
    pub fn new(label: impl Into<String>, min: f32, max: f32, value: f32) -> Self {
        Self {
            label: label.into(),
            min,
            max,
            value: value.clamp(min, max),
            on_change: None,
            track_color: Color::rgba(0.12, 0.13, 0.15, 1.0),
            fill_color: Color::rgba(0.941, 0.443, 0.522, 1.0),
        }
    }

    pub fn with_change(mut self, on_change: impl Into<String>) -> Self {
        self.on_change = Some(on_change.into());
        self
    }

    pub fn ratio(&self) -> f32 {
        if (self.max - self.min).abs() < 0.0001 {
            0.0
        } else {
            ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        }
    }
}

impl Widget for SliderBase {
    fn type_name(&self) -> &str {
        "Slider"
    }

    fn compute_size(&self, style: &NodeStyle) -> (Option<f32>, Option<f32>) {
        (style.width.or(Some(220.0)), style.height.or(Some(36.0)))
    }

    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
        let label_h = 16.0;
        let track_h = 8.0;

        // 1. Метка и значение
        let text_rect = DrawRect::new(layout.x, layout.y, layout.width, label_h);
        let val_text = format!("{}: {:.1}", self.label, self.value);
        dl.add_text(
            &val_text,
            text_rect,
            node.style.font_family.clone(),
            12.0,
            Color::rgba(0.85, 0.85, 0.88, 1.0),
            None,
            false,
            false,
        );

        // 2. Трек
        let track_y = layout.y + label_h + 4.0;
        dl.add_rect(
            DrawRect::new(layout.x, track_y, layout.width, track_h),
            4.0,
            Some(self.track_color.clone()),
            Some(Color::rgba(0.22, 0.23, 0.27, 1.0)),
            1.0,
        );

        // 3. Заполненная часть
        let filled_w = layout.width * self.ratio();
        if filled_w > 0.0 {
            dl.add_rect(
                DrawRect::new(layout.x, track_y, filled_w, track_h),
                4.0,
                Some(self.fill_color.clone()),
                None,
                0.0,
            );
        }
    }

    fn hit_test(&self, node: &UiNode, layout: &ComputedLayout, mx: f32, my: f32) -> Option<HitAction> {
        let inside = mx >= layout.x
            && mx <= (layout.x + layout.width)
            && my >= layout.y
            && my <= (layout.y + layout.height);

        if inside {
            if let Some(ref handler) = self.on_change {
                let ratio = ((mx - layout.x) / layout.width.max(1.0)).clamp(0.0, 1.0);
                let val = self.min + ratio * (self.max - self.min);
                return Some(HitAction::SliderStart {
                    node_id: node.id.clone(),
                    on_change: handler.clone(),
                    min: self.min,
                    max: self.max,
                    val,
                });
            }
        }
        None
    }

    fn cursor(&self, _node: &UiNode, _layout: &ComputedLayout, _mx: f32, _my: f32) -> Option<PointerShape> {
        Some(PointerShape::Hand)
    }
}

// ---------------------------------------------------------------------------
// 6. CardBase: Базовый класс для карточек, панелей и секций меню
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CardBase {
    pub title: Option<String>,
    pub header_height: f32,
    pub base: BaseWidget,
}

impl CardBase {
    pub fn new(title: Option<impl Into<String>>) -> Self {
        Self {
            title: title.map(|t| t.into()),
            header_height: 28.0,
            base: BaseWidget::new()
                .with_bg(Color::rgba(0.12, 0.13, 0.16, 1.0))
                .with_border(Color::rgba(0.22, 0.23, 0.28, 1.0), 1.0, 6.0),
        }
    }
}

impl Widget for CardBase {
    fn type_name(&self) -> &str {
        "Card"
    }

    fn compile(&self, node: &UiNode, layout: &ComputedLayout, dl: &mut DrawList) {
        // Подложка карточки
        self.base.compile_background_with_style(&node.style, layout, dl);

        // Если есть заголовок — рисуем плашку шапки
        if let Some(ref title) = self.title {
            let header_rect = DrawRect::new(layout.x, layout.y, layout.width, self.header_height);
            dl.add_rect(
                header_rect,
                self.base.border_radius,
                Some(Color::rgba(0.15, 0.16, 0.20, 1.0)),
                None,
                0.0,
            );

            // Разделительная линия
            dl.add_line(
                crate::render::draw_list::DrawVec2::new(layout.x, layout.y + self.header_height),
                crate::render::draw_list::DrawVec2::new(layout.x + layout.width, layout.y + self.header_height),
                Color::rgba(0.22, 0.23, 0.28, 1.0),
                1.0,
            );

            // Текст заголовка
            let text_rect = DrawRect::new(
                layout.x + 10.0,
                layout.y,
                layout.width - 20.0,
                self.header_height,
            );
            dl.add_text(
                title,
                text_rect,
                node.style.font_family.clone(),
                12.5,
                Color::rgba(0.92, 0.92, 0.95, 1.0),
                None,
                false,
                true,
            );
        }
    }
}

/// Вспомогательный трейт-расширение для насыщения UiNode пользовательским виджетом
impl UiNode {
    pub fn from_widget<W: Widget + 'static>(id: impl Into<String>, widget: W) -> Self {
        Self::new(id, crate::tree::widgets::ElementKind::Widget(Arc::new(widget)))
    }
}
