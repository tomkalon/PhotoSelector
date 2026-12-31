//! Pamięć podręczna i oznaczenia. Wszystko poza katalogiem ze zdjęciami.
use crate::alike;
use crate::analyze::{self, Analysis};
use crate::lock;
use crate::scan::{FileRef, Shot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::DirEntry;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Podnieść po zmianie sposobu oceniania, podglądu lub miniatury.
pub const VERSION: u32 = 14;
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

/// Oznaczenie z pełnymi ścieżkami, niezależne od tego, z jakiego katalogu je postawiono.
#[derive(Clone, Debug)]
pub struct Placed {
    pub mark: Mark,
    pub files: Vec<(PathBuf, u64, u64)>,
}

impl Placed {
    pub fn new(root: &Path, shot: &Shot, mark: Mark) -> Self {
        Self { mark, files: shot.files().map(|f| (root.join(&f.rel), f.size, f.mtime)).collect() }
    }
    /// Zapis względem `base`. Pliki spoza niego pomijamy, bo z tego katalogu ich nie widać.
    fn under(&self, base: &Path) -> SavedMark {
        let file = |(p, size, mtime): &(PathBuf, u64, u64)| {
            Some(FileRef { rel: p.strip_prefix(base).ok()?.to_string_lossy().into_owned(), size: *size, mtime: *mtime })
        };
        SavedMark::Shot { mark: self.mark, files: self.files.iter().filter_map(file).collect() }
    }
}

/// Oznaczenia dopasowane do ujęć, które są teraz na dysku.
#[derive(Default)]
pub struct Resolved {
    pub marks: BTreeMap<String, Mark>,
    pub legacy: Vec<String>,
    pub stale: usize,
    /// Oznaczone do usunięcia, zanim dograno RAW.
    pub grown: usize,
    /// Same RAW-y, których JPG usunięto wcześniej w PhotoSelectorze.
    pub gone: Vec<usize>,
}

/// `saved` dostaje przy okazji „Do edycji” zapamiętane przy samym ujęciu.
pub fn resolve(shots: &[Shot], saved: &mut Marks, history: &History) -> Resolved {
    let mut r = Resolved::default();
    for shot in shots {
        let key = &shot.source().rel;
        let fate = shot.identity().and_then(|i| history.get(&i));
        if fate == Some(&Fate::Edit) {
            // „Do edycji” przechodzi na RAW dograny później, także do innego folderu
            saved.insert(key.clone(), SavedMark::new(shot, Mark::Edit));
        } else if fate == Some(&Fate::Gone) && shot.jpg.is_none() {
            r.gone.push(shot.id);
        }
        if let Some(entry) = saved.get(key) {
            if let Some(m) = entry.for_shot(shot) {
                r.grown += usize::from(m == Mark::Drop && entry.grown(shot));
                r.marks.insert(key.clone(), m);
                if matches!(entry, SavedMark::Legacy(Mark::Drop)) {
                    r.legacy.push(key.clone());
                }
            } else {
                r.stale += 1;
            }
        }
    }
    r
}

/// Oznaczenia jednego katalogu, ułożone według ścieżek małymi literami.
struct MarkFile {
    changed: SystemTime,
    marks: BTreeMap<String, (String, SavedMark)>,
}

/// Pliki oznaczeń przeczytane najwyżej raz, przydatne przy przeglądaniu wielu katalogów naraz.
pub struct MarkFiles {
    names: HashSet<String>,
    read: HashMap<String, Arc<MarkFile>>,
}

fn low(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// Ścieżka bez pierwszych `n` folderów.
fn cut(rel: &str, n: usize) -> String {
    Path::new(rel).components().skip(n).collect::<PathBuf>().to_string_lossy().into_owned()
}

pub struct Store {
    dir: PathBuf,
    /// Zdjęcia właśnie dekodowane. Drugi chętny czeka na wynik, zamiast liczyć to samo.
    busy: Mutex<HashSet<PathBuf>>,
    done: Condvar,
    /// Bajty zajęte przez podglądy.
    views: AtomicU64,
    /// Niezatwierdzone poprawki, przeczytane przy pierwszym użyciu.
    pub(crate) edits: Mutex<Option<Arc<crate::edit::Kepts>>>,
    /// Plik historii korekt czyta i zapisuje tylko jeden wątek naraz.
    pub(crate) steps: Mutex<()>,
    pub(crate) origins: crate::recipe::Origins,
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
pub fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    replace(path, data, true)
}

/// `safe` czeka, aż dane znajdą się na dysku. Pamięci podręcznej nie warto tak chronić:
/// po zaniku prądu sprawdzamy ją przy odczycie i w razie potrzeby liczymy od nowa.
fn replace(path: &Path, data: &[u8], safe: bool) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}-{:?}.tmp", std::process::id(), std::thread::current().id()));
    let r = std::fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(data)?;
            if safe { f.sync_all() } else { Ok(()) }
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

pub(crate) fn files(dir: &Path) -> impl Iterator<Item = (String, DirEntry)> + use<> {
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
        std::fs::create_dir_all(dir.join("luts"))?;
        std::fs::create_dir_all(dir.join("signs"))?;
        std::fs::create_dir_all(dir.join("cards"))?;
        std::fs::create_dir_all(dir.join("effects"))?;
        std::fs::create_dir_all(dir.join("presets"))?;
        Ok(Self {
            dir,
            busy: Mutex::default(),
            done: Condvar::new(),
            views: AtomicU64::new(0),
            edits: Mutex::default(),
            steps: Mutex::default(),
            origins: crate::recipe::Origins::default(),
        })
    }
    /// Miejsce na pliki, które czekają w schowku.
    /// Recipe z aparatu przy zdjęciach, które już otwarto.
    pub fn films(&self) -> PathBuf {
        self.dir.join("recipe.jsonl")
    }
    /// Losowy, stały numer tego komputera. Po nim aparat Nikon poznaje, z kim go sparowano.
    pub fn computer(&self) -> std::io::Result<[u8; 16]> {
        use std::hash::{BuildHasher, Hasher};
        let file = self.dir.join("komputer.bin");
        if let Some(id) = std::fs::read(&file).ok().and_then(|b| b.try_into().ok()) {
            return Ok(id);
        }
        // ziarno skrótu w bibliotece Rusta pochodzi z losowości systemu
        let half = || std::hash::RandomState::new().build_hasher().finish();
        let id = (u128::from(half()) << 64 | u128::from(half())).to_le_bytes();
        write(&file, &id)?;
        Ok(id)
    }
    /// Zaszyfrowane hasło do Wi-Fi aparatu. Nie wchodzi do kopii danych, bo na innym komputerze i tak byłoby nieczytelne.
    pub fn camera(&self) -> PathBuf {
        self.dir.join("aparat.bin")
    }
    pub fn clip(&self) -> PathBuf {
        self.dir.join("clip")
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
        let mut views: Vec<_> = files(&self.cache())
            .filter(|(name, _)| name.ends_with(".view.jpg"))
            .filter_map(|(_, e)| e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), e.path()))))
            .collect();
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
        let copy = Path::new(&f.rel).file_stem().is_some_and(|s| crate::crop::original(&s.to_string_lossy()).is_some());
        let saved = || {
            let mut a: Analysis = starts_as_jpg(&th).then(|| std::fs::read(&js).ok().and_then(|b| serde_json::from_slice(&b).ok())).flatten()?;
            if copy && !a.apart {
                return None;
            }
            if !a.even && a.width.max(a.height) < analyze::EDGE as u32 && crate::meta::may_be_jpg(Path::new(&f.rel)) {
                return None;
            }
            // oceny sprzed 0.5.2 nie mają obrazka do serii, a miniatura wystarczy, żeby go dorobić
            if a.look.is_empty() {
                a.look = alike::look(&std::fs::read(&th).unwrap_or_default());
                let _ = replace(&js, &serde_json::to_vec(&a).unwrap_or_default(), false);
            }
            Some(a)
        };
        let saved = || {
            let mut a = saved()?;
            if !a.lids {
                // gdy zdjęcia nie da się teraz odczytać, zostaje to, co było
                if a.faces > 0 {
                    a.closed = analyze::closed(&root.join(&f.rel), a.photo).unwrap_or(a.closed);
                }
                a.lids = true;
                let _ = replace(&js, &serde_json::to_vec(&a).unwrap_or_default(), false);
            }
            Some(a)
        };
        self.cached(self.key(root, f), saved, || {
            let a = analyze::analyze(&root.join(&f.rel), !self.has_view(root, f))?;
            if let Some(v) = &a.view {
                self.save_view(root, f, v);
            }
            replace(&th, &a.thumb, false).and_then(|()| replace(&js, &serde_json::to_vec(&a.info).unwrap_or_default(), false)).map_err(|e| e.to_string())?;
            Ok(a.info)
        })
    }
    /// Ocena zdjęcia nadpisanego poprawioną wersją. Podpis i obrazek zostają po starej, żeby nie wypadło ze swojej serii.
    pub fn corrected(&self, root: &Path, f: &FileRef, old: &Analysis) -> Result<Analysis, String> {
        let a = Analysis { sig: old.sig.clone(), look: old.look.clone(), ..self.analysis(root, f)? };
        replace(&self.key(root, f).with_extension("json"), &serde_json::to_vec(&a).unwrap_or_default(), false).map_err(|e| e.to_string())?;
        Ok(a)
    }
    /// Mały obraz do biblioteki, bez oceniania zdjęcia. Ocena zrobiona później zapisze go od nowa.
    pub fn small(&self, root: &Path, f: &FileRef) -> Result<Vec<u8>, String> {
        let path = self.thumb(root, f);
        self.cached(
            self.key(root, f),
            || std::fs::read(&path).ok().filter(|b| b.starts_with(&[0xFF, 0xD8])),
            || {
                let b = analyze::thumb(&root.join(&f.rel))?;
                let _ = replace(&path, &b, false);
                Ok(b)
            },
        )
    }
    /// Nazwa zdjęcia w pamięci podręcznej.
    pub fn stamp(&self, root: &Path, f: &FileRef) -> String {
        self.key(root, f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    /// Zdjęcia, które mają już ocenę.
    pub fn rated(&self) -> HashSet<String> {
        files(&self.cache()).filter_map(|(n, _)| n.strip_suffix(".json").map(str::to_string)).collect()
    }
    pub fn score(&self, stamp: &str) -> Option<f32> {
        std::fs::read(self.cache().join(stamp).with_extension("json")).ok().and_then(|b| serde_json::from_slice::<Analysis>(&b).ok()).map(|a| a.total)
    }
    /// Miniatura, ocena i poprawka idą za plikiem przeniesionym lub skopiowanym w inne miejsce.
    pub fn carry(&self, from: (&Path, u64), to: (&Path, u64), size: u64, copy: bool) {
        self.carry_edit(from, to, size, copy);
        if !copy {
            self.carry_steps(from, to, size);
            self.carry_origin(from.0, to.0);
        }
        let key = |(p, mtime): (&Path, u64)| self.key(Path::new(""), &FileRef { rel: p.to_string_lossy().into_owned(), size, mtime });
        let (old, new) = (key(from), key(to));
        // miniatura przed oceną, bo ocena bez miniatury i tak byłaby liczona od nowa
        for ext in ["jpg", "json", "view.jpg"] {
            let (a, b) = (old.with_extension(ext), new.with_extension(ext));
            let _ = if copy { if ext == "view.jpg" { continue } else { std::fs::copy(a, b).map(|_| ()) } } else { std::fs::rename(a, b) };
        }
    }
    pub fn last_root(&self) -> Option<PathBuf> {
        std::fs::read_to_string(self.dir.join("last.txt")).ok().map(PathBuf::from).filter(|p| p.is_dir())
    }
    pub fn set_last_root(&self, root: &Path) {
        // wygoda, nie dane: brak zapisu niczego nie psuje
        let _ = write(&self.dir.join("last.txt"), root.to_string_lossy().as_bytes());
    }
    /// Kopia oznaczeń i historii przed aktualizacją programu, w `backup/<wersja>`.
    pub fn backup(&self, version: &str) -> Result<PathBuf, String> {
        let to = self.dir.join("backup").join(version);
        let copy = || -> std::io::Result<()> {
            std::fs::create_dir_all(to.join("marks"))?;
            for (name, e) in files(&self.dir.join("marks")).filter(|(n, _)| n.ends_with(".json")) {
                std::fs::copy(e.path(), to.join("marks").join(name))?;
            }
            for file in ["history.json", "library.json", crate::edit::FILE].iter().filter(|f| self.dir.join(f).exists()) {
                std::fs::copy(self.dir.join(file), to.join(file))?;
            }
            Ok(())
        };
        copy().map(|()| to.clone()).map_err(|e| format!("Nie udało się zrobić kopii oznaczeń: {e}"))
    }
    /// To samo razem ze stylami, znakami, efektami i presetami, które wczytanie kopii danych mogłoby zastąpić.
    pub fn backup_all(&self, version: &str) -> Result<PathBuf, String> {
        let to = self.backup(version)?;
        let copy = || -> std::io::Result<()> {
            for (dir, ext) in [
                ("luts", crate::color::EXT),
                ("signs", crate::sign::EXT),
                ("cards", crate::card::EXT),
                ("effects", crate::preset::EFFECT),
                ("presets", crate::preset::PRESET),
            ] {
                std::fs::create_dir_all(to.join(dir))?;
                for path in crate::shelf::files(&self.dir.join(dir), ext).into_values() {
                    std::fs::copy(&path, to.join(dir).join(path.file_name().unwrap_or_default()))?;
                }
            }
            Ok(())
        };
        copy().map(|()| to.clone()).map_err(|e| format!("Nie udało się zrobić kopii stylów i znaków: {e}"))
    }
    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
    pub(crate) fn luts_dir(&self) -> PathBuf {
        self.dir.join("luts")
    }
    pub(crate) fn signs_dir(&self) -> PathBuf {
        self.dir.join("signs")
    }
    pub(crate) fn cards_dir(&self) -> PathBuf {
        self.dir.join("cards")
    }
    pub(crate) fn effects_dir(&self) -> PathBuf {
        self.dir.join("effects")
    }
    pub(crate) fn presets_dir(&self) -> PathBuf {
        self.dir.join("presets")
    }
    pub(crate) fn marks_dir(&self) -> PathBuf {
        self.dir.join("marks")
    }
    pub(crate) fn marks_path(&self, root: &Path) -> PathBuf {
        self.marks_dir().join(hash(&root.to_string_lossy().to_lowercase())).with_extension("json")
    }
    /// Oznaczenia według ścieżki pliku źródłowego.
    pub fn marks(&self, root: &Path) -> Result<Marks, String> {
        let path = self.marks_path(root);
        match std::fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).map_err(|e| format!("Nieprawidłowe oznaczenia w {}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Marks::new()),
            Err(e) => Err(format!("Nie udało się odczytać oznaczeń z {}: {e}", path.display())),
        }
    }
    pub fn mark_files(&self) -> MarkFiles {
        MarkFiles { names: files(&self.dir.join("marks")).map(|(n, _)| n).collect(), read: HashMap::new() }
    }
    fn mark_file(&self, base: &Path, seen: &mut MarkFiles) -> Result<Option<Arc<MarkFile>>, String> {
        let path = self.marks_path(base);
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !seen.names.contains(&name) {
            return Ok(None);
        }
        if let Some(f) = seen.read.get(&name) {
            return Ok(Some(f.clone()));
        }
        let changed = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let f = Arc::new(MarkFile { changed, marks: self.marks(base)?.into_iter().map(|(k, m)| (k.to_lowercase(), (k, m))).collect() });
        seen.read.insert(name, f.clone());
        Ok(Some(f))
    }
    /// Oznaczenia zdjęć z `root` bez względu na to, czy postawiono je po otwarciu tego katalogu,
    /// nadrzędnego czy podfolderu. Przy różnicy wygrywa później zmieniony plik.
    pub fn marks_in(&self, root: &Path, shots: &[Shot], seen: &mut MarkFiles) -> Result<Marks, String> {
        let mut found: Vec<(SystemTime, Marks)> = Vec::new();
        for base in root.ancestors() {
            let Some(f) = self.mark_file(base, seen)? else { continue };
            let sub = root.strip_prefix(base).unwrap_or(Path::new(""));
            let n = sub.components().count();
            let start = if n == 0 { String::new() } else { low(sub) + std::path::MAIN_SEPARATOR_STR };
            let inside = f.marks.range(start.clone()..).take_while(|(k, _)| k.starts_with(&start)).map(|(_, (rel, m))| {
                (
                    cut(rel, n),
                    match m {
                        SavedMark::Shot { mark, files } => SavedMark::Shot {
                            mark: *mark,
                            files: files
                                .iter()
                                .filter(|f| f.rel.to_lowercase().starts_with(&start))
                                .map(|f| FileRef { rel: cut(&f.rel, n), ..f.clone() })
                                .collect(),
                        },
                        old => old.clone(),
                    },
                )
            });
            found.push((f.changed, inside.collect()));
        }
        let dirs: std::collections::BTreeSet<&Path> =
            shots.iter().flat_map(Shot::files).flat_map(|f| Path::new(&f.rel).ancestors().skip(1)).filter(|d| !d.as_os_str().is_empty()).collect();
        for d in dirs {
            let Some(f) = self.mark_file(&root.join(d), seen)? else { continue };
            let full = |rel: &str| d.join(rel).to_string_lossy().into_owned();
            found.push((
                f.changed,
                f.marks
                    .values()
                    .map(|(rel, m)| {
                        (
                            full(rel),
                            match m {
                                SavedMark::Shot { mark, files } => {
                                    SavedMark::Shot { mark: *mark, files: files.iter().map(|f| FileRef { rel: full(&f.rel), ..f.clone() }).collect() }
                                }
                                old => old.clone(),
                            },
                        )
                    })
                    .collect(),
            ));
        }
        found.sort_by_key(|f| f.0);
        Ok(found.into_iter().flat_map(|f| f.1).collect())
    }
    /// Nowa treść plików oznaczeń obejmujących zmienione zdjęcia. Pliki dla `roots` powstaną, nawet gdy ich nie było.
    fn spread(&self, roots: &[&Path], skip: Option<&Path>, changes: &[(PathBuf, Option<Placed>)]) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
        let mut by: BTreeMap<PathBuf, (&Path, Marks)> = BTreeMap::new();
        for (path, change) in changes {
            for base in path.ancestors().skip(1).filter(|b| Some(*b) != skip) {
                let file = self.marks_path(base);
                if !by.contains_key(&file) {
                    if !file.exists() && !(change.is_some() && roots.contains(&base)) {
                        continue;
                    }
                    by.insert(file.clone(), (base, self.marks(base)?));
                }
                let Some((_, marks)) = by.get_mut(&file) else { continue };
                let rel = path.strip_prefix(base).unwrap_or(path).to_string_lossy().into_owned();
                match change {
                    Some(p) => marks.insert(rel, p.under(base)),
                    None => marks.remove(&rel),
                };
            }
        }
        by.into_iter().map(|(file, (_, m))| Ok((file, serde_json::to_vec(&m).map_err(|e| e.to_string())?))).collect()
    }
    /// Zapisuje wszystkie pliki albo żaden.
    pub(crate) fn commit(&self, files: Vec<(PathBuf, Vec<u8>)>) -> Result<(), String> {
        let mut done: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
        for (path, data) in files {
            let old = std::fs::read(&path).ok();
            if let Err(e) = write(&path, &data) {
                for (path, old) in done {
                    let _ = match old {
                        Some(b) => write(&path, &b),
                        None => std::fs::remove_file(&path),
                    };
                }
                return Err(format!("Nie udało się zapisać danych: {e}"));
            }
            done.push((path, old));
        }
        Ok(())
    }
    /// Zapisuje oznaczenia otwartego katalogu. Zmienione `keys` trafiają też tam, gdzie te same zdjęcia
    /// oznaczono po otwarciu innego katalogu, żeby biblioteka i selekcja zawsze pokazywały to samo.
    pub fn save_marks<'a>(&self, root: &Path, m: &Marks, keys: impl IntoIterator<Item = &'a String>) -> Result<(), String> {
        let changes: Vec<_> = keys
            .into_iter()
            .map(|k| {
                (
                    root.join(k),
                    m.get(k).and_then(|s| match s {
                        SavedMark::Shot { mark, files } => {
                            Some(Placed { mark: *mark, files: files.iter().map(|f| (root.join(&f.rel), f.size, f.mtime)).collect() })
                        }
                        SavedMark::Legacy(_) => None,
                    }),
                )
            })
            .collect();
        let mut files = self.spread(&[], Some(root), &changes)?;
        files.push((self.marks_path(root), serde_json::to_vec(m).map_err(|e| e.to_string())?));
        self.commit(files)
    }
    /// Zmienia oznaczenia pojedynczych zdjęć według pełnych ścieżek. `root` to sesja, do której trafiają nowe.
    pub fn place_marks(&self, root: &Path, changes: &[(PathBuf, Option<Placed>)]) -> Result<(), String> {
        self.commit(self.spread(&[root], None, changes)?)
    }
    /// Zapisuje kopię danych zrobioną przed wczytaniem innej, w `backup`.
    pub fn keep_backup(&self, name: &str, data: &[u8]) -> Result<PathBuf, String> {
        let to = self.dir.join("backup");
        std::fs::create_dir_all(&to)
            .and_then(|()| write(&to.join(name), data))
            .map(|()| to.join(name))
            .map_err(|e| format!("Nie udało się zachować obecnych danych: {e}"))
    }
    /// Zapisuje plik z danymi biblioteki obok oznaczeń.
    pub fn save_file<T: Serialize>(&self, name: &str, value: &T, safe: bool) -> Result<(), String> {
        let data = serde_json::to_vec(value).map_err(|e| e.to_string())?;
        replace(&self.dir.join(name), &data, safe).map_err(|e| format!("Nie udało się zapisać {name}: {e}"))
    }
    /// `None`, gdy pliku nie ma. Uszkodzony to błąd, żeby nikt nie zastąpił go pustym.
    pub fn read_file<T: serde::de::DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        match std::fs::read(self.dir.join(name)) {
            Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|e| format!("Uszkodzony plik {name}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Nie udało się odczytać {name}: {e}")),
        }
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
    use crate::{
        meta::Meta,
        scan::{Found, pair},
    };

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
        st.save_marks(root, &marks, []).unwrap();
        st.change_history(|h| {
            h.insert("a".into(), Fate::Edit);
        })
        .unwrap();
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
    fn marks_are_the_same_from_every_folder() {
        let dir = std::env::temp_dir().join(format!("photoselector-marks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let st = Store::new(dir.clone()).unwrap();
        // ta sama para widziana z katalogu nadrzędnego i z samej sesji
        let shots = |at: &str| {
            pair(
                ["JPG", "RAW"]
                    .map(|d| {
                        let rel = format!("{at}{d}\\1.{}", if d == "JPG" { "jpg" } else { "raf" });
                        Found {
                            path: Path::new("C:\\x").join(&rel),
                            file: FileRef { rel, size: 2, mtime: 3 },
                            meta: Meta { camera: "X".into(), time: Some(5), ..Default::default() },
                        }
                    })
                    .into(),
            )
        };
        let (top, session) = (Path::new("C:\\Zdjęcia"), Path::new("C:\\Zdjęcia\\Las"));
        let (wide, own) = (shots("Las\\"), shots(""));
        let get = |root: &Path, s: &[Shot]| {
            let mut m = st.marks_in(root, s, &mut st.mark_files()).unwrap();
            resolve(s, &mut m, &History::new()).marks.into_values().next()
        };
        let set = |root: &Path, s: &[Shot], mark: Option<Mark>| {
            let mut m = st.marks_in(root, s, &mut st.mark_files()).unwrap();
            let key = s[0].source().rel.clone();
            match mark {
                Some(v) => m.insert(key.clone(), SavedMark::new(&s[0], v)),
                None => m.remove(&key),
            };
            st.save_marks(root, &m, [&key]).unwrap();
        };
        set(top, &wide, Some(Mark::Drop));
        assert_eq!((get(top, &wide), get(session, &own)), (Some(Mark::Drop), Some(Mark::Drop)));
        set(session, &own, Some(Mark::Keep));
        assert_eq!((get(top, &wide), get(session, &own)), (Some(Mark::Keep), Some(Mark::Keep)));
        set(top, &wide, Some(Mark::Edit));
        assert_eq!((get(top, &wide), get(session, &own)), (Some(Mark::Edit), Some(Mark::Edit)));
        set(session, &own, None);
        assert_eq!((get(top, &wide), get(session, &own)), (None, None));
        // przeniesienie do innego folderu
        set(top, &wide, Some(Mark::Keep));
        let new = Path::new("C:\\Zdjęcia\\Nowy");
        st.place_marks(
            new,
            &[
                (session.join("JPG\\1.jpg"), None),
                (new.join("1.jpg"), Some(Placed { mark: Mark::Keep, files: vec![(new.join("1.jpg"), 2, 3), (new.join("1.raf"), 2, 3)] })),
            ],
        )
        .unwrap();
        assert_eq!(get(session, &own), None);
        let moved = pair(
            ["jpg", "raf"]
                .map(|e| Found {
                    path: format!("1.{e}").into(),
                    file: FileRef { rel: format!("1.{e}"), size: 2, mtime: 3 },
                    meta: Meta { camera: "X".into(), time: Some(5), ..Default::default() },
                })
                .into(),
        );
        assert_eq!(get(new, &moved), Some(Mark::Keep));
        // uszkodzonego pliku nie nadpisujemy
        std::fs::write(st.marks_path(top), "{").unwrap();
        assert!(st.marks_in(session, &own, &mut st.mark_files()).is_err());
        assert!(st.save_marks(session, &Marks::new(), [&own[0].source().rel]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn history_follows_a_shot_to_another_folder() {
        let dir = std::env::temp_dir().join(format!("photoselector-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone()).unwrap();
        let shot = |rel: &str, subsec, camera: &str| {
            pair(vec![Found {
                path: rel.into(),
                file: FileRef { rel: rel.into(), size: 2, mtime: 3 },
                meta: Meta { camera: camera.into(), time: Some(5), subsec, ..Default::default() },
            }])
            .pop()
            .unwrap()
        };
        let jpg = shot("karta/DSCF1.JPG", 20, "X");
        store
            .change_history(|h| {
                h.insert(jpg.identity().unwrap(), Fate::Gone);
            })
            .unwrap();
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
