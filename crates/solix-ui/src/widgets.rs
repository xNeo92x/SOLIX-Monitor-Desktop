//! Kleine, wiederverwendbare Bausteine im Stil der Original-Oberfläche.

use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, SharedString, Stateful, Styled, div, prelude::*, px, relative, svg,
};

use crate::assets::Icon;
use crate::theme::{Palette, alpha};

pub fn icon(icon: Icon, size: f32, color: Hsla) -> gpui::Svg {
    svg().path(icon.path()).size(px(size)).flex_none().text_color(color)
}

/// `flex: <grow> 1 0` – ersetzt `grid-template-columns: 1.72fr .72fr`.
pub fn grow(mut element: Div, factor: f32) -> Div {
    let style = element.style();
    style.flex_grow = Some(factor);
    style.flex_shrink = Some(1.);
    style.flex_basis = Some(relative(0.).into());
    element
}

/// `.surface`: Karte mit Rahmen, Radius 26 und Schatten.
pub fn surface(palette: &Palette) -> Div {
    div()
        .bg(palette.surface_card)
        .border_1()
        .border_color(alpha(palette.outline_soft, 0.65))
        .rounded(px(26.))
        .shadow(palette.card_shadow())
        .when(palette.festive, |this| this.relative().child(crate::festive::snow_cap(*palette)))
}

pub fn eyebrow(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight(750.))
        .text_color(palette.primary)
        .child(text.into())
}

/// Überschrift einer Karte (Eyebrow + h2).
pub fn section_title(kicker: &'static str, title: &'static str, palette: &Palette) -> Div {
    div().flex().flex_col().child(eyebrow(spaced(kicker), palette)).child(
        div()
            .mt(px(3.))
            .text_size(px(17.))
            .font_weight(FontWeight::BOLD)
            .child(title),
    )
}

/// Simuliert `letter-spacing: .14em` für Großbuchstaben-Labels.
pub fn spaced(text: &str) -> String {
    text.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\u{200A}")
}

pub fn muted(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div().text_size(px(12.)).text_color(palette.on_surface_variant).child(text.into())
}

/// Runder Icon-Button (42 px), optional „tonal“ hervorgehoben.
pub fn icon_button(id: impl Into<ElementId>, icon_kind: Icon, tonal: bool, palette: &Palette) -> Stateful<Div> {
    let fg = if tonal { palette.on_primary_container } else { palette.on_surface };
    icon_button_with(id, tonal, palette).child(icon(icon_kind, 21., fg))
}

/// Icon-Button ohne Inhalt – für eigene (z. B. rotierte) Icons.
pub fn icon_button_with(id: impl Into<ElementId>, tonal: bool, palette: &Palette) -> Stateful<Div> {
    let bg = if tonal { palette.primary_container } else { gpui::transparent_black() };
    let hover = if tonal { bg } else { palette.surface_high };
    div()
        .id(id)
        .size(px(42.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

/// `.button.primary` / `.button.secondary`.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, palette: &Palette) -> Stateful<Div> {
    let (bg, fg) = if primary {
        (palette.primary, palette.on_primary)
    } else {
        (palette.surface_high, palette.on_surface)
    };
    div()
        .id(id)
        .h(px(44.))
        .px(px(20.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(22.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .font_weight(FontWeight(650.))
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .child(label.into())
}

/// Schalter im Material-Stil (48 × 28).
pub fn switch(id: impl Into<ElementId>, checked: bool, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(48.))
        .h(px(28.))
        .p(px(3.))
        .flex()
        .flex_none()
        .rounded(px(16.))
        .bg(if checked { palette.primary } else { palette.outline_soft })
        .when(checked, |this| this.justify_end())
        .cursor_pointer()
        .child(
            div()
                .size(px(22.))
                .rounded_full()
                .bg(gpui::white())
                .shadow(vec![gpui::BoxShadow {
                    color: alpha(gpui::black(), 0.2),
                    offset: gpui::point(px(0.), px(2.)),
                    blur_radius: px(5.),
                    spread_radius: px(0.),
                    inset: false,
                }]),
        )
}

/// Farbige Icon-Kachel (`.node-icon`, `.metric-icon`).
pub fn icon_tile(icon_kind: Icon, color: Hsla, size: f32, radius: f32, icon_size: f32, tint: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(alpha(color, tint))
        .child(icon(icon_kind, icon_size, color))
}

pub fn into_any(element: impl IntoElement) -> AnyElement {
    element.into_any_element()
}
