//! Die einzelnen Bereiche der Hauptansicht (analog zu index.html).

use gpui::{AnyElement, Div, Hsla, relative};

use super::*;

impl SolixApp {
    // ── Update-Hinweis ───────────────────────────────────────────────────────

    pub(super) fn render_update_banner(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let current = Version::current();
        let notify_only = self.host.update_mode() == UpdateMode::NotifyOnly;
        let (title, subtitle, actions, progress): (String, String, Vec<AnyElement>, Option<f32>) = match &self.update {
            UpdateState::Available(update) => {
                let html = update.html_url.clone();
                let mut actions = vec![into_any(
                    button("update-notes", t("Release notes", "Versionshinweise"), false, palette).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, _| this.host.open_url(&html),
                    )),
                )];
                actions.push(into_any(
                    button(
                        "update-install",
                        if notify_only { t("Download", "Herunterladen") } else { t("Install now", "Jetzt installieren") },
                        true,
                        palette,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.install_update(cx))),
                ));
                (
                    tr!("Update to v{} available", "Update auf v{} verfügbar", update.version),
                    tr!("Installed: v{current} · {}", "Installiert: v{current} · {}", update.title),
                    actions,
                    None,
                )
            }
            UpdateState::Downloading { update, done, total } => {
                let fraction = if *total > 0 { (*done as f32 / *total as f32).clamp(0., 1.) } else { 0. };
                (
                    tr!("Downloading v{} …", "Lade v{} herunter …", update.version),
                    tr!(
                        "{:.1} of {:.1} MB · checksum will be verified afterwards",
                        "{:.1} von {:.1} MB · Prüfsumme wird anschließend kontrolliert",
                        mb(*done),
                        mb(*total)
                    ),
                    vec![],
                    Some(fraction),
                )
            }
            UpdateState::Installed(version) => (
                tr!("v{version} has been installed", "v{version} wurde installiert"),
                t("Restart SOLIX Monitor to use the new version.", "Starte SOLIX Monitor neu, um die neue Version zu verwenden.").into(),
                vec![into_any(
                    button("update-restart", t("Restart", "Neu starten"), true, palette)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.host.restart())),
                )],
                None,
            ),
            UpdateState::ReadyToInstall(version) => (
                tr!("v{version} is ready to install", "v{version} ist bereit zur Installation"),
                t(
                    "Confirm the installation in the Android dialog. If Android asks, allow SOLIX Monitor to install apps and tap “Install” again.",
                    "Bestätige die Installation im Android-Dialog. Falls Android nachfragt, erlaube SOLIX Monitor das Installieren von Apps und tippe erneut auf „Installieren“.",
                )
                .into(),
                vec![into_any(
                    button("update-open-installer", t("Install", "Installieren"), true, palette)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_installer(cx))),
                )],
                None,
            ),
            _ => return None,
        };

        Some(
            surface(palette)
                .mb(px(18.))
                .p(px(16.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(14.))
                .child(icon_tile(Icon::Download, palette.primary, 42., 14., 22., 0.12))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(div().font_weight(FontWeight::BOLD).text_size(px(15.)).child(title))
                        .child(muted(subtitle, palette))
                        .children(progress.map(|fraction| {
                            div()
                                .mt(px(6.))
                                .h(px(6.))
                                .w_full()
                                .rounded(px(3.))
                                .bg(palette.surface_high)
                                .child(div().h_full().w(relative(fraction)).rounded(px(3.)).bg(palette.primary))
                        })),
                )
                .child(div().flex().gap(px(10.)).children(actions))
                .into_any_element(),
        )
    }

    // ── Energiefluss + Batterie ─────────────────────────────────────────────

    pub(super) fn render_hero(&self, layout: Layout, fit: Fit, palette: &Palette, window: &Window) -> impl IntoElement {
        let widget = self.widget_mode;
        // Schmale Displays (Smartphones): kleinere Knoten, damit sich die
        // untere Reihe (Batterie/Netz) nicht überlappt.
        let compact = window.viewport_size().width.as_f32() < 520.;
        let flow = self.render_flow_card(palette, compact, fit);
        let battery = self.render_battery_card(palette, fit);
        if widget || layout != Layout::Wide {
            div().flex().flex_col().gap(px(if widget { 12. } else { 18. })).child(flow).child(battery)
        } else {
            div()
                .flex()
                .gap(px(18.))
                .child(grow(div(), 1.72).min_w_0().flex().flex_col().child(flow.flex_1()))
                .child(grow(div(), 0.72).min_w(px(280.)).flex().flex_col().child(battery))
        }
    }

    fn render_flow_card(&self, palette: &Palette, compact: bool, fit: Fit) -> Div {
        let widget = self.widget_mode;
        // Knoten und Mittelpunkt wandern mit der Grafikhöhe (Original: 310 px).
        let (diagram, node_top, hub_top) = if widget {
            (292., 22., 117.)
        } else {
            (fit.diagram, (fit.diagram * 77. / 310. - 55.).max(0.), fit.diagram * 145. / 310. - 28.)
        };
        let s = self.snapshot.as_ref().filter(|_| self.connection == Connection::Online);
        let value = |f: fn(&Snapshot) -> i32| s.map(|s| watts(f(s))).unwrap_or_else(|| "— W".into());
        let threshold = solix_core::model::FLOW_THRESHOLD_W;
        let states = match s {
            Some(s) => [
                FlowState { active: s.pv_w > threshold, reverse: false },
                FlowState { active: s.load_w > threshold, reverse: false },
                FlowState { active: s.battery_w.abs() > threshold, reverse: s.battery_w > 0 },
                FlowState { active: s.grid_w.abs() > threshold, reverse: s.grid_w > 0 },
            ],
            None => [FlowState::default(); 4],
        };
        let battery_label = s.map_or(t("Battery", "Batterie"), |s| s.battery_flow_label());
        let grid_label = s.map_or(t("Grid", "Netz"), |s| s.grid_flow_label());
        let updated = match (&self.connection, &self.snapshot) {
            (Connection::Error(_), _) => t("Connection lost", "Verbindung unterbrochen").to_string(),
            (_, Some(s)) => clock(s.timestamp_ms, "%H:%M:%S"),
            _ => t("No data yet", "Noch keine Daten").to_string(),
        };

        let (node_width, tile, tile_radius, tile_icon, value_size) =
            if compact { (88., 52., 17., 26., 16.) } else { (112., 60., 20., 30., 18.) };
        let node = |icon_kind: Icon, color: Hsla, label: &'static str, value: String| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .min_w(px(node_width))
                .child(
                    // Deckender Untergrund, damit die Flusslinien nicht durchscheinen.
                    div()
                        .mb(px(7.))
                        .rounded(px(tile_radius))
                        .bg(palette.surface_card)
                        .child(icon_tile(icon_kind, color, tile, tile_radius, tile_icon, 0.15)),
                )
                .child(div().text_size(px(12.)).text_color(palette.on_surface_variant).child(label))
                .child(
                    div()
                        .mt(px(2.))
                        .text_size(px(value_size))
                        .font_weight(FontWeight::BOLD)
                        .whitespace_nowrap()
                        .child(value),
                )
        };

        surface(palette)
            .when(widget, |this| this.pt(px(8.)).px(px(13.)).pb(px(13.)))
            .when(!widget, |this| this.p(px(22.)))
            .when(!widget, |this| {
                this.child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(16.))
                        .child(section_title("LIVE", t("Energy flow", "Energiefluss"), palette))
                        .child(muted(updated, palette)),
                )
            })
            .child(
                div()
                    .relative()
                    .h(px(diagram))
                    .mt(px(4.))
                    .child(graphics::flow_lines(states, *palette, now_ms(), true))
                    .child(
                        node(Icon::Sun, palette.solar, "Solar", value(|s| s.pv_w))
                            .absolute()
                            .left(relative(0.03))
                            .top(px(node_top)),
                    )
                    .child(
                        node(Icon::Home, palette.home, t("Home", "Haus"), value(|s| s.load_w))
                            .absolute()
                            .right(relative(0.03))
                            .top(px(node_top)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .flex()
                            .justify_center()
                            .child(node(Icon::Battery, palette.battery, battery_label, value(|s| s.battery_w))),
                    )
                    .child(
                        node(Icon::Grid, palette.grid, grid_label, value(|s| s.grid_w))
                            .absolute()
                            .right(relative(0.03))
                            .bottom_0(),
                    )
                    .child(
                        div().absolute().left_0().right_0().top(px(hub_top)).flex().justify_center().child(
                            div()
                                .size(px(56.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(palette.primary)
                                .shadow(vec![gpui::BoxShadow {
                                    color: alpha(palette.primary, 0.35),
                                    offset: gpui::point(px(0.), px(8.)),
                                    blur_radius: px(24.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                                .child(icon(Icon::Bolt, 26., palette.on_primary)),
                        ),
                    ),
            )
    }

    fn render_battery_card(&self, palette: &Palette, fit: Fit) -> Div {
        let widget = self.widget_mode;
        let s = self.snapshot.as_ref();
        let soc = s.map(|s| s.battery_soc);
        let ring_size = if widget { 126. } else { fit.ring };
        let ring = div()
            .relative()
            .size(px(ring_size))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(graphics::soc_ring(soc.unwrap_or(0) as f32, 14., *palette))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .child(
                        div()
                            .text_size(px(if widget { 35. } else { 52. }))
                            .font_weight(FontWeight::BOLD)
                            .child(soc.map_or("—".to_string(), |soc| soc.to_string())),
                    )
                    .child(div().ml(px(4.)).text_color(palette.on_surface_variant).child("%")),
            );

        let meta_box = |label: &'static str, value: String| {
            div()
                .flex_1()
                .min_w_0()
                .p(px(12.))
                .rounded(px(16.))
                .bg(palette.surface_low)
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(11.)).text_color(palette.on_surface_variant).child(label))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(value),
                )
        };
        let capacity = s.map_or("— kWh".into(), |s| format!("{:.1} kWh", s.rated_energy_kwh));
        let mode = s.map_or("—".into(), |s| s.operating_mode.clone());
        let status = s.map_or("—".into(), |s| s.battery_status.clone());

        let heading = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(16.))
            .child(section_title(t("STORAGE", "SPEICHER"), t("Battery", "Batterie"), palette))
            .child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(10.))
                    .text_size(px(11.5))
                    .font_weight(FontWeight(650.))
                    .text_color(palette.primary)
                    .bg(alpha(palette.primary_container, 0.52))
                    .child(status),
            );

        if widget {
            surface(palette).p(px(16.)).flex().flex_col().child(heading).child(
                div()
                    .mt(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(18.))
                    .child(ring)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(meta_box(t("Capacity", "Kapazität"), capacity))
                            .child(meta_box(t("Mode", "Modus"), mode)),
                    ),
            )
        } else {
            // Füllt die Höhe der Energiefluss-Karte; der Ring bleibt mittig.
            surface(palette)
                .flex_1()
                .p(px(22.))
                .flex()
                .flex_col()
                .child(heading)
                .child(div().flex_1().mt(px(22.)).mb(px(18.)).flex().items_center().justify_center().child(ring))
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .child(meta_box(t("Capacity", "Kapazität"), capacity))
                        .child(meta_box(t("Mode", "Modus"), mode)),
                )
        }
    }

    // ── Kennzahlen ───────────────────────────────────────────────────────────

    pub(super) fn render_metrics(&self, layout: Layout, palette: &Palette) -> impl IntoElement {
        let s = self.snapshot.as_ref();
        let metric = |icon_kind: Icon, color: Hsla, label: &'static str, value: String| {
            div()
                .bg(palette.surface_card)
                .border_1()
                .border_color(alpha(palette.outline_soft, 0.65))
                .rounded(px(20.))
                .p(px(16.))
                .flex()
                .items_center()
                .gap(px(12.))
                .min_w_0()
                .child(icon_tile(icon_kind, color, 42., 14., 22., 0.13))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .mb(px(4.))
                                .text_size(px(11.))
                                .text_color(palette.on_surface_variant)
                                .child(label),
                        )
                        .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child(value)),
                )
        };
        let columns = match layout {
            Layout::Wide => 4,
            Layout::Medium => 2,
            Layout::Narrow => 1,
        };
        div()
            .mt(px(14.))
            .grid()
            .grid_cols(columns)
            .gap(px(14.))
            .child(metric(Icon::Sun, palette.solar, t("Total PV generation", "PV-Erzeugung gesamt"), s.map_or("— kWh".into(), |s| energy(s.pv_total_kwh))))
            .child(metric(Icon::Battery, palette.primary, t("Total charged", "Geladen gesamt"), s.map_or("— kWh".into(), |s| energy(s.charge_total_kwh))))
            .child(metric(Icon::Bolt, palette.violet, t("Total discharged", "Entladen gesamt"), s.map_or("— kWh".into(), |s| energy(s.discharge_total_kwh))))
            .child(metric(Icon::Grid, palette.grid, t("AC output", "AC-Ausgang"), s.map_or("— W".into(), |s| watts(s.ac_output_w))))
    }

    // ── Verlauf + Gerät ──────────────────────────────────────────────────────

    pub(super) fn render_details(&self, layout: Layout, fit: Fit, palette: &Palette) -> impl IntoElement {
        let chart = self.render_chart_card(layout, fit, palette);
        let device = self.render_device_card(fit, palette);
        if layout == Layout::Wide {
            div()
                .mt(px(18.))
                .flex()
                .gap(px(18.))
                .child(grow(div(), 1.7).min_w_0().flex().flex_col().child(chart))
                .child(grow(div(), 0.7).min_w(px(280.)).flex().flex_col().child(device))
        } else {
            div().mt(px(18.)).flex().flex_col().gap(px(18.)).child(chart).child(device)
        }
    }

    fn render_chart_card(&self, layout: Layout, fit: Fit, palette: &Palette) -> Div {
        let points = self.history.points().to_vec();
        let (y_min, y_max) = self.history.y_range();
        let now = now_ms();
        let legend_item = |label: &'static str, color: Hsla| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_color(palette.on_surface_variant)
                .child(div().size(px(8.)).rounded_full().bg(color))
                .child(label)
        };
        let label_color = palette.on_surface_variant;
        let plot_height = fit.chart - 23.;

        let body: AnyElement = if points.len() < 2 {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.5))
                .text_color(label_color)
                .child(t("The history appears after the first readings.", "Der Verlauf erscheint nach den ersten Messungen."))
                .into_any_element()
        } else {
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(plot_height))
                        .flex()
                        .child(
                            div()
                                .w(px(42.))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .justify_between()
                                .items_end()
                                .pr(px(7.))
                                .children((0..=4).map(|i| {
                                    let value = y_max - (y_max - y_min) * i as f64 / 4.;
                                    div()
                                        .h(px(CHART_INSET_Y * 2.))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.))
                                        .text_color(alpha(label_color, 0.8))
                                        .child(axis_kw(value))
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .pr(px(8.))
                                .child(graphics::power_chart(points, (y_min, y_max), now, *palette)),
                        ),
                )
                .child(
                    div()
                        .h(px(23.))
                        .ml(px(42.))
                        .mr(px(8.))
                        .flex()
                        .items_end()
                        .justify_between()
                        .text_size(px(10.))
                        .text_color(label_color)
                        .children([60_u64, 30, 0].map(|minutes| clock(now - minutes * 60_000, "%H:%M"))),
                )
                .into_any_element()
        };

        surface(palette)
            .p(px(22.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(16.))
                    .child(section_title(t("LAST 60 MINUTES", "LETZTE 60 MINUTEN"), t("Power history", "Leistungsverlauf"), palette))
                    .when(layout != Layout::Narrow, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(12.))
                                .text_size(px(11.))
                                .child(legend_item("PV", palette.solar))
                                .child(legend_item(t("Home", "Haus"), palette.home))
                                .child(legend_item(t("Battery", "Batterie"), palette.violet))
                                .child(legend_item(t("Grid", "Netz"), palette.grid)),
                        )
                    }),
            )
            .child(div().relative().h(px(fit.chart)).mt(px(18.)).child(body))
    }

    fn render_device_card(&self, fit: Fit, palette: &Palette) -> Div {
        let s = self.snapshot.as_ref();
        let row = |label: &'static str, value: String, last: bool| {
            div()
                .flex()
                .justify_between()
                .gap(px(16.))
                .py(px(fit.row_pad))
                .when(!last, |this| this.border_b_1().border_color(alpha(palette.outline_soft, 0.55)))
                .child(div().text_size(px(12.)).text_color(palette.on_surface_variant).child(label))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight(650.))
                        .text_right()
                        .child(value),
                )
        };
        let source = if self.settings.demo_mode { t("Demo data", "Demo-Daten") } else { t("Local · Modbus TCP", "Lokal · Modbus TCP") };
        surface(palette)
            .p(px(22.))
            .child(section_title(t("SYSTEM", "ANLAGE"), t("Device", "Gerät"), palette))
            .child(
                div()
                    .mt(px(18.))
                    .child(row(t("Model", "Modell"), s.map_or("—".into(), |s| s.device_model.clone()), false))
                    .child(row("Firmware", s.map_or("—".into(), |s| s.firmware.clone()), false))
                    .child(row(t("Max. charge", "Max. Laden"), s.map_or("— W".into(), |s| watts(s.max_charge_w)), false))
                    .child(row(t("Max. discharge", "Max. Entladen"), s.map_or("— W".into(), |s| watts(s.max_discharge_w)), false))
                    .child(row(t("Data source", "Datenquelle"), source.into(), false))
                    .child(row(t("App version", "App-Version"), format!("v{}", Version::current()), true)),
            )
    }

    // ── Einstellungsdialog ──────────────────────────────────────────────────

    pub(super) fn render_dialog(
        &self,
        layout: Layout,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        let viewport = window.viewport_size();
        let demo = dialog.demo_mode;

        let field = |label: &'static str, input: &Entity<InputState>, window: &Window, cx: &App| {
            let focused = input.read(cx).focus_handle(cx).is_focused(window);
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .min_w_0()
                .child(
                    div()
                        .pl(px(4.))
                        .text_size(px(11.5))
                        .text_color(palette.on_surface_variant)
                        .child(label),
                )
                .child(
                    div()
                        .h(px(50.))
                        .px(px(if focused { 13. } else { 14. }))
                        .flex()
                        .items_center()
                        .rounded(px(15.))
                        .bg(palette.surface_low)
                        .when(focused, |this| this.border_2().border_color(palette.primary))
                        .when(!focused, |this| this.border_1().border_color(palette.outline_soft))
                        .when(demo, |this| this.opacity(0.55))
                        .child(div().flex_1().child(Input::new(input).appearance(false).disabled(demo))),
                )
        };

        let switch_row = |id: &'static str, title: &'static str, detail: String, checked: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .p(px(14.))
                .rounded(px(18.))
                .bg(palette.surface_low)
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .min_w_0()
                        .child(div().text_size(px(13.5)).font_weight(FontWeight::BOLD).child(title))
                        .child(div().text_size(px(11.)).text_color(palette.on_surface_variant).child(detail)),
                )
                .child(switch(SharedString::from(format!("{id}-switch")), checked, palette))
        };

        let refresh_chips = div().flex().gap(px(8.)).children(REFRESH_CHOICES.iter().map(|&seconds| {
            let selected = dialog.refresh_seconds == seconds;
            div()
                .id(SharedString::from(format!("refresh-{seconds}")))
                .flex_1()
                .h(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .text_size(px(12.5))
                .font_weight(FontWeight(650.))
                .cursor_pointer()
                .when(selected, |this| this.bg(palette.primary_container).text_color(palette.on_primary_container))
                .when(!selected, |this| {
                    this.bg(palette.surface_low)
                        .border_1()
                        .border_color(palette.outline_soft)
                        .text_color(palette.on_surface)
                })
                .child(format!("{seconds} s"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(dialog) = this.dialog.as_mut() {
                        dialog.refresh_seconds = seconds;
                        cx.notify();
                    }
                }))
        }));

        let test_box = match &dialog.test {
            TestState::Hidden => None,
            TestState::Running => Some((t("Checking connection …", "Verbindung wird geprüft …").to_string(), palette.on_surface)),
            TestState::Success(message) => Some((message.clone(), palette.primary)),
            TestState::Failure(message) => Some((message.clone(), palette.danger)),
        };

        let update_status = match &self.update {
            UpdateState::Checking => t("Checking for updates …", "Suche nach Updates …").to_string(),
            UpdateState::UpToDate => tr!("v{} is up to date", "v{} ist aktuell", Version::current()),
            UpdateState::Available(update) => tr!("v{} available", "v{} verfügbar", update.version),
            UpdateState::Downloading { .. } => t("Downloading update …", "Update wird geladen …").into(),
            UpdateState::Installed(version) => tr!("v{version} installed – restart required", "v{version} installiert – Neustart nötig"),
            UpdateState::ReadyToInstall(version) => {
                tr!("v{version} downloaded – confirm the installation", "v{version} geladen – Installation bestätigen")
            }
            UpdateState::Failed(error) => error.clone(),
            UpdateState::Idle => tr!("Installed: v{}", "Installiert: v{}", Version::current()),
        };
        let updates_enabled = self.host.update_mode() != UpdateMode::Disabled;
        let installation = self.host.installation();
        let narrow = layout == Layout::Narrow;

        let content = div()
            .id("settings-dialog")
            .w(px((viewport.width.as_f32() - 30.).min(560.)))
            .max_h(px(viewport.height.as_f32() - 30.))
            .overflow_y_scroll()
            .p(px(25.))
            .rounded(px(28.))
            .bg(palette.surface)
            .text_color(palette.on_surface)
            .shadow(vec![gpui::BoxShadow {
                color: alpha(gpui::black(), 0.28),
                offset: gpui::point(px(0.), px(24.)),
                blur_radius: px(70.),
                spread_radius: px(0.),
                inset: false,
            }])
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // Kopf
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(eyebrow(spaced(t("CONNECTION", "VERBINDUNG")), palette))
                            .child(
                                div()
                                    .mt(px(4.))
                                    .text_size(px(21.5))
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("Settings", "Einstellungen")),
                            ),
                    )
                    .child(
                        icon_button("settings-close", Icon::Close, false, palette).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.close_settings(window, cx),
                        )),
                    ),
            )
            .child(
                div()
                    .mt(px(14.))
                    .mb(px(20.))
                    .text_size(px(13.))
                    .line_height(relative(1.5))
                    .text_color(palette.on_surface_variant)
                    .child(t(
                        "Your data stays in your home network. No Anker account credentials are required.",
                        "Die Daten bleiben in deinem Heimnetz. Es werden keine Anker-Zugangsdaten benötigt.",
                    )),
            )
            .child(
                switch_row(
                    "demo",
                    t("Demo mode", "Demo-Modus"),
                    t("Try the interface without a real system", "Oberfläche ohne echte Anlage ausprobieren").into(),
                    demo,
                ).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(dialog) = this.dialog.as_mut() {
                            dialog.demo_mode = !dialog.demo_mode;
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                div()
                    .mt(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(13.))
                    .child(field(t("IP address or hostname", "IP-Adresse oder Hostname"), &dialog.host, window, cx))
                    .child(
                        div()
                            .flex()
                            .gap(px(13.))
                            .child(field("Port", &dialog.port, window, cx).flex_1())
                            .child(field(t("Device ID", "Geräte-ID"), &dialog.unit, window, cx).flex_1()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .pl(px(4.))
                                    .text_size(px(11.5))
                                    .text_color(palette.on_surface_variant)
                                    .child(t("Refresh interval", "Aktualisierung")),
                            )
                            .child(refresh_chips),
                    ),
            )
            .children(test_box.map(|(message, color)| {
                div()
                    .mt(px(14.))
                    .px(px(13.))
                    .py(px(11.))
                    .rounded(px(13.))
                    .bg(palette.surface_low)
                    .text_size(px(12.))
                    .text_color(color)
                    .child(message)
            }))
            .when(updates_enabled, |this| {
                this.child(
                    div()
                        .mt(px(22.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(eyebrow(spaced("UPDATES"), palette))
                        .child(
                            switch_row(
                                "auto-update",
                                t("Check for updates automatically", "Automatisch nach Updates suchen"),
                                tr!(
                                    "Compare with github.com/{} at startup",
                                    "Beim Start github.com/{} abgleichen",
                                    self.host.update_repo()
                                ),
                                dialog.auto_update_check,
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(dialog) = this.dialog.as_mut() {
                                    dialog.auto_update_check = !dialog.auto_update_check;
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(muted(update_status, palette).flex_1().min_w_0())
                                .child(
                                    button("check-updates", t("Check now", "Jetzt prüfen"), false, palette).on_click(cx.listener(
                                        |this, _: &ClickEvent, _, cx| this.check_updates(true, cx),
                                    )),
                                ),
                        ),
                )
            })
            .when(installation != Installation::Unsupported, |this| {
                let installed = installation == Installation::Installed;
                this.child(
                    div()
                        .mt(px(22.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(eyebrow(spaced("INSTALLATION"), palette))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    muted(
                                        if installed {
                                            t(
                                                "Installed – available in the application menu with its icon.",
                                                "Installiert – im Anwendungsmenü mit Symbol verfügbar.",
                                            )
                                        } else {
                                            t(
                                                "Running from a download folder. Install permanently for a menu entry, icon and taskbar pinning.",
                                                "Läuft aus einem Download-Ordner. Fest installieren für Menüeintrag, Symbol und Anheften an die Fensterleiste.",
                                            )
                                        },
                                        palette,
                                    )
                                    .flex_1()
                                    .min_w_0(),
                                )
                                .when(!installed, |this| {
                                    this.child(button("install-app", t("Install", "Installieren"), false, palette).on_click(
                                        cx.listener(|this, _: &ClickEvent, _, cx| this.install_app(cx)),
                                    ))
                                }),
                        ),
                )
            })
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .when(narrow, |this| this.flex_col())
                    .justify_end()
                    .gap(px(10.))
                    .child(
                        button("test-connection", t("Test connection", "Verbindung testen"), false, palette)
                            .when(dialog.test == TestState::Running, |this| this.opacity(0.55))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.test_connection(cx))),
                    )
                    .child(
                        button("save-settings", t("Save", "Speichern"), true, palette).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.submit_settings(window, cx),
                        )),
                    ),
            );

        Some(
            div()
                .id("settings-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::Hsla { a: 0.48, ..gpui::rgb(0x08140e).into() })
                .child(content)
                .into_any_element(),
        )
    }
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / 1_048_576.
}

/// Lokale Uhrzeit für einen Unix-Zeitstempel in Millisekunden.
fn clock(timestamp_ms: u64, format: &str) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(timestamp_ms as i64)
        .single()
        .map(|time| time.format(format).to_string())
        .unwrap_or_default()
}
