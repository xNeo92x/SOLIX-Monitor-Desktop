//! Weihnachts-Theme: nur vom 24. bis 26. Dezember (lokale Zeit) aktiv.
//!
//! Zeichnet eine Lichterkette am oberen Rand, leise fallenden Schnee hinter
//! den Karten und Schneehauben auf den Karten. `SOLIX_SEASON=christmas`
//! erzwingt das Theme zur Vorschau, `SOLIX_SEASON=off` schaltet es ab. Die
//! Variable wird zur Laufzeit gelesen und, falls dort nicht gesetzt, beim
//! Bauen (für Vorschau-Builds, etwa eine Android-APK).

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;
use std::time::Instant;

use chrono::{Datelike, NaiveDate};
use gpui::{Hsla, PathBuilder, Pixels, Point, Window, canvas, point, prelude::*, px, rgb};

use crate::theme::{Palette, alpha};

/// Ob `date` in den Weihnachtsfeiertagen (24.–26. Dezember) liegt.
pub fn is_christmas(date: NaiveDate) -> bool {
    date.month() == 12 && (24..=26).contains(&date.day())
}

/// Ob das Weihnachts-Theme jetzt angezeigt wird.
pub fn active() -> bool {
    let forced = std::env::var("SOLIX_SEASON")
        .ok()
        .or_else(|| option_env!("SOLIX_SEASON").map(str::to_owned))
        .map(|value| value.trim().to_ascii_lowercase());
    match forced.as_deref() {
        Some("christmas" | "xmas" | "weihnachten") => true,
        Some("off" | "none" | "aus") => false,
        _ => is_christmas(chrono::Local::now().date_naive()),
    }
}

/// Höhe des Streifens, den die Lichterkette oben belegt.
pub const GARLAND_HEIGHT: f32 = 30.;

fn seconds() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

/// Reproduzierbare Pseudozufallszahl in `[0, 1)`.
fn noise(index: usize, salt: u32) -> f32 {
    let mut x = (index as u32).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    x as f32 / u32::MAX as f32
}

fn fill(window: &mut Window, points: &[Point<Pixels>], color: Hsla) {
    let mut builder = PathBuilder::fill();
    builder.add_polygon(points, true);
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn ellipse(window: &mut Window, center: (f32, f32), radius: (f32, f32), color: Hsla) {
    let steps = ((radius.0.max(radius.1) * 2.5) as usize).clamp(10, 28);
    let points: Vec<_> = (0..steps)
        .map(|step| {
            let angle = step as f32 / steps as f32 * TAU;
            point(px(center.0 + radius.0 * angle.cos()), px(center.1 + radius.1 * angle.sin()))
        })
        .collect();
    fill(window, &points, color);
}

// ── Lichterkette ────────────────────────────────────────────────────────────

/// Durchhängende Lichterkette über die volle Breite, Lämpchen funkeln sanft.
pub fn garland(palette: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x.as_f32();
            let y0 = bounds.origin.y.as_f32() + 3.;
            let width = bounds.size.width.as_f32();
            let spans = (width / 190.).round().max(2.) as usize;
            let span = width / spans as f32;
            let sag = 11.;
            let time = seconds();

            let mut wire = PathBuilder::stroke(px(1.6));
            wire.move_to(point(px(x0), px(y0)));
            for index in 0..spans {
                let left = x0 + index as f32 * span;
                wire.curve_to(point(px(left + span), px(y0)), point(px(left + span / 2.), px(y0 + 2. * sag)));
            }
            let wire_color = if palette.dark { hex(0x4c5f52) } else { hex(0x3f5a47) };
            if let Ok(path) = wire.build() {
                window.paint_path(path, wire_color);
            }

            let colors = [palette.berry, palette.gold, hex(0x2fa85a), hex(0x3a8ee6)];
            const PER_SPAN: usize = 5;
            for index in 0..spans {
                let left = x0 + index as f32 * span;
                for bulb in 0..PER_SPAN {
                    let t = (bulb as f32 + 0.5) / PER_SPAN as f32;
                    let x = left + span * t;
                    let y = y0 + 4. * sag * t * (1. - t);
                    let n = index * PER_SPAN + bulb;
                    let color = colors[n % colors.len()];
                    // Jedes Lämpchen funkelt in eigenem Takt.
                    let glow = 0.5 + 0.5 * (time * (1.1 + noise(n, 7) * 0.9) + noise(n, 3) * TAU).sin();
                    ellipse(window, (x, y + 8.), (9., 9.), alpha(color, 0.10 + 0.22 * glow));
                    ellipse(window, (x, y + 1.5), (2.2, 2.2), wire_color);
                    ellipse(window, (x, y + 7.5), (3.4, 5.), alpha(color, 0.72 + 0.28 * glow));
                    ellipse(window, (x - 1., y + 6.), (1., 1.5), alpha(hex(0xffffff), 0.35 + 0.35 * glow));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .right_0()
    .h(px(GARLAND_HEIGHT))
}

// ── Schneefall ──────────────────────────────────────────────────────────────

/// Langsam fallender Schnee über die ganze Fläche (liegt hinter den Karten).
pub fn snowfall(palette: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x.as_f32();
            let y0 = bounds.origin.y.as_f32();
            let width = bounds.size.width.as_f32();
            let height = bounds.size.height.as_f32();
            let time = seconds();
            let color = if palette.dark { hex(0xeef4f8) } else { hex(0x9db6cc) };
            let count = (width * height / 14_000.).clamp(24., 110.) as usize;
            for index in 0..count {
                let depth = noise(index, 2);
                let size = 1.4 + 3.4 * depth;
                let speed = 12. + 26. * depth;
                let travel = height + 24.;
                let y = y0 - 12. + (noise(index, 3) * travel + time * speed) % travel;
                let sway = (time * (0.35 + 0.4 * noise(index, 4)) + noise(index, 5) * TAU).sin() * (6. + 10. * depth);
                let x = x0 + noise(index, 1) * width + sway;
                let tint = alpha(color, 0.5 + 0.45 * noise(index, 6));
                if size > 3.6 {
                    // Größere Flocken als sechsarmiger Stern.
                    let spin = time * 0.4 + noise(index, 8) * PI;
                    let mut star = PathBuilder::stroke(px(1.3));
                    for arm in 0..3 {
                        let angle = spin + arm as f32 * PI / 3.;
                        let (dx, dy) = (angle.cos() * size * 1.4, angle.sin() * size * 1.4);
                        star.move_to(point(px(x - dx), px(y - dy)));
                        star.line_to(point(px(x + dx), px(y + dy)));
                    }
                    if let Ok(path) = star.build() {
                        window.paint_path(path, tint);
                    }
                } else {
                    ellipse(window, (x, y), (size / 2., size / 2.), tint);
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

// ── Schneehaube ─────────────────────────────────────────────────────────────

/// Abstand der Zeichenfläche über der Kartenkante.
const CAP_RISE: f32 = 8.;

/// Schneehaube auf der Oberkante einer Karte (`.surface`).
pub fn snow_cap(palette: Palette) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let width = bounds.size.width.as_f32();
            if width < 80. {
                return;
            }
            let edge = bounds.origin.y.as_f32() + CAP_RISE;
            let left = bounds.origin.x.as_f32() + 22.;
            let right = bounds.origin.x.as_f32() + width - 22.;
            let seed = width as usize;
            // Zwei bis vier "Tropfen" hängen etwas tiefer über die Kante.
            let drips: Vec<(f32, f32, f32)> = (0..2 + seed % 3)
                .map(|n| {
                    let at = left + (right - left) * (0.12 + 0.76 * noise(seed + n, 11));
                    (at, 12. + 18. * noise(seed + n, 12), 5. + 7. * noise(seed + n, 13))
                })
                .collect();
            const STEPS: usize = 48;
            let mut top = Vec::with_capacity(STEPS + 1);
            let mut bottom = Vec::with_capacity(STEPS + 1);
            for step in 0..=STEPS {
                let t = step as f32 / STEPS as f32;
                let x = left + (right - left) * t;
                let taper = (PI * t).sin().max(0.).powf(0.3);
                let lumps = 0.8 * (t * 23. + seed as f32).sin() + 0.5 * (t * 41.).sin();
                top.push(point(px(x), px(edge - (7. + 1.6 * lumps) * taper)));
                let mut hang = 4.5;
                for (at, reach, depth) in &drips {
                    let d = (x - at) / reach;
                    if d.abs() < 1. {
                        hang += depth * (1. - d * d).powi(2);
                    }
                }
                bottom.push(point(px(x), px(edge + hang * taper)));
            }
            let mut outline = top;
            outline.extend(bottom.into_iter().rev());
            let (snow, shade) = if palette.dark {
                (hex(0xe9f0f4), alpha(hex(0x000000), 0.35))
            } else {
                (hex(0xffffff), alpha(hex(0x8fa7bd), 0.55))
            };
            let shadow: Vec<_> = outline.iter().map(|p| point(p.x, p.y + px(1.4))).collect();
            fill(window, &shadow, shade);
            fill(window, &outline, snow);
        },
    )
    .absolute()
    .top(px(-CAP_RISE))
    .left_0()
    .right_0()
    .h(px(CAP_RISE + 30.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_christmas_days() {
        let day = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        assert!(!is_christmas(day(12, 23)));
        assert!(is_christmas(day(12, 24)));
        assert!(is_christmas(day(12, 25)));
        assert!(is_christmas(day(12, 26)));
        assert!(!is_christmas(day(12, 27)));
        assert!(!is_christmas(day(6, 25)));
    }
}
