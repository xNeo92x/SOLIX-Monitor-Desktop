//! Kleiner, abhängigkeitsfreier Versionsvergleich für Tags wie `v1.2.3`.

use std::cmp::Ordering;
use std::sync::OnceLock;

/// Von der App gesetzte eigene Version (siehe [`Version::set_current`]).
static CURRENT: OnceLock<Version> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Vorabversion (`-beta.1`); `None` für stabile Versionen.
    pub pre: Option<String>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre.to_string())),
            None => (text, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self { major, minor, patch, pre })
    }

    /// Version der laufenden App. Ohne [`Version::set_current`] ist das die
    /// Paketversion von `solix-core`.
    pub fn current() -> Self {
        CURRENT
            .get()
            .cloned()
            .unwrap_or_else(|| Self::parse(env!("CARGO_PKG_VERSION")).expect("gültige Paketversion"))
    }

    /// Legt die Version der App fest, wenn sie – wie bei der Android-App –
    /// eine eigene Versionsnummer hat. Nur der erste Aufruf zählt.
    pub fn set_current(version: &str) {
        if let Some(version) = Self::parse(version) {
            let _ = CURRENT.set(version);
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("v0.2.1") > v("0.2.0"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("0.10.0") > v("0.9.9"));
        assert_eq!(v("v1.2"), v("1.2.0"));
        assert!(Version::parse("latest").is_none());
    }
}
