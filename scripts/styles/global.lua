local Styles = {}

Styles.fonts = {
    default = "fonts/Inter-Regular.ttf",
    heading = "fonts/Inter-Bold.ttf",
    mono = "fonts/JetBrainsMono-Regular.ttf",
    icons = "fonts/LucideIcons.ttf",
}

Styles.vars = {
    colors = {
        background = { r = 0.11, g = 0.12, b = 0.14, a = 1.0 },
        card = { r = 0.15, g = 0.16, b = 0.18, a = 1.0 },
        card_border = { r = 0.22, g = 0.24, b = 0.28, a = 1.0 },
        primary = { r = 0.25, g = 0.55, b = 0.95, a = 1.0 },
        accent = { r = 0.20, g = 0.80, b = 0.60, a = 1.0 },
        text = { r = 0.95, g = 0.95, b = 0.95, a = 1.0 },
        text_muted = { r = 0.65, g = 0.65, b = 0.68, a = 1.0 },
        danger = { r = 0.90, g = 0.25, b = 0.25, a = 1.0 },
    },
    metrics = {
        base_padding = 12.0,
        base_gap = 8.0,
        radius_sm = 4.0,
        radius_md = 8.0,
        radius_lg = 12.0,
    }
}

Styles.classes = {
    ["window"] = {
        bg = Styles.vars.colors.background,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        padding = 16.0,
        gap = 12.0,
        border_radius = Styles.vars.metrics.radius_md,
        flex_direction = "Column"
    },

    ["header"] = {
        flex_direction = "Row",
        gap = 8.0,
        margin = 0.0
    },

    ["title"] = {
        font_size = 17.0,
        font = Styles.fonts.heading,
        color = Styles.vars.colors.accent,
        text_stroke = {
            color = { r = 0.0, g = 0.0, b = 0.0, a = 0.8 },
            width = 1.0
        }
    },

    ["card"] = {
        bg = Styles.vars.colors.card,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        padding = 12.0,
        gap = 8.0,
        border_radius = Styles.vars.metrics.radius_sm,
        flex_direction = "Column"
    },

    ["btn-primary"] = {
        bg = Styles.vars.colors.primary,
        border_color = { r = 0.4, g = 0.65, b = 1.0, a = 0.8 },
        border_width = 1.0,
        height = 32.0,
        padding = 6.0,
        border_radius = Styles.vars.metrics.radius_sm
    },

    ["btn-secondary"] = {
        bg = Styles.vars.colors.card,
        border_color = Styles.vars.colors.card_border,
        border_width = 1.0,
        height = 32.0,
        padding = 6.0,
        border_radius = Styles.vars.metrics.radius_sm
    },

    ["text-muted"] = {
        font_size = 12.0,
        font = Styles.fonts.default,
        color = Styles.vars.colors.text_muted
    }
}

return Styles
