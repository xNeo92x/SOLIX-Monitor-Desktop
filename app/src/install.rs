//! Feste Installation für den aktuellen Benutzer (`--install` / `--uninstall`).
//!
//! * Linux: `~/.local/bin/solix-monitor`, Symbole unter
//!   `~/.local/share/icons/hicolor` und `solix-monitor.desktop` im
//!   Anwendungsmenü. Der Dateiname passt zur Wayland-App-ID, damit Fenster und
//!   Fensterleiste das Symbol zeigen.
//! * Windows: `%LOCALAPPDATA%\Programs\SOLIX Monitor\solix-monitor.exe` plus
//!   Verknüpfungen im Startmenü und auf dem Desktop.
//!
//! Der Ordner bleibt für den Benutzer beschreibbar, damit der Updater die
//! Datei später selbst ersetzen kann. Einstellungen werden nicht angefasst.

use std::fs;
use std::path::{Path, PathBuf};

use solix_core::i18n::t;
use solix_core::tr;

/// Kopiert die laufende Programmdatei an den Installationsort und richtet
/// Menüeintrag bzw. Verknüpfungen ein. Liefert den Zielpfad.
pub fn install(current: &Path) -> Result<PathBuf, String> {
    let target = target_path()?;
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    }
    let same = fs::canonicalize(&target).ok().as_deref() == Some(current);
    if !same {
        // Erst daneben schreiben, dann umbenennen: auch eine laufende alte
        // Version lässt sich so ersetzen.
        let staged = target.with_extension("install-tmp");
        fs::copy(current, &staged).map_err(|error| io_error(&staged, error))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)).map_err(|error| io_error(&staged, error))?;
        }
        if let Err(error) = fs::rename(&staged, &target) {
            let _ = fs::remove_file(&staged);
            return Err(io_error(&target, error));
        }
    }
    platform::integrate(&target)?;
    Ok(target)
}

/// Ob `executable` die installierte Kopie ist.
pub fn is_installed(executable: &Path) -> bool {
    target_path().ok().and_then(|target| fs::canonicalize(target).ok()).as_deref() == Some(executable)
}

/// Entfernt Programmdatei, Symbole und Verknüpfungen (Einstellungen bleiben).
pub fn uninstall() -> Result<PathBuf, String> {
    let target = target_path()?;
    platform::remove()?;
    match fs::remove_file(&target) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        // Unter Windows lässt sich die gerade laufende EXE nicht löschen.
        Err(error) => return Err(io_error(&target, error)),
    }
    Ok(target)
}

fn io_error(path: &Path, error: std::io::Error) -> String {
    tr!("{}: {error}", "{}: {error}", path.display())
}

#[cfg(not(windows))]
fn target_path() -> Result<PathBuf, String> {
    let bin = std::env::var_os("XDG_BIN_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/bin")))
        .ok_or_else(|| t("Home folder not found.", "Benutzerordner nicht gefunden.").to_string())?;
    Ok(bin.join("solix-monitor"))
}

#[cfg(windows)]
fn target_path() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir()
        .ok_or_else(|| t("Local app data folder not found.", "Lokaler Anwendungsordner nicht gefunden.").to_string())?;
    Ok(base.join("Programs").join("SOLIX Monitor").join("solix-monitor.exe"))
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    const ICONS: [(&str, &[u8]); 3] = [
        ("512x512", include_bytes!("../icons/512x512.png")),
        ("128x128", include_bytes!("../icons/128x128.png")),
        ("32x32", include_bytes!("../icons/32x32.png")),
    ];

    fn data_dir() -> Result<PathBuf, String> {
        dirs::data_dir().ok_or_else(|| t("Data folder not found.", "Datenordner nicht gefunden.").to_string())
    }

    fn desktop_file(data: &Path) -> PathBuf {
        data.join("applications").join("solix-monitor.desktop")
    }

    pub fn integrate(target: &Path) -> Result<(), String> {
        let data = data_dir()?;
        for (size, png) in ICONS {
            let path = data.join("icons/hicolor").join(size).join("apps/solix-monitor.png");
            fs::create_dir_all(path.parent().unwrap_or(&data)).map_err(|error| io_error(&path, error))?;
            fs::write(&path, png).map_err(|error| io_error(&path, error))?;
        }
        let exec = target.display().to_string().replace(' ', "\\s");
        let entry = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=SOLIX Monitor\n\
             GenericName=Solar Monitor\n\
             GenericName[de]=Solar-Monitor\n\
             Comment=Live data from the Anker SOLIX Solarbank 4 E5000 Pro\n\
             Comment[de]=Live-Daten der Anker SOLIX Solarbank 4 E5000 Pro\n\
             Exec={exec}\n\
             Icon=solix-monitor\n\
             Terminal=false\n\
             Categories=Utility;System;Monitor;\n\
             Keywords=Anker;Solarbank;SOLIX;PV;Solar;Battery;Batterie;\n\
             StartupWMClass=solix-monitor\n\
             Actions=Widget;\n\
             \n\
             [Desktop Action Widget]\n\
             Name=Start as widget\n\
             Name[de]=Als Widget starten\n\
             Exec={exec} --widget\n"
        );
        let file = desktop_file(&data);
        fs::create_dir_all(file.parent().unwrap_or(&data)).map_err(|error| io_error(&file, error))?;
        fs::write(&file, entry).map_err(|error| io_error(&file, error))?;
        refresh_caches(&data);
        Ok(())
    }

    pub fn remove() -> Result<(), String> {
        let data = data_dir()?;
        let _ = fs::remove_file(desktop_file(&data));
        for (size, _) in ICONS {
            let _ = fs::remove_file(data.join("icons/hicolor").join(size).join("apps/solix-monitor.png"));
        }
        refresh_caches(&data);
        Ok(())
    }

    /// Menü- und Symbolzwischenspeicher aktualisieren (optional vorhanden).
    fn refresh_caches(data: &Path) {
        let run = |program: &str, args: &[&std::ffi::OsStr]| {
            let _ = std::process::Command::new(program)
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        };
        run("update-desktop-database", &[data.join("applications").as_os_str()]);
        run("gtk-update-icon-cache", &["-q".as_ref(), "-t".as_ref(), data.join("icons/hicolor").as_os_str()]);
        run("kbuildsycoca6", &[]);
    }
}

#[cfg(windows)]
mod platform {
    use super::*;

    fn shortcuts() -> Vec<PathBuf> {
        let mut links = Vec::new();
        if let Some(roaming) = dirs::data_dir() {
            let menu = roaming.join("Microsoft\\Windows\\Start Menu\\Programs");
            links.push(menu.join("SOLIX Monitor.lnk"));
            links.push(menu.join("SOLIX Monitor (Widget).lnk"));
        }
        if let Some(desktop) = dirs::desktop_dir() {
            links.push(desktop.join("SOLIX Monitor.lnk"));
        }
        links
    }

    pub fn integrate(target: &Path) -> Result<(), String> {
        let escape = |path: &Path| path.display().to_string().replace('\'', "''");
        let exe = escape(target);
        let dir = escape(target.parent().unwrap_or(target));
        let mut script = String::from("$s = New-Object -ComObject WScript.Shell;");
        for link in shortcuts() {
            let widget = link.file_name().is_some_and(|name| name.to_string_lossy().contains("Widget"));
            script.push_str(&format!(
                "$l = $s.CreateShortcut('{}'); $l.TargetPath = '{exe}'; $l.WorkingDirectory = '{dir}'; \
                 $l.IconLocation = '{exe},0'; $l.Arguments = '{}'; $l.Save();",
                escape(&link),
                if widget { "--widget" } else { "" },
            ));
        }
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|error| error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(t("Shortcuts could not be created.", "Verknüpfungen konnten nicht erstellt werden.").into())
        }
    }

    pub fn remove() -> Result<(), String> {
        for link in shortcuts() {
            let _ = fs::remove_file(link);
        }
        Ok(())
    }
}
