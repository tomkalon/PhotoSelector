//! Zdjęcia z telefonu w oknie: polecenia i folder docelowy. Z telefonem rozmawia `photoselector_phone::inbox`.
use crate::{App, Shared, library, log};
use photoselector_core::{scan, scan::FileRef};
use photoselector_phone::inbox::{FIRST, Home, Inbox, View};
use std::path::PathBuf;

#[derive(Default)]
pub struct Phone {
    pub inbox: Inbox,
}
impl Phone {
    /// Telefon ma już wybrany folder, więc nie wolno go usunąć ani zamknąć programu do aktualizacji.
    pub fn working(&self) -> bool {
        self.inbox.working()
    }
    /// Odebrany plik pod adresem `/d…/<kolejka>/<numer>`. `None`, gdy to kolejka z aparatu.
    pub fn file(&self, serial: u32, n: usize) -> Option<(PathBuf, FileRef)> {
        let (dir, rel) = self.inbox.file(serial, n)?;
        let (size, mtime) = scan::stat(&dir.join(&rel)).ok()?;
        Some((dir, FileRef { rel, size, mtime }))
    }
}
pub fn is_phone(serial: u64) -> bool {
    serial >= u64::from(FIRST)
}

fn say(t: &str) {
    match t.strip_prefix("BŁĄD: ") {
        Some(e) => log::write("BŁĄD", &format!("telefon: {e}")),
        None => log::write("TELEFON", t),
    }
}

/// Stan odbierania. `shown`: ekran telefonu jest otwarty.
#[tauri::command(async)]
pub fn phone(shown: bool, app: Shared) -> View {
    app.phone.inbox.view(shown)
}
#[tauri::command(async)]
pub fn phone_open(app: Shared) -> Result<(), String> {
    if app.camera.working() {
        return Err("Najpierw rozłącz aparat, bo komputer korzysta z jego Wi-Fi.".into());
    }
    app.phone.inbox.clear();
    app.phone.inbox.open(say)
}
/// Folder na zdjęcia. Błąd wyjaśnia, dlaczego nie można go użyć, a telefon wtedy czeka.
#[tauri::command(async)]
pub fn phone_aim(target: Option<u32>, place: Option<PathBuf>, name: String, app: Shared) -> Result<(), String> {
    aim(&app, target, place, &name)
}
fn aim(app: &App, target: Option<u32>, place: Option<PathBuf>, name: &str) -> Result<(), String> {
    let room = library::room(app, target, place.as_deref(), name);
    app.phone.inbox.aim(room.as_ref().ok().map(|r| Home { name: r.name.clone(), root: r.root.clone(), dir: r.homes.0.clone(), fresh: r.fresh }));
    room.map(|_| ())
}
#[tauri::command(async)]
pub fn phone_code(app: Shared) {
    app.phone.inbox.code();
}
#[tauri::command(async)]
pub fn phone_end(app: Shared) {
    log::write("TELEFON", "koniec odbierania");
    app.phone.inbox.end();
}

#[cfg(test)]
mod tests {
    use super::*;
    use photoselector_core::store::Store;
    use std::sync::Arc;

    #[test]
    fn destination_is_checked_like_everywhere_else() {
        let dir = std::env::temp_dir().join(format!("ps-app-telefon-{}", std::process::id()));
        let (data, place) = (dir.join("dane"), dir.join("zdjecia"));
        std::fs::create_dir_all(place.join("Jest")).unwrap();
        let app = Arc::new(App::new(Store::new(data).unwrap(), 7, false).unwrap());
        library::add(&app, &place).unwrap();
        aim(&app, None, Some(place.clone()), "Wigilia").unwrap();
        assert!(app.phone.inbox.view(true).ready && !place.join("Wigilia").exists());
        for (at, name) in [(place.clone(), "Jest"), (place.clone(), "a?b"), (dir.clone(), "Obcy"), (place.join(".."), "Obcy")] {
            assert!(aim(&app, None, Some(at), name).is_err(), "{name}");
            // telefon nie może wysłać do poprzedniego, już nieaktualnego folderu
            assert!(!app.phone.inbox.view(true).ready);
        }
        assert!(app.phone.file(FIRST, 0).is_none() && is_phone(u64::from(FIRST)) && !is_phone(12));
        app.library.finish();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
