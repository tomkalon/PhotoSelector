//! Pamięć podręczna i oznaczenia. Wszystko poza katalogiem ze zdjęciami.
use crate::analyze::{self, Analysis};
use crate::lock;
use crate::scan::{FileRef, Shot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Podnieść po zmianie sposobu oceniania, podglądu lub miniatury.
const VERSION: u32 = 13;
/// Miejsce na podglądy ekranowe, ok. 4–6 tysięcy zdjęć. Usunięty podgląd powstanie znów, gdy będzie potrzebny.
const VIEWS_LIMIT: u64 = 3_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Keep,
    Drop,
    /// Do edycji z RAW-a. Chronione tak jak `Keep`.
    Edit,
}

/// Co wiemy o ujęciu niezależnie od folderu i od tego, które z jego plików są teraz na dysku.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fate {
    /// JPG trafił do Kosza z PhotoSelectora.
    Gone,
    Edit,
}

pub type History = BTreeMap<String, Fate>;

/// Stary format pamiętał wyłącznie ścieżkę. Nowy obejmuje oba pliki ujęcia.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SavedMark {
    Shot { mark: Mark, files: Vec<FileRef> },
    Legacy(Mark),
}

impl SavedMark {
    pub fn new(shot: &Shot, mark: Mark) -> Self {
        Self::Shot { mark, files: shot.files().cloned().collect() }
    }

    /// Oznaczenie obowiązuje, dopóki pliki, które obejmowało, są niezmienione.
    /// Dogranie drugiego pliku pary (zwykle RAW-a) go nie unieważnia.
    pub fn for_shot(&self, shot: &Shot) -> Option<Mark> {
        match self {
            Self::Shot { mark, files } => (!files.is_empty() && files.iter().all(|f| shot.files().any(|s| s == f))).then_some(*mark),
            Self::Legacy(mark) => Some(*mark),
        }
    }

    /// Czy od oznaczenia przybył drugi plik pary.
    pub fn grown(&self, shot: &Shot) -> bool {
        matches!(self, Self::Shot { files, .. } if files.len() < shot.files().count())
    }
}

pub type Marks = BTreeMap<String, SavedMark>;

pub struct Store {
    dir: PathBuf,
    /// Zdjęcia właśnie dekodowane. Drugi chętny czeka na wynik, zamiast liczyć to samo.
    busy: Mutex<HashSet<PathBuf>>,
    done: Condvar,
    /// Bajty zajęte przez podglądy.
    views: AtomicU64,
}

struct Claim<'a> {
    store: &'a Store,
    key: PathBuf,
}
impl Drop for Claim<'_> {
    fn drop(&mut self) {
        lock(&self.store.busy).remove(&self.key);
        self.store.done.notify_all();
    }
}

fn hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

/// Zapis przez plik tymczasowy, żeby przerwanie nie zostawiło połowy pliku.
fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    replace(path, data, true)
}

/// `safe` czeka, aż dane znajdą się na dysku. Pamięci podręcznej nie warto tak chronić:
/// po zaniku prądu sprawdzamy ją przy odczycie i w razie potrzeby liczymy od nowa.
fn replace(path: &Path, data: &[u8], safe: bool) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}-{:?}.tmp", std::process::id(), std::thread::current().id()));
    let r = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(data)?;
        if safe { f.sync_all() } else { Ok(()) }
    }).and_then(|()| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn files(dir: &Path) -> impl Iterator<Item = (String, DirEntry)> + use<> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e))
}

fn starts_as_jpg(path: &Path) -> bool {
    let mut b = [0; 2];
    std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_ok() && b == [0xFF, 0xD8]
}

impl Store {
    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir.join("cache").join(VERSION.to_string()))?;
        std::fs::create_dir_all(dir.join("marks"))?;
        Ok(Self { dir, busy: Mutex::default(), done: Condvar::new(), views: AtomicU64::new(0) })
    }
    fn cache(&self) -> PathBuf {
        self.dir.join("cache").join(VERSION.to_string())
    }
    /// Wynik zapisany wcześniej albo policzony teraz, przez jeden wątek naraz dla danego zdjęcia.
    fn cached<T>(&self, key: PathBuf, saved: impl Fn() -> Option<T>, make: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        if let Some(v) = saved() {
            return Ok(v);
        }
        drop(self.done.wait_while(lock(&self.busy), |b| !b.insert(key.clone())).unwrap_or_else(PoisonError::into_inner));
        let _claim = Claim { store: self, key };
        saved().map_or_else(make, Ok)
    }
    /// Porządki na start: pliki starszych wersji programu, resztki po przerwanych zapisach
    /// i podglądy ponad limit. Oznaczeń i historii nie dotyka.
    pub fn tidy(&self) -> usize {
        let is_ours = |name: &str| name.len() > 16 && name.as_bytes()[..16].iter().all(u8::is_ascii_hexdigit) && name.as_bytes()[16] == b'.';
        let clear = |dir: &Path| files(dir).filter(|(n, e)| is_ours(n) && std::fs::remove_file(e.path()).is_ok()).count();
        let cache = self.dir.join("cache");
        // wersje do 8 trzymały pliki wprost w `cache`
        let mut n = clear(&cache);
        for (name, e) in files(&cache) {
            if name.parse::<u32>().is_ok_and(|v| v < VERSION) {
                n += clear(&e.path());
                let _ = std::fs::remove_dir(e.path());
            }
        }
        // świeży plik tymczasowy może należeć do drugiego otwartego okna
        let old = |e: &DirEntry| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(3600)));
        n += files(&self.cache()).filter(|(name, e)| is_ours(name) && name.ends_with(".tmp") && old(e) && std::fs::remove_file(e.path()).is_ok()).count();
        n + self.trim_views(VIEWS_LIMIT)
    }
    fn key(&self, root: &Path, f: &FileRef) -> PathBuf {
        self.cache().join(hash(&format!("{}|{}|{}", root.join(&f.rel).to_string_lossy().to_lowercase(), f.size, f.mtime)))
    }
    pub fn thumb(&self, root: &Path, f: &FileRef) -> PathBuf {
        self.key(root, f).with_extension("jpg")
    }
    fn view_path(&self, root: &Path, f: &FileRef) -> PathBuf {
        self.key(root, f).with_extension("view.jpg")
    }
    pub fn has_view(&self, root: &Path, f: &FileRef) -> bool {
        starts_as_jpg(&self.view_path(root, f))
    }
    /// Błąd zapisu tylko spowolni program. Limit miejsca pilnowany jest tutaj, przy każdym zapisie.
    fn save_view(&self, root: &Path, f: &FileRef, data: &[u8]) {
        if replace(&self.view_path(root, f), data, false).is_ok()
            && self.views.fetch_add(data.len() as u64, Ordering::Relaxed) + data.len() as u64 > VIEWS_LIMIT
        {
            // z zapasem, żeby nie przeglądać katalogu przy każdym następnym zdjęciu
            self.trim_views(VIEWS_LIMIT / 10 * 9);
        }
    }
    /// Zdjęcie w rozmiarze ekranu. Drugi element to błąd, przez który oddajemy oryginał.
    pub fn view(&self, root: &Path, f: &FileRef) -> Result<(Vec<u8>, Option<String>), String> {
        let (path, source) = (self.view_path(root, f), root.join(&f.rel));
        let saved = || std::fs::read(&path).ok().filter(|b| b.starts_with(&[0xFF, 0xD8])).map(|b| (b, None));
        self.cached(self.key(root, f), saved, || match analyze::view(&source) {
            Ok(Some(b)) => {
                self.save_view(root, f, &b);
                Ok((b, None))
            }
            Ok(None) => Ok((analyze::full(&source)?, None)),
            // z uszkodzonym plikiem przeglądarka czasem sobie poradzi
            Err(e) => Ok((analyze::full(&source)?, Some(e))),
        })
    }
    /// Usuwa najstarsze podglądy ponad limit. Zwraca liczbę usuniętych.
    pub fn trim_views(&self, limit: u64) -> usize {
        let mut views: Vec<_> = files(&self.cache()).filter(|(name, _)| name.ends_with(".view.jpg"))
            .filter_map(|(_, e)| e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), e.path())))).collect();
        let mut sum: u64 = views.iter().map(|v| v.1).sum();
        views.sort();
        let mut n = 0;
        for (_, size, path) in views {
            if sum <= limit {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                n += 1;
            }
            sum -= size;
        }
        self.views.store(sum, Ordering::Relaxed);
        n
    }
    /// Ocena z pamięci podręcznej albo policzona teraz.
    pub fn analysis(&self, root: &Path, f: &FileRef) -> Result<Analysis, String> {
        let (js, th) = (self.key(root, f).with_extension("json"), self.thumb(root, f));
        let saved = || starts_as_jpg(&th).then(|| std::fs::read(&js).ok().and_then(|b| serde_json::from_slice(&b).ok())).flatten();
        self.cached(self.key(root, f), saved, || {
            let a = analyze::analyze(&root.join(&f.rel), !self.has_view(root, f))?;
            if let Some(v) = &a.view {
                self.save_view(root, f, v);
            }
            replace(&th, &a.thumb, false).and_then(|()| replace(&js, &serde_json::to_vec(&a.info).unwrap_or_default(), false)).map_err(|e| e.to_string())?;
            Ok(a.info)
        })
    }
    /// Ocena zdjęcia nadpisanego poprawioną wersją. Podpis zostaje po starej, żeby nie wypadło ze swojej serii.
    pub fn corrected(&self, root: &Path, f: &FileRef, sig: Vec<f32>) -> Result<Analysis, String> {
        let a = Analysis { sig, ..self.analysis(root, f)? };
        replace(&self.key(root, f).with_extension("json"), &serde_json::to_vec(&a).unwrap_or_default(), false).map_err(|e| e.to_string())?;
        Ok(a)
    }
    pub fn last_root(&self) -> Option<PathBuf> {
        std::fs::read_to_string(self.dir.join("last.txt")).ok().map(PathBuf::from).filter(|p| p.is_dir())
    }
    pub fn set_last_root(&self, root: &Path) {
        // wygoda, nie dane: brak zapisu niczego nie psuje
        let _ = write(&self.dir.join("last.txt"), root.to_string_lossy().as_bytes());
    }
    /// Kopia oznaczeń i historii przed aktualizacją programu, w `backup/<wersja>`.
    pub fn backup(&self, version: &str) -> Result<(), String> {
        let to = self.dir.join("backup").join(version);
        let copy = || -> std::io::Result<()> {
            std::fs::create_dir_all(to.join("marks"))?;
            for (name, e) in files(&self.dir.join("marks")).filter(|(n, _)| n.ends_with(".json")) {
                std::fs::copy(e.path(), to.join("marks").join(name))?;
            }
            if self.history_path().exists() {
                std::fs::copy(self.history_path(), to.join("history.json"))?;
            }
            Ok(())
        };
        copy().map_err(|e| format!("Nie udało się zrobić kopii oznaczeń: {e}"))
    }
    fn marks_path(&self, root: &Path) -> PathBuf {
        self.dir.join("marks").join(hash(&root.to_string_lossy().to_lowercase())).with_extension("json")
    }
    /// Oznaczenia według ścieżki pliku źródłowego.
    pub fn marks(&self, root: &Path) -> Result<Marks, String> {
        let path = self.marks_path(root);
        match std::fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data)
                .map_err(|e| format!("Nieprawidłowe oznaczenia w {}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Marks::new()),
            Err(e) => Err(format!("Nie udało się odczytać oznaczeń z {}: {e}", path.display())),
        }
    }
    pub fn save_marks(&self, root: &Path, m: &Marks) -> Result<(), String> {
        let data = serde_json::to_vec(m).map_err(|e| e.to_string())?;
        write(&self.marks_path(root), &data).map_err(|e| format!("Nie udało się zapisać oznaczeń: {e}"))
    }
}

impl Store {
    fn history_path(&self) -> PathBuf {
        self.dir.join("history.json")
    }
    pub fn history(&self) -> Result<History, String> {
        let path = self.history_path();
        match std::fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).map_err(|e| format!("Nieprawidłowa historia w {}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(History::new()),
            Err(e) => Err(format!("Nie udało się odczytać historii z {}: {e}", path.display())),
        }
    }
    /// Wczytuje historię, zmienia ją i zapisuje, jeśli coś się zmieniło.
    pub fn change_history(&self, f: impl FnOnce(&mut History)) -> Result<(), String> {
        let old = self.history()?;
        let mut new = old.clone();
        f(&mut new);
        if new == old {
            return Ok(());
        }
        let data = serde_json::to_vec(&new).map_err(|e| e.to_string())?;
        write(&self.history_path(), &data).map_err(|e| format!("Nie udało się zapisać historii: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{meta::Meta, scan::{Found, pair}};

    #[test]
    fn mark_is_bound_to_both_files() {
        let file = |rel: &str| Found {
            path: rel.into(),
            file: FileRef { rel: rel.into(), size: 2, mtime: 3 },
            meta: Meta { camera: "X".into(), time: Some(5), ..Default::default() },
        };
        let mut shot = pair(vec![file("a.jpg"), file("a.raf")]).pop().unwrap();
        let saved = SavedMark::new(&shot, Mark::Drop);
        let json = serde_json::to_vec(&saved).unwrap();
        let saved: SavedMark = serde_json::from_slice(&json).unwrap();
        assert_eq!(saved.for_shot(&shot), Some(Mark::Drop));
        shot.raw.as_mut().unwrap().mtime += 1;
        assert_eq!(saved.for_shot(&shot), None);
        shot.raw = None;
        assert_eq!(saved.for_shot(&shot), None);
        let single = SavedMark::new(&shot, Mark::Keep);
        // RAW dograny po selekcji samych JPG
        let mut both = shot.clone();
        both.raw = Some(FileRef { rel: "a.raf".into(), size: 2, mtime: 3 });
        assert_eq!(single.for_shot(&both), Some(Mark::Keep));
        assert!(single.grown(&both) && !single.grown(&shot));
        shot.jpg.as_mut().unwrap().size += 1;
        assert_eq!(single.for_shot(&shot), None);
        let old: Marks = serde_json::from_str(r#"{"a.jpg":"keep"}"#).unwrap();
        assert_eq!(old["a.jpg"].for_shot(&shot), Some(Mark::Keep));
    }

    #[test]
    fn backup_copies_marks_and_leaves_them_in_place() {
        let dir = std::env::temp_dir().join(format!("photoselector-backup-{}", std::process::id()));
        let st = Store::new(dir.clone()).unwrap();
        let (root, marks) = (Path::new("C:/zdjecia"), Marks::from([("1.jpg".into(), SavedMark::Legacy(Mark::Keep))]));
        st.save_marks(root, &marks).unwrap();
        st.change_history(|h| { h.insert("a".into(), Fate::Edit); }).unwrap();
        st.backup("0.1.0").unwrap();
        st.backup("0.1.0").unwrap();
        // kopię da się wczytać tak samo jak oryginał
        for s in [Store::new(dir.join("backup").join("0.1.0")).unwrap(), st] {
            assert!(matches!(s.marks(root).unwrap()["1.jpg"], SavedMark::Legacy(Mark::Keep)));
            assert_eq!(s.history().unwrap()["a"], Fate::Edit);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn history_follows_a_shot_to_another_folder() {
        let dir = std::env::temp_dir().join(format!("photoselector-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone()).unwrap();
        let shot = |rel: &str, subsec, camera: &str| pair(vec![Found {
            path: rel.into(),
            file: FileRef { rel: rel.into(), size: 2, mtime: 3 },
            meta: Meta { camera: camera.into(), time: Some(5), subsec, ..Default::default() },
        }]).pop().unwrap();
        let jpg = shot("karta/DSCF1.JPG", 20, "X");
        store.change_history(|h| { h.insert(jpg.identity().unwrap(), Fate::Gone); }).unwrap();
        let h = store.history().unwrap();
        assert_eq!(h.get(&shot("RAW/dscf1.raf", 20, "X").identity().unwrap()), Some(&Fate::Gone));
        // inne ujęcie z serii i ten sam numer z innego aparatu to nie to samo zdjęcie
        assert_eq!(h.get(&shot("RAW/DSCF1.raf", 40, "X").identity().unwrap()), None);
        assert_eq!(h.get(&shot("RAW/DSCF1.raf", 20, "Y").identity().unwrap()), None);
        assert_eq!(shot("RAW/DSCF1.raf", 20, "").identity(), None);
        // uszkodzonej historii nie nadpisujemy pustą
        std::fs::write(dir.join("history.json"), "{").unwrap();
        assert!(store.change_history(|h| h.clear()).is_err());
        assert_eq!(std::fs::read(dir.join("history.json")).unwrap(), b"{");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
