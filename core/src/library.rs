//! Biblioteka: foldery wskazane przez użytkownika podzielone na sesje. Zdjęć tylko szuka i czyta ich dane.
use crate::meta::{self, Meta};
use crate::scan::{self, FileRef, Found, Shot};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Tyle plików naraz, żeby przy dużym folderze pierwsze sesje pokazały się po chwili.
const CHUNK: usize = 1000;
const RECENT: usize = 100;

/// Plik ze zdjęciem i jego dane EXIF. Bez zmiany rozmiaru i daty nie czytamy go drugi raz.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(flatten)]
    pub file: FileRef,
    pub meta: Meta,
}

/// Pliki według folderu wskazanego przez użytkownika. Da się go odtworzyć, więc to tylko pamięć podręczna.
pub type Index = BTreeMap<PathBuf, Vec<Entry>>;

/// To, czego z dysku nie da się odtworzyć.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub places: Vec<PathBuf>,
    /// Katalog główny: tu domyślnie powstają nowe sesje. Zawsze leży w którymś z `places`.
    pub main: Option<PathBuf>,
    /// Ulubione zdjęcia według `heart`.
    pub photos: BTreeSet<String>,
    /// Ulubione sesje, ścieżki małymi literami.
    pub sessions: BTreeSet<String>,
    /// Sesje otwarte ostatnio do selekcji, od najnowszej, z czasem w sekundach.
    pub recent: Vec<(PathBuf, u64)>,
    /// Okładki wybrane ręcznie: ścieżka sesji małymi literami → zdjęcie według `heart`.
    pub covers: BTreeMap<String, String>,
}

pub fn low(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// Rozpoznaje zdjęcie po przeniesieniu do innego folderu. Bez daty z EXIF zostaje sama ścieżka.
pub fn heart(root: &Path, s: &Shot) -> String {
    s.identity().unwrap_or_else(|| format!("|{}", low(&root.join(&s.source().rel))))
}

pub fn inside(a: &Path, b: &Path) -> bool {
    Path::new(&low(a)).starts_with(low(b))
}

impl Saved {
    /// Dodaje folder. Foldery już dodane, które leżą w nowym, stają się jego częścią.
    /// `false`, gdy nowy leży w którymś z dodanych.
    pub fn add(&mut self, place: &Path) -> bool {
        if self.places.iter().any(|p| inside(place, p)) {
            return false;
        }
        self.places.retain(|p| !inside(p, place));
        self.places.push(place.to_path_buf());
        true
    }
    /// Ustawia katalog główny i w razie potrzeby dodaje go do biblioteki.
    pub fn set_main(&mut self, main: Option<&Path>) {
        if let Some(p) = main {
            self.add(p);
        }
        self.main = main.map(Path::to_path_buf);
    }
    /// Usuwa folder z listy, a razem z nim katalog główny, który w nim leżał.
    pub fn remove(&mut self, gone: impl Fn(&Path) -> bool) {
        self.places.retain(|p| !gone(p));
        self.main = self.main.take().filter(|m| self.places.iter().any(|p| inside(m, p)));
    }
    pub fn opened(&mut self, session: &Path, now: u64) {
        self.recent.retain(|(p, _)| low(p) != low(session));
        self.recent.insert(0, (session.to_path_buf(), now));
        self.recent.truncate(RECENT);
    }
}

pub struct Session {
    pub root: PathBuf,
    pub shots: Vec<Shot>,
}

/// Dzieli pliki folderu na sesje. Ścieżki w ujęciach są względem sesji, tak jak po otwarciu jej do selekcji.
pub fn sessions(place: &Path, files: &[Entry]) -> Vec<Session> {
    let mut by: BTreeMap<PathBuf, Vec<Found>> = BTreeMap::new();
    for e in files {
        let rel = Path::new(&e.file.rel);
        let home = scan::session_of(rel);
        let own = rel.strip_prefix(&home).unwrap_or(rel).to_string_lossy().into_owned();
        by.entry(home).or_default().push(Found { path: place.join(rel), file: FileRef { rel: own, ..e.file.clone() }, meta: e.meta.clone() });
    }
    by.into_iter()
        .map(|(home, found)| Session { root: if home.as_os_str().is_empty() { place.to_path_buf() } else { place.join(home) }, shots: scan::pair(found) })
        .collect()
}

/// Pliki w folderze i podfolderach. Kosza i folderów systemowych nie przeglądamy.
fn walk(place: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    let skip = |e: &walkdir::DirEntry| {
        let name = e.file_name().to_string_lossy();
        e.depth() > 0 && e.file_type().is_dir() && (name.starts_with(['$', '.']) || name == "System Volume Information")
    };
    walkdir::WalkDir::new(place)
        .into_iter()
        .filter_entry(move |e| !skip(e))
        .flatten()
        .filter(|e| e.file_type().is_file() && !e.file_name().to_string_lossy().starts_with("._"))
}

/// Zdjęcia, które program czyta.
fn list(place: &Path) -> Vec<FileRef> {
    let all: Vec<_> = walk(place)
        .filter(|e| meta::may_be_jpg(e.path()) || meta::is_raw(e.path()))
        .filter_map(|e| {
            // Windows podaje rozmiar i datę razem z listą plików, bez otwierania ich
            let (size, mtime) = scan::facts(&e.metadata().ok()?).ok()?;
            Some(FileRef { rel: e.path().strip_prefix(place).ok()?.to_string_lossy().into_owned(), size, mtime })
        })
        .collect();
    // do pliku zaglądamy tylko przy podejrzanej końcówce
    all.into_par_iter().filter(|f| meta::is_raw(Path::new(&f.rel)) || meta::is_jpg(&place.join(&f.rel))).collect()
}

/// Obrazy, których program nie czyta, według rodzaju. `None`, gdy w folderze jest choć jedno zdjęcie, które czyta.
pub fn strangers(place: &Path) -> Option<BTreeMap<String, usize>> {
    const KINDS: [&str; 18] =
        ["png", "webp", "heic", "heif", "avif", "gif", "bmp", "tif", "tiff", "jxl", "psd", "cr2", "cr3", "dng", "orf", "rw2", "pef", "srw"];
    let mut out = BTreeMap::new();
    for e in walk(place) {
        if meta::is_raw(e.path()) || meta::is_jpg(e.path()) {
            return None;
        }
        let kind = meta::ext(e.path());
        if KINDS.contains(&kind.as_str()) {
            *out.entry(kind.to_uppercase()).or_default() += 1;
        }
    }
    Some(out)
}

/// Ile plików jest już wczytanych i ile razem trzeba.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

/// Odświeża listę plików folderu. `publish` dostaje to, co już wiadomo, i mówi, czy wczytywać dalej.
/// `None`, gdy folder jest niedostępny, na przykład na odłączonym dysku: wtedy zostaje stara lista.
pub fn refresh(place: &Path, old: &[Entry], progress: &Progress, mut publish: impl FnMut(&[Entry]) -> bool) -> Option<Vec<Entry>> {
    if !place.is_dir() {
        return None;
    }
    let files = list(place);
    // dysk mógł zniknąć w trakcie
    if !place.is_dir() {
        return None;
    }
    let known: HashMap<&str, &Entry> = old.iter().map(|e| (e.file.rel.as_str(), e)).collect();
    let mut ready = Vec::with_capacity(files.len());
    let mut fresh = Vec::new();
    for f in files {
        match known.get(f.rel.as_str()) {
            Some(e) if e.file == f => ready.push((*e).clone()),
            _ => fresh.push(f),
        }
    }
    progress.total.fetch_add(fresh.len(), Ordering::Relaxed);
    for part in fresh.chunks(CHUNK) {
        ready.par_extend(part.par_iter().map(|f| {
            let e = Entry { meta: meta::read(&place.join(&f.rel)).unwrap_or_default(), file: f.clone() };
            progress.done.fetch_add(1, Ordering::Relaxed);
            e
        }));
        if !publish(&ready) {
            return None;
        }
    }
    if !place.is_dir() {
        return None;
    }
    ready.sort_by(|a, b| a.file.rel.cmp(&b.file.rel));
    Some(ready)
}

/// Dopisuje do listy plik, który program sam przeniósł lub skopiował, i usuwa stary wpis.
pub fn relocate(index: &mut Index, from: &Path, to: &Path, file: (u64, u64), copy: bool) {
    let spot = |index: &Index, p: &Path| index.keys().find(|k| inside(p, k)).cloned();
    let Some(old) = spot(index, from) else { return };
    let rel = |place: &Path, p: &Path| p.components().skip(place.components().count()).collect::<PathBuf>().to_string_lossy().into_owned();
    let Some(files) = index.get_mut(&old) else { return };
    let gone = rel(&old, from);
    let Some(i) = files.iter().position(|e| e.file.rel.eq_ignore_ascii_case(&gone)) else { return };
    let entry = if copy { files[i].clone() } else { files.remove(i) };
    if let Some(new) = spot(index, to) {
        let rel = rel(&new, to);
        if let Some(files) = index.get_mut(&new) {
            files.push(Entry { file: FileRef { rel, size: file.0, mtime: file.1 }, ..entry });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(rel: &str, time: i64) -> Entry {
        Entry { file: FileRef { rel: rel.into(), size: 1, mtime: 1 }, meta: Meta { time: Some(time), camera: "X".into(), ..Meta::default() } }
    }

    #[test]
    fn a_session_is_a_folder_with_its_jpg_and_raw() {
        let s = sessions(
            Path::new("D:\\Z"),
            &[
                entry("Las\\JPG\\1.jpg", 1),
                entry("Las\\raw (2)\\1.raf", 1),
                entry("Las\\JPG\\ALPHA\\1.jpg", 1),
                entry("Las\\Kopia\\1.jpg", 1),
                entry("Las\\Wybrane\\2.jpg", 2),
                entry("3.jpg", 3),
                entry("RAW+JPG\\4.raf", 4),
            ],
        );
        let got: Vec<_> = s.iter().map(|s| (s.root.to_string_lossy().into_owned(), s.shots.len())).collect();
        assert_eq!(got, [("D:\\Z".into(), 2), ("D:\\Z\\Las".into(), 1), ("D:\\Z\\Las\\Wybrane".into(), 1)]);
        let pair = &s[1].shots[0];
        assert_eq!((pair.files().count(), pair.copies.len(), pair.raw.as_ref().unwrap().rel.as_str()), (2, 2, "raw (2)\\1.raf"));
        for (name, part) in [("JPG", true), ("jpg (1)", true), ("Kopia", true), ("Jpgi z lasu", false), ("2026", false), ("Kopie zapasowe", false)] {
            assert_eq!(scan::is_part(name), part, "{name}");
        }
    }

    #[test]
    fn places_do_not_overlap() {
        let mut s = Saved::default();
        assert!(s.add(Path::new("D:\\Z\\2026")) && s.add(Path::new("D:\\Zima")) && !s.add(Path::new("d:\\z\\2026\\las")));
        assert!(s.add(Path::new("D:\\Z")));
        assert_eq!(s.places, [Path::new("D:\\Zima"), Path::new("D:\\Z")]);
        // katalog główny znika razem z folderem, w którym leży
        s.set_main(Some(Path::new("D:\\Z\\2027")));
        assert_eq!((s.places.len(), s.main.as_deref()), (2, Some(Path::new("D:\\Z\\2027"))));
        s.remove(|p| p == Path::new("D:\\Zima"));
        assert!(s.main.is_some());
        s.remove(|p| p == Path::new("D:\\Z"));
        assert!(s.main.is_none() && s.places.is_empty());
        s.set_main(Some(Path::new("D:\\Z")));
        assert_eq!(s.places, [Path::new("D:\\Z")]);
        s.opened(Path::new("D:\\Z\\a"), 1);
        s.opened(Path::new("D:\\Z\\b"), 2);
        s.opened(Path::new("d:\\z\\A"), 3);
        assert_eq!(s.recent.iter().map(|r| r.1).collect::<Vec<_>>(), [3, 2]);
    }

    #[test]
    fn a_jpg_with_a_wrong_ending_is_a_photo_and_a_real_png_is_not() {
        let dir = std::env::temp_dir().join(format!("photoselector-koncowki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["JPG w PNG", "PNG", "Puste"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let jpg = crate::analyze::encode_copy(&image::RgbImage::new(64, 48), None, None).unwrap();
        std::fs::write(dir.join("JPG w PNG/a.png"), &jpg).unwrap();
        std::fs::write(dir.join("PNG/b.PNG"), b"\x89PNG\r\n\x1a\n").unwrap();
        std::fs::write(dir.join("PNG/c.heic"), b"\0\0\0\x18ftypheic").unwrap();
        std::fs::write(dir.join("PNG/d.png"), b"x").unwrap();
        std::fs::write(dir.join("Puste/opis.txt"), "x").unwrap();
        let all = refresh(&dir, &[], &Progress::default(), |_| true).unwrap();
        assert_eq!(all.iter().map(|e| e.file.rel.as_str()).collect::<Vec<_>>(), ["JPG w PNG\\a.png"]);
        let s = sessions(&dir, &all);
        assert!(s.len() == 1 && s[0].shots[0].jpg.is_some() && s[0].shots[0].raw.is_none());
        // selekcja widzi to samo co biblioteka i umie taki plik ocenić
        let one = scan::session(&dir.join("JPG w PNG")).0;
        assert_eq!((one.len(), one[0].name.as_str(), one[0].jpg.is_some()), (1, "a", true));
        assert!(crate::analyze::analyze(&dir.join("JPG w PNG/a.png"), true).is_ok() && scan::session(&dir.join("PNG")).0.is_empty());
        // odłączony dysk nie robi z niego RAW-a
        let away = sessions(Path::new("Q:\\nie ma"), &all);
        assert!(away[0].shots[0].jpg.is_some());
        let named = |d: &str| strangers(&dir.join(d)).map(|m| m.into_iter().collect::<Vec<_>>());
        assert_eq!((named("JPG w PNG"), named("PNG"), named("Puste")), (None, Some(vec![("HEIC".into(), 1), ("PNG".into(), 2)]), Some(vec![])));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refresh_reads_only_changes_and_keeps_an_absent_place() {
        let dir = std::env::temp_dir().join(format!("photoselector-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["a", "$RECYCLE.BIN", ".cache"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
            std::fs::write(dir.join(d).join("1.jpg"), "x").unwrap();
        }
        let p = Progress::default();
        let mut first = refresh(&dir, &[], &p, |_| true).unwrap();
        assert_eq!(first.iter().map(|e| e.file.rel.as_str()).collect::<Vec<_>>(), ["a\\1.jpg"]);
        first[0].meta.camera = "zapamiętany".into();
        std::fs::write(dir.join("a").join("2.jpg"), "x").unwrap();
        let again = refresh(&dir, &first, &p, |_| true).unwrap();
        assert_eq!((again.len(), again[0].meta.camera.as_str(), p.done.load(Ordering::Relaxed)), (2, "zapamiętany", 2));
        // drugi odczyt z pliku daje to samo
        let index = Index::from([(dir.clone(), again)]);
        assert_eq!(serde_json::from_slice::<Index>(&serde_json::to_vec(&index).unwrap()).unwrap(), index);
        let mut index = index;
        relocate(&mut index, &dir.join("a").join("1.jpg"), &dir.join("b").join("1.jpg"), (5, 6), false);
        let rels: Vec<_> = index[&dir].iter().map(|e| (e.file.rel.as_str(), e.file.size, e.meta.camera.as_str())).collect();
        assert_eq!(rels, [("a\\2.jpg", 1, ""), ("b\\1.jpg", 5, "zapamiętany")]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(refresh(&dir, &index[&dir], &p, |_| true).is_none());
    }
}
