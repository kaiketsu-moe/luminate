# Lua GUI Engine (`lua-gui`)

Легковесный модульный GUI-движок с разделением ответственности: **Lua** отвечает за декларативную верстку, стейт-менеджмент и логику интерфейса, а **Rust** — за низкоуровневые вычисления, расчет геометрии (Flexbox через Taffy), диспетчеризацию ввода и рендеринг через архитектуру **`DrawList`**.

Движок спроектирован для создания красивых, быстрых и полностью кастомизируемых меню, оверлеев и инструментов для Windows, Linux и Android.

---

## Ключевые возможности

1. **Декларативный Lua DSL**:
   * Создание интерфейса в стиле современных UI-фреймворков (`ui.Window`, `ui.Container`, `ui.Text`, `ui.Button`, `ui.Checkbox`, `ui.Slider`, `ui.ColorPicker`).
   * Богатый набор ImGui-виджетов: `ui.ComboBox`, `ui.SelectableList`, `ui.ListBox`, `ui.Tooltip`, `ui.TreeView`, `ui.InputText`, `ui.InputNumber`, `ui.RadioButton`, `ui.Separator`.
2. **CSS-подобная система стилей и каскада**:
   * Глобальные таблицы стилей (`assets/styles/global.lua` или `scripts/styles/global.lua`) с переменными, шрифтами и переиспользуемыми классами (`class = "card"`, `class = "btn-primary"`).
3. **Архитектура `DrawList` (Промежуточный слой рендеринга)**:
   * Интерфейс компилируется в плоский поток команд (`DrawCmd::Rect`, `DrawCmd::Line`, `DrawCmd::Circle`, `DrawCmd::Text`, `DrawCmd::PushClipRect` / `PopClipRect`).
   * Рендерер отделен от виджетов, что позволяет легко менять бэкенд вывода (Win32 GDI/GDI+, DirectX 11/12, Vulkan).
   * Поддержка отрисовки высоконагруженного ESP (тысячи линий, скелетов костей, боксов) напрямую через `DrawList`.
4. **Управление курсором (Pointer / Cursor States)**:
   * Автоматическое переключение и возврат курсора в дефолтное состояние при уходе с интерактивных элементов (решение проблемы "залипания" курсора загрузки/ресайза).
   * Поддержка явного указания формы курсора (`cursor = "hand" | "text" | "wait" | "crosshair" | "size_all" ...`) и API `engine.set_pointer(...)` / `engine.reset_pointer()`.
5. **Единый фасад `GuiContext`**:
   * Инкапсулирует `ScriptEngine`, `LayoutEngine`, `InputState` и `Renderer`.
   * Обеспечивает обработку сообщений окна, Drag & Drop, Hit-Testing и отрисовку в 3 строки кода:
     ```rust
     gui.update(&state, width, height);
     gui.handle_win32_message(hwnd, msg, wparam, lparam);
     gui.render(hdc);
     ```
6. **Layout Engine на чистом Rust (Taffy)**:
   * Мгновенный расчет Flexbox (CSS Flexbox) за микросекунды с поддержкой padding, margin, gap, скруглений (`border_radius`) и flex-direction.
7. **Кроссплатформенный `AssetManager`**:
   * Двойная стратегия поиска: чтение с диска для мгновенного Live Hot-Reload во время верстки или статически вшитые ассеты (`register_embedded`) для автономных DLL и мобильных APK.
8. **Антиалиасинг и субпиксельное сглаживание**:
   * Рендеринг шрифтов с субпиксельным качеством (`CLEARTYPE_QUALITY`).
   * Векторные скругления и контуры через GDI+ AntiAlias без пиксельных артефактов.
   * Безопасный откат (fallback) на системные шрифты (`Segoe UI`), если файл шрифта отсутствует.
9. **Двусторонний IPC (Rust ↔ Lua)**:
   * Вызов нативных Rust-команд из Lua через `engine.invoke("command_name", payload)`.
   * Вызов Lua-обработчиков событий из Rust через `script_engine.trigger_event("event_name", payload)`.

---

## Сравнение: `lua-gui` vs `Dear ImGui`

| Критерий | Dear ImGui (C++) | Наш `lua-gui` (Rust + Lua) |
| :--- | :--- | :--- |
| **Парадигма** | **Чистый Immediate Mode:** код логики и рендеринга выполняется одновременно каждый кадр (`if (ImGui::Button()) { ... }`). | **Retained / Declarative Virtual Tree:** Lua декларативно описывает структуру, Rust компилирует граф в Taffy Flexbox, затем рендерит. Ближе к архитектуре **React / Flutter / Slint**. |
| **Скриптинг и Hot-Reload** | Требует перекомпиляции C++ кода (либо внешних громоздких биндингов через Sol2). | **Встроенный Live Hot-Reload:** меняете `.lua` скрипты на диске — меню и стили мгновенно обновляются в работающем приложении без перезапуска и пересборки. |
| **Верстка и выравнивание** | Ручные отступы, `SameLine()`, фиксированные пиксельные координаты. Сложно верстать адаптивные и резиновые сетки. | **Полноценный CSS Flexbox (Taffy):** автоматические строки (`Row`), колонки (`Column`), адаптивные `gap`, динамическое выравнивание и вложенность. |
| **Стилизация и темы** | Структура `ImGuiStyle` с глобальными enum-константами цветов. Кастомные темы громоздки в поддержке. | **CSS-подобный Stylesheet (`global.lua`):** классы, шрифты, токены палитры, наследование и каскадное переопределение. |
| **Состояние (State)** | Внутренний static стек по `ImGuiID` (частые коллизии ID, требующие вызовов `PushID/PopID`). | **Явное реактивное состояние в Lua:** единая таблица `state = { ... }`, изолированность данных и предсказуемость. |
| **Рендеринг примитивов** | Генерирует `ImDrawList` (массив вершин/индексов) для DirectX/OpenGL/Vulkan. | **Архитектура `DrawList`:** поток команд (`DrawCmd::Rect`, `Line`, `Circle`, `Text`, `ClipRect`) с бэкендом Win32 GDI/GDI+ и готовой базой для DirectX 11/12. |
| **Курсоры и ввод** | Ручная установка курсора через `ImGui::SetMouseCursor`. | **Автоматический Hit-Testing и разрешение курсора:** форма указателя возвращается в `default` или переключается на основе дерева нод и настроек. |

---

## Архитектура модулей

```text
crates/lua-gui/src/
├── context.rs           # GuiContext: единый фасад управления UI, вводом и рендерингом
├── draw_list.rs         # Поток команд отрисовки: Rect, Line, Circle, Text, Scissor/ClipRect
├── draw_list_builder.rs # Компиляция UiNode и Taffy-лейаутов в DrawList
├── input.rs             # Диспетчеризация мыши, Hit-Testing, Drag State, разрешение курсора
├── pointer.rs           # PointerShape (Hand, Text, Wait, SizeAll, Crosshair...) и Win32 курсоры
├── tree.rs              # Описание графа UI: UiNode, NodeStyle, ElementKind (все виджеты)
├── layout.rs            # Интеграция с Taffy (Flexbox расчет геометрии)
├── script.rs            # mlua runtime, Lua DSL, IPC и парсинг нод
├── renderer.rs          # Win32GdiRenderer (выполнение команд DrawList, кэш шрифтов, GDI+)
├── custom.rs            # Реестр пользовательских рендереров (CustomElementRegistry)
└── assets.rs            # AssetManager (шрифты, скрипты, темы)
```

---

## Запуск примеров и инструментов

### 1. Standalone ImGui Demo Menu (на базе `GuiContext` и `DrawList`)
Запускает интерактивное окно с полным набором виджетов (вкладки, комбобоксы, пикер цветов, радиокнопки, деревья, списки, бейджи):
```powershell
cargo run --example demo_menu --manifest-path crates/lua-gui/Cargo.toml
```

### 2. Live UI Designer (Hot-Reload)
Запускает отдельное окно предварительного просмотра с автоперезагрузкой интерфейса при каждом сохранении `app.lua`:
```powershell
cargo run --bin designer --manifest-path crates/lua-gui/Cargo.toml
```

### 3. Базовый headless-пример
```powershell
cargo run --example basic --manifest-path crates/lua-gui/Cargo.toml
```
