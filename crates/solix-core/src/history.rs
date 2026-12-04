use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Snapshot;

pub const WINDOW_MS: u64 = 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HistoryPoint {
    pub t: u64,
    pub pv: i32,
    pub load: i32,
    pub battery: i32,
    pub grid: i32,
}

/// Leistungsverlauf der letzten 60 Minuten.
#[derive(Debug, Clone, Default)]
pub struct History {
    points: Vec<HistoryPoint>,
}

impl History {
    pub fn points(&self) -> &[HistoryPoint] {
        &self.points
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }

    pub fn push(&mut self, snapshot: &Snapshot, refresh_seconds: u64, now: u64) {
        let point = HistoryPoint {
            t: snapshot.timestamp_ms,
            pv: snapshot.pv_w,
            load: snapshot.load_w,
            battery: snapshot.battery_w,
            grid: snapshot.grid_w,
        };
        if let Some(last) = self.points.last_mut()
            && last.t == point.t
        {
            *last = point;
        } else {
            self.points.push(point);
        }
        let cutoff = now.saturating_sub(WINDOW_MS);
        self.points.retain(|point| point.t >= cutoff);
        let max_points = (3600 / refresh_seconds.max(1) as usize + 4).clamp(120, 1800);
        if self.points.len() > max_points {
            let excess = self.points.len() - max_points;
            self.points.drain(..excess);
        }
    }

    pub fn load(path: &Path, now: u64) -> Self {
        let points: Vec<HistoryPoint> = fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        let cutoff = now.saturating_sub(WINDOW_MS);
        Self {
            points: points.into_iter().filter(|point| point.t >= cutoff).collect(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let json = serde_json::to_string(&self.points).map_err(|error| error.to_string())?;
        fs::write(path, json).map_err(|error| error.to_string())
    }

    /// Wertebereich der y-Achse wie im Original: Vielfache von 500 W,
    /// symmetrisch, sobald negative Werte vorkommen.
    pub fn y_range(&self) -> (f64, f64) {
        let mut peak = 500_i64;
        let mut has_negative = false;
        for point in &self.points {
            for value in [point.pv, point.load, point.battery, point.grid] {
                peak = peak.max((value as i64).abs());
                has_negative |= value < 0;
            }
        }
        let nice = ((peak + 499) / 500 * 500) as f64;
        (if has_negative { -nice } else { 0.0 }, nice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::demo_snapshot_at;

    #[test]
    fn trims_old_points_and_dedupes() {
        let mut history = History::default();
        history.push(&demo_snapshot_at(1_000), 5, 1_000);
        history.push(&demo_snapshot_at(1_000), 5, 1_000);
        assert_eq!(history.len(), 1);
        history.push(&demo_snapshot_at(WINDOW_MS + 5_000), 5, WINDOW_MS + 5_000);
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn y_range_is_symmetric_with_negatives() {
        let mut history = History::default();
        let mut snapshot = demo_snapshot_at(10);
        snapshot.grid_w = -1200;
        history.push(&snapshot, 5, 10);
        assert_eq!(history.y_range(), (-1500.0, 1500.0));
    }
}
