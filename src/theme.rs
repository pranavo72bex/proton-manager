//! EDM's dark and light palettes.

use gpui::{App, Rgba, WindowAppearance, rgb};

use crate::settings::Theme;

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub stripe: Rgba,
    pub separator: Rgba,
    pub sidebar: Rgba,
    pub hover: Rgba,
    pub warning: Rgba,
    pub field: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub accent_text: Rgba,
    pub bar: Rgba,
    pub success: Rgba,
}

impl Palette {
    pub fn of(appearance: WindowAppearance, mode: Theme) -> Self {
        let dark = match mode {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark),
        };
        if dark {
            Self {
                background: rgb(0x161618),
                text: rgb(0xededec),
                muted: rgb(0x8a8a93),
                stripe: rgb(0x1b1b1e),
                separator: rgb(0x27272a),
                sidebar: rgb(0x121214),
                hover: rgb(0x202023),
                warning: rgb(0xf08585),
                field: rgb(0x121214),
                accent: rgb(0x2563eb),
                on_accent: rgb(0xffffff),
                accent_text: rgb(0x6ea8fe),
                bar: rgb(0x2b7fe0),
                success: rgb(0x6ee7b7),
            }
        } else {
            Self {
                background: rgb(0xffffff),
                text: rgb(0x18181b),
                muted: rgb(0x52525b),
                stripe: rgb(0xfafaf9),
                separator: rgb(0xe8e7e4),
                sidebar: rgb(0xfbfbfa),
                hover: rgb(0xefefed),
                warning: rgb(0xb91c1c),
                field: rgb(0xf7f7f5),
                accent: rgb(0x18181b),
                on_accent: rgb(0xffffff),
                accent_text: rgb(0x1a6bc4),
                bar: rgb(0x2b7fe0),
                success: rgb(0x15803d),
            }
        }
    }

    pub fn chosen(self) -> Rgba {
        Rgba { a: 0.08, ..self.bar }
    }

    /// Gives gpui-component's own widgets (title bar, search field) the same colours.
    pub fn apply(self, cx: &mut App) {
        let theme = gpui_component::Theme::global_mut(cx);
        theme.background = self.background.into();
        theme.foreground = self.text.into();
        theme.muted_foreground = self.muted.into();
        theme.border = self.separator.into();
        theme.input = self.separator.into();
        theme.ring = self.accent_text.into();
        theme.caret = self.text.into();
        theme.title_bar = self.sidebar.into();
        theme.title_bar_border = self.separator.into();
        theme.secondary_hover = self.hover.into();
        theme.popover = self.hover.into();
        theme.popover_foreground = self.text.into();
    }
}
