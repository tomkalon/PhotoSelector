//! Aktualizacja programu z wydań na GitHubie.
//!
//! Podmieniany jest wyłącznie plik programu. Oznaczenia, oceny i ustawienia leżą w osobnym katalogu
//! i aktualizacja ich nie dotyka.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

/// Publiczne repozytorium z wydaniami, `właściciel/nazwa`. Puste wyłącza sprawdzanie.
pub const REPO: &str = "tomkalon/PhotoSelector";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Plik, który musi być dołączony do wydania.
const ASSET: &str = "photoselector.exe";
const MAX_SIZE: u64 = 300_000_000;

/// Program do uruchomienia po zamknięciu tego okna.
pub static NEXT: OnceLock<PathBuf> = OnceLock::new();

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut it = v.strip_prefix('v').unwrap_or(v).split('.').map(|n| n.parse().ok());
    let v = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(v)
}

/// Wydanie nowsze od `current` albo `None`. Adres i suma kontrolna muszą pasować do repozytorium.
fn parse(json: &[u8], repo: &str, current: &str) -> Result<Option<Release>, String> {
    let a: Answer = serde_json::from_slice(json).map_err(|e| format!("niezrozumiała odpowiedź GitHuba: {e}"))?;
    let (new, old) = (numbers(&a.tag_name), numbers(current));
    if new.is_none() || new <= old {
        return Ok(None);
    }
    let file = a.assets.into_iter().find(|f| f.name.eq_ignore_ascii_case(ASSET)).ok_or_else(|| format!("wydanie {} nie ma pliku {ASSET}", a.tag_name))?;
    if !file.browser_download_url.starts_with(&format!("https://github.com/{repo}/releases/download/")) {
        return Err("nieoczekiwany adres pliku".into());
    }
    let sha256 = file.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64).ok_or("wydanie nie ma sumy kontrolnej")?.to_lowercase();
    Ok(Some(Release { version: a.tag_name.trim_start_matches('v').to_string(), url: file.browser_download_url, sha256 }))
}

fn get(url: &str, limit: Duration) -> Result<Option<Vec<u8>>, String> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // certyfikaty i szyfrowanie z Windows
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(limit)).https_only(true).user_agent("PhotoSelector").tls_config(tls).build().into();
    match agent.get(url).call() {
        Ok(mut r) => r.body_mut().with_config().limit(MAX_SIZE).read_to_vec().map(Some).map_err(|e| e.to_string()),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub fn check() -> Result<Option<Release>, String> {
    if REPO.is_empty() {
        return Ok(None);
    }
    // brak wydań to też 404
    let answer = get(&format!("https://api.github.com/repos/{REPO}/releases/latest"), Duration::from_secs(10))?;
    answer.map_or(Ok(None), |b| parse(&b, REPO, VERSION))
}

pub fn download(r: &Release) -> Result<Vec<u8>, String> {
    let data = get(&r.url, Duration::from_secs(600))?.ok_or("Nie ma już pliku tej wersji")?;
    verify(&data, r)?;
    Ok(data)
}

fn verify(data: &[u8], r: &Release) -> Result<(), String> {
    let sum: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    if sum != r.sha256 || !data.starts_with(b"MZ") {
        return Err("Pobrany plik jest uszkodzony. Niczego nie zmieniono.".into());
    }
    Ok(())
}

/// Podmienia plik programu. Działającego pliku Windows nie da się nadpisać, ale można go przemianować,
/// więc poprzednia wersja zostaje obok z dopiskiem `-poprzedni`.
pub fn replace(exe: &Path, data: &[u8]) -> Result<(), String> {
    let stem = exe.file_stem().ok_or("Nieznane położenie programu")?.to_string_lossy();
    let (new, old) = (exe.with_file_name(format!("{stem}-nowy.exe")), exe.with_file_name(format!("{stem}-poprzedni.exe")));
    let run = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&new)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        // `rename` zastępuje starszą kopię
        std::fs::rename(exe, &old)?;
        std::fs::rename(&new, exe).inspect_err(|_| {
            let _ = std::fs::rename(&old, exe);
        })
    };
    run().map_err(|e| {
        let _ = std::fs::remove_file(&new);
        format!("Nie udało się podmienić programu, została dotychczasowa wersja: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str, digest: &str) -> Vec<u8> {
        format!(r#"{{"tag_name":"{tag}","body":"x","assets":[{{"name":"inne.txt","browser_download_url":"x","digest":null}},{{"name":"PhotoSelector.exe","browser_download_url":"{url}","digest":{digest}}}]}}"#).into_bytes()
    }

    #[test]
    fn only_newer_and_trusted_releases_are_offered() {
        let (url, sum) = ("https://github.com/a/b/releases/download/v0.10.0/PhotoSelector.exe", format!("\"sha256:{}\"", "AB".repeat(32)));
        let r = parse(&answer("v0.10.0", url, &sum), "a/b", "0.9.9").unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.sha256), ("0.10.0", "ab".repeat(32)));
        for same in ["v0.9.9", "0.9.8", "v0.9", "nightly", "v1.0.0-beta"] {
            assert_eq!(parse(&answer(same, url, &sum), "a/b", "0.9.9").unwrap(), None, "{same}");
        }
        assert!(parse(&answer("v1.0.0", "https://github.com/zly/b/releases/download/v1.0.0/PhotoSelector.exe", &sum), "a/b", "0.9.9").is_err());
        assert!(parse(&answer("v1.0.0", url, "null"), "a/b", "0.9.9").is_err());
        assert!(parse(b"<html>", "a/b", "0.9.9").is_err());
        assert!(numbers(VERSION).is_some());
    }

    #[test]
    fn damaged_download_is_refused() {
        let r = |d: &[u8]| Release { version: "1.0.0".into(), url: String::new(), sha256: Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect() };
        assert!(verify(b"MZ dobry", &r(b"MZ dobry")).is_ok());
        assert!(verify(b"MZ zepsuty", &r(b"MZ dobry")).is_err());
        assert!(verify(b"<html>", &r(b"<html>")).is_err());
    }

    #[test]
    fn program_is_swapped_and_the_old_one_kept() {
        let dir = std::env::temp_dir().join(format!("photoselector-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (exe, old) = (dir.join("photoselector.exe"), dir.join("photoselector-poprzedni.exe"));
        std::fs::write(&exe, "1").unwrap();
        for (new, before) in [("2", "1"), ("3", "2")] {
            replace(&exe, new.as_bytes()).unwrap();
            assert_eq!((std::fs::read_to_string(&exe).unwrap(), std::fs::read_to_string(&old).unwrap()), (new.into(), before.into()));
        }
        // gdy nie da się przemianować, program zostaje na miejscu
        std::fs::remove_file(&old).unwrap();
        std::fs::create_dir_all(old.join("x")).unwrap();
        assert!(replace(&exe, b"4").is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "3");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Prawdziwe połączenie z publicznym wydaniem: `cargo test -- --ignored`.
    #[test]
    #[ignore = "wymaga internetu"]
    fn github_answers_and_its_checksum_matches() {
        let b = get("https://api.github.com/repos/cli/cli/releases/latest", Duration::from_secs(20)).unwrap().unwrap();
        let a: Answer = serde_json::from_slice(&b).unwrap();
        let f = a.assets.iter().find(|f| f.name.ends_with("checksums.txt")).unwrap();
        let data = get(&f.browser_download_url, Duration::from_secs(30)).unwrap().unwrap();
        let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(f.digest.as_deref(), Some(format!("sha256:{sum}").as_str()));
        assert!(check().is_ok());
        assert_eq!(get("https://api.github.com/repos/cli/cli/releases/tags/nie-ma-takiego", Duration::from_secs(20)).unwrap(), None);
    }
}
