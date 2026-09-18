# Lua GUI Engine (`lua-gui`)

Легковесный кроссплатформенный GUI-движок с разделением ответственности: **Lua** отвечает за верстку, стейт-менеджмент и логику интерфейса, а **Rust** — за низкоуровневые вычисления, расчет геометрии (Flexbox) и рендеринг.

Подходит для Windows, Linux и Android, а также для оверлеев и инструментов.

---

## Ключевые возможности

1. **Декларативный Lua DSL**:
   * Создание интерфейса в стиле современных UI-фреймворков (`ui.Window`, `ui.Container`, `ui.Text`, `ui.Button`).
2. **CSS-подобная система стилей и каскада**:
   * Глобальные файлы стилей (`assets/styles/global.lua`) с переменными, шрифтами и переиспользуемыми классами (`class = "card"`, `class = "btn-primary"`).
3. **Layout Engine на чистом Rust (Taffy)**:
   * Мгновенный расчет Flexbox и Box-модели с поддержкой отступов, скруглений (`border_radius`), flex-direction и выравнивания.
4. **Кроссплатформенный AssetManager**:
   * Поддержка загрузки файлов с диска для Live Hot-Reload во время разработки.
   * Поддержка статически вшитых ассетов (`register_embedded`) для автономных DLL и Android APK.
5. **Антиалиасинг и сглаживание**:
   * Рендеринг шрифтов с субпиксельным сглаживанием (`CLEARTYPE_QUALITY`).
   * Скругленные прямоугольники (`border_radius`) через Win32 GDI `RoundRect` без грубых краев.
   * Безопасный откат (fallback) на системные шрифты, если файл шрифта отсутствует.
6. **Двусторонний IPC (Rust ↔ Lua)**:
   * Вызов Rust-команд из Lua через `engine.invoke("command_name", payload)`.
   * Вызов Lua-обработчиков событий из Rust через `script_engine.trigger_event("event_name", payload)`.

---

## Архитектура Demo Menu (ImGui-Style)

В папке `assets/demo/` реализован пример модульного меню в стиле ImGui:

```text
assets/
├── styles/
│   └── global.lua       # Глобальные токены, палитра цветов, CSS-классы
└── demo/
    ├── menu.lua         # Главный координатор: состояние меню, табы, IPC
    ├── widgets.lua      # Переиспользуемые виджеты (Checkbox, Section...)
    └── tabs/
        ├── esp.lua      # Вкладка Visuals / ESP
        ├── aimbot.lua   # Вкладка Combat / Aimbot
        └── misc.lua     # Вкладка Misc / Diagnostics
```

### Пример подключения модулей в Lua:
```lua
local styles = engine.require_asset("styles/global.lua")
ui.load_styles(styles)

local esp_tab = engine.require_asset("demo/tabs/esp.lua")
local aimbot_tab = engine.require_asset("demo/tabs/aimbot.lua")

function render()
    return ui.Window {
        class = "window",
        children = {
            -- Вкладка рендерится динамически в зависимости от state.active_tab
            esp_tab.render(state)
        }
    }
end
```

---

## Запуск примеров и дизайнера

### 1. Live UI Designer (Hot-Reload)
Запускает отдельное окно предварительного просмотра с мгновенным обновлением интерфейса при сохранении `app.lua`:
```powershell
cargo run --bin designer --manifest-path crates/lua-gui/Cargo.toml
```

### 2. ImGui-Style Demo Menu Example
Запускает интерактивный пример с несколькими скриптами, переключением табов и Rust IPC:
```powershell
cargo run --example demo_menu --manifest-path crates/lua-gui/Cargo.toml
```

### 3. Базовый пример
```powershell
cargo run --example basic --manifest-path crates/lua-gui/Cargo.toml
```
