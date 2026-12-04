//! Plattformunabhängiger Kern von SOLIX Monitor.
//!
//! Dieses Crate enthält keinerlei UI-Code und wird sowohl von der
//! Desktop-Anwendung (Linux/Windows) als auch von der Android-App genutzt.
//!
//! * [`modbus`] – rein lesender Modbus-TCP-Client (`FC03`/`FC04`)
//! * [`reader`] – liest einen vollständigen [`Snapshot`] (live oder Demo)
//! * [`settings`] – Verbindungseinstellungen inkl. Validierung und Persistenz
//! * [`history`] – 60-Minuten-Leistungsverlauf
//! * [`i18n`] – English/German texts, chosen from the system language
//! * [`format`] – Anzeigeformatierung (W/kW, kWh/MWh)
//! * [`update`] – Abgleich mit GitHub-Releases (Feature `update-check`)

pub mod format;
pub mod history;
pub mod i18n;
pub mod modbus;
pub mod model;
pub mod reader;
pub mod settings;
#[cfg(feature = "update-check")]
pub mod update;
pub mod version;

pub use history::{History, HistoryPoint};
pub use model::Snapshot;
pub use reader::{demo_snapshot, read_snapshot};
pub use settings::{Settings, ThemePreference};

/// Aktuelle Unix-Zeit in Millisekunden.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
