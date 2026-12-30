//! Skan katalogu i parowanie JPG z RAW po nazwie, czasie wykonania i aparacie.
use crate::meta::{self, Meta, Settings};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FileRef {
    /// Ścieżka względem katalogu głównego.
    pub rel: String,
    pub size: u64,
    pub mtime: u64,
}

/// Jedno ujęcie: JPG, RAW albo oba.
#[derive(Clone, Debug, Serialize)]
pub struct Shot {
    pub id: usize,
    pub name: String,
    pub jpg: Option<FileRef>,
    pub raw: Option<FileRef>,
    /// Inne pliki tego samego ujęcia (kopie, obróbki). Nigdy nie są usuwane razem z parą.
    pub copies: Vec<String>,
    /// Wyjaśnienie, gdy para jest niepewna i plików nie połączono.
    pub warning: Option<String>,
    pub time: Option<i64>,
    pub subsec: u32,
    pub camera: String,
    pub lens: String,
    /// Proporcje z EXIF, zanim zdjęcie zostanie otwarte.
    pub ratio: Option<f32>,
    pub settings: Settings,
    /// Plik ma już na stałe znak wodny dodany w programie.
    pub signed: bool,
    /// Kopia z przepisem: da się ją dalej zmieniać od oryginału.
    pub recipe: bool,
    /// Kolaż, który można otworzyć i poprawić.
    pub collage: bool,
}

impl Shot {
    pub fn files(&self) -> impl Iterator<Item = &FileRef> {
        self.jpg.iter().chain(&self.raw)
    }
    /// Pliki, które trafią do Kosza. Bez `raw` RAW z pary zostaje, a ujęcie z samym RAW-em usuwamy zawsze, bo ktoś oznaczył właśnie jego.
    pub fn doomed(&self, raw: bool) -> impl Iterator<Item = &FileRef> {
        self.jpg.iter().chain(self.raw.as_ref().filter(|_| raw || self.jpg.is_none()))
    }
    /// Rozpoznaje ujęcie niezależnie od folderu, tak samo jak przy łączeniu w pary.
    /// Bez daty z EXIF i aparatu nie ma pewności, że to to samo ujęcie.
    pub fn identity(&self) -> Option<String> {
        let time = self.time.filter(|_| !self.camera.is_empty())?;
        Some(format!("{}|{time}|{}|{}", self.name.to_lowercase(), self.subsec, self.camera))
    }
    /// Plik, z którego pokazujemy i oceniamy zdjęcie.
    #[allow(clippy::expect_used, reason = "`pair` nie tworzy ujęć bez pliku")]
    pub fn source(&self) -> &FileRef {
        self.jpg.as_ref().or(self.raw.as_ref()).expect("ujęcie ma co najmniej jeden plik")
    }
}

pub struct Found {
    pub path: PathBuf,
    pub file: FileRef,
    pub meta: Meta,
}

pub fn stat(path: &Path) -> std::io::Result<(u64, u64)> {
    let m = std::fs::symlink_metadata(path)?;
    if !m.is_file() {
        return Err(std::io::Error::other("to nie jest zwykły plik"));
    }
    facts(&m)
}

/// Rozmiar i data zmiany w milisekundach.
pub fn facts(m: &std::fs::Metadata) -> std::io::Result<(u64, u64)> {
    Ok((m.len(), m.modified()?.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)))
}

/// Czy folder tylko dzieli pliki jednej sesji według rodzaju: `JPG`, `RAW`, `jpg (1)`, `Kopia`.
pub fn is_part(name: &str) -> bool {
    let mut words = name.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).peekable();
    words.peek().is_some() && words.all(|w| matches!(w.to_lowercase().as_str(), "jpg" | "jpeg" | "raw" | "raf" | "nef" | "arw" | "kopia" | "kopie" | "copy"))
}

/// Folder sesji, do której należy plik o ścieżce względnej `rel`: wszystko przed pierwszym folderem rodzaju plików.
pub fn session_of(rel: &Path) -> PathBuf {
    rel.parent().into_iter().flat_map(Path::components).take_while(|c| !is_part(&c.as_os_str().to_string_lossy())).collect()
}

/// Zwraca ujęcia i listę plików, których nie dało się odczytać.
pub fn scan(root: &Path) -> (Vec<Shot>, Vec<String>) {
    read(root, false)
}

/// Tylko jedna sesja: bez podfolderów, które same są osobnymi sesjami.
pub fn session(root: &Path) -> (Vec<Shot>, Vec<String>) {
    read(root, true)
}

fn read(root: &Path, one: bool) -> (Vec<Shot>, Vec<String>) {
    let mut errors = Vec::new();
    let mut paths = Vec::new();
    // oryginały nadpisanych zdjęć nie są zdjęciami do przeglądania
    let own = |e: &walkdir::DirEntry| {
        e.depth() == 0 || e.file_name() != crate::kept::DIR && (!one || e.depth() != 1 || !e.file_type().is_dir() || is_part(&e.file_name().to_string_lossy()))
    };
    for e in walkdir::WalkDir::new(root).into_iter().filter_entry(own) {
        match e {
            Ok(e) if e.file_type().is_file() && !e.file_name().to_string_lossy().starts_with("._") => {
                if meta::is_jpg(e.path()) || meta::is_raw(e.path()) {
                    paths.push(e.into_path());
                }
            }
            Ok(_) => {}
            Err(e) => errors.push(e.to_string()),
        }
    }
    let (found, failed): (Vec<_>, Vec<_>) = paths.into_par_iter().map(|p| find(root, p)).partition_map(|r| match r {
        Ok(f) => rayon::iter::Either::Left(f),
        Err(e) => rayon::iter::Either::Right(e),
    });
    errors.extend(failed);
    (pair(found), errors)
}

fn find(root: &Path, path: PathBuf) -> Result<Found, String> {
    let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
    match stat(&path) {
        // plik bez czytelnych metadanych zostaje na liście, tylko bez pary
        Ok((size, mtime)) => Ok(Found { meta: meta::read(&path).unwrap_or_default(), file: FileRef { rel, size, mtime }, path }),
        Err(e) => Err(format!("{rel}: {e}")),
    }
}

/// Pojedynczy plik dodany po wczytaniu katalogu, jako osobne ujęcie.
pub fn one(root: &Path, path: &Path) -> Result<Shot, String> {
    pair(vec![find(root, path.to_path_buf())?]).pop().ok_or_else(|| "to nie jest zdjęcie".into())
}

/// Kolejność ujęć: według czasu, a te bez daty na końcu.
pub fn order(a: &Shot, b: &Shot) -> std::cmp::Ordering {
    let key = |s: &Shot| (s.time.is_none(), s.time, s.subsec);
    key(a).cmp(&key(b)).then_with(|| (&a.name, &a.source().rel).cmp(&(&b.name, &b.source().rel)))
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Liczba kroków między folderami dwóch plików.
fn distance(a: &Path, b: &Path) -> usize {
    let a: Vec<_> = a.parent().into_iter().flat_map(Path::components).collect();
    let b: Vec<_> = b.parent().into_iter().flat_map(Path::components).collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    a.len() + b.len() - 2 * common
}

/// Na liście są tylko JPG-i i RAW-y. Plików tu nie otwieramy, bo dysk może być odłączony.
pub fn pair(found: Vec<Found>) -> Vec<Shot> {
    let mut by: BTreeMap<(String, Option<i64>, u32, String), Vec<Found>> = BTreeMap::new();
    let mut lone = Vec::new();
    for f in found {
        // bez daty z EXIF nie ma pewności, że to to samo ujęcie
        if f.meta.time.is_some() && !f.meta.camera.is_empty() {
            by.entry((stem(&f.path), f.meta.time, f.meta.subsec, f.meta.camera.clone())).or_default().push(f);
        } else {
            lone.push(f);
        }
    }
    let mut shots = Vec::new();
    let mut add = |jpg: Option<&Found>, raw: Option<&Found>, copies: Vec<String>| {
        let Some(f) = jpg.or(raw) else { return };
        shots.push(Shot {
            id: 0,
            name: f.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            jpg: jpg.map(|f| f.file.clone()),
            raw: raw.map(|f| f.file.clone()),
            copies,
            warning: None,
            time: f.meta.time,
            subsec: f.meta.subsec,
            camera: f.meta.camera.clone(),
            lens: f.meta.lens.clone(),
            ratio: f.meta.ratio(),
            settings: f.meta.settings,
            signed: f.meta.signed,
            recipe: f.meta.recipe,
            collage: f.meta.collage,
        });
    };
    for files in by.values() {
        let (mut jpgs, mut raws): (Vec<&Found>, Vec<&Found>) = files.iter().partition(|f| !meta::is_raw(&f.path));
        let rank = |f: &Found| (f.path.components().count(), f.file.rel.clone());
        raws.sort_by_key(|f| rank(f));
        let raw = raws.first().copied();
        // najbliższy RAW-owi; przy remisie płytszy folder, potem alfabetycznie
        jpgs.sort_by_key(|f| (raw.map_or(0, |r| distance(&f.path, &r.path)), rank(f)));
        let copies = jpgs.iter().skip(1).chain(raws.iter().skip(1)).map(|f| f.file.rel.clone()).collect();
        add(jpgs.first().copied(), raw, copies);
    }
    for f in &lone {
        if meta::is_raw(&f.path) { add(None, Some(f), vec![]) } else { add(Some(f), None, vec![]) }
    }
    // ta sama nazwa, ale inne dane: nie łączymy, tylko ostrzegamy
    let mut names: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for s in shots.iter().filter(|s| s.jpg.is_some() != s.raw.is_some()) {
        let n = names.entry(s.name.to_lowercase()).or_default();
        n.0 |= s.jpg.is_some();
        n.1 |= s.raw.is_some();
    }
    for s in &mut shots {
        if s.jpg.is_some() != s.raw.is_some() && names.get(&s.name.to_lowercase()) == Some(&(true, true)) {
            s.warning = Some("Jest plik o tej samej nazwie, ale z inną datą lub aparatem albo bez tych danych. Nie połączono ich w parę.".into());
        }
    }
    shots.sort_by(order);
    shots.iter_mut().enumerate().for_each(|(i, s)| s.id = i);
    shots
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(rel: &str, time: Option<i64>, camera: &str) -> Found {
        Found {
            path: Path::new("root").join(rel),
            file: FileRef { rel: rel.into(), size: 1, mtime: 1 },
            meta: Meta { time, camera: camera.into(), ..Meta::default() },
        }
    }
    #[test]
    fn same_and_separate_folders() {
        let s = pair(vec![f("a/1.JPG", Some(5), "X"), f("a/1.RAF", Some(5), "X"), f("JPG/2.jpg", Some(6), "X"), f("RAW/2.raf", Some(6), "X")]);
        assert_eq!(s.len(), 2);
        assert!(s.iter().all(|s| s.jpg.is_some() && s.raw.is_some() && s.warning.is_none()));
    }
    #[test]
    fn raw_of_a_pair_can_stay() {
        let s = pair(vec![f("1.JPG", Some(5), "X"), f("1.RAF", Some(5), "X"), f("2.RAF", Some(6), "X")]);
        let names = |raw| s.iter().map(|s| s.doomed(raw).map(|f| f.rel.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(names(true), [vec!["1.JPG", "1.RAF"], vec!["2.RAF"]]);
        assert_eq!(names(false), [vec!["1.JPG"], vec!["2.RAF"]]);
    }
    #[test]
    fn reused_number_is_not_a_pair() {
        for other in [f("RAW/1.raf", Some(99), "X"), f("RAW/1.raf", Some(5), "Y"), f("RAW/1.raf", None, "")] {
            let s = pair(vec![f("JPG/1.jpg", Some(5), "X"), other]);
            assert_eq!(s.len(), 2);
            assert!(s.iter().all(|s| s.warning.is_some()));
        }
    }
    #[test]
    fn saved_crop_is_a_separate_photo() {
        let s = pair(vec![f("1.jpg", Some(5), "X"), f("1_kadr.jpg", Some(5), "X"), f("1_kadr2.jpg", Some(5), "X"), f("1.raf", Some(5), "X")]);
        assert_eq!(s.iter().map(|s| (s.name.as_str(), s.files().count())).collect::<Vec<_>>(), [("1", 2), ("1_kadr", 1), ("1_kadr2", 1)]);
        assert!(s.iter().all(|s| s.copies.is_empty() && s.warning.is_none()));
        // bez oryginału kadr nie może stać się JPG-iem pary, bo zniknąłby razem z RAW-em
        let s = pair(vec![f("1_kadr.jpg", Some(5), "X"), f("1.raf", Some(5), "X")]);
        assert_eq!((s.len(), s[0].jpg.is_none(), s[1].raw.is_none()), (2, true, true));
        let s = pair(vec![f("1_kadr.jpg", Some(5), "X"), f("1_kadr2.jpg", Some(5), "X"), f("2_kadr.jpg", None, "")]);
        assert_eq!(s.len(), 3);
        // ta sama nazwa z innego dnia to inne zdjęcie
        assert_eq!(pair(vec![f("1.jpg", Some(5), "X"), f("1_kadr.jpg", Some(9), "X")]).len(), 2);
    }
    #[test]
    fn copies_are_listed_not_paired() {
        let s = pair(vec![f("d/JPG/ALPHA/1.jpg", Some(5), "X"), f("d/JPG/1.jpg", Some(5), "X"), f("d/1.raf", Some(5), "X"), f("bak/1.raf", Some(5), "X")]);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].files().count(), 2);
        assert_eq!(s[0].copies.len(), 2);
    }
}
