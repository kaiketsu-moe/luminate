use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PointerShape {
    #[default]
    Default,     // Обычная стрелка (Arrow)
    Hand,        // Рука/указатель для кнопок и ссылок
    Text,        // I-Beam курсор для ввода текста
    Crosshair,   // Перекрестие
    Wait,        // Песочные часы / Загрузка (Wait / Hourglass)
    Progress,    // Стрелка с индикатором загрузки (AppStarting)
    NotAllowed,  // Запрещено / недоступно (No)
    SizeAll,     // Перемещение (Move)
    SizeNS,      // Вертикальный ресайз
    SizeWE,      // Горизонтальный ресайз
    SizeNESW,    // Диагональный ресайз
    SizeNWSE,    // Диагональный ресайз
    Help,        // Справка / вопросительный знак
    None,        // Скрытый курсор
}

impl PointerShape {
    pub fn from_str_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "default" | "arrow" => PointerShape::Default,
            "hand" | "pointer" => PointerShape::Hand,
            "text" | "ibeam" => PointerShape::Text,
            "crosshair" | "cross" => PointerShape::Crosshair,
            "wait" | "busy" | "loading" | "hourglass" => PointerShape::Wait,
            "progress" | "working" | "appstarting" => PointerShape::Progress,
            "not_allowed" | "no" | "forbidden" => PointerShape::NotAllowed,
            "size_all" | "move" => PointerShape::SizeAll,
            "size_ns" | "ns_resize" | "resize_vertical" => PointerShape::SizeNS,
            "size_we" | "we_resize" | "resize_horizontal" => PointerShape::SizeWE,
            "size_nesw" => PointerShape::SizeNESW,
            "size_nwse" => PointerShape::SizeNWSE,
            "help" => PointerShape::Help,
            "none" | "hidden" => PointerShape::None,
            _ => PointerShape::Default,
        }
    }

    pub fn to_str_name(&self) -> &'static str {
        match self {
            PointerShape::Default => "default",
            PointerShape::Hand => "hand",
            PointerShape::Text => "text",
            PointerShape::Crosshair => "crosshair",
            PointerShape::Wait => "wait",
            PointerShape::Progress => "progress",
            PointerShape::NotAllowed => "not_allowed",
            PointerShape::SizeAll => "size_all",
            PointerShape::SizeNS => "size_ns",
            PointerShape::SizeWE => "size_we",
            PointerShape::SizeNESW => "size_nesw",
            PointerShape::SizeNWSE => "size_nwse",
            PointerShape::Help => "help",
            PointerShape::None => "none",
        }
    }
}

#[cfg(windows)]
pub mod win32 {
    use super::PointerShape;
    use windows::Win32::UI::WindowsAndMessaging::{
        LoadCursorW, SetCursor, HCURSOR, IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND,
        IDC_HELP, IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE,
        IDC_SIZEWE, IDC_WAIT,
    };

    pub fn get_win32_cursor(shape: PointerShape) -> HCURSOR {
        let cursor_id = match shape {
            PointerShape::Default => IDC_ARROW,
            PointerShape::Hand => IDC_HAND,
            PointerShape::Text => IDC_IBEAM,
            PointerShape::Crosshair => IDC_CROSS,
            PointerShape::Wait => IDC_WAIT,
            PointerShape::Progress => IDC_APPSTARTING,
            PointerShape::NotAllowed => IDC_NO,
            PointerShape::SizeAll => IDC_SIZEALL,
            PointerShape::SizeNS => IDC_SIZENS,
            PointerShape::SizeWE => IDC_SIZEWE,
            PointerShape::SizeNESW => IDC_SIZENESW,
            PointerShape::SizeNWSE => IDC_SIZENWSE,
            PointerShape::Help => IDC_HELP,
            PointerShape::None => return HCURSOR(std::ptr::null_mut()),
        };

        unsafe { LoadCursorW(None, cursor_id).unwrap_or(HCURSOR(std::ptr::null_mut())) }
    }

    /// Установить текущий указатель Windows.
    /// Возвращает предыдущий дескриптор курсора.
    pub fn apply_win32_cursor(shape: PointerShape) -> HCURSOR {
        if shape == PointerShape::None {
            unsafe { SetCursor(None) }
        } else {
            let cursor = get_win32_cursor(shape);
            unsafe { SetCursor(Some(cursor)) }
        }
    }
}
