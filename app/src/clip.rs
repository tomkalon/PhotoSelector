//! Kopiowanie gotowych zdjęć do schowka i zapis jednego jako pliku. Do schowka trafiają pliki, więc da się je wkleić na Facebooku, w poczcie i w folderze.
use crate::collage::Kind;
use crate::{App, Shared, edits, jpg, library, log, shell};
use photoselector_core::{
    edit::{Edit, Kit},
    export::{self, Format},
    meta,
    recipe::Recipe,
    scan::FileRef,
    store,
};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Manager;

/// Czego nie da się zapisać w JPG, bo ma przezroczyste miejsca.
#[tauri::command(async)]
pub fn clip_holes(ids: Vec<u32>, app: Shared) -> Vec<u32> {
    ids.into_iter()
        .filter(|id| {
            let Some((root, file)) = app.library.file(*id) else { return false };
            let edit = app.store.edit(&root, &file).filter(Edit::valid);
            // poprawka kopii od oryginału zastępuje jej dawny wygląd
            let fresh = edit.as_ref().is_some_and(|e| e.origin) && app.original(&root, &file).is_some();
            edit.is_some_and(|e| (fresh || !e.origin) && e.effects.has_holes()) || !fresh && app.recipe(&root, &file).is_some_and(|r| r.cuts())
        })
        .collect()
}

#[derive(Serialize)]
pub struct Copied {
    count: usize,
    bytes: u64,
    /// Zdjęcia, których nie udało się przygotować, i powód pierwszego błędu.
    failed: usize,
    error: Option<String>,
}

/// Przygotowuje zdjęcia i wkłada je do schowka. `format`: dla zdjęć z przezroczystymi miejscami, a bez niego są złączone z białym tłem.
#[tauri::command(async)]
pub fn clip_copy(ids: Vec<u32>, side: u32, format: Option<Format>, app: Shared, window: tauri::WebviewWindow) -> Result<Copied, String> {
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    let (dir, files, out) = ready(&app, &ids, side, format)?;
    if files.is_empty() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(out.error.unwrap_or_else(|| "Nie skopiowano żadnego zdjęcia.".into()));
    }
    shell::clip(&files, owner)?;
    // poprzednie pliki nie są już potrzebne, bo schowek pokazuje nowe
    sweep(&app, Some(&dir));
    log::write("SCHOWEK", &format!("zdjęć {}, błędów {}", files.len(), out.failed));
    Ok(out)
}

/// Pliki do schowka leżą w danych programu do następnego kopiowania.
pub fn sweep(app: &App, but: Option<&Path>) {
    for e in std::fs::read_dir(app.store.clip()).into_iter().flatten().flatten().filter(|e| but != Some(&e.path())) {
        let _ = std::fs::remove_dir_all(e.path());
    }
}

/// Nowy folder na pliki do schowka.
pub fn room(app: &App) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let dir = app.store.clip().join(stamp.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("Nie udało się przygotować miejsca na zdjęcia: {e}"))?;
    Ok(dir)
}

fn ready(app: &App, ids: &[u32], side: u32, format: Option<Format>) -> Result<(PathBuf, Vec<PathBuf>, Copied), String> {
    let _task = log::task(format!("kopiowanie do schowka, zdjęć {}", ids.len()));
    let dir = room(app)?;
    let all = edits::crew(app, ids, |id| {
        let (root, file) = app.library.file(*id).ok_or("Lista zdjęć zmieniła się w międzyczasie. Zaznacz je jeszcze raz.")?;
        one(app, root, file, side, format)
    });
    let (mut used, mut files, mut out) = (HashSet::new(), vec![], Copied { count: 0, bytes: 0, failed: 0, error: None });
    for (i, r) in all {
        let mut name = |ext: &str| {
            let stem = app.library.file(ids[i]).and_then(|(_, f)| Some(Path::new(&f.rel).file_stem()?.to_string_lossy().into_owned())).unwrap_or_default();
            (1..)
                .map(|n| if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") })
                .find(|n| used.insert(n.to_lowercase()))
                .unwrap_or_default()
        };
        match r.and_then(|(data, ext)| {
            let to = dir.join(name(ext));
            std::fs::write(&to, &data).map_err(|e| format!("Nie udało się zapisać {}: {e}", to.display()))?;
            Ok((to, data.len()))
        }) {
            Ok((to, bytes)) => {
                files.push(to);
                out.count += 1;
                out.bytes += bytes as u64;
            }
            Err(e) => {
                log::write("BŁĄD", &format!("kopiowanie do schowka: {e}"));
                out.failed += 1;
                out.error.get_or_insert(e);
            }
        }
    }
    Ok((dir, files, out))
}

/// Zdjęcie tak, jak je widać w programie: z czego powstaje i co na nie nałożyć.
struct Work {
    path: PathBuf,
    edit: Edit,
    kit: Kit,
    /// Z czego powstała kopia, o ile nie wracamy do jej oryginału.
    recipe: Option<Arc<Recipe>>,
}
impl Work {
    fn new(app: &App, root: PathBuf, file: FileRef) -> Result<Self, String> {
        if !meta::is_jpg(Path::new(&file.rel)) {
            return Err(format!("{} to sam RAW. Potrzebne jest zdjęcie z JPG.", file.rel));
        }
        let edit = app.store.edit(&root, &file).filter(Edit::valid);
        let recipe = app.recipe(&root, &file);
        let (root, file, edit) = app.seen(root, file, edit);
        let edit = edit.unwrap_or_default();
        Ok(Self { path: root.join(&file.rel), kit: edits::kit(app, &edit)?, recipe: recipe.filter(|_| !edit.origin), edit })
    }
    /// Plik z przezroczystym tłem tam, gdzie jest co wyciąć.
    fn clear(&self, format: Format, side: u32) -> Result<Vec<u8>, String> {
        let ready = match &self.recipe {
            Some(r) => r.export(&self.edit, &self.path, &self.kit, format, side)?,
            None => self.edit.export(&self.path, &self.kit, format, side)?,
        };
        Ok(ready.data)
    }
}

fn one(app: &App, root: PathBuf, file: FileRef, side: u32, format: Option<Format>) -> Result<(Vec<u8>, &'static str), String> {
    let w = Work::new(app, root, file)?;
    let holes = w.recipe.as_ref().is_some_and(|r| r.cuts()) || w.edit.effects.has_holes();
    match format.filter(|_| holes) {
        Some(f) => Ok((w.clear(f, side)?, f.ext())),
        None => Ok((export::jpg(&w.edit, &w.path, &w.kit, side, 92)?, "jpg")),
    }
}

/// Rozmiar zdjęcia razem z kadrem i ramką, czyli tyle punktów miałby plik w pełnym rozmiarze.
#[tauri::command(async)]
pub fn photo_size(turn: u64, id: usize, app: Shared) -> Result<(u32, u32), String> {
    let (root, file, edit) = app.shown(turn, id)?;
    let a = app.store.analysis(&root, &file)?;
    let Some(e) = edit else { return Ok((a.width, a.height)) };
    let part = |k: f32, v: u32| ((k * v as f32).round() as u32).clamp(1, v);
    let (w, h) = e.crop.map_or((a.width, a.height), |c| (part(c.w, a.width), part(c.h, a.height)));
    Ok(e.effects.size(w, h))
}

/// Zapisany plik.
#[derive(Serialize)]
pub struct Kept {
    name: String,
    /// Folder, w którym leży.
    folder: String,
    bytes: usize,
}

/// Zapisuje zdjęcie z podglądu jako osobny plik w najlepszej jakości, tam gdzie wskaże użytkownik w oknie Windows.
/// Bez wskazanego miejsca nie dzieje się nic.
#[tauri::command(async)]
pub fn photo_save(turn: u64, id: usize, kind: Kind, side: u32, app: Shared, window: tauri::AppHandle) -> Result<Option<Kept>, String> {
    let (root, file) = jpg(&app, turn, id)?;
    let name = Path::new(&file.rel).file_stem().unwrap_or_default().to_string_lossy();
    let Some(to) = edits::pick(&app, window.path().desktop_dir().ok(), "Zapisz zdjęcie", &name, kind.ext())? else { return Ok(None) };
    guard(&app, &root, &to)?;
    let data = file_of(&app, root, file, kind, side)?;
    store::write(&to, &data).map_err(|e| format!("Nie udało się zapisać {}: {e}", to.display()))?;
    log::write("ZAPIS", &format!("zdjęcie jako plik: {}", to.display()));
    let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
    let kept = Kept { name: part(to.file_name()), folder: part(to.parent().and_then(Path::file_name)), bytes: data.len() };
    if to.parent().is_some_and(|d| library::has(&app, d)) {
        library::refresh(app.inner());
    }
    edits::saved(&app, to);
    Ok(Some(kept))
}
/// Okno Windows pyta o zastąpienie każdego pliku, ale tu mogłoby to być oryginalne zdjęcie.
fn guard(app: &App, root: &Path, to: &Path) -> Result<(), String> {
    let ours = to.parent().is_some_and(|d| d.starts_with(root) || library::has(app, d));
    if ours && to.exists() {
        Err("W tym miejscu jest już zdjęcie o takiej nazwie, a program nie zastępuje oryginałów. Podaj inną nazwę.".into())
    } else {
        Ok(())
    }
}
pub fn file_of(app: &App, root: PathBuf, file: FileRef, kind: Kind, side: u32) -> Result<Vec<u8>, String> {
    let _task = log::task(format!("zdjęcie {} jako plik", file.rel));
    let w = Work::new(app, root, file)?;
    match kind {
        Kind::Jpg => export::jpg(&w.edit, &w.path, &w.kit, side, 100),
        Kind::Png => w.clear(Format::Png, side),
        Kind::Webp => w.clear(Format::Fine, side),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photoselector_core::{
        RgbImage, analyze,
        effect::Effects,
        light::Light,
        scan::{self, Shot},
        store::Store,
    };

    #[test]
    fn photos_for_the_clipboard_look_like_in_the_program() {
        let dir = std::env::temp_dir().join(format!("photoselector-app-schowek-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("Las");
        std::fs::create_dir_all(place.join("Kopie")).unwrap();
        let img = RgbImage::from_raw(600, 400, (0..240_000u32).flat_map(|i| [(i % 600 / 3) as u8, (i / 600 / 2) as u8, 90]).collect()).unwrap();
        for n in ["a.jpg", "b.jpg", "c.jpg", "Kopie/c.jpg"] {
            std::fs::write(place.join(n), analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        }
        let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        let (shots, _) = scan::scan(&place);
        let file = |s: &Shot| s.jpg.clone().unwrap();
        let of = |rel: &str| shots.iter().find(|s| file(s).rel.replace('\\', "/") == rel).unwrap();
        let brighter = Edit { light: Light { exposure: 1.0, ..Light::default() }, ..Edit::default() };
        let torn = Edit { effects: Effects { chips: Some(Default::default()), ..Effects::default() }, ..Edit::default() };
        app.store.keep_edits(&place, &[(file(of("a.jpg")), Some(brighter)), (file(of("b.jpg")), Some(torn))]).unwrap();
        app.library.start(&app, &place);
        let id = |rel: &str| app.library.number(&place, of(rel).source());
        let ids = [id("a.jpg"), id("b.jpg"), id("c.jpg")];
        let names = |f: &[PathBuf]| f.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();

        // bez wyboru formatu wszystko jest w JPG, zmniejszone i z korektą
        let (first, files, out) = ready(&app, &ids, 300, None).unwrap();
        assert_eq!((names(&files), out.count, out.failed), (vec!["a.jpg".into(), "b.jpg".into(), "c.jpg".into()], 3, 0));
        let read = |p: &Path| analyze::upright(&std::fs::read(p).unwrap()).unwrap().0;
        let (a, c) = (read(&files[0]), read(&files[2]));
        assert!(a.dimensions() == (300, 200) && a.get_pixel(150, 100).0[0] > c.get_pixel(150, 100).0[0] + 20);
        // przezroczyste tło tylko tam, gdzie jest co wyciąć, a te same nazwy się nie nadpisują
        let (second, files, _) = ready(&app, &[ids[1], ids[2], id("Kopie/c.jpg")], 0, Some(Format::Png)).unwrap();
        assert_eq!(names(&files), ["b.png", "c.jpg", "c (2).jpg"]);
        // zdjęcie bez zmian w pełnym rozmiarze to dokładnie ten sam plik
        assert_eq!(std::fs::read(&files[1]).unwrap(), std::fs::read(place.join("c.jpg")).unwrap());
        assert!(ready(&app, &[9999], 0, None).unwrap().2.failed == 1);
        // jeden plik: pełny rozmiar bez zmian to ten sam plik, a mniejszy ma wybrany dłuższy bok
        let save = |rel: &str, kind, side| file_of(&app, place.clone(), file(of(rel)), kind, side).unwrap();
        assert_eq!(save("c.jpg", Kind::Jpg, 0), std::fs::read(place.join("c.jpg")).unwrap());
        let a = analyze::upright(&save("a.jpg", Kind::Jpg, 300)).unwrap().0;
        assert!(a.dimensions() == (300, 200) && a.get_pixel(150, 100).0[0] > c.get_pixel(150, 100).0[0] + 20);
        let png = save("a.jpg", Kind::Png, 300);
        assert!(png.starts_with(b"\x89PNG") && png[16..24] == [0, 0, 1, 44, 0, 0, 0, 200]);
        assert!(save("a.jpg", Kind::Webp, 0).starts_with(b"RIFF"));
        // oryginału nie da się zastąpić, a obok może stanąć nowy plik
        assert!(guard(&app, &place, &place.join("a.jpg")).is_err() && guard(&app, &place, &place.join("nowe.jpg")).is_ok());
        assert!(guard(&app, &place, &dir.join("dane/inne.jpg")).is_ok());
        sweep(&app, Some(&second));
        assert!(second.is_dir() && !first.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
