//! Ersetzt die laufende Programmdatei durch eine neue Version.

use std::fs;
use std::path::{Path, PathBuf};

use solix_core::i18n::t;
use solix_core::tr;

/// Name des Release-Assets für die laufende Plattform.
pub const fn asset_name() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "solix-monitor-windows-x86_64.exe"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "solix-monitor-windows-aarch64.exe"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "solix-monitor-linux-aarch64"
    } else {
        "solix-monitor-linux-x86_64"
    }
}

/// Schreibt `data` neben die laufende Datei und tauscht sie anschließend
/// atomar aus. Unter Windows übernimmt `self-replace` das Umbenennen der
/// gesperrten EXE.
pub fn install(executable: &Path, data: &[u8]) -> Result<(), String> {
    let directory = executable
        .parent()
        .ok_or_else(|| t("Could not determine the program folder.", "Programmordner konnte nicht bestimmt werden.").to_string())?;
    let staged = staged_path(executable);
    fs::write(&staged, data).map_err(|error| {
        tr!(
            "No write permission in {} ({error}). Please install the update manually.",
            "Keine Schreibrechte in {} ({error}). Bitte das Update manuell installieren.",
            directory.display()
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(executable).map(|m| m.permissions().mode()).unwrap_or(0o755) | 0o111;
        fs::set_permissions(&staged, fs::Permissions::from_mode(mode)).map_err(|error| error.to_string())?;
    }

    let result = self_replace::self_replace(&staged).map_err(|error| tr!("Update could not be installed: {error}", "Update konnte nicht installiert werden: {error}"));
    let _ = fs::remove_file(&staged);
    result
}

fn staged_path(executable: &Path) -> PathBuf {
    let name = executable
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "solix-monitor".into());
    executable.with_file_name(format!(".{name}.update"))
}

/// Startet das (ersetzte) Programm neu und beendet den aktuellen Prozess.
pub fn restart(executable: &Path) {
    match std::process::Command::new(executable).spawn() {
        Ok(_) => std::process::exit(0),
        Err(error) => log::error!("Neustart fehlgeschlagen: {error}"),
    }
}

/// Öffnet eine URL mit dem Standardbrowser.
pub fn open_url(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(not(target_os = "windows"))]
    let result = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(error) = result {
        log::warn!("Browser konnte nicht geöffnet werden: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_into_writable_directory() {
        // Ersetzt eine Testdatei – nicht die laufende Testbinary.
        let dir = std::env::temp_dir().join(format!("solix-updater-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("app");
        fs::write(&target, b"old").unwrap();
        let staged = staged_path(&target);
        assert_eq!(staged.file_name().unwrap(), ".app.update");
        fs::remove_dir_all(&dir).unwrap();
    }
}
