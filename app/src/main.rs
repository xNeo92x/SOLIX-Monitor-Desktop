//! SOLIX Monitor – Desktop-Anwendung (Linux & Windows) auf Basis von GPUI.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod install;
mod updater;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Focusable, TitlebarOptions, WindowBounds, WindowKind,
    WindowOptions, px, size,
};
use gpui_kit::component::Root;
use solix_core::i18n::t;
use solix_core::tr;
use solix_ui::{AppEvent, Assets, Host, Installation, SolixApp, UpdateMode};

/// GitHub-Repository, dessen Releases der Updater abgleicht.
pub const UPDATE_REPO: &str = "xNeo92x/SOLIX-Monitor-Desktop";

/// Ordnername wie in der Tauri-Version – vorhandene Einstellungen bleiben erhalten.
const CONFIG_DIR: &str = "de.solix-monitor.desktop";

struct DesktopHost {
    executable: Option<PathBuf>,
}

impl Host for DesktopHost {
    fn config_dir(&self) -> Option<PathBuf> {
        // SOLIX_CONFIG_DIR erlaubt einen portablen bzw. alternativen Einstellungsordner.
        std::env::var_os("SOLIX_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| dirs::config_dir().map(|dir| dir.join(CONFIG_DIR)))
    }

    fn supports_widget_mode(&self) -> bool {
        true
    }

    fn open_url(&self, url: &str) {
        updater::open_url(url);
    }

    fn update_repo(&self) -> &'static str {
        UPDATE_REPO
    }

    fn update_asset_name(&self) -> &'static str {
        updater::asset_name()
    }

    fn update_mode(&self) -> UpdateMode {
        if std::env::var_os("SOLIX_DISABLE_UPDATES").is_some() {
            UpdateMode::Disabled
        } else if self.executable.is_some() {
            UpdateMode::SelfReplace
        } else {
            UpdateMode::NotifyOnly
        }
    }

    fn install_update(&self, data: Vec<u8>) -> Result<(), String> {
        let executable = self.executable.as_ref().ok_or_else(|| t("Unknown program path.", "Programmpfad unbekannt.").to_string())?;
        updater::install(executable, &data)
    }

    fn restart(&self) {
        if let Some(executable) = &self.executable {
            updater::restart(executable);
        }
    }

    fn installation(&self) -> Installation {
        match &self.executable {
            Some(executable) if install::is_installed(executable) => Installation::Installed,
            Some(_) => Installation::Portable,
            None => Installation::Unsupported,
        }
    }

    fn install_app(&self) -> Result<(), String> {
        let executable = self.executable.as_ref().ok_or_else(|| t("Unknown program path.", "Programmpfad unbekannt.").to_string())?;
        let target = install::install(executable)?;
        updater::restart(&target);
        Ok(())
    }
}

const MAIN_SIZE: (f32, f32) = (1180., 790.);
const WIDGET_SIZE: (f32, f32) = (420., 664.);
/// Höhe, bei der alle Bereiche ohne Scrollen Platz haben.
const PREFERRED_HEIGHT: f32 = 1060.;

/// Startgröße des Hauptfensters: so hoch, dass der gesamte Inhalt passt
/// (höchstens 88 % des Bildschirms). `SOLIX_WINDOW_SIZE=400x860` simuliert
/// z. B. ein Smartphone.
fn main_size(cx: &App) -> (f32, f32) {
    if let Some(size) = std::env::var("SOLIX_WINDOW_SIZE").ok().and_then(|value| {
        let (w, h) = value.split_once('x')?;
        Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
    }) {
        return size;
    }
    // Wayland kennt keinen „primären“ Bildschirm – dann den ersten nehmen.
    let Some(display) = cx.primary_display().or_else(|| cx.displays().into_iter().next()) else {
        return MAIN_SIZE;
    };
    let screen = display.bounds().size;
    let width = MAIN_SIZE.0.min(screen.width.as_f32() * 0.9);
    let height = PREFERRED_HEIGHT.min(screen.height.as_f32() * 0.88).max(MAIN_SIZE.1.min(screen.height.as_f32()));
    (width, height)
}

/// Programmsymbol als RGBA-Bild für das Fenster.
fn window_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    image::load_from_memory_with_format(include_bytes!("../icons/128x128.png"), image::ImageFormat::Png)
        .map(|icon| std::sync::Arc::new(icon.into_rgba8()))
        .map_err(|error| log::warn!("Fenstersymbol nicht lesbar: {error}"))
        .ok()
}

fn open_window(app: &Entity<SolixApp>, widget: bool, cx: &mut App) -> Option<AnyWindowHandle> {
    let (width, height) = if widget { WIDGET_SIZE } else { main_size(cx) };
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(if widget { "SOLIX Widget".into() } else { "SOLIX Monitor".into() }),
            ..Default::default()
        }),
        // PopUp-Fenster bleiben über anderen Fenstern („always on top“).
        kind: if widget { WindowKind::PopUp } else { WindowKind::Normal },
        is_resizable: !widget,
        window_min_size: Some(size(px(360.), px(480.))),
        app_id: Some("solix-monitor".into()),
        // Nur X11 wertet das aus; Wayland nutzt den .desktop-Eintrag zur App-ID.
        icon: window_icon(),
        ..Default::default()
    };
    let app = app.clone();
    cx.open_window(options, move |window, cx| {
        let focus = app.focus_handle(cx);
        window.focus(&focus, cx);
        cx.new(|cx| Root::new(app.clone(), window, cx))
    })
    .map(|handle| handle.into())
    .map_err(|error| log::error!("Fenster konnte nicht geöffnet werden: {error:#}"))
    .ok()
}

/// `solix-monitor --update`: dieselbe Logik wie der Update-Hinweis in der
/// Oberfläche, aber ohne Fenster (z. B. für Skripte).
fn update_from_terminal(executable: Option<&std::path::Path>) -> Result<(), String> {
    use solix_core::update::{self, CheckResult};
    use solix_core::version::Version;

    let current = Version::current();
    println!("{}", tr!("Installed: v{current} · checking github.com/{UPDATE_REPO} …", "Installiert: v{current} · prüfe github.com/{UPDATE_REPO} …"));
    let update = match update::check(UPDATE_REPO, &current, updater::asset_name())? {
        CheckResult::UpToDate { latest } => {
            println!("{}", tr!("✔ Up to date (latest release: v{latest})", "✔ Aktuell (neuestes Release: v{latest})"));
            return Ok(());
        }
        CheckResult::Available(update) => update,
    };
    println!(
        "{}",
        tr!("New version v{} found – downloading {} …", "Neue Version v{} gefunden – lade {} …", update.version, updater::asset_name())
    );
    let data = update::download_verified(&update, |_, _| {})?;
    println!("{}", tr!("Checksum OK ({} MB)", "Prüfsumme OK ({} MB)", data.len() / 1_048_576));
    updater::install(executable.ok_or_else(|| t("Unknown program path.", "Programmpfad unbekannt.").to_string())?, &data)?;
    println!(
        "{}",
        tr!("✔ v{} installed. Please restart SOLIX Monitor.", "✔ v{} installiert. Bitte SOLIX Monitor neu starten.", update.version)
    );
    Ok(())
}

/// Die Windows-Release-EXE hat kein eigenes Konsolenfenster. Bei
/// Kommandozeilenoptionen an die aufrufende Konsole hängen, damit Ausgaben
/// von `--help`, `--update` oder `--install` sichtbar sind.
#[cfg(windows)]
fn attach_console(args: &[String]) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    if args.iter().any(|arg| arg.starts_with("--") && arg != "--widget" && arg != "--settings") {
        // SAFETY: einfacher Win32-Aufruf ohne Zeiger.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

#[cfg(not(windows))]
fn attach_console(_: &[String]) {}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    // Sprache des Betriebssystems (Deutsch, sonst Englisch); SOLIX_LANG überschreibt.
    let language = solix_core::i18n::init(None);
    log::debug!("Sprache: {}", language.code());

    // Pfad merken, bevor ein Update die Datei ersetzt (/proc/self/exe zeigt
    // danach auf „(deleted)“).
    let executable = std::env::current_exe().ok().and_then(|path| path.canonicalize().ok());
    let args: Vec<String> = std::env::args().skip(1).collect();
    attach_console(&args);
    if args.iter().any(|arg| arg == "--update") {
        std::process::exit(match update_from_terminal(executable.as_deref()) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("✘ {error}");
                1
            }
        });
    }
    if args.iter().any(|arg| arg == "--install") {
        let result = executable
            .as_deref()
            .ok_or_else(|| t("Unknown program path.", "Programmpfad unbekannt.").to_string())
            .and_then(install::install);
        std::process::exit(match result {
            Ok(target) => {
                println!(
                    "{}",
                    tr!(
                        "✔ SOLIX Monitor installed: {}\n  Start it from the application menu – right-click the running window in the taskbar to pin it.",
                        "✔ SOLIX Monitor installiert: {}\n  Start über das Anwendungsmenü – zum Anheften in der Fensterleiste mit der rechten Maustaste auf das laufende Fenster klicken.",
                        target.display()
                    )
                );
                0
            }
            Err(error) => {
                eprintln!("✘ {error}");
                1
            }
        });
    }
    if args.iter().any(|arg| arg == "--uninstall") {
        std::process::exit(match install::uninstall() {
            Ok(target) => {
                println!(
                    "{}",
                    tr!(
                        "✔ Removed {} including menu entry (settings are kept).",
                        "✔ {} samt Menüeintrag entfernt (Einstellungen bleiben erhalten).",
                        target.display()
                    )
                );
                0
            }
            Err(error) => {
                eprintln!("✘ {error}");
                1
            }
        });
    }
    let host: Rc<dyn Host> = Rc::new(DesktopHost { executable });
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        let version = env!("CARGO_PKG_VERSION");
        println!(
            "{}",
            tr!(
                "SOLIX Monitor {version}\n\nOptions:\n  --widget     start in the compact widget mode\n  --settings   open the settings at startup\n  --update     check for and install updates in the terminal\n  --install    install permanently for the current user (menu entry, icon)\n  --uninstall  remove the installation again\n  --version    show the version\n\nEnvironment variables:\n  SOLIX_CONFIG_DIR        alternative settings folder\n  SOLIX_DISABLE_UPDATES   disable the update check\n  SOLIX_LANG              language (en or de), default: system language\n  SOLIX_WINDOW_SIZE       initial size, e.g. 400x860\n  SOLIX_SEASON            christmas = show the Christmas theme now, off = never",
                "SOLIX Monitor {version}\n\nOptionen:\n  --widget     im kompakten Widget-Modus starten\n  --settings   Einstellungen beim Start öffnen\n  --update     im Terminal nach Updates suchen und installieren\n  --install    fest für den aktuellen Benutzer installieren (Menüeintrag, Symbol)\n  --uninstall  Installation wieder entfernen\n  --version    Version anzeigen\n\nUmgebungsvariablen:\n  SOLIX_CONFIG_DIR        alternativer Einstellungsordner\n  SOLIX_DISABLE_UPDATES   Update-Prüfung abschalten\n  SOLIX_LANG              Sprache (en oder de), Standard: Systemsprache\n  SOLIX_WINDOW_SIZE       Startgröße, z. B. 400x860\n  SOLIX_SEASON            christmas = Weihnachts-Theme jetzt zeigen, off = nie"
            )
        );
        return;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("solix-monitor {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let start_widget = args.iter().any(|arg| arg == "--widget");
    let open_settings = args.iter().any(|arg| arg == "--settings");

    gpui_platform::application().with_assets(Assets).run(move |cx: &mut App| {
        solix_ui::init(cx);

        let app = cx.new(|cx| {
            let mut app = SolixApp::new(host.clone(), cx);
            app.set_widget_mode(start_widget, cx);
            app
        });
        let first = open_window(&app, start_widget, cx);
        if open_settings && let Some(handle) = first {
            let app = app.clone();
            let _ = handle.update(cx, |_, window, cx| app.update(cx, |app, cx| app.show_settings(window, cx)));
        }
        let current: Rc<RefCell<Option<AnyWindowHandle>>> = Rc::new(RefCell::new(first));

        // Widget-Modus: kompaktes Fenster öffnen, altes schließen (und umgekehrt).
        cx.subscribe(&app, {
            let current = current.clone();
            move |app, event: &AppEvent, cx| {
                let AppEvent::WidgetModeChanged(widget) = *event;
                let previous = current.borrow_mut().take();
                let next = open_window(&app, widget, cx);
                *current.borrow_mut() = next;
                if let Some(previous) = previous {
                    let _ = previous.update(cx, |_, window, _| window.remove_window());
                }
            }
        })
        .detach();

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        cx.activate(true);
    });
}
