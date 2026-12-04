use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Erlaubte Aktualisierungsintervalle in Sekunden.
pub const REFRESH_CHOICES: [u64; 5] = [2, 5, 10, 30, 60];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemePreference {
    /// Reihenfolge wie im Original: System → Dunkel → Hell → System.
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => crate::i18n::t("System theme", "Systemdarstellung"),
            Self::Dark => crate::i18n::t("Dark theme", "Dunkle Darstellung"),
            Self::Light => crate::i18n::t("Light theme", "Helle Darstellung"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub unit_id: u8,
    pub refresh_seconds: u64,
    pub demo_mode: bool,
    pub theme: ThemePreference,
    /// Beim Start automatisch nach Updates suchen.
    pub auto_update_check: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: "192.168.178.100".into(),
            port: 502,
            unit_id: 1,
            refresh_seconds: 5,
            demo_mode: true,
            theme: ThemePreference::System,
            auto_update_check: true,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if !self.demo_mode && self.host.trim().is_empty() {
            return Err(crate::i18n::t("Please enter a local IP address.", "Bitte eine lokale IP-Adresse eintragen.").into());
        }
        if self.port == 0 {
            return Err(crate::i18n::t("The port must be between 1 and 65535.", "Der Port muss zwischen 1 und 65535 liegen.").into());
        }
        if !(1..=247).contains(&self.unit_id) {
            return Err(crate::i18n::t("The device ID must be between 1 and 247.", "Die Geräte-ID muss zwischen 1 und 247 liegen.").into());
        }
        if !REFRESH_CHOICES.contains(&self.refresh_seconds) {
            return Err(crate::i18n::t("Invalid refresh interval.", "Ungültiges Aktualisierungsintervall.").into());
        }
        Ok(())
    }

    /// Lädt Einstellungen; bei fehlender oder defekter Datei gelten Standardwerte.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|error| error.to_string())?;
        fs::write(path, json).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_of_previous_version() {
        // Dateiformat der Tauri-Version bleibt kompatibel.
        let old = r#"{"host":"10.0.0.5","port":502,"unitId":1,"refreshSeconds":10,"demoMode":false}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.host, "10.0.0.5");
        assert_eq!(settings.refresh_seconds, 10);
        assert!(settings.auto_update_check);
        assert_eq!(settings.theme, ThemePreference::System);
    }

    #[test]
    fn validates() {
        let mut settings = Settings::default();
        assert!(settings.validate().is_ok());
        settings.unit_id = 0;
        assert!(settings.validate().is_err());
        settings.unit_id = 1;
        settings.refresh_seconds = 3;
        assert!(settings.validate().is_err());
    }
}
