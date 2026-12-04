//! Liest einen vollständigen [`Snapshot`] von der Solarbank oder erzeugt
//! Demo-Daten.

use std::net::TcpStream;
use std::time::Duration;

use crate::modbus::{ModbusTcpClient, decode_string, int32, register, uint32};
use crate::i18n::t;
use crate::{Settings, Snapshot, now_ms};

const MODBUS_ATTEMPTS: usize = 3;
const RETRY_DELAY: Duration = Duration::from_millis(250);
const DEFAULT_MODEL: &str = "Solarbank 4 E5000 Pro";

/// Optionaler, plattformspezifischer Verbindungsaufbau. Android nutzt das,
/// um Modbus-Verbindungen explizit über das WLAN zu leiten.
pub type Connector = dyn Fn(&str, u16) -> Result<TcpStream, String> + Send + Sync;

/// Liest einen Snapshot gemäß den Einstellungen (Demo oder live).
pub fn read_snapshot(settings: &Settings) -> Result<Snapshot, String> {
    read_snapshot_with(settings, None)
}

/// Wie [`read_snapshot`], aber mit optionalem eigenem Verbindungsaufbau.
pub fn read_snapshot_with(settings: &Settings, connector: Option<&Connector>) -> Result<Snapshot, String> {
    settings.validate()?;
    if settings.demo_mode {
        return Ok(demo_snapshot());
    }

    let mut last_error = String::new();
    for attempt in 0..MODBUS_ATTEMPTS {
        match live_snapshot(settings, connector) {
            Ok(snapshot) => return Ok(snapshot),
            Err(error) => {
                last_error = error;
                if attempt + 1 < MODBUS_ATTEMPTS {
                    std::thread::sleep(RETRY_DELAY);
                }
            }
        }
    }
    Err(last_error)
}

/// Erzeugt plausible, sich langsam ändernde Demo-Werte.
pub fn demo_snapshot() -> Snapshot {
    demo_snapshot_at(now_ms())
}

pub fn demo_snapshot_at(now: u64) -> Snapshot {
    let phase = (now % 180_000) as f64 / 180_000.0 * std::f64::consts::TAU;
    let pv = (720.0 + phase.sin() * 260.0).max(0.0).round() as i32;
    let load = (410.0 + (phase * 1.7).cos() * 95.0).max(80.0).round() as i32;
    let battery = (pv - load - 18).clamp(-800, 800);
    let grid = load - pv - battery;
    let soc = (68.0 + ((phase.sin() + 1.0) * 4.0).round()).clamp(0.0, 100.0) as u16;
    Snapshot {
        timestamp_ms: now,
        device_model: DEFAULT_MODEL.into(),
        firmware: format!("Demo {}", env!("CARGO_PKG_VERSION")),
        connected: true,
        pv_w: pv,
        load_w: load,
        battery_w: battery,
        grid_w: grid,
        ac_output_w: (pv - battery).max(0),
        battery_soc: soc,
        battery_status: if battery > 10 {
            t("Discharging", "Entlädt").into()
        } else if battery < -10 {
            t("Charging", "Lädt").into()
        } else {
            t("Ready", "Bereit").into()
        },
        operating_mode: t("Self-consumption", "Eigenverbrauch").into(),
        pv_total_kwh: 426.8,
        charge_total_kwh: 318.4,
        discharge_total_kwh: 286.1,
        rated_energy_kwh: 5.0,
        max_charge_w: 2400,
        max_discharge_w: 2400,
    }
}

fn live_snapshot(settings: &Settings, connector: Option<&Connector>) -> Result<Snapshot, String> {
    let mut client = match connector {
        Some(connect) => {
            ModbusTcpClient::from_stream(connect(settings.host.trim(), settings.port)?, settings.unit_id)?
        }
        None => ModbusTcpClient::connect(&settings.host, settings.port, settings.unit_id)?,
    };

    // Offizielle Solarbank-4-Registerbereiche. Der erste Bereich enthält alle
    // Kernwerte und ist deshalb Pflicht, die übrigen sind optional.
    let live = client.read_input(10000, 51)?;
    let totals = client.read_input(10208, 58).unwrap_or_default();
    let info = client.read_input(10090, 67).unwrap_or_default();
    let model_regs = client.read_input(32768, 5).unwrap_or_default();
    let controls = client.read_holding(10060, 13).unwrap_or_default();

    decode_snapshot(&live, &totals, &info, &model_regs, &controls, now_ms())
}

/// Wandelt die rohen Registerblöcke in einen [`Snapshot`] um.
pub fn decode_snapshot(
    live: &[u16],
    totals: &[u16],
    info: &[u16],
    model_regs: &[u16],
    controls: &[u16],
    timestamp_ms: u64,
) -> Result<Snapshot, String> {
    let direct_pv = int32(live, 10000, 10002).unwrap_or(0);
    let third_party_pv = int32(live, 10000, 10004).unwrap_or(0);
    let soc = register(live, 10000, 10014).unwrap_or(0);
    if soc > 100 {
        return Err(crate::tr!("Invalid battery level from device: {soc}%", "Ungültiger Akkustand vom Gerät: {soc}%"));
    }

    let battery_status = match register(live, 10000, 10001).unwrap_or(0) {
        1 => t("Charging", "Lädt"),
        2 => t("Discharging", "Entlädt"),
        3 => t("Sleep mode", "Schlafmodus"),
        _ => t("Ready", "Bereit"),
    };
    let operating_mode = match register(controls, 10060, 10064) {
        Some(0) => t("Self-consumption", "Eigenverbrauch"),
        Some(1) => t("Schedule (TOU)", "Zeitplan (TOU)"),
        Some(3) => t("Third-party control", "Drittanbieter-Steuerung"),
        Some(4) => t("Custom", "Benutzerdefiniert"),
        Some(5) => t("Smart plug overlay", "Steckdosen-Overlay"),
        Some(6) => t("Smart mode", "Smart-Modus"),
        Some(7) => t("Dynamic tariff", "Dynamischer Tarif"),
        _ => t("Unknown", "Unbekannt"),
    };

    let model_raw = decode_string(model_regs);
    let firmware = info
        .get(22..28)
        .map(decode_string)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "–".into());

    Ok(Snapshot {
        timestamp_ms,
        device_model: if model_raw.is_empty() { DEFAULT_MODEL.into() } else { model_raw },
        firmware,
        connected: true,
        pv_w: direct_pv.saturating_add(third_party_pv),
        load_w: int32(live, 10000, 10010).unwrap_or(0),
        battery_w: int32(live, 10000, 10008).unwrap_or(0),
        grid_w: int32(live, 10000, 10012).unwrap_or(0),
        ac_output_w: int32(totals, 10208, 10208).unwrap_or(0),
        battery_soc: soc,
        battery_status: battery_status.into(),
        operating_mode: operating_mode.into(),
        pv_total_kwh: uint32(live, 10000, 10018).unwrap_or(0) as f64 / 10.0,
        charge_total_kwh: uint32(totals, 10208, 10262).unwrap_or(0) as f64 / 10.0,
        discharge_total_kwh: uint32(totals, 10208, 10264).unwrap_or(0) as f64 / 10.0,
        rated_energy_kwh: uint32(totals, 10208, 10250).unwrap_or(0) as f64 / 10.0,
        max_charge_w: int32(live, 10000, 10036).unwrap_or(0),
        max_discharge_w: int32(live, 10000, 10038).unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_is_energy_balanced() {
        for t in (0..180_000).step_by(7_000) {
            let s = demo_snapshot_at(t);
            assert_eq!(s.pv_w + s.battery_w + s.grid_w, s.load_w);
            assert!(s.battery_soc <= 100);
        }
    }

    #[test]
    fn decodes_core_registers() {
        let mut live = vec![0_u16; 51];
        live[1] = 1; // lädt
        live[3] = 500; // PV direkt
        live[5] = 100; // PV Drittanbieter
        live[8] = 0xFFFF;
        live[9] = 0xFF38; // Batterie -200 W
        live[11] = 400; // Last
        live[14] = 77; // SoC
        live[19] = 4268; // PV gesamt 426,8 kWh
        let s = decode_snapshot(&live, &[], &[], &[], &[0, 0, 0, 0, 0], 1).unwrap();
        assert_eq!(s.pv_w, 600);
        assert_eq!(s.battery_w, -200);
        assert_eq!(s.load_w, 400);
        assert_eq!(s.battery_soc, 77);
        assert_eq!(s.battery_status, "Charging");
        assert_eq!(s.operating_mode, "Self-consumption");
        assert!((s.pv_total_kwh - 426.8).abs() < 1e-9);
        assert_eq!(s.device_model, DEFAULT_MODEL);
    }

    #[test]
    fn rejects_invalid_soc() {
        let mut live = vec![0_u16; 51];
        live[14] = 140;
        assert!(decode_snapshot(&live, &[], &[], &[], &[], 1).is_err());
    }
}
