//! Zapis i wczytanie kopii danych programu. Zdjęć nie dotyka.
use crate::{App, Shared, library, log, update};
use photoselector_core::{backup::Backup, lock};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

type Settings = BTreeMap<String, String>;

/// Dane sprzed wczytania kopii. Ten plik też da się wczytać.
const BEFORE: &str = "przed-wczytaniem-kopii.json";

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Kopia danych PhotoSelectora", &["json"])
}

/// Pyta o miejsce i zapisuje kopię. Bez wybranego miejsca nic się nie dzieje.
#[tauri::command(async)]
pub fn backup_save(name: String, settings: Settings, app: Shared) -> Result<Option<PathBuf>, String> {
    let Some(path) = dialog().set_title("Zapisz kopię danych").set_file_name(name).save_file() else { return Ok(None) };
    save(&app, &path, settings).inspect_err(|e| log::write("BŁĄD", &format!("kopia danych: {e}")))?;
    log::write("KOPIA", &format!("zapisano {}", path.display()));
    Ok(Some(path))
}

fn save(app: &App, path: &Path, settings: Settings) -> Result<(), String> {
    let _operation = lock(&app.operation);
    let data = Backup::collect(&app.store, app.library.saved()?, settings, update::VERSION, library::now())?.to_bytes()?;
    std::fs::write(path, data).map_err(|e| format!("Nie udało się zapisać kopii: {e}"))
}

#[derive(Serialize)]
pub struct About {
    time: u64,
    version: String,
    places: Vec<PathBuf>,
    marked: usize,
    hearts: usize,
}

/// Pyta o plik i sprawdza go. Dane zmienia dopiero `backup_load`.
#[tauri::command(async)]
pub fn backup_open(app: Shared) -> Result<Option<About>, String> {
    let Some(path) = dialog().set_title("Wczytaj kopię danych").pick_file() else { return Ok(None) };
    let b = Backup::read(&std::fs::read(&path).map_err(|e| format!("Nie udało się odczytać kopii: {e}"))?)?;
    log::write("KOPIA", &format!("wybrano {}", path.display()));
    let about = About {
        time: b.time,
        version: b.version.clone(),
        places: b.library.places.clone(),
        marked: b.marked(),
        hearts: b.library.photos.len() + b.library.sessions.len(),
    };
    *lock(&app.backup) = Some(b);
    Ok(Some(about))
}

#[derive(Serialize)]
pub struct Loaded {
    settings: Settings,
    /// Gdzie są dane sprzed wczytania.
    before: PathBuf,
}

/// Zastępuje dane programu wybraną kopią i oddaje ustawienia interfejsu, które w niej były.
#[tauri::command(async)]
pub fn backup_load(settings: Settings, app: Shared) -> Result<Loaded, String> {
    let b = lock(&app.backup).take().ok_or("Najpierw wybierz plik z kopią")?;
    let r = load(&app, &b, settings);
    library::refresh(app.inner());
    let before = r.inspect_err(|e| log::write("BŁĄD", &format!("kopia danych: {e}")))?;
    log::write("KOPIA", &format!("wczytano kopię z wersji {}", b.version));
    Ok(Loaded { settings: b.settings, before })
}

fn load(app: &App, b: &Backup, settings: Settings) -> Result<PathBuf, String> {
    if app.camera.working() {
        return Err("Najpierw rozłącz aparat.".into());
    }
    if app.phone.working() {
        return Err("Najpierw zakończ odbieranie zdjęć z telefonu.".into());
    }
    let _operation = lock(&app.operation);
    let before = app.library.reload(app, |now| {
        let old = now.clone().and_then(|saved| Backup::collect(&app.store, saved, settings, update::VERSION, library::now())?.to_bytes());
        let before = match old {
            Ok(data) => app.store.keep_backup(BEFORE, &data)?,
            // uszkodzone dane to właśnie powód, żeby wczytać kopię, więc zachowujemy je bez zmian
            Err(_) => app.store.backup_all("przed-wczytaniem-kopii")?,
        };
        b.restore(&app.store).map(|()| before)
    })?;
    // otwarta selekcja ma oznaczenia sprzed wczytania
    app.turn.fetch_add(1, Ordering::SeqCst);
    *lock(&app.project) = None;
    *lock(&app.moved) = None;
    app.luts.forget();
    app.signs.forget();
    app.cards.forget();
    app.library.build(app);
    Ok(before)
}

#[cfg(test)]
mod tests {
    use super::*;
    use photoselector_core::store::{Mark, Store};

    /// Kopia przeniesiona na nowe miejsce: oznaczenia odnajdują zdjęcia, których folder ma inną ścieżkę.
    #[test]
    fn a_copy_brings_marks_back_even_when_the_folder_moved() {
        let dir = std::env::temp_dir().join(format!("photoselector-app-kopia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (old, new) = (dir.join("stare"), dir.join("nowe"));
        std::fs::create_dir_all(old.join("Las")).unwrap();
        for n in ["1.jpg", "2.jpg"] {
            std::fs::write(old.join("Las").join(n), format!("zdjęcie {n}")).unwrap();
        }
        let app = |name: &str| App::new(Store::new(dir.join(name)).unwrap(), 1, false).unwrap();
        let (a, b) = (app("a"), app("b"));
        a.library.start(&a, &old);
        a.store.place_marks(&old.join("Las"), &[library::marked(&old.join("Las"), "1.jpg", Mark::Keep)]).unwrap();
        let file = dir.join("kopia.json");
        save(&a, &file, Settings::from([("settings".into(), "{}".into())])).unwrap();

        std::fs::rename(&old, &new).unwrap();
        b.library.start(&b, &dir.join("a"));
        let copy = Backup::read(&std::fs::read(&file).unwrap()).unwrap();
        load(&b, &copy, Settings::new()).unwrap();
        assert_eq!(b.library.saved().unwrap(), a.library.saved().unwrap());
        // poprzednie dane da się wczytać z powrotem
        let before = Backup::read(&std::fs::read(dir.join("b").join("backup").join(BEFORE)).unwrap()).unwrap();
        assert_eq!(before.library.places, [dir.join("a")]);
        b.library.start(&b, &new);
        assert_eq!(b.library.found(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
