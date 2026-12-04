//! Selbst gezeichnete Elemente: Energiefluss-Linien, Akkuring und Diagramm.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, canvas, point, prelude::*, px};

use solix_core::HistoryPoint;
use solix_core::history::WINDOW_MS;

use crate::theme::{Palette, alpha};

// ── Energiefluss ─────────────────────────────────────────────────────────────

/// Die vier Kurven der Original-SVG (viewBox 760 × 310, gestreckt).
const VIEWBOX: (f32, f32) = (760., 310.);
const FLOW_PATHS: [[(f32, f32); 4]; 4] = [
    // PV → Hub
    [(135., 77.), (240., 77.), (252., 148.), (350., 148.)],
    // Hub → Haus
    [(410., 148.), (510., 148.), (515., 77.), (625., 77.)],
    // Hub → Batterie
    [(380., 178.), (380., 218.), (380., 228.), (380., 262.)],
    // Hub → Netz
    [(410., 158.), (515., 158.), (535., 246.), (625., 246.)],
];

const DASH: f32 = 8.;
const GAP: f32 = 9.;
const FLOW_PERIOD_MS: u64 = 1050;

#[derive(Debug, Clone, Copy, Default)]
pub struct FlowState {
    pub active: bool,
    /// Läuft gegen die Pfadrichtung (Batterie entlädt, Netzbezug).
    pub reverse: bool,
}

/// Zeichnet die gestrichelten Verbindungen. `time_ms` steuert die Animation.
pub fn flow_lines(states: [FlowState; 4], palette: Palette, time_ms: u64, animate: bool) -> impl IntoElement {
    let colors = [palette.solar, palette.home, palette.battery, palette.grid];
    let inactive = alpha(palette.outline_soft, 0.68);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let sx = bounds.size.width.as_f32() / VIEWBOX.0;
            let sy = bounds.size.height.as_f32() / VIEWBOX.1;
            for (index, curve) in FLOW_PATHS.iter().enumerate() {
                let state = states[index];
                let mut offset = 0.;
                if state.active && animate {
                    // CSS: stroke-dashoffset 0 → -34 in 1.05 s.
                    let progress = (time_ms % FLOW_PERIOD_MS) as f32 / FLOW_PERIOD_MS as f32;
                    offset = progress * 2. * (DASH + GAP);
                    if state.reverse {
                        offset = -offset;
                    }
                }
                let points: Vec<Point<Pixels>> = curve
                    .iter()
                    .map(|(x, y)| point(bounds.origin.x + px(x * sx), bounds.origin.y + px(y * sy)))
                    .collect();
                let color = if state.active { colors[index] } else { inactive };
                paint_dashed_bezier(window, &points, offset, color);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn cubic(p: &[Point<Pixels>], t: f32) -> (f32, f32) {
    let mt = 1. - t;
    let a = mt * mt * mt;
    let b = 3. * mt * mt * t;
    let c = 3. * mt * t * t;
    let d = t * t * t;
    (
        a * p[0].x.as_f32() + b * p[1].x.as_f32() + c * p[2].x.as_f32() + d * p[3].x.as_f32(),
        a * p[0].y.as_f32() + b * p[1].y.as_f32() + c * p[2].y.as_f32() + d * p[3].y.as_f32(),
    )
}

fn paint_dashed_bezier(window: &mut Window, control: &[Point<Pixels>], offset: f32, color: Hsla) {
    const SAMPLES: usize = 80;
    let samples: Vec<(f32, f32)> = (0..=SAMPLES).map(|i| cubic(control, i as f32 / SAMPLES as f32)).collect();
    let mut lengths = vec![0_f32; samples.len()];
    for i in 1..samples.len() {
        let (dx, dy) = (samples[i].0 - samples[i - 1].0, samples[i].1 - samples[i - 1].1);
        lengths[i] = lengths[i - 1] + (dx * dx + dy * dy).sqrt();
    }
    let total = *lengths.last().unwrap_or(&0.);
    if total <= 0. {
        return;
    }
    let at = |distance: f32| -> (f32, f32) {
        let index = lengths.partition_point(|length| *length < distance).clamp(1, samples.len() - 1);
        let (l0, l1) = (lengths[index - 1], lengths[index]);
        let t = if l1 > l0 { (distance - l0) / (l1 - l0) } else { 0. };
        let (a, b) = (samples[index - 1], samples[index]);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };

    let period = DASH + GAP;
    let mut start = offset.rem_euclid(period) - period;
    let mut builder = PathBuilder::stroke(px(3.));
    let mut any = false;
    while start < total {
        let (from, to) = (start.max(0.), (start + DASH).min(total));
        if to > from + 0.5 {
            let steps = 4;
            let first = at(from);
            builder.move_to(point(px(first.0), px(first.1)));
            for step in 1..=steps {
                let p = at(from + (to - from) * step as f32 / steps as f32);
                builder.line_to(point(px(p.0), px(p.1)));
            }
            any = true;
        }
        start += period;
    }
    if any && let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

// ── Akkuring ─────────────────────────────────────────────────────────────────

/// Kreisring mit Füllstand (`conic-gradient` im Original).
pub fn soc_ring(soc: f32, thickness: f32, palette: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let size = bounds.size.width.min(bounds.size.height).as_f32();
            let center = (
                bounds.origin.x.as_f32() + bounds.size.width.as_f32() / 2.,
                bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.,
            );
            let radius = (size - thickness) / 2.;
            paint_arc(window, center, radius, thickness, 0., 1., palette.surface_high);
            let fraction = (soc / 100.).clamp(0., 1.);
            if fraction > 0. {
                paint_arc(window, center, radius, thickness, 0., fraction, palette.primary);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

fn paint_arc(window: &mut Window, center: (f32, f32), radius: f32, width: f32, from: f32, to: f32, color: Hsla) {
    let steps = ((to - from) * 120.).ceil().max(2.) as usize;
    let mut builder = PathBuilder::stroke(px(width));
    for step in 0..=steps {
        let fraction = from + (to - from) * step as f32 / steps as f32;
        let angle = fraction * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let p = point(px(center.0 + radius * angle.cos()), px(center.1 + radius * angle.sin()));
        if step == 0 {
            builder.move_to(p);
        } else {
            builder.line_to(p);
        }
    }
    if (to - from) >= 1. {
        builder.close();
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

// ── Diagramm ─────────────────────────────────────────────────────────────────

/// Vertikaler Innenabstand, damit Gitterlinien mittig zu den Achsenlabels liegen.
pub const CHART_INSET_Y: f32 = 6.;

pub fn power_chart(points: Vec<HistoryPoint>, y_range: (f64, f64), now_ms: u64, palette: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let left = bounds.origin.x.as_f32();
            let top = bounds.origin.y.as_f32() + CHART_INSET_Y;
            let width = bounds.size.width.as_f32();
            let height = bounds.size.height.as_f32() - 2. * CHART_INSET_Y;
            let (y_min, y_max) = y_range;
            let map_y = |value: f64| top + ((y_max - value) / (y_max - y_min)) as f32 * height;
            let start = now_ms.saturating_sub(WINDOW_MS) as f64;
            let map_x = |time: u64| left + ((time as f64 - start) / WINDOW_MS as f64) as f32 * width;

            // Gitterlinien
            let grid_color = alpha(palette.outline_soft, 0.55);
            for i in 0..=4 {
                let y = top + height * i as f32 / 4.;
                let mut builder = PathBuilder::stroke(px(1.));
                builder.move_to(point(px(left), px(y)));
                builder.line_to(point(px(left + width), px(y)));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, grid_color);
                }
            }

            let series: [(fn(&HistoryPoint) -> i32, Hsla); 4] = [
                (|p| p.pv, palette.solar),
                (|p| p.load, palette.home),
                (|p| p.battery, palette.violet),
                (|p| p.grid, palette.grid),
            ];
            for (value, color) in series {
                if points.len() < 2 {
                    break;
                }
                let mut builder = PathBuilder::stroke(px(2.));
                for (index, sample) in points.iter().enumerate() {
                    let p = point(px(map_x(sample.t).max(left)), px(map_y(value(sample) as f64)));
                    if index == 0 {
                        builder.move_to(p);
                    } else {
                        builder.line_to(p);
                    }
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size_full()
}
