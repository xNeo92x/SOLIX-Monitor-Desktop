//! Eingebettete SVG-Icons (identisch zu den Symbolen der Original-Oberfläche).

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sun,
    Home,
    Grid,
    Battery,
    Settings,
    Widget,
    Theme,
    Refresh,
    Close,
    Bolt,
    Download,
    Tree,
}

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Icon::Sun => "icons/sun.svg",
            Icon::Home => "icons/home.svg",
            Icon::Grid => "icons/grid.svg",
            Icon::Battery => "icons/battery.svg",
            Icon::Settings => "icons/settings.svg",
            Icon::Widget => "icons/widget.svg",
            Icon::Theme => "icons/theme.svg",
            Icon::Refresh => "icons/refresh.svg",
            Icon::Close => "icons/close.svg",
            Icon::Bolt => "icons/bolt.svg",
            Icon::Download => "icons/download.svg",
            Icon::Tree => "icons/tree.svg",
        }
    }
}

const FILES: &[(&str, &[u8])] = &[
    ("icons/sun.svg", include_bytes!("../assets/icons/sun.svg")),
    ("icons/home.svg", include_bytes!("../assets/icons/home.svg")),
    ("icons/grid.svg", include_bytes!("../assets/icons/grid.svg")),
    ("icons/battery.svg", include_bytes!("../assets/icons/battery.svg")),
    ("icons/settings.svg", include_bytes!("../assets/icons/settings.svg")),
    ("icons/widget.svg", include_bytes!("../assets/icons/widget.svg")),
    ("icons/theme.svg", include_bytes!("../assets/icons/theme.svg")),
    ("icons/refresh.svg", include_bytes!("../assets/icons/refresh.svg")),
    ("icons/close.svg", include_bytes!("../assets/icons/close.svg")),
    ("icons/bolt.svg", include_bytes!("../assets/icons/bolt.svg")),
    ("icons/download.svg", include_bytes!("../assets/icons/download.svg")),
    ("icons/tree.svg", include_bytes!("../assets/icons/tree.svg")),
];

/// Asset-Quelle für GPUI. Wird beim Erzeugen der `Application` gesetzt.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, data)| Cow::Borrowed(*data)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(FILES
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}
