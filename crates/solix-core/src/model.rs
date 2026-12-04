use serde::{Deserialize, Serialize};

use crate::i18n::t;

/// Momentaufnahme aller angezeigten Werte der Solarbank.
///
/// Vorzeichenkonvention (wie im Original):
/// * `battery_w > 0` → Entladung, `< 0` → Ladung
/// * `grid_w > 0` → Netzbezug, `< 0` → Einspeisung
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub timestamp_ms: u64,
    pub device_model: String,
    pub firmware: String,
    pub connected: bool,
    pub pv_w: i32,
    pub load_w: i32,
    pub battery_w: i32,
    pub grid_w: i32,
    pub ac_output_w: i32,
    pub battery_soc: u16,
    pub battery_status: String,
    pub operating_mode: String,
    pub pv_total_kwh: f64,
    pub charge_total_kwh: f64,
    pub discharge_total_kwh: f64,
    pub rated_energy_kwh: f64,
    pub max_charge_w: i32,
    pub max_discharge_w: i32,
}

/// Schwellwert in Watt, ab dem ein Energiefluss als aktiv gilt.
pub const FLOW_THRESHOLD_W: i32 = 5;

impl Snapshot {
    /// Beschriftung des Batterieknotens im Energiefluss.
    pub fn battery_flow_label(&self) -> &'static str {
        if self.battery_w > 10 {
            t("Discharging", "Entladung")
        } else if self.battery_w < -10 {
            t("Charging", "Ladung")
        } else {
            t("Battery", "Batterie")
        }
    }

    /// Beschriftung des Netzknotens im Energiefluss.
    pub fn grid_flow_label(&self) -> &'static str {
        if self.grid_w > 10 {
            t("Grid import", "Netzbezug")
        } else if self.grid_w < -10 {
            t("Grid export", "Einspeisung")
        } else {
            t("Grid", "Netz")
        }
    }
}
