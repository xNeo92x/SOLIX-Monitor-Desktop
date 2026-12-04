//! Abgleich mit den GitHub-Releases eines Repositorys.
//!
//! Der Updater fragt `GET /repos/{owner}/{repo}/releases/latest` ab,
//! vergleicht den Tag mit der laufenden Version und lädt bei Bedarf das zur
//! Plattform passende Asset herunter. Die Datei wird gegen die im Release
//! veröffentlichte `SHA256SUMS.txt` geprüft, bevor sie verwendet wird.
//!
//! Das eigentliche Ersetzen der laufenden Programmdatei ist plattformabhängig
//! und liegt in der jeweiligen Anwendung.

use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

use crate::version::Version;

pub const CHECKSUM_ASSET: &str = "SHA256SUMS.txt";
const USER_AGENT: &str = concat!("SOLIX-Monitor-Updater/", env!("CARGO_PKG_VERSION"));
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

/// Ein verfügbares Release, das neuer als die laufende Version ist.
#[derive(Debug, Clone)]
pub struct AvailableUpdate {
    pub version: Version,
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub html_url: String,
    pub asset: Option<ReleaseAsset>,
    pub checksums: Option<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub enum CheckResult {
    UpToDate { latest: Version },
    Available(AvailableUpdate),
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(USER_AGENT)
        .build()
        .into()
}

/// Prüft `owner/repo` auf ein neueres Release. `asset_name` ist der
/// Dateiname des Assets für die laufende Plattform.
pub fn check(repo: &str, current: &Version, asset_name: &str) -> Result<CheckResult, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut response = agent()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(404) => crate::i18n::t("No release has been published for this repository yet.", "Für dieses Repository wurde noch kein Release veröffentlicht.").to_string(),
            ureq::Error::StatusCode(403) => crate::i18n::t("GitHub rate limit reached – please try again later.", "GitHub-Abfragelimit erreicht – bitte später erneut versuchen.").to_string(),
            other => crate::tr!("Update server unreachable: {other}", "Update-Server nicht erreichbar: {other}"),
        })?;
    let release: GithubRelease = response
        .body_mut()
        .read_json()
        .map_err(|error| crate::tr!("Invalid response from GitHub: {error}", "Ungültige Antwort von GitHub: {error}"))?;
    evaluate(release, current, asset_name)
}

fn evaluate(release: GithubRelease, current: &Version, asset_name: &str) -> Result<CheckResult, String> {
    let latest = Version::parse(&release.tag_name)
        .ok_or_else(|| crate::tr!("Release tag “{}” is not a version number.", "Release-Tag „{}“ ist keine Versionsnummer.", release.tag_name))?;
    if release.draft || release.prerelease || latest <= *current {
        return Ok(CheckResult::UpToDate { latest });
    }
    let asset = release.assets.iter().find(|asset| asset.name == asset_name).cloned();
    let checksums = release.assets.iter().find(|asset| asset.name == CHECKSUM_ASSET).cloned();
    Ok(CheckResult::Available(AvailableUpdate {
        title: release.name.filter(|name| !name.trim().is_empty()).unwrap_or_else(|| release.tag_name.clone()),
        tag: release.tag_name,
        version: latest,
        notes: release.body.unwrap_or_default(),
        html_url: release.html_url,
        asset,
        checksums,
    }))
}

/// Lädt das Asset herunter und prüft dessen SHA-256-Prüfsumme.
/// `progress` erhält (geladen, gesamt) in Byte.
pub fn download_verified(
    update: &AvailableUpdate,
    mut progress: impl FnMut(u64, u64),
) -> Result<Vec<u8>, String> {
    let asset = update
        .asset
        .as_ref()
        .ok_or_else(|| crate::i18n::t("The release has no file for this system.", "Das Release enthält keine Datei für dieses System.").to_string())?;
    let checksums = update
        .checksums
        .as_ref()
        .ok_or_else(|| crate::i18n::t("The release has no checksums (SHA256SUMS.txt).", "Das Release enthält keine Prüfsummen (SHA256SUMS.txt).").to_string())?;

    let sums = fetch(&checksums.browser_download_url, 1024 * 1024, |_, _| {})?;
    let sums = String::from_utf8_lossy(&sums);
    let expected = expected_checksum(&sums, &asset.name)
        .ok_or_else(|| crate::tr!("No checksum found for {}.", "Keine Prüfsumme für {} gefunden.", asset.name))?;

    let data = fetch(&asset.browser_download_url, MAX_DOWNLOAD_BYTES, |done, total| {
        progress(done, if total == 0 { asset.size } else { total })
    })?;
    let actual = sha256_hex(&data);
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err(crate::i18n::t("Checksum mismatch – download discarded.", "Prüfsumme stimmt nicht – Download verworfen.").into());
    }
    Ok(data)
}

fn fetch(url: &str, limit: u64, mut progress: impl FnMut(u64, u64)) -> Result<Vec<u8>, String> {
    let mut response = agent()
        .get(url)
        .call()
        .map_err(|error| crate::tr!("Download failed: {error}", "Download fehlgeschlagen: {error}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = response.body_mut().with_config().limit(limit).reader();
    let mut data = Vec::with_capacity(total as usize);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| crate::tr!("Download interrupted: {error}", "Download unterbrochen: {error}"))?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
        progress(data.len() as u64, total);
    }
    Ok(data)
}

/// Sucht in einer `sha256sum`-kompatiblen Datei die Prüfsumme für `name`.
pub fn expected_checksum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64).then(|| hash.to_string())
    })
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Kompakte SHA-256-Implementierung (FIPS 180-4), um keine zusätzliche
/// Krypto-Abhängigkeit zu benötigen.
mod sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    pub fn digest(data: &[u8]) -> [u8; 32] {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
        ];
        let mut message = data.to_vec();
        let bit_len = (data.len() as u64).wrapping_mul(8);
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&bit_len.to_be_bytes());

        for chunk in message.chunks_exact(64) {
            let mut w = [0_u32; 64];
            for (i, word) in chunk.chunks_exact(4).enumerate() {
                w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ (!e & g);
                let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            for (state, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
                *state = state.wrapping_add(value);
            }
        }

        let mut out = [0_u8; 32];
        for (i, value) in h.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            html_url: "https://example.invalid/r".into(),
            name: None,
            body: Some("Notizen".into()),
            draft: false,
            prerelease: false,
            assets: vec![
                ReleaseAsset { name: "app-linux".into(), browser_download_url: "u1".into(), size: 3 },
                ReleaseAsset { name: CHECKSUM_ASSET.into(), browser_download_url: "u2".into(), size: 1 },
            ],
        }
    }

    #[test]
    fn detects_newer_release() {
        let current = Version::parse("0.2.0").unwrap();
        match evaluate(release("v0.3.0"), &current, "app-linux").unwrap() {
            CheckResult::Available(update) => {
                assert_eq!(update.version.to_string(), "0.3.0");
                assert_eq!(update.asset.unwrap().browser_download_url, "u1");
                assert!(update.checksums.is_some());
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            evaluate(release("v0.2.0"), &current, "app-linux").unwrap(),
            CheckResult::UpToDate { .. }
        ));
    }

    #[test]
    fn sha256_matches_reference_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1000];
        assert_eq!(sha256_hex(&long), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }

    #[test]
    fn parses_checksum_file() {
        let sums = "abc  other\n41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3 *app-linux\n";
        assert_eq!(
            expected_checksum(sums, "app-linux").as_deref(),
            Some("41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3")
        );
        assert!(expected_checksum(sums, "missing").is_none());
    }
}
