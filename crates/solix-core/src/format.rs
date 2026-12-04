//! Anzeigeformatierung, identisch zur ursprünglichen JavaScript-Oberfläche.

/// `850 W`, `1.25 kW`, `12.3 kW` – immer als Betrag.
pub fn watts(value: i32) -> String {
    let number = (value as f64).abs();
    if number >= 1000.0 {
        let decimals = if number >= 10_000.0 { 1 } else { 2 };
        format!("{:.*} kW", decimals, number / 1000.0)
    } else {
        format!("{} W", number.round() as i64)
    }
}

/// `426.8 kWh` bzw. `1.23 MWh`.
pub fn energy(kwh: f64) -> String {
    if kwh >= 1000.0 {
        format!("{:.2} MWh", kwh / 1000.0)
    } else {
        format!("{kwh:.1} kWh")
    }
}

/// Beschriftung der y-Achse: `1.5k`, `-0.5k`, `0k`.
pub fn axis_kw(value: f64) -> String {
    let rounded = (value / 100.0).round() / 10.0;
    if rounded == rounded.trunc() {
        format!("{}k", rounded as i64)
    } else {
        format!("{rounded}k")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_power() {
        assert_eq!(watts(850), "850 W");
        assert_eq!(watts(-850), "850 W");
        assert_eq!(watts(1250), "1.25 kW");
        assert_eq!(watts(12_340), "12.3 kW");
    }

    #[test]
    fn formats_energy() {
        assert_eq!(energy(426.84), "426.8 kWh");
        assert_eq!(energy(1234.0), "1.23 MWh");
    }

    #[test]
    fn formats_axis() {
        assert_eq!(axis_kw(1500.0), "1.5k");
        assert_eq!(axis_kw(-500.0), "-0.5k");
        assert_eq!(axis_kw(0.0), "0k");
        assert_eq!(axis_kw(1000.0), "1k");
    }
}
