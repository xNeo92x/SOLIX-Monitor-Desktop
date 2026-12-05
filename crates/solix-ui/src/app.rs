//! Hauptansicht von SOLIX Monitor.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gpui::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render,
    SharedString, Subscription, Task, Transformation, Window, WindowAppearance, div, linear_color_stop,
    linear_gradient, prelude::*, px, radians,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Theme, ThemeMode};

use solix_core::format::{axis_kw, energy, watts};
use solix_core::i18n::t;
use solix_core::tr;
use solix_core::reader::read_snapshot_with;
use solix_core::settings::REFRESH_CHOICES;
use solix_core::update::{self, AvailableUpdate, CheckResult};
use solix_core::version::Version;
use solix_core::{History, Settings, Snapshot, ThemePreference, now_ms};

use crate::assets::Icon;
use crate::festive;
use crate::graphics::{self, CHART_INSET_Y, FlowState};
use crate::host::{Host, Installation, UpdateMode};
use crate::theme::{Palette, alpha};
use crate::widgets::*;

#[path = "sections.rs"]
mod sections;

const SETTINGS_FILE: &str = "settings.json";
const HISTORY_FILE: &str = "history.json";
const TOAST_MS: u64 = 3600;

/// Ereignisse an die Plattform-Schicht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    /// Widget-Modus wurde umgeschaltet (Desktop: Fenster wechseln).
    WidgetModeChanged(bool),
}

#[derive(Debug, Clone, PartialEq)]
enum Connection {
    Pending,
    Online,
    Error(String),
}

#[derive(Debug, Clone)]
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(Box<AvailableUpdate>),
    Downloading { update: Box<AvailableUpdate>, done: u64, total: u64 },
    Installed(Version),
    /// APK geladen und an den Paketinstaller übergeben (Android).
    ReadyToInstall(Version),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
enum TestState {
    Hidden,
    Running,
    Success(String),
    Failure(String),
}

struct SettingsDialog {
    host: Entity<InputState>,
    port: Entity<InputState>,
    unit: Entity<InputState>,
    refresh_seconds: u64,
    demo_mode: bool,
    auto_update_check: bool,
    test: TestState,
    _subscriptions: Vec<Subscription>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Wide,
    Medium,
    Narrow,
}

/// Höhen, die sich im breiten Layout an die Fensterhöhe anpassen, damit
/// der gesamte Inhalt ohne Scrollen sichtbar ist (mit Mindestgrößen –
/// darunter wird gescrollt).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fit {
    /// Höhe der Energiefluss-Grafik.
    diagram: f32,
    /// Durchmesser des Akkurings.
    ring: f32,
    /// Höhe des Diagrammbereichs im Leistungsverlauf.
    chart: f32,
    /// Vertikaler Innenabstand der Gerätezeilen.
    row_pad: f32,
}

impl Fit {
    const DEFAULT: Self = Self { diagram: 310., ring: 184., chart: 190., row_pad: 11. };
    /// Gerätezeile ohne Innenabstand (Text + Trennlinie) und Zeilenanzahl.
    const ROW: f32 = 22.;
    const ROWS: f32 = 6.;

    fn for_height(height: f32) -> Self {
        // Feste Anteile: Ränder, Kopfzeile, Kennzahlen, Kartenköpfe.
        const FIXED: f32 = 22. + 70. + 90. + 18. + 32. + 94. + 108.;
        let free = (height - FIXED).max(0.);
        // Unter 310 px (Originalhöhe) rückt der Mittelpunkt an den Batterieknoten.
        let diagram = (free * 0.58).clamp(310., 720.);
        let body = (free - diagram).clamp(Self::ROWS * (Self::ROW + 8.), 720.);
        let row_pad = ((body / Self::ROWS - Self::ROW) / 2.).clamp(4., 40.);
        Self {
            diagram,
            ring: (diagram - 98.).clamp(120., 280.),
            chart: Self::ROWS * (Self::ROW + 2. * row_pad),
            row_pad,
        }
    }
}

pub struct SolixApp {
    host: Rc<dyn Host>,
    settings: Settings,
    snapshot: Option<Snapshot>,
    connection: Connection,
    history: History,
    polling: bool,
    widget_mode: bool,
    toast: Option<(SharedString, u64)>,
    toast_seq: u64,
    dialog: Option<SettingsDialog>,
    update: UpdateState,
    applied_dark: Option<bool>,
    focus_handle: FocusHandle,
    _poll_task: Task<()>,
    _animation_task: Task<()>,
}

impl EventEmitter<AppEvent> for SolixApp {}

impl Focusable for SolixApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SolixApp {
    pub fn new(host: Rc<dyn Host>, cx: &mut Context<Self>) -> Self {
        let settings = host
            .config_dir()
            .map(|dir| Settings::load(&dir.join(SETTINGS_FILE)))
            .unwrap_or_default();
        let history = match (host.persist_history(), host.config_dir()) {
            (true, Some(dir)) => History::load(&dir.join(HISTORY_FILE), now_ms()),
            _ => History::default(),
        };

        let animation_task = cx.spawn(async move |this, cx| {
            loop {
                let animating = this.update(cx, |this, cx| {
                    let animating = this.needs_animation();
                    if animating {
                        cx.notify();
                    }
                    animating
                });
                let Ok(animating) = animating else { break };
                let delay = if animating { 33 } else { 250 };
                cx.background_executor().timer(Duration::from_millis(delay)).await;
            }
        });

        let mut this = Self {
            host,
            settings,
            snapshot: None,
            connection: Connection::Pending,
            history,
            polling: false,
            widget_mode: false,
            toast: None,
            toast_seq: 0,
            dialog: None,
            update: UpdateState::Idle,
            applied_dark: None,
            focus_handle: cx.focus_handle(),
            _poll_task: Task::ready(()),
            _animation_task: animation_task,
        };
        this.restart_polling(cx);
        this.poll(cx);
        if this.settings.auto_update_check && this.host.update_mode() != UpdateMode::Disabled {
            this.check_updates(false, cx);
        }
        this
    }

    pub fn widget_mode(&self) -> bool {
        self.widget_mode
    }

    /// Setzt den Widget-Modus ohne Ereignis (z. B. beim Start mit `--widget`).
    pub fn set_widget_mode(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.widget_mode = enabled && self.host.supports_widget_mode();
        cx.notify();
    }

    /// Öffnet den Einstellungsdialog (z. B. beim ersten Start).
    pub fn show_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(window, cx);
    }

    // ── Datenabruf ───────────────────────────────────────────────────────────

    fn restart_polling(&mut self, cx: &mut Context<Self>) {
        let interval = Duration::from_secs(self.settings.refresh_seconds);
        self._poll_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(interval).await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        });
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        if self.polling {
            return;
        }
        self.polling = true;
        cx.notify();
        let settings = self.settings.clone();
        let connector = self.host.connector();
        let task = cx.background_spawn(async move { read_snapshot_with(&settings, connector.as_deref()) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.polling = false;
                this.apply_result(result, cx);
            })
            .ok();
        })
        .detach();
    }

    fn apply_result(&mut self, result: Result<Snapshot, String>, cx: &mut Context<Self>) {
        match result {
            Ok(snapshot) => {
                self.history.push(&snapshot, self.settings.refresh_seconds, now_ms());
                self.snapshot = Some(snapshot);
                self.connection = Connection::Online;
                self.save_history();
            }
            Err(error) => {
                let changed = self.connection != Connection::Error(error.clone());
                self.connection = Connection::Error(error.clone());
                if changed {
                    self.show_toast(error, cx);
                }
            }
        }
        cx.notify();
    }

    fn config_path(&self, file: &str) -> Option<PathBuf> {
        self.host.config_dir().map(|dir| dir.join(file))
    }

    fn save_history(&self) {
        if self.host.persist_history()
            && let Some(path) = self.config_path(HISTORY_FILE)
            && let Err(error) = self.history.save(&path)
        {
            log::warn!("Verlauf konnte nicht gespeichert werden: {error}");
        }
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        match self.config_path(SETTINGS_FILE) {
            Some(path) => self.settings.save(&path),
            None => {
                cx.notify();
                Ok(())
            }
        }
    }

    // ── Toast ────────────────────────────────────────────────────────────────

    fn show_toast(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toast = Some((message.into(), id));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(TOAST_MS)).await;
            this.update(cx, |this, cx| {
                if this.toast.as_ref().map(|toast| toast.1) == Some(id) {
                    this.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    // ── Darstellung ──────────────────────────────────────────────────────────

    fn needs_animation(&self) -> bool {
        festive::active()
            || self.polling
            || self.snapshot.as_ref().is_some_and(|s| {
                self.connection == Connection::Online
                    && [s.pv_w, s.load_w, s.battery_w, s.grid_w].iter().any(|value| value.abs() > 5)
            })
            || matches!(self.update, UpdateState::Downloading { .. })
    }

    fn palette(&self, window: &Window) -> Palette {
        let dark = match self.settings.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => {
                matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark)
            }
        };
        if festive::active() {
            Palette::christmas(dark)
        } else if dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.theme = self.settings.theme.next();
        if let Err(error) = self.save_settings(cx) {
            log::warn!("Darstellung konnte nicht gespeichert werden: {error}");
        }
        let label = self.settings.theme.label();
        self.show_toast(label, cx);
    }

    fn toggle_widget_mode(&mut self, cx: &mut Context<Self>) {
        if !self.host.supports_widget_mode() {
            return;
        }
        self.widget_mode = !self.widget_mode;
        cx.emit(AppEvent::WidgetModeChanged(self.widget_mode));
        cx.notify();
    }

    // ── Einstellungen ────────────────────────────────────────────────────────

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.settings.clone();
        let make = |value: String, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
        };
        let host_input = make(settings.host.clone(), "192.168.178.100", window, cx);
        let port_input = make(settings.port.to_string(), "502", window, cx);
        let unit_input = make(settings.unit_id.to_string(), "1", window, cx);

        let mut subscriptions = Vec::new();
        for (input, numeric) in [(&host_input, false), (&port_input, true), (&unit_input, true)] {
            subscriptions.push(cx.subscribe_in(
                input,
                window,
                move |this: &mut Self, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Focus => this.host.text_input_focused(numeric),
                    InputEvent::Blur => this.host.text_input_blurred(),
                    InputEvent::PressEnter { .. } => this.submit_settings(window, cx),
                    _ => {}
                },
            ));
        }

        self.dialog = Some(SettingsDialog {
            host: host_input,
            port: port_input,
            unit: unit_input,
            refresh_seconds: settings.refresh_seconds,
            demo_mode: settings.demo_mode,
            auto_update_check: settings.auto_update_check,
            test: TestState::Hidden,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = None;
        self.host.text_input_blurred();
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn read_dialog(&self, cx: &App) -> Result<Settings, String> {
        let dialog = self.dialog.as_ref().ok_or_else(|| t("Dialog closed", "Dialog geschlossen").to_string())?;
        let invalid = || t(
                "Port, device ID or refresh interval is invalid.",
                "Port, Geräte-ID oder Aktualisierungsintervall ist ungültig.",
            )
            .to_string();
        let candidate = Settings {
            host: dialog.host.read(cx).value().trim().to_string(),
            port: dialog.port.read(cx).value().trim().parse().map_err(|_| invalid())?,
            unit_id: dialog.unit.read(cx).value().trim().parse().map_err(|_| invalid())?,
            refresh_seconds: dialog.refresh_seconds,
            demo_mode: dialog.demo_mode,
            theme: self.settings.theme,
            auto_update_check: dialog.auto_update_check,
        };
        candidate.validate()?;
        Ok(candidate)
    }

    fn submit_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let candidate = match self.read_dialog(cx) {
            Ok(candidate) => candidate,
            Err(error) => return self.show_toast(error, cx),
        };
        let previous = std::mem::replace(&mut self.settings, candidate);
        if let Err(error) = self.save_settings(cx) {
            self.settings = previous;
            return self.show_toast(error, cx);
        }
        self.history.clear();
        self.save_history();
        self.snapshot = None;
        self.connection = Connection::Pending;
        self.close_settings(window, cx);
        self.restart_polling(cx);
        self.poll(cx);
        self.show_toast(t("Settings saved", "Einstellungen gespeichert"), cx);
    }

    fn test_connection(&mut self, cx: &mut Context<Self>) {
        let candidate = match self.read_dialog(cx) {
            Ok(candidate) => candidate,
            Err(error) => {
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.test = TestState::Failure(error);
                }
                return cx.notify();
            }
        };
        let Some(dialog) = self.dialog.as_mut() else { return };
        if dialog.test == TestState::Running {
            return;
        }
        dialog.test = TestState::Running;
        cx.notify();
        let connector = self.host.connector();
        let task = cx.background_spawn(async move { read_snapshot_with(&candidate, connector.as_deref()) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                if let Some(dialog) = this.dialog.as_mut() {
                    dialog.test = match result {
                        Ok(s) => TestState::Success(tr!(
                            "Connection successful · {} · {}%",
                            "Verbindung erfolgreich · {} · {}%",
                            s.device_model,
                            s.battery_soc
                        )),
                        Err(error) => TestState::Failure(error),
                    };
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    // ── Updates ──────────────────────────────────────────────────────────────

    fn check_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(self.update, UpdateState::Checking | UpdateState::Downloading { .. }) {
            return;
        }
        self.update = UpdateState::Checking;
        cx.notify();
        let repo = self.host.update_repo();
        let asset = self.host.update_asset_name();
        let task = cx.background_spawn(async move { update::check(repo, &Version::current(), asset) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.update = match result {
                    Ok(CheckResult::Available(update)) => UpdateState::Available(Box::new(update)),
                    Ok(CheckResult::UpToDate { latest }) => {
                        if manual {
                            let current = Version::current();
                            let shown = if latest > current { latest } else { current };
                            this.show_toast(tr!("SOLIX Monitor is up to date (v{shown})", "SOLIX Monitor ist aktuell (v{shown})"), cx);
                        }
                        UpdateState::UpToDate
                    }
                    Err(error) => {
                        log::warn!("Update-Prüfung fehlgeschlagen: {error}");
                        if manual {
                            this.show_toast(error.clone(), cx);
                            UpdateState::Failed(error)
                        } else {
                            UpdateState::Idle
                        }
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Available(update) = &self.update else { return };
        let update = update.clone();
        match self.host.update_mode() {
            UpdateMode::Disabled => {}
            UpdateMode::NotifyOnly => {
                let url = update
                    .asset
                    .as_ref()
                    .map(|asset| asset.browser_download_url.clone())
                    .unwrap_or_else(|| update.html_url.clone());
                self.host.open_url(&url);
            }
            UpdateMode::SelfReplace | UpdateMode::PackageInstaller => {
                if update.asset.is_none() {
                    self.host.open_url(&update.html_url);
                    return self.show_toast(t("No matching package – opened the release page", "Kein passendes Paket – Release-Seite geöffnet"), cx);
                }
                let done = Arc::new(AtomicU64::new(0));
                let total = Arc::new(AtomicU64::new(update.asset.as_ref().map_or(0, |a| a.size)));
                self.update = UpdateState::Downloading { update: update.clone(), done: 0, total: 0 };
                cx.notify();

                let (done_bg, total_bg) = (done.clone(), total.clone());
                let download = cx.background_spawn(async move {
                    update::download_verified(&update, |d, t| {
                        done_bg.store(d, Ordering::Relaxed);
                        total_bg.store(t, Ordering::Relaxed);
                    })
                });
                // Fortschritt regelmäßig in die Oberfläche übernehmen.
                cx.spawn({
                    let (done, total) = (done.clone(), total.clone());
                    async move |this, cx| {
                        loop {
                            cx.background_executor().timer(Duration::from_millis(150)).await;
                            let running = this.update(cx, |this, cx| {
                                if let UpdateState::Downloading { done: d, total: t, .. } = &mut this.update {
                                    *d = done.load(Ordering::Relaxed);
                                    *t = total.load(Ordering::Relaxed);
                                    cx.notify();
                                    true
                                } else {
                                    false
                                }
                            });
                            if !matches!(running, Ok(true)) {
                                break;
                            }
                        }
                    }
                })
                .detach();
                cx.spawn(async move |this, cx| {
                    let result = download.await;
                    this.update(cx, |this, cx| {
                        let version = match &this.update {
                            UpdateState::Downloading { update, .. } => update.version.clone(),
                            _ => Version::current(),
                        };
                        let outcome = result.and_then(|data| this.host.install_update(data));
                        this.update = match outcome {
                            Ok(()) if this.host.update_mode() == UpdateMode::PackageInstaller => {
                                UpdateState::ReadyToInstall(version)
                            }
                            Ok(()) => UpdateState::Installed(version),
                            Err(error) => {
                                this.show_toast(error.clone(), cx);
                                UpdateState::Failed(error)
                            }
                        };
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }
        }
    }

    fn open_installer(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.host.open_installer() {
            self.show_toast(error, cx);
        }
    }

    fn install_app(&mut self, cx: &mut Context<Self>) {
        // Bei Erfolg beendet sich die App und startet die installierte Kopie.
        if let Err(error) = self.host.install_app() {
            self.show_toast(error, cx);
        }
    }

    fn layout(&self, window: &Window) -> Layout {
        if self.widget_mode {
            return Layout::Narrow;
        }
        let width = window.viewport_size().width.as_f32();
        if width >= 900. {
            Layout::Wide
        } else if width >= 620. {
            Layout::Medium
        } else {
            Layout::Narrow
        }
    }
}

// ── Rendering ───────────────────────────────────────────────────────────────

impl Render for SolixApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette(window);
        if self.applied_dark != Some(palette.dark) {
            self.applied_dark = Some(palette.dark);
            let mode = if palette.dark { ThemeMode::Dark } else { ThemeMode::Light };
            Theme::change(mode, Some(window), cx);
        }
        let layout = self.layout(window);
        let (inset_top, inset_bottom, inset_left, inset_right) = self.host.safe_area();
        let fit = if layout == Layout::Wide && !self.widget_mode {
            Fit::for_height(window.viewport_size().height.as_f32() - inset_top - inset_bottom)
        } else {
            Fit::DEFAULT
        };
        let padding = if self.widget_mode || layout == Layout::Narrow { 16. } else { 28. };
        // Platz für die Lichterkette im Weihnachts-Theme.
        let garland_space = if palette.festive { festive::GARLAND_HEIGHT - 10. } else { 0. };

        div()
            .id("solix-root")
            .key_context("SolixApp")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    if this.dialog.is_some() {
                        this.close_settings(window, cx);
                    } else if this.widget_mode {
                        this.toggle_widget_mode(cx);
                    }
                }
            }))
            .relative()
            .size_full()
            .bg(palette.surface)
            .text_color(palette.on_surface)
            .text_size(px(14.))
            .child(
                // Entspricht dem radialen Farbverlauf oben links.
                div().absolute().top_0().left_0().right_0().h(px(520.)).bg(if palette.festive {
                    linear_gradient(
                        180.,
                        linear_color_stop(alpha(palette.berry, if palette.dark { 0.20 } else { 0.13 }), 0.),
                        linear_color_stop(alpha(palette.berry, 0.), 1.),
                    )
                } else {
                    linear_gradient(
                        180.,
                        linear_color_stop(alpha(palette.primary_container, if palette.dark { 0.30 } else { 0.36 }), 0.),
                        linear_color_stop(alpha(palette.primary_container, 0.), 1.),
                    )
                }),
            )
            .when(palette.festive, |this| this.child(festive::snowfall(palette)))
            .child(
                div()
                    .id("main-scroll")
                    .absolute()
                    .inset_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1460.))
                            .mx_auto()
                            .pl(px(padding + inset_left))
                            .pr(px(padding + inset_right))
                            .pt(px(inset_top + garland_space + if self.widget_mode { 16. } else { 22. }))
                            .pb(px(inset_bottom + if self.widget_mode { 16. } else { 32. }))
                            .child(self.render_topbar(layout, &palette, cx))
                            .children(self.render_update_banner(&palette, cx))
                            .child(self.render_hero(layout, fit, &palette, window))
                            .when(!self.widget_mode, |this| {
                                this.child(self.render_metrics(layout, &palette))
                                    .child(self.render_details(layout, fit, &palette))
                            }),
                    ),
            )
            .when(palette.festive, |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(inset_top))
                        .left_0()
                        .right_0()
                        .h(px(festive::GARLAND_HEIGHT))
                        .child(festive::garland(palette)),
                )
            })
            .children(self.render_dialog(layout, &palette, window, cx))
            .children(self.toast.as_ref().map(|(message, _)| {
                div()
                    .absolute()
                    .bottom(px(20. + inset_bottom))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .px(px(16.))
                    .child(
                        div()
                            .px(px(16.))
                            .py(px(11.))
                            .rounded(px(14.))
                            .bg(palette.on_surface)
                            .text_color(palette.surface)
                            .text_size(px(12.5))
                            .shadow(palette.card_shadow())
                            .child(message.clone()),
                    )
            }))
    }
}

impl SolixApp {
    fn render_topbar(&self, layout: Layout, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let widget = self.widget_mode;
        let (pill_bg, pill_fg, dot, label) = match &self.connection {
            Connection::Pending => (palette.surface_high, palette.on_surface_variant, palette.outline, t("Connecting …", "Verbinde …")),
            Connection::Online => (
                alpha(palette.primary_container, 0.58),
                palette.on_primary_container,
                palette.primary,
                if self.settings.demo_mode { t("Demo active", "Demo aktiv") } else { t("Connected locally", "Lokal verbunden") },
            ),
            Connection::Error(_) => (alpha(palette.danger, 0.10), palette.danger, palette.danger, t("Not connected", "Nicht verbunden")),
        };
        let label = if widget && self.connection == Connection::Online { "Live" } else { label };
        let brand_size = if widget { 40. } else { 48. };

        let refresh_angle = if self.polling {
            (now_ms() % 700) as f32 / 700. * std::f32::consts::TAU
        } else {
            0.
        };

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(20.))
            .mb(px(if widget { 12. } else { 22. }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(13.))
                    .min_w_0()
                    .child(
                        div()
                            .size(px(brand_size))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(if widget { 13. } else { 16. }))
                            .bg(if palette.festive { palette.berry } else { palette.primary })
                            .shadow(palette.card_shadow())
                            .child(if palette.festive {
                                icon(Icon::Tree, if widget { 23. } else { 28. }, gpui::white())
                            } else {
                                icon(Icon::Bolt, if widget { 22. } else { 27. }, palette.on_primary)
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(if widget { 16. } else { 20. }))
                                    .font_weight(FontWeight::BOLD)
                                    .whitespace_nowrap()
                                    .child("SOLIX Monitor"),
                            )
                            .when(!widget, |this| {
                                this.child(
                                    div()
                                        .mt(px(2.))
                                        .flex()
                                        .gap(px(5.))
                                        .text_size(px(13.))
                                        .text_color(palette.on_surface_variant)
                                        .whitespace_nowrap()
                                        .when(palette.festive, |this| {
                                            this.child(
                                                div()
                                                    .text_color(palette.gold)
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(t("Merry Christmas!", "Frohe Weihnachten!")),
                                            )
                                        })
                                        .when(!palette.festive || layout != Layout::Narrow, |this| {
                                            this.child(if palette.festive {
                                                "· Solarbank 4 E5000 Pro"
                                            } else {
                                                "Solarbank 4 E5000 Pro"
                                            })
                                        }),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(if layout == Layout::Narrow && !widget { 2. } else { 8. }))
                    .when(layout != Layout::Narrow || widget, |this| {
                        this.child(
                            div()
                                .h(px(36.))
                                .px(px(if widget { 10. } else { 14. }))
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .rounded(px(18.))
                                .bg(pill_bg)
                                .text_color(pill_fg)
                                .text_size(px(12.5))
                                .whitespace_nowrap()
                                .child(div().size(px(8.)).rounded_full().bg(dot))
                                .child(div().font_weight(FontWeight::BOLD).child(label)),
                        )
                    })
                    .child(
                        // Drehendes Icon während der Abfrage (`.spinning`).
                        icon_button_with("refresh", false, palette)
                            .child(
                                icon(Icon::Refresh, 21., palette.on_surface)
                                    .with_transformation(Transformation::rotate(radians(refresh_angle))),
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.poll(cx))),
                    )
                    .when(self.host.supports_widget_mode(), |this| {
                        this.child(
                            icon_button("widget", Icon::Widget, widget, palette)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_widget_mode(cx))),
                        )
                    })
                    .when(!widget, |this| {
                        this.child(
                            icon_button("theme", Icon::Theme, false, palette)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.cycle_theme(cx))),
                        )
                    })
                    .child(
                        icon_button("settings", Icon::Settings, true, palette).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.open_settings(window, cx),
                        )),
                    ),
            )
    }
}
