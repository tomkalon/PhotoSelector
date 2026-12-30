//! Kopiowanie gotowych zdjęć do schowka i zapis jednego jako pliku. Do schowka trafiają pliki, więc da się je wkleić na Facebooku, w poczcie i w folderze.
use crate::collage::Kind;
use crate::{App, Shared, edits, jpg, library, log, shell};
use photoselector_core::{
    edit::{Edit, Kit},
    export::{self, Format},
    meta,
    recipe::Recipe,
    scan::FileRef,
    store, transfer,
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
pub fn clip_copy(ids: Vec<u32>, side: u32, format: Option<Format>, name: Option<String>, app: Shared, window: tauri::WebviewWindow) -> Result<Copied, String> {
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    fair(name.as_deref())?;
    let dir = room(&app)?;
    let (files, out) = ready(&app, &ids, (side, format), name.as_deref(), &dir);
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

/// Zapisuje te same gotowe zdjęcia w folderze `to`, wskazanym wcześniej w oknie Windows. Niczego tam nie zastępuje.
#[tauri::command(async)]
pub fn clip_save(ids: Vec<u32>, side: u32, format: Option<Format>, name: Option<String>, to: PathBuf, app: Shared) -> Result<Copied, String> {
    fair(name.as_deref())?;
    let dir = library::outside(&app, &to)?;
    if let Some(taken) = name.as_deref().and_then(|n| taken(&dir, n, ids.len(), format)) {
        return Err(format!("W tym folderze jest już plik {taken}. Podaj inną nazwę albo wybierz inny folder."));
    }
    let (files, out) = ready(&app, &ids, (side, format), name.as_deref(), &dir);
    let Some(first) = files.first() else { return Err(out.error.unwrap_or_else(|| "Nie zapisano żadnego zdjęcia.".into())) };
    log::write("ZAPIS", &format!("kopie w {}: zdjęć {}, błędów {}", dir.display(), files.len(), out.failed));
    if library::has(&app, &dir) {
        library::refresh(app.inner());
    }
    edits::saved(&app, first.clone());
    Ok(out)
}

/// Nazwa kopii numer `n` z `all`. `$N` to miejsce na numer, a bez niego numer stoi na końcu. Zera z przodu są po to,
/// żeby 10 nie stało przed 2. Podgląd w oknie liczy ją tak samo (`copyName`).
fn numbered(name: &str, n: usize, all: usize) -> String {
    let nr = format!("{n:0w$}", w = all.to_string().len());
    let name = name.trim().replace("$n", "$N");
    if name.contains("$N") {
        name.replace("$N", &nr)
    } else if name.is_empty() || name.ends_with(['_', '-']) {
        name + &nr
    } else {
        format!("{name}_{nr}")
    }
}
/// Czy z takiej nazwy powstaną pliki, które przyjmie Windows.
fn fair(name: Option<&str>) -> Result<(), String> {
    match name.and_then(|n| transfer::wrong_name(&numbered(n, 1, 1))) {
        Some(e) => Err(e.replace("folderu", "pliku")),
        None => Ok(()),
    }
}
/// Pierwsza z numerowanych nazw, która jest już w folderze.
fn taken(dir: &Path, name: &str, all: usize, format: Option<Format>) -> Option<String> {
    let kinds = ["jpg"].into_iter().chain(format.map(Format::ext));
    (1..=all).flat_map(|n| kinds.clone().map(move |ext| format!("{}.{ext}", numbered(name, n, all)))).find(|n| dir.join(n).exists())
}
/// Nowy plik. Istniejącego nigdy nie zastępuje.
fn put(to: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    f.write_all(data).and_then(|()| f.sync_all()).inspect_err(|_| {
        let _ = std::fs::remove_file(to);
    })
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

/// Gotowe pliki w folderze `dir`, w kolejności `ids`. Z `names` są ponumerowane, a bez niego mają nazwy oryginałów.
fn ready(app: &App, ids: &[u32], (side, format): (u32, Option<Format>), names: Option<&str>, dir: &Path) -> (Vec<PathBuf>, Copied) {
    let _task = log::task(format!("gotowe kopie, zdjęć {}", ids.len()));
    let all = edits::crew(app, ids, |id| {
        let (root, file) = app.library.file(*id).ok_or("Lista zdjęć zmieniła się w międzyczasie. Zaznacz je jeszcze raz.")?;
        one(app, root, file, side, format)
    });
    let (mut used, mut nr, mut files, mut out) = (HashSet::new(), 0, vec![], Copied { count: 0, bytes: 0, failed: 0, error: None });
    for (i, r) in all {
        let mut name = |ext: &str| {
            if let Some(name) = names {
                // zdjęcie, którego nie udało się przygotować, nie zostawia dziury w numerach
                nr += 1;
                return format!("{}.{ext}", numbered(name, nr, ids.len()));
            }
            let stem = app.library.file(ids[i]).and_then(|(_, f)| Some(Path::new(&f.rel).file_stem()?.to_string_lossy().into_owned())).unwrap_or_default();
            (1..)
                .map(|n| if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") })
                .find(|n| !dir.join(n).exists() && used.insert(n.to_lowercase()))
                .unwrap_or_default()
        };
        match r.and_then(|(data, ext)| {
            let to = dir.join(name(ext));
            put(&to, &data).map_err(|e| format!("Nie udało się zapisać {}: {e}", to.display()))?;
            Ok((to, data.len()))
        }) {
            Ok((to, bytes)) => {
                files.push(to);
                out.count += 1;
                out.bytes += bytes as u64;
            }
            Err(e) => {
                log::write("BŁĄD", &format!("gotowe kopie: {e}"));
                out.failed += 1;
                out.error.get_or_insert(e);
            }
        }
    }
    (files, out)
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
        if meta::is_raw(Path::new(&file.rel)) {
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
    fn copies_are_numbered_so_they_sort_in_order() {
        let all = [("ppt44", 7, 9), ("ppt44", 7, 20), ("ppt44_", 7, 120), ("ppt_$N", 3, 10), ("$n - Babia Góra", 1, 5), (" ", 2, 10)];
        assert_eq!(all.map(|(name, n, all)| numbered(name, n, all)), ["ppt44_7", "ppt44_07", "ppt44_007", "ppt_03", "1 - Babia Góra", "02"]);
        assert!(fair(None).is_ok() && fair(Some("")).is_ok() && fair(Some("ppt_$N")).is_ok());
        assert!(["a/b", "..\\x", "co?", "com$N", "x$N."].iter().all(|n| fair(Some(n)).is_err()));
    }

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
        let first = room(&app).unwrap();
        let (files, out) = ready(&app, &ids, (300, None), None, &first);
        assert_eq!((names(&files), out.count, out.failed), (vec!["a.jpg".into(), "b.jpg".into(), "c.jpg".into()], 3, 0));
        let read = |p: &Path| analyze::upright(&std::fs::read(p).unwrap()).unwrap().0;
        let (a, c) = (read(&files[0]), read(&files[2]));
        assert!(a.dimensions() == (300, 200) && a.get_pixel(150, 100).0[0] > c.get_pixel(150, 100).0[0] + 20);
        // przezroczyste tło tylko tam, gdzie jest co wyciąć, a te same nazwy się nie nadpisują
        std::thread::sleep(std::time::Duration::from_millis(5));
        let second = room(&app).unwrap();
        let (files, _) = ready(&app, &[ids[1], ids[2], id("Kopie/c.jpg")], (0, Some(Format::Png)), None, &second);
        assert_eq!(names(&files), ["b.png", "c.jpg", "c (2).jpg"]);
        // zdjęcie bez zmian w pełnym rozmiarze to dokładnie ten sam plik
        assert_eq!(std::fs::read(&files[1]).unwrap(), std::fs::read(place.join("c.jpg")).unwrap());
        assert!(ready(&app, &[9999], (0, None), None, &second).1.failed == 1);
        // numery idą po kolei według listy, bez dziury po nieudanym zdjęciu, a zajętej nazwy nic nie zastępuje
        let out = dir.join("Wpis");
        std::fs::create_dir_all(&out).unwrap();
        let order = [ids[2], 9999, ids[0], ids[1]];
        assert_eq!(taken(&out, "ppt44", 4, None), None);
        let (files, _) = ready(&app, &order, (300, Some(Format::Png)), Some("ppt44"), &out);
        assert_eq!(names(&files), ["ppt44_1.jpg", "ppt44_2.jpg", "ppt44_3.png"]);
        assert!(read(&files[0]).as_raw() == c.as_raw() && read(&files[1]).as_raw() == a.as_raw());
        assert_eq!((taken(&out, "ppt44", 4, None), taken(&out, "ppt44", 12, None)), (Some("ppt44_1.jpg".into()), None));
        let before = std::fs::read(&files[0]).unwrap();
        assert_eq!(ready(&app, &order[2..3], (0, None), Some("ppt44"), &out).1.failed, 1);
        assert_eq!(std::fs::read(&files[0]).unwrap(), before);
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
