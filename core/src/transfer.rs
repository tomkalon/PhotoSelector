//! Przenoszenie i kopiowanie ujęć do innego folderu. Żaden istniejący plik nie jest nadpisywany,
//! a JPG, RAW i ich pliki XMP idą razem albo wcale.
use crate::meta;
use crate::scan::{self, Shot};
use std::collections::BTreeSet;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Jeden plik, który zmienił miejsce.
#[derive(Clone, Debug, PartialEq)]
pub struct Put {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Dlaczego Windows nie przyjmie takiej nazwy folderu.
pub fn wrong_name(name: &str) -> Option<&'static str> {
    let stem = name.split('.').next().unwrap_or_default().trim().to_lowercase();
    let device = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if name.trim().is_empty() {
        Some("Podaj nazwę folderu.")
    } else if name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) || name.contains(char::is_control) {
        Some("Nazwa nie może zawierać znaków \\ / : * ? \" < > |")
    } else if device || name.ends_with(['.', ' ']) || name.starts_with(' ') || name.chars().count() > 120 {
        Some("Windows nie pozwala na taką nazwę folderu.")
    } else {
        None
    }
}

#[cfg(windows)]
fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Zmiana miejsca na tym samym dysku. Istniejący plik to błąd, w przeciwieństwie do `std::fs::rename`.
#[cfg(windows)]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    // SAFETY: obie ścieżki są zakończone zerem i żyją przez całe wywołanie.
    if unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
#[cfg(not(windows))]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    if to.try_exists()? { Err(io::ErrorKind::AlreadyExists.into()) } else { std::fs::rename(from, to) }
}

/// Wolne miejsce na dysku z tym folderem.
#[cfg(windows)]
pub fn free(dir: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut n = 0;
    // SAFETY: ścieżka jest zakończona zerem, a niepotrzebne wyniki wolno pominąć.
    (unsafe { GetDiskFreeSpaceExW(wide(dir).as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(n)
}
#[cfg(not(windows))]
pub fn free(_: &Path) -> Option<u64> {
    None
}

#[cfg(windows)]
pub fn same_disk(a: &Path, b: &Path) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetVolumePathNameW;
    let disk = |p: &Path| {
        let mut v = [0u16; 512];
        // SAFETY: bufor ma podaną długość, a ścieżka jest zakończona zerem.
        (unsafe { GetVolumePathNameW(wide(p).as_ptr(), v.as_mut_ptr(), v.len() as u32) } != 0).then_some(v)
    };
    disk(a).is_some_and(|v| disk(b) == Some(v))
}
#[cfg(not(windows))]
pub fn same_disk(_: &Path, _: &Path) -> bool {
    true
}

pub fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    let (mut x, mut y) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(b.read(&mut y)? == 0);
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// Kopia powstaje pod nazwą tymczasową i dostaje właściwą dopiero w całości, sprawdzona bajt po bajcie.
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    if to.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let tmp = to.with_file_name(format!("{}.{}.photoselector-tmp", to.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    let r = std::fs::copy(from, &tmp)
        .and_then(|_| if same_bytes(from, &tmp)? { rename_new(&tmp, to) } else { Err(io::Error::other("kopia różni się od oryginału")) });
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

pub(crate) fn put(p: &Put, copy: bool) -> io::Result<()> {
    const OTHER_DISK: i32 = 17;
    if copy {
        return copy_new(&p.from, &p.to);
    }
    match rename_new(&p.from, &p.to) {
        Err(e) if e.raw_os_error() == Some(OTHER_DISK) => {
            copy_new(&p.from, &p.to)?;
            // dopiero gdy na drugim dysku jest identyczna kopia
            std::fs::remove_file(&p.from).inspect_err(|_| {
                let _ = std::fs::remove_file(&p.to);
            })
        }
        r => r,
    }
}

/// Foldery w sesji docelowej na JPG-i i RAW-y. Gdy wszystkie leżą dotąd w jednym podfolderze, trafią tam także nowe.
pub fn homes(root: &Path, shots: &[Shot]) -> (PathBuf, PathBuf) {
    let home = |files: Vec<&str>| {
        let dirs: BTreeSet<_> = files.iter().map(|rel| Path::new(rel).parent().unwrap_or(Path::new(""))).collect();
        match dirs.first() {
            Some(d) if dirs.len() == 1 => root.join(d),
            _ => root.to_path_buf(),
        }
    };
    (
        home(shots.iter().filter_map(|s| s.jpg.as_ref()).map(|f| f.rel.as_str()).collect()),
        home(shots.iter().filter_map(|s| s.raw.as_ref()).map(|f| f.rel.as_str()).collect()),
    )
}

/// Pliki ujęcia i leżące obok pliki XMP z ustawieniami obróbki.
fn parts(root: &Path, shot: &Shot) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    for f in shot.files() {
        let path = root.join(&f.rel);
        for p in std::iter::once(path.clone()).chain(sidecars(&path)) {
            if !all.contains(&p) {
                all.push(p);
            }
        }
    }
    all
}

/// Istniejące pliki XMP zdjęcia: `1.xmp` i `1.raf.xmp`.
pub fn sidecars(path: &Path) -> Vec<PathBuf> {
    let named = path.with_file_name(format!("{}.xmp", path.file_name().unwrap_or_default().to_string_lossy()));
    [path.with_extension("xmp"), named].into_iter().filter(|p| p.is_file()).collect()
}

/// Przenosi lub kopiuje jedno ujęcie. Gdy nazwa jest zajęta przez inne zdjęcie, wszystkie pliki dostają ten sam dopisek.
pub fn shot(root: &Path, shot: &Shot, homes: &(PathBuf, PathBuf), copy: bool) -> Result<Vec<Put>, String> {
    if let Some(f) = shot.files().find(|f| scan::stat(&root.join(&f.rel)).ok() != Some((f.size, f.mtime))) {
        return Err(format!("{}: plik zmienił się lub zniknął", f.rel));
    }
    let files = parts(root, shot);
    let plan = |n: u32| -> Vec<Put> {
        files
            .iter()
            .map(|from| {
                let name = from.file_name().unwrap_or_default().to_string_lossy();
                let stem = from.file_stem().unwrap_or_default().to_string_lossy();
                // `DSCF1.RAF.xmp` też zaczyna się od nazwy ujęcia
                let cut = name.char_indices().nth(stem.chars().count().min(shot.name.chars().count())).map_or(name.len(), |c| c.0);
                let name = if n < 2 { name.into_owned() } else { format!("{} ({n}){}", &name[..cut], &name[cut..]) };
                let raw = meta::is_raw(from) || shot.raw.as_ref().is_some_and(|r| root.join(&r.rel).parent() == from.parent()) && !meta::is_jpg(from);
                Put { from: from.clone(), to: if raw { &homes.1 } else { &homes.0 }.join(name) }
            })
            .fold(Vec::new(), |mut all: Vec<Put>, mut p| {
                // XMP o tej samej nazwie przy JPG-u i przy RAW-ie, gdy oba trafiają do jednego folderu
                if all.iter().any(|x| x.to == p.to) {
                    let name = p.to.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    p.to.set_file_name(format!("{} (RAW).xmp", name.trim_end_matches(".xmp")));
                }
                all.push(p);
                all
            })
    };
    let plan =
        (1..1000).map(plan).find(|p| p.iter().all(|p| matches!(p.to.try_exists(), Ok(false)))).ok_or_else(|| format!("{}: brak wolnej nazwy", shot.name))?;
    for (i, p) in plan.iter().enumerate() {
        if let Err(e) = put(p, copy) {
            let left = back(&plan[..i], copy);
            return Err(format!("{}: {e}{}", shot.source().rel, left.map(|e| format!(". Sprawdź pliki: {e}")).unwrap_or_default()));
        }
    }
    Ok(plan)
}

/// Odwraca niedokończone przeniesienie. Kopie, które przed chwilą powstały, po prostu znikają.
fn back(done: &[Put], copy: bool) -> Option<String> {
    done.iter()
        .rev()
        .filter_map(|p| {
            if copy { std::fs::remove_file(&p.to) } else { put(&Put { from: p.to.clone(), to: p.from.clone() }, false) }
                .err()
                .map(|e| format!("{}: {e}", p.to.display()))
        })
        .reduce(|a, b| a + ", " + &b)
}

/// Przenosi pliki ujęcia z powrotem: wszystkie albo żaden.
pub fn undo(done: &[Put]) -> Result<(), String> {
    let plan: Vec<Put> = done.iter().map(|p| Put { from: p.to.clone(), to: p.from.clone() }).collect();
    for (i, p) in plan.iter().enumerate() {
        if let Err(e) = put(p, false) {
            back(&plan[..i], false);
            return Err(format!("{}: {e}", p.from.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        meta::Meta,
        scan::{FileRef, Found, pair},
    };

    #[test]
    fn shot_moves_as_a_whole_and_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("photoselector-transfer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (a, b) = (dir.join("a"), dir.join("b"));
        for d in [a.join("JPG"), a.join("RAW"), b.clone()] {
            std::fs::create_dir_all(d).unwrap();
        }
        let write = |rel: &str| std::fs::write(dir.join(rel), rel).unwrap();
        ["a/JPG/1.jpg", "a/RAW/1.raf", "a/RAW/1.xmp", "a/JPG/1.jpg.xmp", "b/1.raf"].iter().for_each(|f| write(f));
        let found = ["JPG\\1.jpg", "RAW\\1.raf"].map(|rel| {
            let (size, mtime) = scan::stat(&a.join(rel)).unwrap();
            Found { path: a.join(rel), file: FileRef { rel: rel.into(), size, mtime }, meta: Meta { time: Some(1), camera: "X".into(), ..Meta::default() } }
        });
        let s = pair(found.into()).pop().unwrap();
        let there = |p: &Path| {
            let mut v: Vec<_> = walkdir::WalkDir::new(p)
                .into_iter()
                .flatten()
                .filter(|e| e.file_type().is_file())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        };
        // w folderze jest inne zdjęcie o tej nazwie, więc cała para dostaje dopisek
        let copied = shot(&a, &s, &(b.clone(), b.clone()), true).unwrap();
        assert_eq!(there(&b), ["1 (2).jpg", "1 (2).jpg.xmp", "1 (2).raf", "1 (2).xmp", "1.raf"]);
        assert_eq!((there(&a).len(), copied.len()), (4, 4));
        assert_eq!(std::fs::read_to_string(b.join("1.raf")).unwrap(), "b/1.raf");
        assert_eq!(scan::stat(&b.join("1 (2).jpg")).unwrap(), scan::stat(&a.join("JPG/1.jpg")).unwrap());
        let moved = shot(&a, &s, &(b.join("nie ma"), b.clone()), false);
        assert!(moved.is_err());
        assert_eq!(there(&a).len(), 4, "nieudane przeniesienie niczego nie rozdziela");
        let moved = shot(&a, &s, &(b.clone(), b.clone()), false).unwrap();
        assert!(there(&a).is_empty() && b.join("1 (3).raf").exists());
        // powrót nie nadpisuje nowego pliku i wtedy nie rusza też reszty
        write("a/RAW/1.raf");
        assert!(undo(&moved).is_err());
        assert_eq!(there(&a), ["1.raf"]);
        std::fs::remove_file(a.join("RAW/1.raf")).unwrap();
        undo(&moved).unwrap();
        assert_eq!(there(&a).len(), 4);
        // plik zmieniony po wczytaniu zostaje
        std::fs::write(a.join("JPG/1.jpg"), "inna treść").unwrap();
        assert!(shot(&a, &s, &(b.clone(), b.clone()), false).is_err());
        assert!(same_disk(&a, &b) && free(&b).unwrap() > 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn new_photos_join_existing_subfolders() {
        let f = |rel: &str| Found { path: rel.into(), file: FileRef { rel: rel.into(), size: 1, mtime: 1 }, meta: Meta::default() };
        let r = Path::new("D:\\S");
        assert_eq!(homes(r, &pair(vec![f("JPG\\1.jpg"), f("RAW\\1.raf"), f("RAW\\2.raf")])), (r.join("JPG"), r.join("RAW")));
        assert_eq!(homes(r, &pair(vec![f("1.jpg"), f("JPG\\2.jpg")])), (r.to_path_buf(), r.to_path_buf()));
    }

    #[test]
    fn folder_names() {
        assert!(["", "  ", "a/b", "a:b", "CON", "com1.txt", "koniec.", "x "].iter().all(|n| wrong_name(n).is_some()));
        assert!(["Wystawa zimowa", "2026-12 Święta (JPG)", "konsola"].iter().all(|n| wrong_name(n).is_none()));
    }
}
