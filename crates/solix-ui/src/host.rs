//! Schnittstelle zwischen der gemeinsamen Oberfläche und der jeweiligen
//! Plattform (Desktop oder Android).

use std::path::PathBuf;
use std::sync::Arc;

use solix_core::reader::Connector;

/// Wie die Plattform mit Updates umgeht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateMode {
    /// Keine Update-Prüfung.
    Disabled,
    /// Nur prüfen; die Installation erfolgt über einen Link (Android-APK).
    NotifyOnly,
    /// Herunterladen, prüfen und die laufende Programmdatei ersetzen.
    SelfReplace,
    /// Herunterladen, prüfen und dem Paketinstaller des Systems übergeben
    /// (Android-APK). Der Benutzer bestätigt die Installation dort.
    PackageInstaller,
}

/// Ob die Anwendung fest installiert ist (nur Desktop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installation {
    /// Plattform installiert selbst (Android) – keine Anzeige.
    Unsupported,
    /// Läuft aus dem Installationsordner.
    Installed,
    /// Läuft z. B. aus dem Download-Ordner.
    Portable,
}

pub trait Host: 'static {
    /// Ordner für `settings.json` und `history.json`.
    fn config_dir(&self) -> Option<PathBuf>;

    /// Ob der Verlauf zwischen Starts erhalten bleiben soll.
    fn persist_history(&self) -> bool {
        true
    }

    /// Desktop: kompaktes, stets sichtbares Widget-Fenster.
    fn supports_widget_mode(&self) -> bool {
        false
    }

    /// Kompakte Darstellung erzwingen (z. B. sehr schmale Displays).
    fn is_touch(&self) -> bool {
        false
    }

    /// Bereiche, die von Status- und Navigationsleiste verdeckt werden
    /// (oben, unten, links, rechts) in logischen Pixeln.
    fn safe_area(&self) -> (f32, f32, f32, f32) {
        (0., 0., 0., 0.)
    }

    /// Optionaler eigener Socket-Aufbau (Android: über WLAN routen).
    fn connector(&self) -> Option<Arc<Connector>> {
        None
    }

    /// Ein Textfeld hat den Fokus erhalten (Android: Bildschirmtastatur).
    fn text_input_focused(&self, _numeric: bool) {}

    /// Kein Textfeld ist mehr fokussiert.
    fn text_input_blurred(&self) {}

    /// Öffnet eine URL im Browser.
    fn open_url(&self, url: &str);

    /// GitHub-Repository `owner/name`, dessen Releases abgefragt werden.
    fn update_repo(&self) -> &'static str;

    /// Dateiname des Release-Assets für diese Plattform.
    fn update_asset_name(&self) -> &'static str;

    fn update_mode(&self) -> UpdateMode;

    /// Ersetzt die laufende Programmdatei durch `data` (nur `SelfReplace`).
    fn install_update(&self, _data: Vec<u8>) -> Result<(), String> {
        Err(solix_core::i18n::t(
            "Automatic installation is not supported on this system.",
            "Automatische Installation wird auf diesem System nicht unterstützt.",
        )
        .into())
    }

    /// Startet die Anwendung neu (nach einer Installation).
    fn restart(&self) {}

    /// Öffnet den Paketinstaller erneut für das bereits geladene Update
    /// (nur `PackageInstaller`).
    fn open_installer(&self) -> Result<(), String> {
        Err(solix_core::i18n::t(
            "Automatic installation is not supported on this system.",
            "Automatische Installation wird auf diesem System nicht unterstützt.",
        )
        .into())
    }

    fn installation(&self) -> Installation {
        Installation::Unsupported
    }

    /// Installiert fest (Menüeintrag, Symbol) und startet die installierte Kopie.
    fn install_app(&self) -> Result<(), String> {
        Err(solix_core::i18n::t(
            "Installation is not supported on this system.",
            "Installation wird auf diesem System nicht unterstützt.",
        )
        .into())
    }
}
