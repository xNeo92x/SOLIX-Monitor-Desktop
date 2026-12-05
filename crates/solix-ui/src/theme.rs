//! Material-3-Farbschema der ursprünglichen Oberfläche (styles.css).

use gpui::{BoxShadow, Hsla, point, px, rgb};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub primary_container: Hsla,
    pub on_primary_container: Hsla,
    pub surface: Hsla,
    pub surface_low: Hsla,
    pub surface_high: Hsla,
    pub surface_card: Hsla,
    pub on_surface: Hsla,
    pub on_surface_variant: Hsla,
    pub outline: Hsla,
    pub outline_soft: Hsla,
    pub solar: Hsla,
    pub home: Hsla,
    pub battery: Hsla,
    pub grid: Hsla,
    pub violet: Hsla,
    pub danger: Hsla,
    pub shadow: Hsla,
    /// Weihnachts-Theme aktiv (Lichterkette, Schnee, festliche Akzente).
    pub festive: bool,
    /// Festliches Rot (Logo, Lichter, Farbverlauf).
    pub berry: Hsla,
    /// Festliches Gold (Gruß, Stern, Lichter).
    pub gold: Hsla,
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

/// Entspricht `color-mix(in srgb, color X%, transparent)`.
pub fn alpha(color: Hsla, value: f32) -> Hsla {
    Hsla { a: color.a * value, ..color }
}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            primary: hex(0x006c4c),
            on_primary: hex(0xffffff),
            primary_container: hex(0x8cf8cb),
            on_primary_container: hex(0x002116),
            surface: hex(0xf7faf7),
            surface_low: hex(0xf0f4f0),
            surface_high: hex(0xe8eee9),
            surface_card: alpha(hex(0xffffff), 0.88),
            on_surface: hex(0x191c1a),
            on_surface_variant: hex(0x404943),
            outline: hex(0x707973),
            outline_soft: hex(0xc0c9c3),
            solar: hex(0xf5a900),
            home: hex(0x00a878),
            battery: hex(0x00a878),
            grid: hex(0x3578e5),
            violet: hex(0x7c5cff),
            danger: hex(0xba1a1a),
            shadow: alpha(hex(0x20372c), 0.09),
            festive: false,
            berry: hex(0xc62828),
            gold: hex(0xb7860b),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            primary: hex(0x70dbb0),
            on_primary: hex(0x003828),
            primary_container: hex(0x00513a),
            on_primary_container: hex(0x8cf8cb),
            surface: hex(0x101412),
            surface_low: hex(0x171b19),
            surface_high: hex(0x232925),
            surface_card: alpha(hex(0x1c211e), 0.94),
            on_surface: hex(0xe1e3df),
            on_surface_variant: hex(0xc0c9c3),
            outline: hex(0x8a938d),
            outline_soft: hex(0x3f4943),
            shadow: alpha(hex(0x000000), 0.24),
            berry: hex(0xef5350),
            gold: hex(0xf2c14e),
            ..Self::light()
        }
    }

    /// Weihnachts-Variante: Tannengrün, Beerenrot und Gold auf warmem
    /// Untergrund (hell) bzw. tiefem Nachtgrün (dunkel). Die Energiefarben
    /// bleiben unverändert, damit die Werte gleich lesbar sind.
    pub fn christmas(dark: bool) -> Self {
        if dark {
            Self {
                primary: hex(0x8fd9a4),
                on_primary: hex(0x00391b),
                primary_container: hex(0x1d5130),
                on_primary_container: hex(0xabf5bf),
                surface: hex(0x0c1410),
                surface_low: hex(0x121c16),
                surface_high: hex(0x1d2a22),
                surface_card: alpha(hex(0x15201a), 0.94),
                outline_soft: hex(0x34463a),
                festive: true,
                ..Self::dark()
            }
        } else {
            Self {
                primary: hex(0x1e6b3a),
                primary_container: hex(0xb8f0c4),
                on_primary_container: hex(0x00210c),
                surface: hex(0xfbf8f2),
                surface_low: hex(0xf5f0e7),
                surface_high: hex(0xece5d8),
                surface_card: alpha(hex(0xffffff), 0.9),
                outline_soft: hex(0xd9cfc0),
                shadow: alpha(hex(0x4a2c1a), 0.10),
                festive: true,
                ..Self::light()
            }
        }
    }

    /// `--shadow` aus dem Original.
    pub fn card_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.shadow,
            offset: point(px(0.), px(if self.dark { 16. } else { 12. })),
            blur_radius: px(if self.dark { 38. } else { 34. }),
            spread_radius: px(0.),
            inset: false,
        }]
    }
}
