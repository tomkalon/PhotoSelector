//! Przenoszenie do Kosza Windows. Nic tu nie kasuje plików na stałe: gdy Kosz nie działa,
//! operacja jest odmawiana, zanim ruszymy jakiekolwiek zdjęcie.
use crate::scan::{FileRef, stat};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

pub type Items = Vec<trash::TrashItem>;

#[derive(Debug, Default, serde::Serialize)]
pub struct Report {
    pub moved: Vec<String>,
    pub failed: Vec<String>,
    #[serde(skip)]
    pub items: Items,
    pub warnings: Vec<String>,
}

/// Dysk, na którym leży folder, o ile ma Kosz.
#[cfg(windows)]
fn volume(root: &Path) -> Option<[u16; 512]> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
    const FIXED: u32 = 3;
    let w: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    let mut vol = [0u16; 512];
    // SAFETY: oba bufory są poprawne i zakończone zerem, długość odpowiada rozmiarowi `vol`.
    unsafe { GetVolumePathNameW(w.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) != 0 && GetDriveTypeW(vol.as_ptr()) == FIXED }.then_some(vol)
}
#[cfg(windows)]
fn has_bin(root: &Path) -> bool {
    volume(root).is_some()
}
#[cfg(not(windows))]
fn has_bin(_: &Path) -> bool {
    true
}

/// Ile bajtów jest w Koszu na tym dysku, ile się tam mieści i czy Windows ma go omijać.
#[cfg(windows)]
fn bin_state(root: &Path) -> (u64, Option<u64>, bool) {
    use windows_sys::Win32::{
        Storage::FileSystem::GetVolumeNameForVolumeMountPointW,
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW},
    };
    let Some(vol) = volume(root) else { return (0, None, false) };
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
    let mut name = [0u16; 64];
    // SAFETY: `vol` jest zakończone zerem, `info` ma ustawiony rozmiar, a długość odpowiada rozmiarowi `name`.
    let (known, named) = unsafe {
        (SHQueryRecycleBinW(vol.as_ptr(), &mut info) == 0, GetVolumeNameForVolumeMountPointW(vol.as_ptr(), name.as_mut_ptr(), name.len() as u32) != 0)
    };
    let used = if known { info.i64Size.max(0) as u64 } else { 0 };
    let name = String::from_utf16_lossy(&name);
    let (Some(a), Some(b)) = (name.find('{').filter(|_| named), name.find('}')) else { return (used, None, false) };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(&format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\{}", &name[a..=b]));
    let read = |what: &str| {
        let (what, mut value, mut size) = (wide(what), 0u32, 4u32);
        // SAFETY: nazwy są zakończone zerem, a bufor ma cztery bajty, tyle co żądany typ DWORD.
        (unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), what.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut value).cast(), &mut size) }
            == 0)
            .then_some(value)
    };
    (used, read("MaxCapacity").map(|mb| u64::from(mb) << 20), read("NukeOnDelete") == Some(1))
}
#[cfg(not(windows))]
fn bin_state(_: &Path) -> (u64, Option<u64>, bool) {
    (0, None, false)
}

/// Czy tyle bajtów zmieści się w Koszu. `true`: zmieści się, ale Windows skasuje z niego na stałe najstarsze pliki.
pub fn crowded(root: &Path, size: u64) -> Result<bool, String> {
    if !has_bin(&std::path::absolute(root).map_err(|e| e.to_string())?) {
        return Err(NO_BIN.into());
    }
    fits(size, bin_state(root))
}
fn fits(size: u64, (used, max, off): (u64, Option<u64>, bool)) -> Result<bool, String> {
    let gb = |n: u64| format!("{:.1} GB", n as f64 / 1e9).replace('.', ",");
    match max {
        _ if off => Err("W ustawieniach Kosza Windows wybrano dla tego dysku usuwanie plików od razu na stałe. Niczego nie usunięto.".into()),
        Some(max) if size > max => Err(format!(
            "Te zdjęcia zajmują {}, a Kosz na tym dysku mieści {}. Niczego nie usunięto. Możesz powiększyć Kosz w jego właściwościach.",
            gb(size),
            gb(max)
        )),
        Some(max) => Ok(used.saturating_add(size) > max),
        None => Ok(false),
    }
}

/// Pełna postać ścieżki. Kosz podaje długie nazwy, więc bez tego nie rozpoznamy plików z folderu podanego skrótem (`ZDJCIA~1`).
#[cfg(windows)]
pub fn long(path: &Path) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
    let w: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut out = vec![0u16; 32768];
    // SAFETY: ścieżka kończy się zerem, a długość odpowiada rozmiarowi `out`.
    let n = unsafe { GetLongPathNameW(w.as_ptr(), out.as_mut_ptr(), out.len() as u32) } as usize;
    if n == 0 || n > out.len() { path.into() } else { std::ffi::OsString::from_wide(&out[..n]).into() }
}
#[cfg(not(windows))]
pub fn long(path: &Path) -> PathBuf {
    path.into()
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Ujęcia z jednej sesji. Usuwa się cały zestaw plików ujęcia albo żaden.
pub fn to_bin(root: &Path, shots: &[Vec<FileRef>]) -> Result<Report, String> {
    if !has_bin(&std::path::absolute(root).map_err(|e| e.to_string())?) {
        return Err(NO_BIN.into());
    }
    send(&[(root, shots)], |_, rel| rel.to_string())
}

/// Ujęcia z wielu sesji za jednym razem: odczyt Kosza trwa, więc nie powtarzamy go dla każdej.
/// W raporcie są pełne ścieżki. Sesje z dysków bez Kosza są pomijane.
pub fn to_bin_all(groups: &[(&Path, &[Vec<FileRef>])]) -> Result<Report, String> {
    let (with, without): (Vec<_>, Vec<_>) = groups.iter().copied().partition(|(root, _)| has_bin(root));
    let mut rep = send(&with, |root, rel| root.join(rel).to_string_lossy().into_owned())?;
    rep.failed.extend(without.iter().map(|(root, _)| format!("{}: {NO_BIN}", root.display())));
    Ok(rep)
}

const NO_BIN: &str = "Na dysku sieciowym lub wymiennym Windows nie ma Kosza. Niczego nie usunięto.";

/// trash 5.4.2 używa na Windows RecycleItem. Gdy plik nie może trafić do Kosza,
/// system zwraca błąd. Nie trzeba tworzyć ani kasować pliku próbnego wśród zdjęć.
fn send(groups: &[(&Path, &[Vec<FileRef>])], label: impl Fn(&Path, &str) -> String) -> Result<Report, String> {
    let mut rep = Report::default();
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for (root, shots) in groups {
        // w raporcie zostaje folder zapisany tak, jak go podano
        let given = std::path::absolute(root).map_err(|e| e.to_string())?;
        let root = long(&given);
        for files in *shots {
            for f in files {
                if f.rel.is_empty() || !Path::new(&f.rel).components().all(|c| matches!(c, Component::Normal(_))) || !seen.insert(path_key(&root.join(&f.rel)))
                {
                    return Err("Niepoprawna lub podwójna ścieżka. Niczego nie usunięto.".into());
                }
            }
            let changed = files.iter().find(|f| stat(&root.join(&f.rel)).ok() != Some((f.size, f.mtime)));
            match changed {
                Some(f) => rep.failed.push(format!("{}: plik zmienił się lub zniknął od czasu wczytania, pominięto ujęcie", label(&given, &f.rel))),
                None => paths.extend(files.iter().map(|f| (label(&given, &f.rel), root.join(&f.rel)))),
            }
        }
    }
    if paths.is_empty() {
        return Ok(rep);
    }

    // Starsze wersje o tej samej nazwie mogą mieć nawet tę samą sekundę usunięcia.
    let old: HashSet<_> = trash::os_limited::list().map_err(|e| format!("Nie można sprawdzić Kosza: {e}"))?.into_iter().map(|item| item.id).collect();
    let err = trash::delete_all(paths.iter().map(|(_, p)| p)).err();
    let mut new_items = HashMap::<String, Items>::new();
    match trash::os_limited::list() {
        Ok(items) => {
            for item in items.into_iter().filter(|i| !old.contains(&i.id)) {
                new_items.entry(path_key(&item.original_path())).or_default().push(item);
            }
        }
        Err(e) => rep.warnings.push(format!("Sprawdź Kosz w Windows. Nie udało się odczytać jego zawartości: {e}")),
    }
    for (rel, path) in paths {
        let mut items = new_items.remove(&path_key(&path)).unwrap_or_default();
        if items.len() == 1 {
            rep.items.push(items.remove(0));
            rep.moved.push(rel);
        } else if matches!(path.try_exists(), Ok(false)) {
            rep.moved.push(rel.clone());
            rep.warnings.push(format!("{rel}: przywracanie dostępne tylko z Kosza Windows."));
        } else {
            let reason = err.as_ref().map(ToString::to_string).unwrap_or_else(|| "nie udało się przenieść".into());
            rep.failed.push(format!("{rel}: {reason}"));
        }
    }
    Ok(rep)
}

/// W razie konfliktu zostawiamy całą operację do ponowienia.
pub fn restore(items: &[trash::TrashItem]) -> Result<usize, String> {
    let present: HashSet<_> = trash::os_limited::list().map_err(|e| e.to_string())?.into_iter().collect();
    for item in items {
        let path = item.original_path();
        if !present.get(item).is_some_and(|i| i.original_path() == path && i.time_deleted == item.time_deleted) {
            return Err(format!("Nie znaleziono w Koszu pozycji {}. Sprawdź Kosz w Windows.", path.display()));
        }
        if path.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("Plik {} już istnieje. Nie nadpisano go.", path.display()));
        }
    }
    // Windows nie odtworzy folderu, który zniknął razem z plikami
    let mut made = vec![];
    for dir in items.iter().map(|i| i.original_parent.as_path()).collect::<HashSet<_>>() {
        let new: Vec<_> = dir.ancestors().take_while(|p| !p.exists()).collect();
        std::fs::create_dir_all(dir).map_err(|e| format!("Nie udało się odtworzyć folderu {}: {e}", dir.display()))?;
        made.extend(new);
    }
    trash::os_limited::restore_all(items.iter().cloned()).map_err(|e| {
        // znikną tylko foldery, które zostały puste
        made.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
        made.iter().for_each(|p| {
            let _ = std::fs::remove_dir(p);
        });
        format!("Sprawdź stan plików w Koszu: {e}")
    })?;
    Ok(items.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn short_paths_are_made_long() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let dir = std::env::temp_dir().join(format!("photoselector długa nazwa {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let mut out = [0u16; 1024];
        // SAFETY: ścieżka kończy się zerem, a długość odpowiada rozmiarowi `out`.
        let n = unsafe { windows_sys::Win32::Storage::FileSystem::GetShortPathNameW(w.as_ptr(), out.as_mut_ptr(), out.len() as u32) } as usize;
        // na dysku bez krótkich nazw obie postacie są takie same
        assert_eq!(long(Path::new(&std::ffi::OsString::from_wide(&out[..n]))), long(&dir));
        assert!(long(&dir).ends_with(dir.file_name().unwrap()));
        assert_eq!(long(Path::new("C:\\nie ma takiego")), Path::new("C:\\nie ma takiego"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_bin_must_have_room() {
        assert_eq!(fits(10, (0, None, false)), Ok(false));
        assert_eq!((fits(10, (90, Some(100), false)), fits(10, (91, Some(100), false)), fits(100, (100, Some(100), false))), (Ok(false), Ok(true), Ok(true)));
        assert!(fits(101, (0, Some(100), false)).unwrap_err().contains("mieści"));
        assert!(fits(1, (0, Some(100), true)).unwrap_err().contains("na stałe"));
        // na dysku systemowym Kosz jest zawsze, a jego rozmiar da się odczytać
        assert_eq!(crowded(&std::env::temp_dir(), 0).map(|_| ()), Ok(()));
    }
}
