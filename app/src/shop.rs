//! Program zainstalowany ze Sklepu Microsoft.
//!
//! Taki program aktualizuje Sklep, więc własna aktualizacja jest wtedy wyłączona. Dane ma we własnym folderze,
//! bo zwykły `%LOCALAPPDATA%` Windows pokazuje mu tylko częściowo: dawne pliki zmieniałby na miejscu, a nowe
//! trafiałyby obok. Przy pierwszym uruchomieniu kopiuje raz dane wersji z GitHuba i niczego w nich nie zmienia.
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Dzienniki i kopie zapasowe zostają przy starej wersji, a pliki ze schowka nikomu już nie są potrzebne.
/// Pamięć podręczną podłącza osobno `link_cache`, a ustawienia okna `bring`.
const SKIP: [&str; 5] = ["logs", "backup", "clip", "cache", "EBWebView"];
/// Ustawienia, które przeglądarka okna trzyma poza naszymi plikami.
const SETTINGS: &str = "EBWebView/Default/Local Storage";

/// Nazwa paczki, na przykład `1234tomkalon.GemmaPhotoSelector_abcd`. `None` to zwykły plik programu.
pub fn family() -> Option<String> {
    let mut name = [0u16; 256];
    let mut len = name.len() as u32;
    // SAFETY: bufor ma podaną długość, a funkcja nie pisze poza nim.
    let r = unsafe { windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName(&mut len, name.as_mut_ptr()) };
    (r == 0).then(|| String::from_utf16_lossy(&name[..(len as usize).saturating_sub(1)])).filter(|n| ours(n))
}

/// Zwykły program uruchomiony z cudzej paczki, na przykład z Terminala, też widzi jej nazwę.
fn ours(name: &str) -> bool {
    name.to_ascii_lowercase().contains("photoselector")
}

/// Folder danych paczki. `old` to dotychczasowy folder danych, `%LOCALAPPDATA%\pl.photoselector.app`.
pub fn home(old: &Path, family: &str) -> Option<PathBuf> {
    Some(old.parent()?.join("Packages").join(family).join("LocalState").join("dane"))
}

/// Przy pierwszym uruchomieniu kopiuje dane wersji z GitHuba. Zwraca, czy było co kopiować.
pub fn bring(old: &Path, new: &Path) -> std::io::Result<bool> {
    if new.exists() || !old.join("marks").is_dir() {
        return Ok(false);
    }
    // gotowy folder pojawia się na końcu, więc przerwane kopiowanie zacznie się następnym razem od nowa
    let part = new.with_file_name("dane-w-trakcie");
    if part.exists() {
        std::fs::remove_dir_all(&part)?;
    }
    copy(old, &part, &SKIP.map(OsStr::new))?;
    // otwarta stara wersja może trzymać te pliki. Wtedy ustawienia okna będą domyślne, a oznaczenia i tak przejdą
    if copy(&old.join(SETTINGS), &part.join(SETTINGS), &[OsStr::new("LOCK")]).is_err() {
        let _ = std::fs::remove_dir_all(part.join(SETTINGS));
    }
    std::fs::rename(&part, new)?;
    Ok(true)
}

fn copy(from: &Path, to: &Path, skip: &[&OsStr]) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name();
        if skip.contains(&name.as_os_str()) {
            continue;
        }
        if e.file_type()?.is_dir() {
            copy(&e.path(), &to.join(name), skip)?;
        } else {
            std::fs::copy(e.path(), to.join(name))?;
        }
    }
    Ok(())
}

/// Podłącza gotowe oceny i miniatury bez zajmowania miejsca drugi raz. Program zapisuje te pliki zawsze od nowa,
/// a nie na miejscu, więc obie wersje sobie nie przeszkadzają. Czego się nie da, to policzy się samo.
pub fn link_cache(old: &Path, new: &Path) -> usize {
    let mut n = 0;
    for dir in std::fs::read_dir(old.join("cache")).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        let to = new.join("cache").join(dir.file_name());
        if std::fs::create_dir_all(&to).is_ok() {
            let files = std::fs::read_dir(dir.path()).into_iter().flatten().flatten();
            n += files.filter(|f| std::fs::hard_link(f.path(), to.join(f.file_name())).is_ok()).count();
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_program_is_not_from_the_store() {
        assert_eq!(family(), None);
        assert!(ours("1234tomkalon.GEMMAPhotoSelector_abcd") && !ours("Microsoft.WindowsTerminal_8wekyb3d8bbwe"));
    }

    #[test]
    fn data_is_taken_over_once_and_left_untouched() {
        let base = std::env::temp_dir().join(format!("photoselector-shop-{}", std::process::id()));
        let old = base.join("pl.photoselector.app");
        let new = home(&old, "x.PhotoSelector_1").unwrap();
        assert_eq!(new, base.join("Packages/x.PhotoSelector_1/LocalState/dane"));
        // nowy użytkownik: nie ma czego kopiować
        assert!(!bring(&old, &new).unwrap() && !new.exists());
        let put = |name: &str, text: &str| {
            std::fs::create_dir_all(old.join(name).parent().unwrap()).unwrap();
            std::fs::write(old.join(name), text).unwrap();
        };
        for (name, text) in [
            ("marks/a.json", "1"),
            ("history.json", "2"),
            ("logs/photoselector.log", "3"),
            ("cache/9/abc.json", "4"),
            ("EBWebView/Default/Local Storage/leveldb/1.log", "5"),
            ("EBWebView/Default/Local Storage/leveldb/LOCK", ""),
            ("EBWebView/Default/Cache/x", "6"),
        ] {
            put(name, text);
        }
        // resztka po przerwanym kopiowaniu nie może trafić do danych
        std::fs::create_dir_all(new.with_file_name("dane-w-trakcie/marks")).unwrap();
        std::fs::write(new.with_file_name("dane-w-trakcie/marks/zly.json"), "0").unwrap();
        assert!(bring(&old, &new).unwrap());
        let read = |name: &str| std::fs::read_to_string(new.join(name)).ok();
        assert_eq!((read("marks/a.json").as_deref(), read("history.json").as_deref()), (Some("1"), Some("2")));
        assert_eq!(read("EBWebView/Default/Local Storage/leveldb/1.log").as_deref(), Some("5"));
        for gone in ["marks/zly.json", "logs", "cache", "EBWebView/Default/Cache", "EBWebView/Default/Local Storage/leveldb/LOCK"] {
            assert!(!new.join(gone).exists(), "{gone}");
        }
        assert_eq!((link_cache(&old, &new), read("cache/9/abc.json").as_deref()), (1, Some("4")));
        // za drugim razem liczą się już tylko własne dane
        std::fs::write(new.join("marks/a.json"), "nowe").unwrap();
        assert!(!bring(&old, &new).unwrap());
        assert_eq!((read("marks/a.json").as_deref(), std::fs::read_to_string(old.join("marks/a.json")).unwrap().as_str()), (Some("nowe"), "1"));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
