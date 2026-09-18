-- crates/lua-gui/scripts/styles/global.lua
-- Глобальная таблица стилей: Графитовый минимализм + Мягкий коралловый розовый акцент

local Styles = {}

Styles.fonts = {
    default = "fonts/JetBrainsMono-Regular.ttf",
    heading = "fonts/JetBrainsMono-Bold.ttf",
    medium  = "fonts/JetBrainsMono-Medium.ttf",
    light   = "fonts/JetBrainsMono-Light.ttf",
    mono    = "fonts/JetBrainsMono-Regular.ttf",
}

Styles.vars = {
    colors = {
        -- Графитовая палитра (основная)
        background         = { r = 0.086, g = 0.090, b = 0.106, a = 0.98 }, -- #16171b
        surface            = { r = 0.114, g = 0.118, b = 0.137, a = 1.0  }, -- #1d1e23
        card               = { r = 0.102, g = 0.106, b = 0.125, a = 1.0  }, -- #1a1b20
        card_border        = { r = 0.165, g = 0.173, b = 0.200, a = 1.0  }, -- #2a2c33
        card_border_light  = { r = 0.220, g = 0.231, b = 0.267, a = 1.0  }, -- #383b44
        input_bg           = { r = 0.078, g = 0.082, b = 0.094, a = 1.0  }, -- #141518

        -- Мягкий кораллово-розовый (акцент)
        primary            = { r = 0.941, g = 0.443, b = 0.522, a = 1.0  }, -- #f07185
        primary_hover      = { r = 0.965, g = 0.533, b = 0.604, a = 1.0  }, -- #f6889a
        primary_muted      = { r = 0.231, g = 0.137, b = 0.169, a = 1.0  }, -- #3b232b
        accent             = { r = 0.941, g = 0.443, b = 0.522, a = 1.0  }, -- #f07185
        accent_soft        = { r = 0.988, g = 0.647, b = 0.702, a = 1.0  }, -- #fca5b3
        accent_glow        = { r = 0.941, g = 0.443, b = 0.522, a = 0.35 },

        -- Типографика и индикаторы
        text               = { r = 0.945, g = 0.949, b = 0.957, a = 1.0  }, -- #f1f2f4
        text_muted         = { r = 0.550, g = 0.565, b = 0.612, a = 1.0  }, -- #8c909c
        text_subtle        = { r = 0.380, g = 0.395, b = 0.440, a = 1.0  }, -- #616570
        success            = { r = 0.340, g = 0.800, b = 0.550, a = 1.0  }, -- #57cc8c
        danger             = { r = 0.920, g = 0.350, b = 0.400, a = 1.0  }, -- #eb5966
    },
    metrics = {
        base_padding = 12.0,
        base_gap     = 8.0,
        radius_sm    = 3.0,
        radius_md    = 6.0,
        radius_lg    = 8.0,
    }
}

Styles.classes = {
    ["window"] = {
        bg = Styles.vars.colors.background,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        padding = 14.0,
        gap = 10.0,
        border_radius = Styles.vars.metrics.radius_md,
        flex_direction = "Column"
    },

    ["header"] = {
        flex_direction = "Row",
        gap = 8.0,
        margin = 0.0
    },

    ["title"] = {
        font_size = 15.0,
        font = Styles.fonts.heading,
        color = Styles.vars.colors.accent,
        text_stroke = {
            color = { r = 0.0, g = 0.0, b = 0.0, a = 0.6 },
            width = 1.0
        }
    },

    ["subtitle"] = {
        font_size = 11.0,
        font = Styles.fonts.default,
        color = Styles.vars.colors.text_muted
    },

    ["card"] = {
        bg = Styles.vars.colors.card,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        padding = 10.0,
        gap = 8.0,
        border_radius = Styles.vars.metrics.radius_sm,
        flex_direction = "Column"
    },

    ["card-elevated"] = {
        bg = Styles.vars.colors.surface,
        border_color = Styles.vars.colors.card_border_light,
        border_width = 1.0,
        padding = 10.0,
        gap = 8.0,
        border_radius = Styles.vars.metrics.radius_sm,
        flex_direction = "Column"
    },

    ["section-title"] = {
        font_size = 10.5,
        font = Styles.fonts.heading,
        color = Styles.vars.colors.accent,
        text_stroke = {
            color = { r = 0.0, g = 0.0, b = 0.0, a = 0.4 },
            width = 1.0
        }
    },

    ["btn-primary"] = {
        bg = Styles.vars.colors.primary,
        border_color = Styles.vars.colors.primary_hover,
        border_width = 1.0,
        height = 28.0,
        padding = 4.0,
        border_radius = Styles.vars.metrics.radius_sm
    },

    ["btn-secondary"] = {
        bg = Styles.vars.colors.card,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        height = 28.0,
        padding = 4.0,
        border_radius = Styles.vars.metrics.radius_sm
    },

    ["btn-danger"] = {
        bg = { r = 0.35, g = 0.12, b = 0.14, a = 1.0 },
        border_color = Styles.vars.colors.danger,
        border_width = 1.0,
        height = 28.0,
        padding = 4.0,
        border_radius = Styles.vars.metrics.radius_sm
    },

    ["text-muted"] = {
        font_size = 11.0,
        font = Styles.fonts.default,
        color = Styles.vars.colors.text_muted
    },

    ["text-code"] = {
        font_size = 11.0,
        font = Styles.fonts.mono,
        color = Styles.vars.colors.accent_soft
    },

    ["badge-coral"] = {
        bg = Styles.vars.colors.primary_muted,
        border_color = Styles.vars.colors.primary,
        border_width = 1.0,
        padding = 4.0,
        border_radius = Styles.vars.metrics.radius_sm,
        flex_direction = "Row"
    },

    ["badge-graphite"] = {
        bg = Styles.vars.colors.input_bg,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        padding = 4.0,
        border_radius = Styles.vars.metrics.radius_sm,
        flex_direction = "Row"
    }
}

return Styles
