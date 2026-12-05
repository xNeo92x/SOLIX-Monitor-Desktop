//! Gemeinsame GPUI-Oberfläche von SOLIX Monitor.
//!
//! Die Oberfläche bildet die Struktur der ursprünglichen HTML/CSS-Version
//! nach: Kopfzeile, Energiefluss, Akkuring, Kennzahlen, 60-Minuten-Verlauf,
//! Geräteinformationen, Einstellungsdialog und Widget-Modus. Das Layout
//! passt sich wie die CSS-Media-Queries an die Fensterbreite an und wird
//! unverändert auch von der Android-App verwendet.

mod app;
pub mod assets;
pub mod festive;
mod graphics;
pub mod host;
pub mod theme;
mod widgets;

pub use app::{AppEvent, SolixApp};
pub use assets::Assets;
pub use host::{Host, Installation, UpdateMode};

/// Initialisiert GPUI-Kit (Eingabefelder, Fokusverwaltung, Theme).
pub fn init(cx: &mut gpui::App) {
    gpui_kit::init(cx);
}
