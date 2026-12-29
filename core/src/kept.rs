//! Oryginały nadpisanych zdjęć. Leżą obok nich, w ukrytym folderze, więc idą za sesją na inny dysk i komputer.
//! Biblioteka i lista zdjęć ich nie pokazują, a nadpisane zdjęcie znajduje swój po przepisie w pliku.
use crate::recipe::{self, Recipe};
use crate::transfer::{Put, put, rename_new};
use crate::{meta, scan};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub const DIR: &str = ".photoselector-oryginaly";
/// Tyle nadpisań jednego pliku najwyżej sprawdzamy.
const DEEP: usize = 50;

/// Miejsce oryginału o odcisku `from`. Osobny folder na każdy zostawia plikowi jego nazwę.
pub(crate) fn spot(dir: &Path, from: &str, name: &OsStr) -> Option<PathBuf> {
    // odcisk z cudzego pliku mógłby być ścieżką
    let plain = !from.is_empty() && from.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-');
    plain.then(|| dir.join(DIR).join(from).join(name))
}
pub fn is_hidden(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == DIR)
}

/// Przepis pliku, który zajął miejsce swojego oryginału.
pub(crate) fn over(path: &Path) -> Option<Recipe> {
    meta::read(path).ok().filter(|m| m.recipe)?;
    Recipe::read(&std::fs::read(path).ok()?).filter(|r| r.over)
}

fn chain(dir: &Path, path: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    if !dir.join(DIR).is_dir() {
        return all;
    }
    let mut now = path.to_path_buf();
    while all.len() < DEEP {
        let next = over(&now).and_then(|r| spot(dir, &r.from, OsStr::new(&r.name))).filter(|p| p.is_file() && !all.contains(p));
        let Some(p) = next else { break };
        all.push(p.clone());
        now = p;
    }
    all
}
/// Ukryte wersje zdjęcia `path`, od ostatnio nadpisanej. Ostatnia na liście to właściwy oryginał.
pub fn all(path: &Path) -> Vec<PathBuf> {
    path.parent().map(|dir| chain(dir, path)).unwrap_or_default()
}

/// Chowa plik `path` i zwraca jego nowe miejsce. Na dysku nie przybywa przy tym danych.
pub(crate) fn hide(path: &Path) -> Result<PathBuf, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let print = recipe::print(&bytes).ok_or("Nie udało się rozpoznać zdjęcia")?;
    let (dir, name) = path.parent().zip(path.file_name()).ok_or("Zła ścieżka zdjęcia")?;
    let to = spot(dir, &print, name).ok_or("Zła ścieżka zdjęcia")?;
    let failed = |e: std::io::Error| format!("Nie udało się zachować oryginału: {e}");
    std::fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(failed)?;
    veil(&dir.join(DIR));
    // identyczny oryginał może już tu być, na przykład gdy ktoś sam przywrócił swoją kopię
    if std::fs::read(&to).is_ok_and(|b| b == bytes) {
        std::fs::remove_file(path).map_err(failed)?;
        return Ok(to);
    }
    rename_new(path, &to).inspect_err(|_| tidy(dir)).map_err(failed)?;
    Ok(to)
}

/// Przenosi ukryte wersje za zdjęciem, które z `from` trafiło do `to`. Zwraca ich nowe miejsca, od najnowszej.
pub fn carry(from: &Path, to: &Path) -> Result<Vec<PathBuf>, String> {
    let (Some(old), Some(new)) = (from.parent(), to.parent()) else { return Ok(vec![]) };
    if old == new || !old.join(DIR).is_dir() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for p in chain(old, to) {
        let place = p.strip_prefix(old).map_err(|e| e.to_string())?;
        let target = new.join(place);
        let failed = |e: std::io::Error| format!("{}: zdjęcie jest przeniesione, ale jego ukryty oryginał został w starym folderze: {e}", to.display());
        std::fs::create_dir_all(target.parent().unwrap_or(new)).map_err(failed)?;
        veil(&new.join(DIR));
        put(&Put { from: p, to: target.clone() }, false).map_err(failed)?;
        out.push(target);
    }
    tidy(old);
    Ok(out)
}

/// Usuwa puste foldery po oryginałach. `remove_dir` nie ruszy folderu, w którym coś jest.
pub fn tidy(dir: &Path) {
    let all = dir.join(DIR);
    for e in std::fs::read_dir(&all).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let _ = std::fs::remove_dir(e.path());
    }
    let _ = std::fs::remove_dir(all);
}

/// Folder nie ma się pokazywać w Eksploratorze. Gdy się nie uda, nic złego się nie dzieje.
#[cfg(windows)]
fn veil(dir: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};
    let name: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: ścieżka jest zakończona zerem i żyje przez całe wywołanie.
    unsafe { SetFileAttributesW(name.as_ptr(), FILE_ATTRIBUTE_HIDDEN) };
}
#[cfg(not(windows))]
fn veil(_: &Path) {}

/// Pliki ukrytych wersji zdjęcia `rel`, ze ścieżką względem `root`, do usunięcia razem z nim.
pub fn files(root: &Path, rel: &str) -> Vec<scan::FileRef> {
    all(&root.join(rel))
        .into_iter()
        .filter_map(|p| {
            let (size, mtime) = scan::stat(&p).ok()?;
            Some(scan::FileRef { rel: p.strip_prefix(root).ok()?.to_string_lossy().into_owned(), size, mtime })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::encode_copy;
    use crate::color::Cubes;
    use crate::edit::{Edit, Kit};
    use crate::light::Light;
    use image::RgbImage;

    fn photo(path: &Path) -> Vec<u8> {
        let img = RgbImage::from_fn(300, 200, |x, y| image::Rgb([(x / 2) as u8, y as u8, 90]));
        std::fs::write(path, encode_copy(&img, None, None).unwrap()).unwrap();
        std::fs::read(path).unwrap()
    }
    fn write(edit: &Edit, from: &Path, path: &Path) {
        let (root, rel) = (path.parent().unwrap(), path.file_name().unwrap().to_string_lossy().into_owned());
        let (size, mtime) = scan::stat(path).unwrap();
        let kit = Kit { luts: Cubes::default(), sign: None, card: None, raw: None };
        edit.overwrite_from(from, root, &scan::FileRef { rel, size, mtime }, &kit).unwrap();
    }

    #[test]
    fn an_overwritten_photo_keeps_its_hidden_original() {
        let dir = std::env::temp_dir().join(format!("photoselector-ukryte-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Inny")).unwrap();
        let path = dir.join("a.jpg");
        let old = photo(&path);
        let light = |exposure| Edit { light: Light { exposure, ..Light::default() }, ..Edit::default() };
        write(&light(0.8), &path, &path);
        // oryginał jest cały, a lista zdjęć go nie pokazuje
        let hidden = all(&path);
        assert!(hidden.len() == 1 && is_hidden(&hidden[0]) && std::fs::read(&hidden[0]).unwrap() == old);
        assert_eq!(scan::scan(&dir).0.iter().map(|s| s.source().rel.clone()).collect::<Vec<_>>(), ["a.jpg"]);
        assert_eq!(files(&dir, "a.jpg")[0].size, old.len() as u64);

        // następne nadpisanie powstaje z oryginału i nie dokłada kolejnej ukrytej wersji
        let first = std::fs::read(&path).unwrap();
        write(&light(-0.5), &hidden[0], &path);
        assert!(all(&path) == hidden && std::fs::read(&path).unwrap() != first && over(&path).unwrap().name == "a.jpg");
        // zmiana na gotowym pliku chowa i jego, a na końcu nadal jest pierwszy oryginał
        write(&light(0.3), &path, &path);
        assert!(all(&path).len() == 2 && all(&path)[1] == hidden[0]);

        // po przeniesieniu zdjęcia ukryte wersje idą za nim, a stary folder znika
        let to = dir.join("Inny").join("a.jpg");
        std::fs::rename(&path, &to).unwrap();
        assert_eq!(carry(&path, &to).unwrap().len(), 2);
        assert!(!dir.join(DIR).exists() && std::fs::read(&all(&to)[1]).unwrap() == old);
        // zdjęcie zmienione gdzie indziej nie przyznaje się do cudzego oryginału
        photo(&to);
        assert!(all(&to).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
