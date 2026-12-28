//! Palettes for the app: our own light and dark, plus Adwaita, Breeze,
//! SteamOS and OLED, as in ProtonPlus.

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
        match mode {
            Theme::Adwaita => Self::adwaita(),
            Theme::Breeze => Self::breeze(),
            Theme::Steamos => Self::steamos(),
            Theme::Oled => Self::oled(),
            Theme::System | Theme::Light | Theme::Dark => Self::basic(appearance, mode),
        }
    }

    fn basic(appearance: WindowAppearance, mode: Theme) -> Self {
        let dark = match mode {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark),
            _ => false,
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

    /// GNOME's dark palette.
    fn adwaita() -> Self {
        Self {
            background: rgb(0x1e1e1e),
            text: rgb(0xffffff),
            muted: rgb(0xb0b0b0),
            stripe: rgb(0x252526),
            separator: rgb(0x3d3d3d),
            sidebar: rgb(0x303030),
            hover: rgb(0x353535),
            warning: rgb(0xff7b63),
            field: rgb(0x303030),
            accent: rgb(0x3584e4),
            on_accent: rgb(0xffffff),
            accent_text: rgb(0x62a0ea),
            bar: rgb(0x3584e4),
            success: rgb(0x57e389),
        }
    }

    /// KDE's dark palette.
    fn breeze() -> Self {
        Self {
            background: rgb(0x1b1e20),
            text: rgb(0xeff0f1),
            muted: rgb(0x9aa0a6),
            stripe: rgb(0x202326),
            separator: rgb(0x31363b),
            sidebar: rgb(0x232629),
            hover: rgb(0x2a2e32),
            warning: rgb(0xda4453),
            field: rgb(0x232629),
            accent: rgb(0x3daee9),
            on_accent: rgb(0xffffff),
            accent_text: rgb(0x3daee9),
            bar: rgb(0x3daee9),
            success: rgb(0x27ae60),
        }
    }

    /// Steam Deck's dark blue-grey palette.
    fn steamos() -> Self {
        Self {
            background: rgb(0x10161c),
            text: rgb(0xe6edf3),
            muted: rgb(0x8b98a5),
            stripe: rgb(0x141b22),
            separator: rgb(0x262f38),
            sidebar: rgb(0x171d24),
            hover: rgb(0x1f2831),
            warning: rgb(0xff6b6b),
            field: rgb(0x171d24),
            accent: rgb(0x1a9fff),
            on_accent: rgb(0xffffff),
            accent_text: rgb(0x66c0f4),
            bar: rgb(0x1a9fff),
            success: rgb(0x5bd6a0),
        }
    }

    /// Pure black, for OLED screens.
    fn oled() -> Self {
        Self {
            background: rgb(0x000000),
            text: rgb(0xf5f5f5),
            muted: rgb(0x9a9a9a),
            stripe: rgb(0x0a0a0a),
            separator: rgb(0x1f1f1f),
            sidebar: rgb(0x000000),
            hover: rgb(0x151515),
            warning: rgb(0xf08585),
            field: rgb(0x0d0d0d),
            accent: rgb(0x2563eb),
            on_accent: rgb(0xffffff),
            accent_text: rgb(0x6ea8fe),
            bar: rgb(0x2b7fe0),
            success: rgb(0x6ee7b7),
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
        theme.popover = self.sidebar.into();
        theme.tokens.popover = theme.popover.into();
        theme.popover_foreground = self.text.into();
        // Switches: on is the accent, off a grey that shows on every card.
        theme.primary = self.bar.into();
        theme.tokens.primary = theme.primary.into();
        theme.switch = Rgba { a: 0.5, ..self.muted }.into();
        theme.tokens.switch = theme.switch.into();
    }
}
