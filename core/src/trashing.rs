//! Przenoszenie do Kosza Windows. Nic tu nie kasuje plików na stałe: gdy Kosz nie działa,
//! operacja jest odmawiana, zanim ruszymy jakiekolwiek zdjęcie.
use crate::scan::{FileRef, stat};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

pub type Items = Vec<trash::TrashItem>;

#[derive(Debug, Default, serde::Serialize)]
pub struct Report {
    pub moved: Vec<String>,
    pub failed: Vec<String>,
    #[serde(skip)]
    pub items: Items,
    pub warnings: Vec<String>,
}

#[cfg(windows)]
fn has_bin(root: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
    const FIXED: u32 = 3;
    let w: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    let mut vol = [0u16; 512];
    // SAFETY: oba bufory są poprawne i zakończone zerem, długość odpowiada rozmiarowi `vol`.
    unsafe { GetVolumePathNameW(w.as_ptr(), vol.as_mut_ptr(), vol.len() as u32) != 0 && GetDriveTypeW(vol.as_ptr()) == FIXED }
}
#[cfg(not(windows))]
fn has_bin(_: &Path) -> bool {
    true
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
        let root = std::path::absolute(root).map_err(|e| e.to_string())?;
        for files in *shots {
            for f in files {
                if f.rel.is_empty() || !Path::new(&f.rel).components().all(|c| matches!(c, Component::Normal(_)))
                    || !seen.insert(path_key(&root.join(&f.rel)))
                {
                    return Err("Niepoprawna lub podwójna ścieżka. Niczego nie usunięto.".into());
                }
            }
            let changed = files.iter().find(|f| stat(&root.join(&f.rel)).ok() != Some((f.size, f.mtime)));
            match changed {
                Some(f) => rep.failed.push(format!("{}: plik zmienił się lub zniknął od czasu wczytania, pominięto ujęcie", label(&root, &f.rel))),
                None => paths.extend(files.iter().map(|f| (label(&root, &f.rel), root.join(&f.rel)))),
            }
        }
    }
    if paths.is_empty() {
        return Ok(rep);
    }

    // Starsze wersje o tej samej nazwie mogą mieć nawet tę samą sekundę usunięcia.
    let old: HashSet<_> = trash::os_limited::list().map_err(|e| format!("Nie można sprawdzić Kosza: {e}"))?
        .into_iter().map(|item| item.id).collect();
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
    trash::os_limited::restore_all(items.iter().cloned()).map_err(|e| format!("Sprawdź stan plików w Koszu: {e}"))?;
    Ok(items.len())
}
