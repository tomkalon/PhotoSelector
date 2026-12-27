//! Kopiowanie gotowych zdjęć do schowka. Do schowka trafiają pliki, więc da się je wkleić na Facebooku, w poczcie i w folderze.
use crate::{App, Shared, edits, log, shell};
use photoselector_core::{
    edit::Edit,
    export::{self, Format},
};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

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

/// Jedno zdjęcie tak, jak je widać w programie.
fn one(app: &App, root: PathBuf, file: photoselector_core::scan::FileRef, side: u32, format: Option<Format>) -> Result<(Vec<u8>, &'static str), String> {
    if !photoselector_core::meta::is_jpg(Path::new(&file.rel)) {
        return Err(format!("{} to sam RAW. Do schowka można skopiować zdjęcia z JPG.", file.rel));
    }
    let edit = app.store.edit(&root, &file).filter(Edit::valid);
    let recipe = app.recipe(&root, &file);
    let (root, file, edit) = app.seen(root, file, edit);
    let (path, edit) = (root.join(&file.rel), edit.unwrap_or_default());
    let kit = edits::kit(app, &edit)?;
    if let Some(f) = format {
        if let Some(r) = recipe.filter(|r| !edit.origin && r.cuts()) {
            return Ok((r.export(&edit, &path, &kit, f, side)?.data, f.ext()));
        }
        if edit.effects.has_holes() {
            return Ok((edit.export(&path, &kit, f, side)?.data, f.ext()));
        }
    }
    Ok((export::jpg(&edit, &path, &kit, side)?, "jpg"))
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
        sweep(&app, Some(&second));
        assert!(second.is_dir() && !first.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
