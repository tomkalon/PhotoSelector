//! Biblioteka w oknie: lista sesji i zdjęć, odświeżanie w tle oraz przenoszenie do innych folderów.
use crate::{App, Shared, log, originals, shell};
use photoselector_core::{
    backup::{INDEX, LOST, SAVED, SCORES, Scores},
    kept,
    library::{self, Index, Progress, Saved},
    lock, meta,
    moves::{self, Lost, Shots},
    scan::{self, FileRef, Shot},
    store::{self, Fate, Mark, Placed},
    transfer::{self, Put},
    trashing,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub mod spare;

/// Tyle zaginionych ujęć pamiętamy. Większość to zdjęcia po prostu usunięte.
const LOST_LIMIT: usize = 20_000;
/// Co tyle ujęć zapisujemy oznaczenia przeniesionych zdjęć.
const FLUSH: usize = 20;

pub struct Library {
    /// Błąd odczytu zostaje tutaj, żeby uszkodzonego pliku nie zastąpić pustym.
    saved: Mutex<Result<Saved, String>>,
    index: Mutex<Index>,
    /// Oceny zdjęć ocenionych już w selekcji, według nazwy w pamięci podręcznej.
    scores: Mutex<BTreeMap<String, f32>>,
    offline: Mutex<HashSet<PathBuf>>,
    /// Te z niedostępnych folderów, których nie ma, choć ich dysk jest podłączony.
    gone: Mutex<HashSet<PathBuf>>,
    /// Oznaczone i ulubione zdjęcia, których nie ma na dawnym miejscu.
    lost: Mutex<Vec<Lost>>,
    offer: Mutex<Option<Offer>>,
    view: Mutex<Arc<View>>,
    rev: AtomicU64,
    building: Mutex<()>,
    refreshing: AtomicBool,
    again: AtomicBool,
    progress: Mutex<Option<Arc<Progress>>>,
    ids: Mutex<HashMap<String, u32>>,
    job: Mutex<Option<Job>>,
    /// Miejsca spoza biblioteki wskazane w oknie Windows, od ostatniego. `None`: jeszcze nie odczytane z dysku.
    spots: Mutex<Option<Vec<PathBuf>>>,
    stop: AtomicBool,
    /// Ostatnio wyrzucone z biblioteki, do przywrócenia.
    binned: Mutex<Option<Binned>>,
    /// Oryginały z okna „Usuń oryginały”, także ukryte, pod numerami dla miniatur.
    hidden: Mutex<HashMap<u32, (PathBuf, FileRef)>>,
}

#[derive(Default)]
struct View {
    sessions: Vec<Shown>,
    spots: HashMap<u32, (usize, usize)>,
    data: Data,
}

struct Shown {
    id: u32,
    root: PathBuf,
    shots: Vec<Shot>,
    marks: BTreeMap<String, Mark>,
}

#[derive(Serialize)]
struct PlaceRow {
    path: PathBuf,
    offline: bool,
    gone: bool,
}

#[derive(Serialize)]
struct SessionRow {
    id: u32,
    root: PathBuf,
    place: usize,
    star: bool,
    /// Kiedy ostatnio otwarto ją do selekcji, zero: nigdy.
    opened: u64,
    /// Zdjęcie wybrane na okładkę. Bez niego okładkę dobiera interfejs.
    chosen: Option<u32>,
}

/// numer, nazwa, sesja, czas, proporcje, aparat, obiektyw, oznaczenie, ulubione, ocena, bajty, rodzaje plików, bajty RAW-a, który ma JPG,
/// znacznik zapisanych ustawień albo zero
type Row = (u32, String, usize, i64, f32, usize, usize, Option<Mark>, bool, Option<u8>, u64, u8, u64, u32, bool);

#[derive(Default, Serialize)]
struct Data {
    places: Vec<PlaceRow>,
    /// Katalog główny, w którym domyślnie powstają nowe sesje.
    main: Option<PathBuf>,
    sessions: Vec<SessionRow>,
    cams: Vec<String>,
    lenses: Vec<String>,
    shots: Vec<Row>,
    errors: Vec<String>,
}

/// Przeniesione lub skopiowane ujęcie, potrzebne do cofnięcia.
struct Step {
    root: PathBuf,
    puts: Vec<Put>,
    mark: Option<Mark>,
    old: Vec<PathBuf>,
}

#[derive(Clone, Default, Serialize)]
struct JobRow {
    name: String,
    #[serde(rename = "move")]
    moves: bool,
    undo: bool,
    done: usize,
    total: usize,
    ended: bool,
    stopped: bool,
    failed: usize,
    error: Option<String>,
    /// Sesja, do której trafiły zdjęcia.
    to: Option<u32>,
    can_undo: bool,
}

struct Job {
    row: JobRow,
    target: PathBuf,
    /// Folder powstał przy tej okazji, więc po cofnięciu pusty znika.
    created: bool,
    steps: Vec<Step>,
}

struct Binned {
    items: trashing::Items,
    /// Do Kosza poszły same RAW-y, a ich JPG zostały.
    raws: bool,
    /// Sesja i pliki ujęcia, najpierw ten, przy którym zapisano oznaczenie.
    shots: Vec<(PathBuf, Vec<PathBuf>)>,
    /// Ujęcia zapisane w historii jako usunięte JPG.
    gone: Vec<String>,
}

/// Zdjęcia przeniesione poza programem, które się odnalazły. Bez zgody użytkownika nic z nimi nie robimy.
#[derive(Clone, Default, PartialEq, Serialize)]
struct Offer {
    shots: usize,
    /// Z sesji, do sesji, ile ujęć.
    rows: Vec<(PathBuf, PathBuf, usize)>,
    /// Ujęcia, które mają kilka takich samych plików w różnych miejscach.
    unclear: usize,
    /// Foldery biblioteki, których już nie ma, a ich zdjęcia są gdzie indziej.
    places: Vec<PathBuf>,
}

#[derive(Serialize)]
pub struct Answer {
    rev: u64,
    /// Część adresu obrazów. Inna w każdym uruchomieniu, żeby przeglądarka nie pokazała starego obrazu pod tym samym numerem.
    stamp: u64,
    data: Option<serde_json::Value>,
    scan: Option<(usize, usize)>,
    refreshing: bool,
    job: Option<JobRow>,
    moved: Option<Offer>,
    /// Czy da się przywrócić ostatnio wyrzucone.
    restorable: bool,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Library {
    pub fn new(app: &store::Store) -> Self {
        let saved = app.read_file::<Saved>(SAVED).map(|s| {
            s.unwrap_or_else(|| {
                // pierwsze uruchomienie z biblioteką: zaczynamy od folderu, na którym skończono
                let mut s = Saved::default();
                if let Some(p) = app.last_root() {
                    s.add(&p);
                    s.opened(&p, now());
                }
                s
            })
        });
        if let Err(e) = &saved {
            log::write("BŁĄD", &format!("biblioteka: {e}"));
        }
        let scores = app.read_file::<Scores>(SCORES).ok().flatten().filter(|s| s.0 == store::VERSION).map(|s| s.1).unwrap_or_default();
        Self {
            saved: Mutex::new(saved),
            index: Mutex::new(app.read_file(INDEX).ok().flatten().unwrap_or_default()),
            scores: Mutex::new(scores),
            offline: Mutex::default(),
            spots: Mutex::default(),
            gone: Mutex::default(),
            lost: Mutex::new(
                app.read_file(LOST)
                    .unwrap_or_else(|e| {
                        log::write("BŁĄD", &e);
                        None
                    })
                    .unwrap_or_default(),
            ),
            offer: Mutex::default(),
            view: Mutex::default(),
            rev: AtomicU64::new(0),
            building: Mutex::new(()),
            refreshing: AtomicBool::new(false),
            again: AtomicBool::new(false),
            progress: Mutex::default(),
            ids: Mutex::default(),
            job: Mutex::new(None),
            stop: AtomicBool::new(false),
            binned: Mutex::default(),
            hidden: Mutex::default(),
        }
    }
    /// Ten sam numer dla tego samego pliku, dopóki program działa.
    fn id(&self, key: String) -> u32 {
        let mut ids = lock(&self.ids);
        let next = ids.len() as u32 + 1;
        *ids.entry(key).or_insert(next)
    }
    fn session_id(&self, root: &Path) -> u32 {
        self.id(format!("s|{}", library::low(root)))
    }
    /// Numer pliku zdjęcia: ten sam, dopóki plik się nie zmieni.
    pub fn number(&self, root: &Path, f: &FileRef) -> u32 {
        self.id(format!("{}|{}|{}", library::low(&root.join(&f.rel)), f.size, f.mtime))
    }
    /// Plik do pokazania pod adresem z numerem zdjęcia.
    pub fn file(&self, id: u32) -> Option<(PathBuf, FileRef)> {
        let v = lock(&self.view).clone();
        let Some(&(s, i)) = v.spots.get(&id) else { return lock(&self.hidden).get(&id).cloned() };
        Some((v.sessions[s].root.clone(), v.sessions[s].shots[i].source().clone()))
    }
    /// Pliki sesji `root` o tej nazwie, bez względu na podfolder.
    pub fn named(&self, root: &Path, name: &str) -> Vec<(PathBuf, FileRef)> {
        let v = lock(&self.view).clone();
        let mine = v.sessions.iter().filter(|s| s.root == root).flat_map(|s| s.shots.iter());
        mine.map(Shot::source)
            .filter(|f| Path::new(&f.rel).file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)))
            .map(|f| (root.to_path_buf(), f.clone()))
            .collect()
    }
    /// Numer zdjęcia spod ścieżki. Pliku, którego nie ma na liście, na przykład ukrytego oryginału, też da się użyć.
    pub fn reach(&self, path: &Path) -> Option<u32> {
        let v = lock(&self.view).clone();
        for s in v.sessions.iter().filter(|s| path.starts_with(&s.root)) {
            if let Some(f) = s.shots.iter().map(Shot::source).find(|f| s.root.join(&f.rel) == path) {
                return Some(self.number(&s.root, f));
            }
        }
        let (size, mtime) = scan::stat(path).ok()?;
        let (root, file) = (path.parent()?.to_path_buf(), FileRef { rel: path.file_name()?.to_string_lossy().into_owned(), size, mtime });
        let id = self.number(&root, &file);
        lock(&self.hidden).insert(id, (root, file));
        Some(id)
    }
    pub fn saved(&self) -> Result<Saved, String> {
        lock(&self.saved).clone()
    }
    /// Podmienia dane na dysku przez `replace` i wczytuje je od nowa. W tym czasie nic innego ich nie zapisuje.
    pub fn reload<T>(&self, app: &App, replace: impl FnOnce(&Result<Saved, String>) -> Result<T, String>) -> Result<T, String> {
        struct Quiet<'a>(&'a AtomicBool);
        impl Drop for Quiet<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        // odświeżanie zapisuje listę plików, więc czekamy na jego koniec i nie dajemy zacząć następnego
        let started = std::time::Instant::now();
        while self.refreshing.swap(true, Ordering::SeqCst) {
            if started.elapsed().as_secs() > 60 {
                return Err("Biblioteka właśnie się odświeża. Spróbuj jeszcze raz za chwilę.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _quiet = Quiet(&self.refreshing);
        let mut job = lock(&self.job);
        if job.as_ref().is_some_and(|j| !j.row.ended) {
            return Err("Poczekaj, aż skończy się przenoszenie zdjęć.".into());
        }
        let mut saved = lock(&self.saved);
        let done = replace(&saved)?;
        let new = Self::new(&app.store);
        *saved = lock(&new.saved).clone();
        *lock(&self.index) = std::mem::take(&mut *lock(&new.index));
        *lock(&self.scores) = std::mem::take(&mut *lock(&new.scores));
        *lock(&self.lost) = std::mem::take(&mut *lock(&new.lost));
        lock(&self.offline).clear();
        lock(&self.gone).clear();
        // cofanie dotyczy danych, których już nie ma
        *job = None;
        *lock(&self.offer) = None;
        *lock(&self.binned) = None;
        Ok(done)
    }
    fn change(&self, app: &App, f: impl FnOnce(&mut Saved)) -> Result<(), String> {
        let mut saved = lock(&self.saved);
        let old = saved.as_ref().map_err(Clone::clone)?;
        let mut new = old.clone();
        f(&mut new);
        if new != *old {
            app.store.save_file(SAVED, &new, true)?;
            *saved = Ok(new);
        }
        Ok(())
    }
    pub fn opened(&self, app: &App, root: &Path) {
        if let Err(e) = self.change(app, |s| s.opened(root, now())) {
            log::write("BŁĄD", &e);
        }
    }
    /// Czy trwa przenoszenie lub kopiowanie.
    pub fn working(&self) -> bool {
        lock(&self.job).as_ref().is_some_and(|j| !j.row.ended)
    }
    /// Kończy po bieżącym ujęciu, żeby zamknięcie okna nie rozdzieliło pary.
    pub fn finish(&self) {
        self.stop.store(true, Ordering::SeqCst);
        while self.working() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// Składa listę dla interfejsu z tego, co już wiadomo. Nie dotyka folderów ze zdjęciami.
    pub fn build(&self, app: &App) {
        let _one = lock(&self.building);
        let (saved, mut errors) = match &*lock(&self.saved) {
            Ok(s) => (s.clone(), vec![]),
            Err(e) => (Saved::default(), vec![e.clone()]),
        };
        let history = app.store.history().unwrap_or_else(|e| {
            errors.push(e);
            Default::default()
        });
        let parts: Vec<_> = {
            let index = lock(&self.index);
            saved.places.iter().map(|p| library::sessions(p, index.get(p).map_or(&[], Vec::as_slice))).collect()
        };
        let (offline, gone, scores) = (lock(&self.offline).clone(), lock(&self.gone).clone(), lock(&self.scores).clone());
        let opened: HashMap<String, u64> = saved.recent.iter().map(|(p, t)| (library::low(p), *t)).collect();
        let mut names: [HashMap<String, usize>; 2] = Default::default();
        let mut number = |kind: usize, name: &str| {
            let n = names[kind].len();
            *names[kind].entry(name.to_string()).or_insert(n)
        };
        let mut marks = app.store.mark_files();
        let edited = app.store.edits().is_ok_and(|e| !e.is_empty());
        let mut v = View::default();
        for (place, sessions) in parts.into_iter().enumerate() {
            v.data.places.push(PlaceRow {
                path: saved.places[place].clone(),
                offline: offline.contains(&saved.places[place]),
                gone: gone.contains(&saved.places[place]),
            });
            for s in sessions {
                let mut known = app.store.marks_in(&s.root, &s.shots, &mut marks).unwrap_or_else(|e| {
                    if !errors.contains(&e) {
                        errors.push(e);
                    }
                    Default::default()
                });
                let known = store::resolve(&s.shots, &mut known, &history).marks;
                let at = v.sessions.len();
                let (cover, mut chosen) = (saved.covers.get(&library::low(&s.root)), None);
                for shot in &s.shots {
                    let f = shot.source();
                    let id = self.number(&s.root, f);
                    v.spots.insert(id, (at, shot.id));
                    if chosen.is_none() && cover.is_some_and(|c| *c == library::heart(&s.root, shot)) {
                        chosen = Some(id);
                    }
                    let kinds = shot.files().fold(0, |k, f| {
                        k | match photoselector_core::meta::ext(Path::new(&f.rel)).as_str() {
                            "raf" => 2,
                            "nef" => 4,
                            "arw" => 8,
                            _ => 1,
                        }
                    });
                    // zdjęcie z zapisanymi ustawieniami wygląda tu tak samo jak w selekcji
                    let edit = if edited { app.store.edit(&s.root, f).filter(|e| e.valid() && !e.is_none()) } else { None };
                    // poprawka kopii dotyczy jej oryginału, a bez niego widać samą kopię
                    let wide = edit.as_ref().filter(|e| e.origin).map(|_| app.wide(&s.root, f));
                    let edit = if wide == Some(None) { None } else { edit };
                    let ratio = wide.flatten().map_or_else(|| shot.ratio.unwrap_or(1.5), |[w, h]| w as f32 / h as f32);
                    let shape = edit.as_ref().map_or(ratio, |e| e.effects.shape(ratio * e.crop.map_or(1.0, |c| c.w / c.h)));
                    v.data.shots.push((
                        id,
                        shot.name.clone(),
                        at,
                        shot.time.unwrap_or(f.mtime as i64 / 1000),
                        shape.clamp(0.3, 4.0),
                        number(0, &shot.camera),
                        number(1, &shot.lens),
                        known.get(&f.rel).copied(),
                        saved.photos.contains(&library::heart(&s.root, shot)),
                        scores.get(&app.store.stamp(&s.root, f)).map(|v| v.round() as u8),
                        shot.files().map(|f| f.size).sum(),
                        kinds,
                        shot.raw.as_ref().filter(|_| shot.jpg.is_some()).map_or(0, |f| f.size),
                        edit.map_or(0, |e| e.stamp()),
                        shot.collage,
                    ));
                }
                let (id, low) = (self.session_id(&s.root), library::low(&s.root));
                v.data.sessions.push(SessionRow {
                    id,
                    root: s.root.clone(),
                    place,
                    star: saved.sessions.contains(&low),
                    opened: opened.get(&low).copied().unwrap_or(0),
                    chosen,
                });
                v.sessions.push(Shown { id, root: s.root, shots: s.shots, marks: known });
            }
        }
        let [cams, lenses] = names.map(|m| {
            let mut list: Vec<_> = m.into_iter().collect();
            list.sort_by_key(|x| x.1);
            list.into_iter().map(|x| x.0).collect()
        });
        (v.data.cams, v.data.lenses, v.data.errors, v.data.main) = (cams, lenses, errors, saved.main);
        *lock(&self.view) = Arc::new(v);
        self.rev.fetch_add(1, Ordering::SeqCst);
    }

    /// Zdjęcia według sesji: folder, wszystkie ujęcia sesji i miejsca wybranych.
    pub fn spots(&self, ids: &[u32]) -> Vec<(PathBuf, Vec<Shot>, HashSet<usize>)> {
        let v = lock(&self.view).clone();
        let mut by: BTreeMap<usize, HashSet<usize>> = BTreeMap::new();
        for &(s, i) in ids.iter().filter_map(|id| v.spots.get(id)) {
            by.entry(s).or_default().insert(i);
        }
        by.into_iter().map(|(s, going)| (v.sessions[s].root.clone(), v.sessions[s].shots.clone(), going)).collect()
    }
    /// Dopisuje oceny zdjęć, które oceniono od ostatniego razu.
    fn rate(&self, app: &App) -> bool {
        let rated = app.store.rated();
        let v = lock(&self.view).clone();
        let known = lock(&self.scores).clone();
        let new: Vec<(String, f32)> = v
            .sessions
            .iter()
            .flat_map(|s| s.shots.iter().map(|x| app.store.stamp(&s.root, x.source())))
            .filter(|k| rated.contains(k) && !known.contains_key(k))
            .filter_map(|k| app.store.score(&k).map(|s| (k, s)))
            .collect();
        if new.is_empty() {
            return false;
        }
        let mut scores = lock(&self.scores);
        scores.extend(new);
        let _ = app.store.save_file(SCORES, &(store::VERSION, &*scores), false);
        true
    }

    fn scan(&self, app: &App) {
        let places = lock(&self.saved).as_ref().map(|s| s.places.clone()).unwrap_or_default();
        let wanted = |p: &PathBuf| lock(&self.saved).as_ref().is_ok_and(|s| s.places.contains(p));
        // zdjęcia przenoszone właśnie przez program nie są zaginione
        let busy = self.working();
        let before = lock(&self.index).clone();
        let mut changed = {
            let mut index = lock(&self.index);
            let n = index.len();
            index.retain(|p, _| places.contains(p));
            n != index.len()
        };
        let progress = Arc::new(Progress::default());
        *lock(&self.progress) = Some(progress.clone());
        for p in &places {
            let _task = log::task(format!("odświeżanie biblioteki {}", p.display()));
            let old = lock(&self.index).get(p).cloned().unwrap_or_default();
            let new = library::refresh(p, &old, &progress, |part| {
                // przy pierwszym wczytywaniu pokazujemy to, co już jest
                if old.is_empty() && wanted(p) {
                    lock(&self.index).insert(p.clone(), part.to_vec());
                    self.build(app);
                }
                wanted(p)
            });
            let away = new.is_none() && wanted(p);
            changed |= if away { lock(&self.offline).insert(p.clone()) } else { lock(&self.offline).remove(p) };
            changed |= if away && moves::vanished(p) { lock(&self.gone).insert(p.clone()) } else { lock(&self.gone).remove(p) };
            if let Some(new) = new
                && new != old
                && wanted(p)
            {
                changed = true;
                lock(&self.index).insert(p.clone(), new);
            }
        }
        *lock(&self.progress) = None;
        if changed && !busy && !self.working() {
            self.miss(app, &before);
        }
        if changed || self.rev.load(Ordering::SeqCst) == 0 {
            if let Err(e) = app.store.save_file(INDEX, &*lock(&self.index), false) {
                log::write("BŁĄD", &e);
            }
            self.build(app);
        }
        if self.rate(app) {
            self.build(app);
        }
        self.propose();
    }

    /// Porównuje listę plików sprzed odświeżenia z nową i zapamiętuje, co zniknęło ze swojego miejsca.
    fn miss(&self, app: &App, before: &Index) {
        let after = lock(&self.index).clone();
        let offline = lock(&self.offline).clone();
        let gone_place = |p: &PathBuf| offline.contains(p) && moves::vanished(p);
        let split = |index: &Index, keep: &dyn Fn(&PathBuf) -> bool| -> Vec<library::Session> {
            index.iter().filter(|(p, _)| keep(p)).flat_map(|(p, f)| library::sessions(p, f)).collect()
        };
        // folder usunięty z biblioteki albo na odłączonym dysku niczego nie zgubił
        let old = split(before, &|p| after.contains_key(p) && (!offline.contains(p) || gone_place(p)));
        let new = split(&after, &|p| !offline.contains(p));
        let (old, new) = (Shots::new(old.iter().map(|s| (s.root.as_path(), &s.shots[..]))), Shots::new(new.iter().map(|s| (s.root.as_path(), &s.shots[..]))));
        let gone = old.missing_in(&new);
        let (saved, history) = (lock(&self.saved).as_ref().cloned().unwrap_or_default(), app.store.history().unwrap_or_default());
        let mut marks = app.store.mark_files();
        let mut known: HashMap<&Path, BTreeMap<String, Mark>> = HashMap::new();
        let still: HashSet<&Path> = new.roots().collect();
        let mut lost = lock(&self.lost);
        // zdjęcie wróciło na miejsce, na przykład po cofnięciu w Eksploratorze
        lost.retain(|l| !l.files.iter().any(|f| new.has(&f.0)));
        let mut have: HashSet<String> = lost.iter().map(|l| library::low(&l.files[0].0)).collect();
        let mut led: HashMap<PathBuf, PathBuf> = HashMap::new();
        for at in gone {
            let (root, shot) = old.at(at);
            let marks = known.entry(root).or_insert_with(|| {
                let shots = old.session(at);
                let mut m = app.store.marks_in(root, shots, &mut marks).unwrap_or_default();
                store::resolve(shots, &mut m, &history).marks
            });
            let heart = library::heart(root, shot);
            let l = Lost {
                session: root.to_path_buf(),
                files: moves::files(root, shot),
                mark: marks.get(&shot.source().rel).copied(),
                heart: heart.starts_with('|') && saved.photos.contains(&heart),
                star: (saved.sessions.contains(&library::low(root)) || saved.covers.contains_key(&library::low(root))) && !still.contains(root),
                copies: old.copies(at),
            };
            // miniatury i oceny to tylko pamięć podręczna, więc idą za zdjęciem bez pytania
            if let [to] = new.find(&l)[..] {
                let (root, shot) = new.at(to);
                led.insert(old.source(at), new.source(to));
                for ((from, size, mtime), f) in l.files.iter().zip(shot.files()) {
                    app.store.carry((from, *mtime), (&root.join(&f.rel), f.mtime), *size, false);
                }
            }
            if (l.mark.is_some() || l.heart || l.star) && have.insert(library::low(&l.files[0].0)) {
                lost.push(l);
            }
        }
        // kopia, która sama zmieniła folder, nadal jest tylko kopią
        for l in lost.iter_mut() {
            let more: Vec<_> = l.copies.iter().filter_map(|c| led.get(c)).filter(|c| !l.copies.contains(c)).cloned().collect();
            l.copies.extend(more);
        }
        let extra = lost.len().saturating_sub(LOST_LIMIT);
        lost.drain(..extra);
        if let Err(e) = app.store.save_file(LOST, &*lost, true) {
            log::write("BŁĄD", &e);
        }
    }

    /// Dopasowuje zaginione zdjęcia do tych, które są teraz na dysku.
    fn matched(&self, v: &View) -> (Vec<(Lost, PathBuf, Shot)>, usize) {
        let lost = lock(&self.lost);
        if lost.is_empty() {
            return (vec![], 0);
        }
        let online: Vec<&Shown> = v.sessions.iter().zip(&v.data.sessions).filter(|(_, r)| !v.data.places[r.place].offline).map(|x| x.0).collect();
        let now = Shots::new(online.iter().map(|s| (s.root.as_path(), &s.shots[..])));
        let (mut found, mut unclear) = (vec![], 0);
        for l in lost.iter().filter(|l| !l.files.iter().any(|f| now.has(&f.0))) {
            let all = now.find(l);
            // zdjęcie z nową decyzją jest już załatwione, chyba że chodzi o serduszko
            let open: Vec<_> = all.iter().filter(|at| l.heart || l.star || !online[at.0].marks.contains_key(&now.at(**at).1.source().rel)).collect();
            match (all.len(), &open[..]) {
                (1, [at]) => {
                    let (root, shot) = now.at(**at);
                    found.push((l.clone(), root.to_path_buf(), shot.clone()));
                }
                (0 | 1, _) => {}
                _ => unclear += 1,
            }
        }
        (found, unclear)
    }

    fn propose(&self) {
        let v = lock(&self.view).clone();
        let (found, unclear) = self.matched(&v);
        let mut rows: BTreeMap<(PathBuf, PathBuf), usize> = BTreeMap::new();
        for (l, to, _) in &found {
            *rows.entry((l.session.clone(), to.clone())).or_default() += 1;
        }
        let places = if found.is_empty() {
            vec![]
        } else {
            v.data
                .places
                .iter()
                .filter(|p| p.offline && moves::vanished(&p.path) && found.iter().any(|(l, ..)| l.session.starts_with(&p.path)))
                .map(|p| p.path.clone())
                .collect()
        };
        let offer = (!found.is_empty()).then(|| Offer { shots: found.len(), rows: rows.into_iter().map(|((a, b), n)| (a, b, n)).collect(), unclear, places });
        let mut old = lock(&self.offer);
        if *old != offer {
            if let Some(o) = &offer {
                log::write("BIBLIOTEKA", &format!("poza programem przeniesiono ujęć: {}, niejasnych: {}", o.shots, o.unclear));
                for (from, to, n) in o.rows.iter().take(50) {
                    log::write("BIBLIOTEKA", &format!("  {} -> {}, ujęć {n}", from.display(), to.display()));
                }
            }
            *old = offer;
        }
    }

    /// Przypisuje zapisane oznaczenia i ulubione zdjęciom w nowych miejscach. Samych zdjęć nie dotyka.
    fn adopt(&self, app: &App) -> Result<usize, String> {
        let v = lock(&self.view).clone();
        let (found, _) = self.matched(&v);
        let places = lock(&self.offer).as_ref().map(|o| o.places.clone()).unwrap_or_default();
        // od pokazania pytania coś mogło się znowu zmienić
        let found: Vec<_> = found
            .into_iter()
            .filter(|(l, root, shot)| {
                l.files.iter().all(|f| !f.0.exists()) && shot.files().all(|f| scan::stat(&root.join(&f.rel)).is_ok_and(|s| s == (f.size, f.mtime)))
            })
            .collect();
        if found.is_empty() {
            return Err("Tych zdjęć nie ma już w tym miejscu. Odśwież bibliotekę i spróbuj jeszcze raz.".into());
        }
        app.store.backup("przed-zmiana-folderow")?;
        let mut by: BTreeMap<&PathBuf, Changes> = BTreeMap::new();
        for (l, root, shot) in &found {
            let taken = v.sessions.iter().find(|s| s.root == *root).is_some_and(|s| s.marks.contains_key(&shot.source().rel));
            if let Some(mark) = l.mark.filter(|_| !taken) {
                let c = by.entry(root).or_default();
                c.push((l.files[0].0.clone(), None));
                c.push((root.join(&shot.source().rel), Some(Placed::new(root, shot, mark))));
            }
        }
        for (root, changes) in &by {
            app.store.place_marks(root, changes)?;
        }
        // sesja jest teraz tam, dokąd trafiła większość jej zdjęć
        let mut votes: BTreeMap<&PathBuf, BTreeMap<&PathBuf, usize>> = BTreeMap::new();
        for (l, to, _) in &found {
            *votes.entry(&l.session).or_default().entry(to).or_default() += 1;
        }
        let still: HashSet<String> =
            v.sessions.iter().zip(&v.data.sessions).filter(|(_, r)| !v.data.places[r.place].offline).map(|(s, _)| library::low(&s.root)).collect();
        self.change(app, |s| {
            for (l, root, shot) in found.iter().filter(|f| f.0.heart) {
                s.photos.remove(&format!("|{}", library::low(&l.files[0].0)));
                s.photos.insert(library::heart(root, shot));
            }
            for (from, to) in votes.iter().filter(|(f, _)| !still.contains(&library::low(f))).filter_map(|(f, t)| Some((*f, *t.iter().max_by_key(|x| x.1)?.0)))
            {
                if s.sessions.remove(&library::low(from)) {
                    s.sessions.insert(library::low(to));
                }
                if let Some(key) = s.covers.remove(&library::low(from)) {
                    // zdjęcie bez daty było zapamiętane po ścieżce, więc dostaje nową
                    let key = found
                        .iter()
                        .find(|(l, ..)| key == format!("|{}", library::low(&l.files[0].0)))
                        .map_or(key, |(_, root, shot)| library::heart(root, shot));
                    s.covers.entry(library::low(to)).or_insert(key);
                }
                if let Some(i) = s.recent.iter().position(|r| library::low(&r.0) == library::low(from)) {
                    let time = s.recent.remove(i).1;
                    if !s.recent.iter().any(|r| library::low(&r.0) == library::low(to)) {
                        s.recent.insert(i, (to.clone(), time));
                    }
                }
            }
            s.remove(|p| places.iter().any(|x| x == p));
        })?;
        let done: HashSet<&PathBuf> = found.iter().map(|(l, ..)| &l.files[0].0).collect();
        let mut lost = lock(&self.lost);
        lost.retain(|l| !done.contains(&l.files[0].0));
        app.store.save_file(LOST, &*lost, true)?;
        Ok(found.len())
    }
}

/// Zgoda na przypisanie oznaczeń zdjęciom przeniesionym poza programem.
#[tauri::command(async)]
pub fn library_adopt(app: Shared) -> Result<usize, String> {
    if app.library.working() {
        return Err("Poczekaj, aż skończy się przenoszenie zdjęć".into());
    }
    let n = {
        let _operation = lock(&app.operation);
        app.library.adopt(&app)
    };
    *lock(&app.library.offer) = None;
    app.library.build(&app);
    refresh(app.inner());
    let n = n?;
    log::write("BIBLIOTEKA", &format!("przypisano oznaczenia zdjęciom przeniesionym poza programem: {n}"));
    Ok(n)
}

/// Użytkownik nie chce przypisywać oznaczeń pokazanym zdjęciom i nie chce o to pytań.
#[tauri::command(async)]
pub fn library_forget(app: Shared) -> Result<(), String> {
    let v = lock(&app.library.view).clone();
    let skip: HashSet<PathBuf> = app.library.matched(&v).0.into_iter().map(|(l, ..)| l.files[0].0.clone()).collect();
    let mut lost = lock(&app.library.lost);
    lost.retain(|l| !skip.contains(&l.files[0].0));
    log::write("BIBLIOTEKA", &format!("użytkownik nie chce przypisywać oznaczeń zdjęciom przeniesionym poza programem: {}", skip.len()));
    *lock(&app.library.offer) = None;
    app.store.save_file(LOST, &*lost, true)
}

/// Odświeża w tle. Prośba w trakcie odświeżania powtórzy je na końcu.
pub fn refresh(app: &Arc<App>) {
    app.library.again.store(true, Ordering::SeqCst);
    if app.library.refreshing.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        while app.library.again.swap(false, Ordering::SeqCst) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.library.scan(&app))).is_err() {
                *lock(&app.library.progress) = None;
            }
        }
        app.library.refreshing.store(false, Ordering::SeqCst);
        if app.library.again.load(Ordering::SeqCst) {
            refresh(&app);
        }
    });
}

#[tauri::command(async)]
pub fn library(rev: u64, app: Shared) -> Answer {
    let l = &app.library;
    let new = l.rev.load(Ordering::SeqCst);
    let v = lock(&l.view).clone();
    Answer {
        rev: new,
        stamp: app.session,
        data: (new != rev).then(|| serde_json::to_value(&v.data).ok()).flatten(),
        scan: lock(&l.progress).as_ref().map(|p| (p.done.load(Ordering::Relaxed), p.total.load(Ordering::Relaxed))),
        refreshing: l.refreshing.load(Ordering::SeqCst),
        job: lock(&l.job).as_ref().map(|j| j.row.clone()),
        moved: lock(&l.offer).clone(),
        restorable: lock(&l.binned).is_some(),
    }
}

/// Nowe oznaczenia widać od razu, a zmiany na dysku po chwili.
#[tauri::command(async)]
pub fn library_refresh(app: Shared) {
    app.library.build(&app);
    refresh(app.inner());
}

#[tauri::command(async)]
pub fn library_add(path: PathBuf, app: Shared) -> Result<Added, String> {
    let added = add(app.inner(), &path)?;
    let within = match &*lock(&app.library.saved) {
        Ok(s) if !added => s.places.iter().find(|p| library::inside(&path, p) && library::low(p) != library::low(&path)).cloned(),
        _ => None,
    };
    Ok(Added { added, within, other: library::strangers(&path), path })
}
/// Co się stało po wskazaniu folderu. Okno mówi z tego, dlaczego nic nowego nie widać.
#[derive(Serialize)]
pub struct Added {
    added: bool,
    path: PathBuf,
    /// Folder biblioteki, w którym wskazany już leży.
    within: Option<PathBuf>,
    /// Obrazy, których program nie czyta, według rodzaju. `None`, gdy są też zdjęcia, które czyta.
    other: Option<BTreeMap<String, usize>>,
}
pub fn add(app: &Arc<App>, path: &Path) -> Result<bool, String> {
    let place = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !place.is_dir() {
        return Err(format!("Nie ma folderu {}", path.display()));
    }
    let mut added = false;
    app.library.change(app, |s| added = s.add(&place))?;
    if added {
        log::write("BIBLIOTEKA", &format!("dodano {}", place.display()));
        app.library.build(app);
    }
    refresh(app);
    Ok(added)
}

/// Ustawia katalog główny: folder, w którym domyślnie powstają nowe sesje. Trafia też do biblioteki.
#[tauri::command(async)]
pub fn library_main(path: Option<PathBuf>, app: Shared) -> Result<(), String> {
    let path = path.map(|p| std::path::absolute(p).map_err(|e| e.to_string())).transpose()?;
    if let Some(p) = path.as_ref().filter(|p| !p.is_dir()) {
        return Err(format!("Nie ma folderu {}", p.display()));
    }
    app.library.change(&app, |s| s.set_main(path.as_deref()))?;
    log::write("BIBLIOTEKA", &path.map_or_else(|| "bez katalogu głównego".into(), |p| format!("katalog główny: {}", p.display())));
    app.library.build(&app);
    refresh(app.inner());
    Ok(())
}

/// Usuwa folder z biblioteki. Zdjęcia, oznaczenia i ulubione zostają.
#[tauri::command(async)]
pub fn library_remove(path: PathBuf, app: Shared) -> Result<(), String> {
    app.library.change(&app, |s| s.remove(|p| p == path))?;
    log::write("BIBLIOTEKA", &format!("usunięto z listy {}", path.display()));
    app.library.build(&app);
    refresh(app.inner());
    Ok(())
}

#[tauri::command(async)]
pub fn library_heart(id: u32, on: bool, app: Shared) -> Result<(), String> {
    let v = lock(&app.library.view).clone();
    let (s, i) = *v.spots.get(&id).ok_or("Nieznane zdjęcie")?;
    let key = library::heart(&v.sessions[s].root, &v.sessions[s].shots[i]);
    app.library.change(&app, |s| {
        if on {
            s.photos.insert(key);
        } else {
            s.photos.remove(&key);
        }
    })
}

#[tauri::command(async)]
pub fn library_star(id: u32, on: bool, app: Shared) -> Result<(), String> {
    let v = lock(&app.library.view).clone();
    let key = library::low(&v.sessions.iter().find(|s| s.id == id).ok_or("Nieznana sesja")?.root);
    app.library.change(&app, |s| {
        if on {
            s.sessions.insert(key);
        } else {
            s.sessions.remove(&key);
        }
    })
}

/// Okładka sesji, w której jest zdjęcie. `on: false` wraca do dobieranej automatycznie.
#[tauri::command(async)]
pub fn library_cover(id: u32, on: bool, app: Shared) -> Result<(), String> {
    set_cover(&app, id, on)
}
fn set_cover(app: &App, id: u32, on: bool) -> Result<(), String> {
    let v = lock(&app.library.view).clone();
    let (s, i) = *v.spots.get(&id).ok_or("Nieznane zdjęcie")?;
    keep_cover(app, &v.sessions[s].root, &v.sessions[s].shots[i], on)
}
fn keep_cover(app: &App, root: &Path, shot: &Shot, on: bool) -> Result<(), String> {
    let (session, key) = (library::low(root), library::heart(root, shot));
    app.library.change(app, |s| {
        if on {
            s.covers.insert(session, key);
        } else {
            s.covers.remove(&session);
        }
    })
}

/// To samo w selekcji, gdzie zdjęcia mają inne numery niż w bibliotece.
#[tauri::command(async)]
pub fn session_cover(turn: u64, id: usize, on: bool, app: Shared) -> Result<(), String> {
    let (root, shots) = {
        let p = lock(&app.project);
        let p = p.as_ref().ok_or("Nie otwarto katalogu")?;
        if app.turn.load(Ordering::SeqCst) != turn {
            return Err("Katalog jest właśnie wczytywany ponownie".into());
        }
        (p.root.clone(), p.shots.clone())
    };
    keep_cover(&app, &root, shots.get(id).ok_or("Nieznane zdjęcie")?, on)
}
/// Wybrana ręcznie okładka sesji otwartej w selekcji.
pub fn cover_in(app: &App, root: &Path, shots: &[Shot]) -> Option<usize> {
    let saved = app.library.saved().ok()?;
    let key = saved.covers.get(&library::low(root))?;
    shots.iter().find(|s| library::heart(root, s) == *key).map(|s| s.id)
}

#[derive(Serialize)]
pub struct Details {
    session: PathBuf,
    shot: Shot,
}

#[tauri::command(async)]
pub fn library_shot(id: u32, app: Shared) -> Option<Details> {
    let v = lock(&app.library.view).clone();
    let (s, i) = *v.spots.get(&id)?;
    Some(Details { session: v.sessions[s].root.clone(), shot: v.sessions[s].shots[i].clone() })
}

#[tauri::command(async)]
pub fn library_reveal(id: u32, app: Shared) -> Result<(), String> {
    let (root, f) = app.library.file(id).ok_or("Nieznane zdjęcie")?;
    shell::reveal(&[root.join(f.rel)]).map(|_| ())
}

#[cfg(test)]
impl Library {
    /// Dodaje folder i od razu go wczytuje.
    pub fn start(&self, app: &App, place: &Path) {
        self.change(app, |s| {
            s.add(place);
        })
        .unwrap();
        self.scan(app);
    }
    /// Ile przeniesionych zdjęć czeka na zgodę.
    pub fn found(&self) -> usize {
        lock(&self.offer).as_ref().map_or(0, |o| o.shots)
    }
}
#[cfg(test)]
pub fn marked(root: &Path, name: &str, mark: Mark) -> (PathBuf, Option<Placed>) {
    (root.join(name), Some(placed(mark, &[root.join(name)])))
}
/// Numer sesji w tym folderze i liczba jej ujęć.
pub fn session_at(app: &App, root: &Path) -> Option<(u32, usize)> {
    lock(&app.library.view).sessions.iter().find(|s| s.root == root).map(|s| (s.id, s.shots.len()))
}

struct Plan {
    /// Folder poza biblioteką: program nie pamięta w nim oznaczeń ani ulubionych.
    outside: bool,
    target: PathBuf,
    name: String,
    fresh: bool,
    homes: (PathBuf, PathBuf),
    go: Vec<(PathBuf, Shot, Option<Mark>, String)>,
    skip: usize,
    /// Tyle bajtów przybędzie na dysku docelowym.
    need: u64,
    free: Option<u64>,
}

#[derive(serde::Deserialize)]
pub struct Order {
    ids: Vec<u32>,
    /// Istniejąca sesja albo nowy folder `name` w `place`.
    target: Option<u32>,
    place: Option<PathBuf>,
    name: String,
    #[serde(rename = "move")]
    moves: bool,
    /// `place` to gotowy folder wskazany w oknie Windows, także poza biblioteką.
    #[serde(default)]
    outside: bool,
}

/// Zapamiętane miejsca spoza biblioteki.
const SPOTS: &str = "outside.json";
fn spots(app: &App) -> Vec<PathBuf> {
    lock(&app.library.spots).get_or_insert_with(|| app.store.read_file(SPOTS).ok().flatten().unwrap_or_default()).clone()
}
fn use_spot(app: &App, path: PathBuf) {
    let mut all = spots(app);
    all.retain(|p| library::low(p) != library::low(&path));
    all.insert(0, path);
    all.truncate(6);
    if let Err(e) = app.store.save_file(SPOTS, &all, false) {
        log::write("BŁĄD", &format!("ostatnie miejsca kopiowania: {e}"));
    }
    *lock(&app.library.spots) = Some(all);
}

#[derive(Serialize)]
pub struct Spot {
    path: PathBuf,
    /// Czy folder teraz jest, na przykład czy dysk jest podłączony.
    here: bool,
}
#[tauri::command(async)]
pub fn outside_list(app: Shared) -> Vec<Spot> {
    spots(&app).into_iter().map(|path| Spot { here: path.is_dir(), path }).collect()
}
/// Okno Windows z wyborem dowolnego folderu. Tylko tak wskazane miejsce może być celem poza biblioteką.
#[tauri::command(async)]
pub fn outside_pick(title: Option<String>, app: Shared) -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let mut dialog = rfd::FileDialog::new().set_title(title.unwrap_or_else(|| "Gdzie skopiować zdjęcia?".into()));
    if let Some(p) = spots(&app).into_iter().chain(home).find(|p| p.is_dir()) {
        dialog = dialog.set_directory(p);
    }
    let path = dialog.pick_folder()?;
    use_spot(&app, path.clone());
    Some(path)
}
/// Pokazuje w Eksploratorze to, co przed chwilą skopiowano.
#[tauri::command(async)]
pub fn transfer_show(app: Shared) -> Result<usize, String> {
    let files: Vec<PathBuf> =
        lock(&app.library.job).as_ref().map(|j| j.steps.iter().filter_map(|s| s.puts.first()).map(|p| p.to.clone()).collect()).unwrap_or_default();
    crate::shell::reveal(&files)
}

/// Czy folder należy do biblioteki.
pub fn has(app: &App, dir: &Path) -> bool {
    lock(&app.library.view).data.places.iter().any(|p| dir.starts_with(&p.path))
}
/// Czy w tym folderze leży jakieś miejsce z biblioteki.
pub fn holds(app: &App, dir: &Path) -> bool {
    lock(&app.library.view).data.places.iter().any(|p| p.path.starts_with(dir))
}
/// Sprawdza folder wskazany w oknie Windows.
pub fn outside(app: &App, path: &Path) -> Result<PathBuf, String> {
    let place = Some(path.to_path_buf()).filter(|p| spots(app).contains(p)).ok_or("Wybierz folder w oknie Windows.")?;
    if place.components().any(|c| c.as_os_str() == kept::DIR) {
        return Err("To ukryty folder programu z oryginałami. Wybierz inny.".into());
    }
    if !place.is_dir() {
        return Err("Tego folderu teraz nie ma. Podłącz dysk albo wybierz inne miejsce.".into());
    }
    Ok(place)
}
fn outside_room(app: &App, o: &Order) -> Result<Room, String> {
    if o.moves {
        return Err("W inne miejsce można tylko kopiować.".into());
    }
    let place = outside(app, o.place.as_deref().ok_or("Wybierz folder w oknie Windows.")?)?;
    let name = place.file_name().unwrap_or(place.as_os_str()).to_string_lossy().into_owned();
    Ok(Room { homes: (place.clone(), place.clone()), disk: place.clone(), root: place, name, fresh: false })
}

/// Folder, do którego mają trafić zdjęcia, już sprawdzony.
pub struct Room {
    pub root: PathBuf,
    /// Istniejący folder na tym samym dysku.
    pub disk: PathBuf,
    pub name: String,
    /// Folderu jeszcze nie ma i trzeba go utworzyć.
    pub fresh: bool,
    /// Miejsce na JPG i na RAW.
    pub homes: (PathBuf, PathBuf),
}

fn room_in(app: &App, v: &View, target: Option<u32>, place: Option<&Path>, name: &str) -> Result<Room, String> {
    let away = lock(&app.library.offline).clone();
    let gone = lock(&app.library.gone).clone();
    let room = match target {
        Some(id) => {
            let s = v.sessions.iter().find(|s| s.id == id).ok_or("Nie ma już tego folderu")?;
            Room {
                homes: transfer::homes(&s.root, &s.shots),
                root: s.root.clone(),
                disk: s.root.clone(),
                name: s.root.file_name().unwrap_or(s.root.as_os_str()).to_string_lossy().into_owned(),
                fresh: false,
            }
        }
        None => {
            let place = place.ok_or("Wybierz folder")?;
            // interfejs może wskazać tylko miejsce w bibliotece
            if !v.data.places.iter().any(|p| place.starts_with(&p.path)) || place.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return Err("Tego folderu nie ma w bibliotece".into());
            }
            if let Some(e) = transfer::wrong_name(name) {
                return Err(e.into());
            }
            // takie zdjęcia należałyby do sesji z folderu wyżej, a nie do nowej
            if scan::is_part(name) {
                return Err(format!("„{name}” to nazwa podfolderu z rodzajem plików. Dodaj do niej coś własnego, np. „{name} Wyjazd”."));
            }
            let root = place.join(name);
            Room { homes: (root.clone(), root.clone()), root, disk: place.to_path_buf(), name: name.into(), fresh: true }
        }
    };
    if gone.iter().any(|p| room.root.starts_with(p)) || moves::vanished(&room.disk) {
        return Err("Nie ma już tego folderu".into());
    }
    if away.iter().any(|p| room.root.starts_with(p)) || !room.disk.is_dir() {
        return Err("Dysk z tym folderem jest odłączony".into());
    }
    if room.fresh && room.root.exists() {
        return Err("Taki folder już tu jest. Wybierz go z listy istniejących.".into());
    }
    Ok(room)
}
/// Sprawdza folder docelowy: istniejącą sesję albo nowy folder `name` w `place`.
pub fn room(app: &App, target: Option<u32>, place: Option<&Path>, name: &str) -> Result<Room, String> {
    let v = lock(&app.library.view).clone();
    room_in(app, &v, target, place, name)
}

fn plan(app: &App, o: &Order) -> Result<Plan, String> {
    let v = lock(&app.library.view).clone();
    let away = lock(&app.library.offline).clone();
    let gone = lock(&app.library.gone).clone();
    // wskazany folder może być sesją z biblioteki
    let aim = o.target.or_else(|| o.place.as_ref().filter(|_| o.outside).and_then(|p| v.sessions.iter().find(|s| s.root == *p)).map(|s| s.id));
    let away_from_all = o.outside && aim.is_none();
    let Room { root: target, disk, name, fresh, homes } =
        if away_from_all { outside_room(app, o)? } else { room_in(app, &v, aim, o.place.as_deref(), &o.name)? };
    let there = aim.and_then(|id| v.sessions.iter().find(|s| s.id == id));
    let outside = !v.data.places.iter().any(|p| target.starts_with(&p.path));
    // w obcym folderze nie znamy zdjęć, więc to samo poznajemy po nazwie i rozmiarze plików
    let same = |s: &Shot| {
        away_from_all && s.files().all(|f| Path::new(&f.rel).file_name().and_then(|n| scan::stat(&target.join(n)).ok()).is_some_and(|(size, _)| size == f.size))
    };
    let sign = |s: &Shot| s.identity().unwrap_or_else(|| format!("{}|{}", s.name.to_lowercase(), s.source().size));
    let mut present: HashSet<String> = there.iter().flat_map(|s| s.shots.iter().map(sign)).collect();
    let mut p = Plan { outside, homes, free: transfer::free(&disk), target: target.clone(), name, fresh, go: vec![], skip: 0, need: 0 };
    for id in &o.ids {
        let (s, i) = *v.spots.get(id).ok_or("Lista zdjęć zmieniła się w międzyczasie. Zaznacz je jeszcze raz.")?;
        let (s, shot) = (&v.sessions[s], &v.sessions[s].shots[i]);
        if gone.iter().any(|p| s.root.starts_with(p)) {
            return Err("Folderu z częścią tych zdjęć już nie ma".into());
        }
        if away.iter().any(|p| s.root.starts_with(p)) {
            return Err("Część zdjęć jest na odłączonym dysku".into());
        }
        if !present.insert(sign(shot)) || same(shot) {
            p.skip += 1;
            continue;
        }
        if !o.moves || !transfer::same_disk(&s.root, &disk) {
            p.need += shot.files().map(|f| f.size).sum::<u64>();
            if o.moves {
                p.need += originals::of(&s.root, shot).iter().map(|f| f.size).sum::<u64>();
            }
        }
        p.go.push((s.root.clone(), shot.clone(), s.marks.get(&shot.source().rel).copied(), library::heart(&s.root, shot)));
    }
    Ok(p)
}

#[derive(Serialize)]
pub struct Check {
    go: usize,
    skip: usize,
    need: u64,
    free: Option<u64>,
}

/// Co się stanie po naciśnięciu przycisku. Błąd to wyjaśnienie, dlaczego nie można.
#[tauri::command(async)]
pub fn transfer_check(order: Order, app: Shared) -> Result<Check, String> {
    let p = plan(&app, &order)?;
    if p.free.is_some_and(|f| f < p.need) {
        let lack = format!("{:.1}", (p.need - p.free.unwrap_or(0)) as f64 / 1e9).replace('.', ",");
        return Err(format!("Za mało miejsca na dysku. Brakuje {lack} GB."));
    }
    Ok(Check { go: p.go.len(), skip: p.skip, need: p.need, free: p.free })
}

#[tauri::command(async)]
pub fn transfer(order: Order, app: Shared) -> Result<(), String> {
    let p = plan(&app, &order)?;
    if p.go.is_empty() {
        return Err("Te zdjęcia już są w tym folderze".into());
    }
    if p.free.is_some_and(|f| f < p.need) {
        return Err("Za mało miejsca na dysku".into());
    }
    {
        let mut job = lock(&app.library.job);
        if job.as_ref().is_some_and(|j| !j.row.ended) {
            return Err("Poprzednie przenoszenie jeszcze trwa".into());
        }
        if p.fresh {
            std::fs::create_dir(&p.target).map_err(|e| format!("Nie udało się utworzyć folderu: {e}"))?;
        }
        app.library.stop.store(false, Ordering::SeqCst);
        let row = JobRow {
            name: p.name.clone(),
            moves: order.moves,
            total: p.go.len(),
            to: (!order.outside).then(|| app.library.session_id(&p.target)),
            ..Default::default()
        };
        *job = Some(Job { row, target: p.target.clone(), created: p.fresh, steps: vec![] });
    }
    log::write("PRZENOSZENIE", &format!("{} ujęć {} do {}", if order.moves { "przenoszenie" } else { "kopiowanie" }, p.go.len(), p.target.display()));
    background(app.inner(), move |app| run(app, p, !order.moves));
    Ok(())
}

/// Praca w tle. Także po awarii okno musi się dowiedzieć, że się skończyła.
fn background(app: &Arc<App>, f: impl FnOnce(&App) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&app))).is_err() {
            problem(&app, "Praca przerwana przez błąd programu. Szczegóły są w dzienniku.".into());
        }
        app.library.build(&app);
        if let Some(j) = &mut *lock(&app.library.job) {
            j.row.can_undo = !j.row.undo && !j.steps.is_empty();
            j.row.ended = true;
            log::write(
                "PRZENOSZENIE",
                &format!(
                    "koniec{}: ujęć {} z {}, błędów {}{}",
                    if j.row.undo { " cofania" } else { "" },
                    j.row.done,
                    j.row.total,
                    j.row.failed,
                    if j.row.stopped { ", przerwane przez użytkownika" } else { "" }
                ),
            );
        }
        refresh(&app);
    });
}

fn problem(app: &App, e: String) {
    log::write("BŁĄD", &format!("przenoszenie: {e}"));
    if let Some(j) = &mut *lock(&app.library.job) {
        j.row.failed += 1;
        j.row.error.get_or_insert(e);
    }
}

fn step(app: &App) {
    if let Some(j) = &mut *lock(&app.library.job) {
        j.row.done += 1;
    }
}

/// Pamięć podręczna, lista plików i oznaczenie po zmianie miejsca plików ujęcia.
fn follow(app: &App, puts: &[Put], copy: bool) {
    let mut index = lock(&app.library.index);
    for p in puts {
        // na dysku FAT data zmiany jest zaokrąglana, więc czytamy ją od nowa
        let Ok((size, mtime)) = scan::stat(&p.to) else { continue };
        let old = index.iter().find_map(|(place, files)| {
            let rel = p.from.strip_prefix(place).ok()?.to_string_lossy();
            files.iter().find(|e| e.file.rel == rel).map(|e| e.file.mtime)
        });
        if let Some(old) = old {
            app.store.carry((&p.from, old), (&p.to, mtime), size, copy);
            library::relocate(&mut index, &p.from, &p.to, (size, mtime), copy);
        }
    }
    drop(index);
    // ukryty oryginał nadpisanego zdjęcia idzie razem z nim
    for p in puts.iter().filter(|p| !copy && meta::is_jpg(&p.to)) {
        if let Err(e) = originals::follow(app, &p.from, &p.to) {
            problem(app, e);
        }
    }
}

fn placed(mark: Mark, files: &[PathBuf]) -> Placed {
    Placed { mark, files: files.iter().filter_map(|p| scan::stat(p).ok().map(|(s, t)| (p.clone(), s, t))).collect() }
}

type Changes = Vec<(PathBuf, Option<Placed>)>;

fn flush(app: &App, root: &Path, changes: &mut Changes) {
    if !changes.is_empty()
        && let Err(e) = app.store.place_marks(root, changes)
    {
        problem(app, format!("Zdjęcia są na miejscu, ale ich oznaczeń nie zapisano: {e}"));
    }
    changes.clear();
}

/// Ulubione zdjęcie bez daty z EXIF pamiętamy po ścieżce, więc musi pójść za plikiem.
fn keep_heart(app: &App, from: &Path, to: &Path, copy: bool) {
    let key = |p: &Path| format!("|{}", library::low(p));
    if !lock(&app.library.saved).as_ref().is_ok_and(|s| s.photos.contains(&key(from))) {
        return;
    }
    let r = app.library.change(app, |s| {
        if !copy {
            s.photos.remove(&key(from));
        }
        s.photos.insert(key(to));
    });
    if let Err(e) = r {
        problem(app, format!("Zdjęcie jest na miejscu, ale nie zapisano, że jest ulubione: {e}"));
    }
}

fn run(app: &App, p: Plan, copy: bool) {
    let mut changes = Changes::new();
    for (root, shot, mark, heart) in &p.go {
        let _operation = lock(&app.operation);
        if app.library.stop.load(Ordering::SeqCst) {
            if let Some(j) = &mut *lock(&app.library.job) {
                j.row.stopped = true;
            }
            break;
        }
        let _task = log::task(format!("przenoszenie {}", root.join(&shot.source().rel).display()));
        match transfer::shot(root, shot, &p.homes, copy) {
            Err(e) => problem(app, e),
            Ok(puts) if p.outside => {
                if let Some(j) = &mut *lock(&app.library.job) {
                    j.steps.push(Step { root: root.clone(), puts, mark: None, old: vec![] });
                }
            }
            Ok(puts) => {
                follow(app, &puts, copy);
                // najpierw JPG, tak samo jak w `Shot::source`
                let old: Vec<PathBuf> = shot.files().map(|f| root.join(&f.rel)).collect();
                let new: Vec<PathBuf> = old.iter().filter_map(|o| puts.iter().find(|p| p.from == *o)).map(|p| p.to.clone()).collect();
                if let Some(m) = mark {
                    if !copy {
                        changes.push((old[0].clone(), None));
                    }
                    changes.push((new[0].clone(), Some(placed(*m, &new))));
                }
                if heart.starts_with('|') {
                    keep_heart(app, &old[0], &new[0], copy);
                }
                if let Some(j) = &mut *lock(&app.library.job) {
                    j.steps.push(Step { root: root.clone(), puts, mark: *mark, old });
                }
                if changes.len() >= FLUSH {
                    flush(app, &p.target, &mut changes);
                }
            }
        }
        step(app);
    }
    let _operation = lock(&app.operation);
    flush(app, &p.target, &mut changes);
    if p.fresh {
        // nic się nie udało: pusty folder tylko by przeszkadzał
        let _ = std::fs::remove_dir(&p.target);
    }
    let _ = app.store.save_file(INDEX, &*lock(&app.library.index), false);
}

/// Cofa ostatnie przeniesienie. Skopiowane pliki trafiają do Kosza.
#[tauri::command(async)]
pub fn transfer_undo(app: Shared) -> Result<(), String> {
    let (steps, target, created, copy) = {
        let mut job = lock(&app.library.job);
        let j = job.as_mut().filter(|j| j.row.can_undo).ok_or("Nie ma czego cofnąć")?;
        app.library.stop.store(false, Ordering::SeqCst);
        let copy = !j.row.moves;
        j.row = JobRow { undo: true, name: j.row.name.clone(), moves: !copy, total: j.steps.len(), ..Default::default() };
        (std::mem::take(&mut j.steps), j.target.clone(), j.created, copy)
    };
    background(app.inner(), move |app| {
        let _operation = lock(&app.operation);
        if copy {
            undo_copy(app, &steps, &target)
        } else {
            undo_move(app, steps)
        }
        if created {
            let _ = std::fs::remove_dir(&target);
        }
        let _ = app.store.save_file(INDEX, &*lock(&app.library.index), false);
    });
    Ok(())
}

fn undo_move(app: &App, steps: Vec<Step>) {
    for s in steps.into_iter().rev() {
        match transfer::undo(&s.puts) {
            Err(e) => problem(app, e),
            Ok(()) => {
                let back: Vec<Put> = s.puts.iter().map(|p| Put { from: p.to.clone(), to: p.from.clone() }).collect();
                follow(app, &back, false);
                if let Some(new) = s.puts.iter().find(|p| p.from == s.old[0]) {
                    if let Some(mark) = s.mark {
                        flush(app, &s.root, &mut vec![(new.to.clone(), None), (s.old[0].clone(), Some(placed(mark, &s.old)))]);
                    }
                    keep_heart(app, &new.to, &s.old[0], false);
                }
            }
        }
        step(app);
    }
}

fn undo_copy(app: &App, steps: &[Step], target: &Path) {
    let files: Vec<Vec<FileRef>> = steps
        .iter()
        .map(|s| {
            s.puts
                .iter()
                .filter_map(|p| {
                    let (size, mtime) = scan::stat(&p.to).ok()?;
                    Some(FileRef { rel: p.to.strip_prefix(target).ok()?.to_string_lossy().into_owned(), size, mtime })
                })
                .collect()
        })
        .collect();
    match trashing::to_bin(target, &files) {
        Err(e) => problem(app, format!("{e} Kopie zostały w folderze.")),
        Ok(rep) => {
            rep.failed.into_iter().for_each(|e| problem(app, e));
            let gone: HashSet<PathBuf> = rep.moved.iter().map(|rel| target.join(rel)).collect();
            for (place, files) in lock(&app.library.index).iter_mut() {
                files.retain(|e| !gone.contains(&place.join(&e.file.rel)));
            }
            let mut changes: Changes = steps
                .iter()
                .filter(|s| s.mark.is_some())
                .filter_map(|s| s.puts.iter().find(|p| p.from == s.old[0]))
                .filter(|p| gone.contains(&p.to))
                .map(|p| (p.to.clone(), None))
                .collect();
            flush(app, target, &mut changes);
        }
    }
    steps.iter().for_each(|_| step(app));
}

/// Odrzucone ujęcia o podanych numerach, według sesji. Gdy lista jest nieaktualna, nie zwraca żadnego.
fn rejected(app: &App, ids: &[u32]) -> Result<BTreeMap<PathBuf, Vec<Shot>>, String> {
    if app.library.working() {
        return Err("Poczekaj na koniec przenoszenia zdjęć.".into());
    }
    let v = lock(&app.library.view).clone();
    let mut by: BTreeMap<PathBuf, Vec<Shot>> = BTreeMap::new();
    for id in ids.iter().collect::<HashSet<_>>() {
        let shot = v.spots.get(id).map(|&(s, i)| (&v.sessions[s], &v.sessions[s].shots[i])).filter(|(s, x)| s.marks.get(&x.source().rel) == Some(&Mark::Drop));
        let (s, x) = shot.ok_or("Lista zmieniła się w międzyczasie. Niczego nie zmieniono.")?;
        by.entry(s.root.clone()).or_default().push(x.clone());
    }
    Ok(by)
}

/// Przenosi do Kosza odrzucone ujęcia z wielu sesji naraz. Bez `raw` RAW-y z par zostają.
#[tauri::command(async)]
pub fn library_purge(ids: Vec<u32>, raw: bool, app: Shared) -> Result<trashing::Report, String> {
    let rep = purge(&app, &ids, raw)?;
    refresh(app.inner());
    Ok(rep)
}

fn purge(app: &App, ids: &[u32], raw: bool) -> Result<trashing::Report, String> {
    let _operation = lock(&app.operation);
    let by = rejected(app, ids)?;
    let _task = log::task(format!("przenoszenie do Kosza z biblioteki, ujęć {}", ids.len()));
    let files: Vec<(&Path, Vec<Vec<FileRef>>)> = by
        .iter()
        .map(|(root, shots)| (root.as_path(), shots.iter().map(|s| s.doomed(raw).cloned().chain(originals::of(root, s)).collect()).collect()))
        .collect();
    let mut rep = trashing::to_bin_all(&files.iter().map(|(root, f)| (*root, &f[..])).collect::<Vec<_>>())?;
    if !rep.moved.is_empty() {
        let moved: HashSet<PathBuf> = rep.moved.iter().map(PathBuf::from).collect();
        let (mut gone, mut kept) = (vec![], vec![]);
        for (root, shots) in &by {
            let mut changes = Changes::new();
            for s in shots.iter().filter(|s| s.files().any(|f| moved.contains(&root.join(&f.rel)))) {
                changes.push((root.join(&s.source().rel), None));
                kept.push((root.clone(), s.files().map(|f| root.join(&f.rel)).collect()));
                if s.jpg.as_ref().is_some_and(|f| moved.contains(&root.join(&f.rel))) {
                    gone.extend(s.identity());
                }
            }
            if !changes.is_empty()
                && let Err(e) = app.store.place_marks(root, &changes)
            {
                rep.warnings.push(e);
            }
        }
        // Po przeniesieniu nawet błąd zapisu oznaczeń nie może zgubić opcji przywracania.
        originals::tidy(&moved);
        *lock(&app.library.binned) =
            (!rep.items.is_empty()).then(|| Binned { items: std::mem::take(&mut rep.items), raws: false, shots: kept, gone: gone.clone() });
        if let Err(e) = app.store.change_history(|h| h.extend(gone.into_iter().map(|i| (i, Fate::Gone)))) {
            rep.warnings.push(e);
        }
        unlist(app, &moved);
    }
    tell(&rep);
    Ok(rep)
}

/// Usuwa z listy pliki, które trafiły do Kosza.
fn unlist(app: &App, moved: &HashSet<PathBuf>) {
    for (place, files) in lock(&app.library.index).iter_mut() {
        files.retain(|e| !moved.contains(&place.join(&e.file.rel)));
    }
    let _ = app.store.save_file(INDEX, &*lock(&app.library.index), false);
    app.library.build(app);
}
fn tell(rep: &trashing::Report) {
    log::write("KOSZ", &format!("z biblioteki przeniesiono plików {}, pominięto {}", rep.moved.len(), rep.failed.len()));
    for e in rep.failed.iter().chain(&rep.warnings) {
        log::write("BŁĄD", &format!("Kosz: {e}"));
    }
}

/// Przenosi do Kosza same RAW-y podanych par, a JPG zostają. RAW-ów bez JPG i zdjęć „Do edycji” nie przyjmuje.
#[tauri::command(async)]
pub fn library_purge_raws(ids: Vec<u32>, app: Shared) -> Result<trashing::Report, String> {
    let rep = purge_raws(&app, &ids)?;
    refresh(app.inner());
    Ok(rep)
}

/// Ujęcie, jego RAW i oznaczenie.
type Pair<'a> = (&'a Shot, &'a FileRef, Option<Mark>);

fn purge_raws(app: &App, ids: &[u32]) -> Result<trashing::Report, String> {
    let _operation = lock(&app.operation);
    if app.library.working() {
        return Err("Poczekaj na koniec przenoszenia zdjęć.".into());
    }
    let v = lock(&app.library.view).clone();
    let mut by: BTreeMap<&Path, Vec<Pair>> = BTreeMap::new();
    let mut alone = vec![];
    for id in ids.iter().collect::<HashSet<_>>() {
        let pair = v.spots.get(id).and_then(|&(s, i)| {
            let (s, x) = (&v.sessions[s], &v.sessions[s].shots[i]);
            let mark = s.marks.get(&x.source().rel).copied();
            if mark == Some(Mark::Edit) {
                return None;
            }
            Some((s.root.as_path(), x, x.jpg.as_ref()?, x.raw.as_ref()?, mark))
        });
        let (root, x, jpg, raw, mark) = pair.ok_or("Lista zmieniła się w międzyczasie. Niczego nie usunięto.")?;
        // gdy JPG zniknął poza programem, RAW jest jedynym plikiem tego zdjęcia
        if scan::stat(&root.join(&jpg.rel)).is_ok_and(|s| s == (jpg.size, jpg.mtime)) {
            by.entry(root).or_default().push((x, raw, mark));
        } else {
            alone.push(format!("{}: JPG zmienił się lub zniknął, RAW został", root.join(&raw.rel).display()));
        }
    }
    let _task = log::task(format!("przenoszenie RAW-ów do Kosza, plików {}", ids.len()));
    let files: Vec<(&Path, Vec<Vec<FileRef>>)> = by.iter().map(|(root, list)| (*root, list.iter().map(|x| vec![x.1.clone()]).collect())).collect();
    let mut rep = trashing::to_bin_all(&files.iter().map(|(root, f)| (*root, &f[..])).collect::<Vec<_>>())?;
    rep.failed.extend(alone);
    if !rep.moved.is_empty() {
        let moved: HashSet<PathBuf> = rep.moved.iter().map(PathBuf::from).collect();
        let mut kept = vec![];
        for (root, list) in &by {
            let mut changes = Changes::new();
            for (x, _, mark) in list.iter().filter(|x| moved.contains(&root.join(&x.1.rel))) {
                kept.push((root.to_path_buf(), x.files().map(|f| root.join(&f.rel)).collect()));
                // oznaczenie obejmowało oba pliki, więc bez tej zmiany przestałoby obowiązywać
                if let Some(mark) = mark {
                    changes.push((root.join(&x.source().rel), Some(Placed::new(root, &Shot { raw: None, ..(*x).clone() }, *mark))));
                }
            }
            if !changes.is_empty()
                && let Err(e) = app.store.place_marks(root, &changes)
            {
                rep.warnings.push(e);
            }
        }
        *lock(&app.library.binned) = (!rep.items.is_empty()).then(|| Binned { items: std::mem::take(&mut rep.items), raws: true, shots: kept, gone: vec![] });
        unlist(app, &moved);
    }
    tell(&rep);
    Ok(rep)
}

/// Co zniknie z dysku razem z sesją i o czym trzeba przed tym powiedzieć.
#[derive(Debug, PartialEq, Serialize)]
pub struct Whole {
    shots: usize,
    files: usize,
    size: u64,
    keep: usize,
    edit: usize,
    fav: usize,
    /// Pliki, które nie są zdjęciami z tej sesji. Zostają.
    others: usize,
    /// Osobne sesje w podfolderach. Też zostają.
    inner: usize,
    /// Folder zniknie, bo nic w nim nie zostanie.
    folder: bool,
    /// W Koszu brakuje miejsca, więc Windows skasuje z niego na stałe najstarsze pliki.
    crowded: bool,
}

/// Tyle wpisów w folderze najwyżej przeglądamy, bo sesją może być też główny folder dysku.
const LOOK: usize = 50_000;

/// Pliki, które idą do Kosza razem albo wcale.
type Groups = Vec<Vec<FileRef>>;

/// Sesja i jej pliki do usunięcia: pary, kopie i pliki XMP. Najpierw sprawdza, czy w ogóle wolno ją ruszyć.
fn whole(app: &App, id: u32) -> Result<(Whole, PathBuf, Vec<Shot>, Groups), String> {
    if app.library.working() {
        return Err("Poczekaj na koniec przenoszenia zdjęć.".into());
    }
    if app.camera.working() {
        return Err("Najpierw zakończ połączenie z aparatem.".into());
    }
    if app.phone.working() {
        return Err("Najpierw zakończ odbieranie zdjęć z telefonu.".into());
    }
    let v = lock(&app.library.view).clone();
    let at = v.sessions.iter().position(|s| s.id == id).ok_or("Nie ma już tej sesji")?;
    let Shown { root, shots, .. } = &v.sessions[at];
    let place = &v.data.places[v.data.sessions[at].place];
    if place.gone || moves::vanished(root) {
        return Err("Nie ma już folderu z tą sesją".into());
    }
    if place.offline || !root.is_dir() {
        return Err("Dysk z tą sesją jest odłączony".into());
    }
    let mut seen = HashSet::new();
    let mut groups = Groups::new();
    let extra = |path: &Path| -> Option<FileRef> {
        let (size, mtime) = scan::stat(path).ok()?;
        Some(FileRef { rel: path.strip_prefix(root).ok()?.to_string_lossy().into_owned(), size, mtime })
    };
    for s in shots {
        // rozmiar i data z listy, żeby plik zmieniony od czasu wczytania został na miejscu
        let own =
            s.files().flat_map(|f| std::iter::once(f.clone()).chain(transfer::sidecars(&root.join(&f.rel)).into_iter().filter_map(|p| extra(&p)))).collect();
        let copies =
            s.copies.iter().map(|rel| root.join(rel)).map(|p| std::iter::once(p.clone()).chain(transfer::sidecars(&p)).filter_map(|p| extra(&p)).collect());
        for mut group in std::iter::once::<Vec<FileRef>>(own).chain(copies) {
            let hidden: Vec<_> = group.iter().filter(|f| meta::is_jpg(&root.join(&f.rel))).flat_map(|f| kept::files(root, &f.rel)).collect();
            group.extend(hidden);
            groups.push(group.into_iter().filter(|f| seen.insert(library::low(&root.join(&f.rel)))).collect());
        }
    }
    groups.retain(|g| !g.is_empty());
    let nested: HashSet<String> = v.sessions.iter().filter(|s| s.id != id && s.root.starts_with(root)).map(|s| library::low(&s.root)).collect();
    let others = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !nested.contains(&library::low(e.path())))
        .take(LOOK)
        .flatten()
        .filter(|e| !e.file_type().is_dir() && !seen.contains(&library::low(e.path())))
        .count();
    let size = groups.iter().flatten().map(|f| f.size).sum();
    let rows = || v.data.shots.iter().filter(|r| r.2 == at);
    let marked = |m| rows().filter(|r| r.7 == Some(m)).count();
    let w = Whole {
        shots: shots.len(),
        files: groups.iter().map(Vec::len).sum(),
        size,
        keep: marked(Mark::Keep),
        edit: marked(Mark::Edit),
        fav: rows().filter(|r| r.8).count(),
        others,
        inner: nested.len(),
        folder: others == 0 && nested.is_empty() && !fixed(&v, root),
        crowded: trashing::crowded(root, size)?,
    };
    Ok((w, root.clone(), shots.clone(), groups))
}
/// Folder z listy biblioteki i katalog główny zostają nawet puste. Tak samo foldery, w których leżą.
fn fixed(v: &View, dir: &Path) -> bool {
    v.data.places.iter().map(|p| &p.path).chain(&v.data.main).any(|p| Path::new(&library::low(p)).starts_with(library::low(dir)))
}

/// Dane do pytania przed usunięciem sesji. Niczego nie zmienia.
#[tauri::command(async)]
pub fn library_session(id: u32, app: Shared) -> Result<Whole, String> {
    Ok(whole(&app, id)?.0)
}

/// Przenosi do Kosza wszystkie zdjęcia sesji. `files` i `size` to liczby, na które zgodził się użytkownik.
#[tauri::command(async)]
pub fn library_purge_session(id: u32, files: usize, size: u64, app: Shared) -> Result<trashing::Report, String> {
    let rep = purge_session(&app, id, files, size)?;
    refresh(app.inner());
    Ok(rep)
}

fn purge_session(app: &App, id: u32, files: usize, size: u64) -> Result<trashing::Report, String> {
    let _operation = lock(&app.operation);
    let (w, root, shots, groups) = whole(app, id)?;
    if (w.files, w.size) != (files, size) {
        return Err("Sesja zmieniła się w międzyczasie. Niczego nie usunięto.".into());
    }
    let _task = log::task(format!("przenoszenie do Kosza całej sesji {}, plików {files}", root.display()));
    let mut rep = trashing::to_bin_all(&[(&root, &groups)])?;
    if !rep.moved.is_empty() {
        let moved: HashSet<PathBuf> = rep.moved.iter().map(PathBuf::from).collect();
        let gone: Vec<String> =
            shots.iter().filter(|s| s.jpg.as_ref().is_some_and(|f| moved.contains(&root.join(&f.rel)))).filter_map(Shot::identity).collect();
        // Oznaczenia zostają zapisane przy ścieżkach, więc wrócą ze zdjęciami także po przywróceniu ich w Koszu Windows.
        *lock(&app.library.binned) =
            (!rep.items.is_empty()).then(|| Binned { items: std::mem::take(&mut rep.items), raws: false, shots: vec![], gone: gone.clone() });
        if let Err(e) = app.store.change_history(|h| h.extend(gone.into_iter().map(|i| (i, Fate::Gone)))) {
            rep.warnings.push(e);
        }
        originals::tidy(&moved);
        sweep(&root, &moved, |dir| fixed(&lock(&app.library.view), dir));
        unlist(app, &moved);
    }
    tell(&rep);
    Ok(rep)
}

/// Sprząta po sesji puste foldery. `remove_dir` nigdy nie usuwa folderu, w którym coś jest.
fn sweep(root: &Path, moved: &HashSet<PathBuf>, stays: impl Fn(&Path) -> bool) {
    let emptied: HashSet<&Path> = moved.iter().filter_map(|p| p.parent()).collect();
    // gdy nie zostało nic poza folderami, znikają też te, które były puste od początku
    let bare = walkdir::WalkDir::new(root).into_iter().take(LOOK).all(|e| e.is_ok_and(|e| e.file_type().is_dir()));
    let dirs: Vec<PathBuf> = if bare {
        walkdir::WalkDir::new(root).contents_first(true).into_iter().flatten().map(|e| e.into_path()).collect()
    } else {
        let mut dirs: Vec<PathBuf> = emptied.into_iter().filter(|d| *d != root).map(Path::to_path_buf).collect();
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        dirs
    };
    for dir in dirs.iter().filter(|d| !stays(d)) {
        let _ = std::fs::remove_dir(dir);
    }
}

/// Przywraca ostatnio wyrzucone z biblioteki pliki i ich oznaczenia.
#[tauri::command(async)]
pub fn library_restore(app: Shared) -> Result<(usize, Option<String>), String> {
    let r = unbin(&app)?;
    refresh(app.inner());
    Ok(r)
}

fn unbin(app: &App) -> Result<(usize, Option<String>), String> {
    let _operation = lock(&app.operation);
    let mut binned = lock(&app.library.binned);
    let b = binned.as_ref().ok_or("Nie ma czego przywracać")?;
    let _task = log::task("przywracanie z Kosza do biblioteki".into());
    let n = trashing::restore(&b.items)?;
    log::write("KOSZ", &format!("przywrócono do biblioteki plików {n}"));
    let mut warning = app
        .store
        .change_history(|h| {
            b.gone.iter().for_each(|i| {
                h.remove(i);
            })
        })
        .err();
    // same RAW-y wracają do zdjęć, które przez ten czas mogły dostać inne oznaczenie
    let now: HashMap<PathBuf, Mark> = if b.raws {
        app.library.build(app);
        lock(&app.library.view).sessions.iter().flat_map(|s| s.marks.iter().map(|(rel, m)| (s.root.join(rel), *m))).collect()
    } else {
        HashMap::new()
    };
    let mut by: BTreeMap<&Path, Changes> = BTreeMap::new();
    for (root, files) in &b.shots {
        if let Some(mark) = if b.raws { now.get(&files[0]).copied() } else { Some(Mark::Drop) } {
            by.entry(root).or_default().push((files[0].clone(), Some(placed(mark, files))));
        }
    }
    for (root, changes) in by {
        if let Err(e) = app.store.place_marks(root, &changes) {
            warning.get_or_insert(e);
        }
    }
    *binned = None;
    Ok((n, warning))
}

/// Zdejmuje odrzucenie. Pliki zostają tam, gdzie są.
#[tauri::command(async)]
pub fn library_undrop(ids: Vec<u32>, app: Shared) -> Result<(), String> {
    let _operation = lock(&app.operation);
    for (root, shots) in rejected(&app, &ids)? {
        app.store.place_marks(&root, &shots.iter().map(|s| (root.join(&s.source().rel), None)).collect::<Vec<_>>())?;
    }
    app.library.build(&app);
    Ok(())
}

/// Kończy przenoszenie po bieżącym ujęciu albo zamyka komunikat o wyniku.
#[tauri::command(async)]
pub fn transfer_close(app: Shared) {
    let mut job = lock(&app.library.job);
    if job.as_ref().is_some_and(|j| j.row.ended) {
        *job = None;
    } else {
        app.library.stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Najmniejszy JPG z aparatem i datą, a dla RAF ten sam JPG jako podgląd.
    fn photo(raw: bool, second: u8) -> Vec<u8> {
        let entry =
            |tag: u16, kind: u16, count: u32, value: u32| [&tag.to_le_bytes()[..], &kind.to_le_bytes(), &count.to_le_bytes(), &value.to_le_bytes()].concat();
        let mut tiff = b"II*\0\x08\0\0\0\x02\0".to_vec();
        tiff.extend(entry(0x0110, 2, 6, 56));
        tiff.extend(entry(0x8769, 4, 1, 38));
        tiff.extend([0; 4]);
        tiff.extend([1, 0]);
        tiff.extend(entry(0x9003, 2, 20, 62));
        tiff.extend([0; 4]);
        tiff.extend(b"X-S20\0");
        tiff.extend(format!("2026:12:24 10:00:{second:02}\0").bytes());
        let mut jpg = vec![0xff, 0xd8, 0xff, 0xe1];
        jpg.extend((tiff.len() as u16 + 8).to_be_bytes());
        jpg.extend(b"Exif\0\0");
        jpg.extend(tiff);
        jpg.extend([0xff, 0xda, 0, 0, 0xff, 0xd9, 0, 0, 0, 0]);
        if !raw {
            return jpg;
        }
        let mut raf = b"FUJIFILMCCD-RAW ".to_vec();
        raf.resize(84, 0);
        raf.extend(92u32.to_be_bytes());
        raf.extend((jpg.len() as u32).to_be_bytes());
        raf.extend(jpg);
        raf
    }

    /// Zapisane ustawienia widać też w bibliotece, a adres bez znacznika to zawsze zdjęcie z dysku.
    #[test]
    fn saved_settings_show_in_the_library() {
        use photoselector_core::{RgbImage, analyze, crop::Crop, edit::Edit};
        let dir = std::env::temp_dir().join(format!("photoselector-lib-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("zdjecia");
        std::fs::create_dir_all(&place).unwrap();
        let img = RgbImage::from_fn(300, 200, |x, y| [x as u8, y as u8, 90].into());
        std::fs::write(place.join("a.jpg"), analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        let app = App::new(store::Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        app.library
            .change(&app, |s| {
                s.add(&place);
            })
            .unwrap();
        app.library.scan(&app);
        let row = || lock(&app.library.view).data.shots[0].clone();
        let (id, plain) = (row().0, row().13);
        let size = |look: &str| analyze::upright(&crate::image(&app, &format!("/lthumb/1/{id}{look}")).unwrap()).unwrap().0.dimensions();
        assert_eq!((plain, size("")), (0, (300, 200)));
        let file = lock(&app.library.view).sessions[0].shots[0].jpg.clone().unwrap();
        let keep = |e: Option<Edit>| {
            app.store.keep_edits(&place, &[(file.clone(), e)]).unwrap();
            app.library.build(&app);
            row()
        };
        let half = keep(Some(Edit { crop: Some(Crop { w: 0.5, ..Crop::FULL }), ..Edit::default() }));
        assert!(half.13 != 0 && (half.4 - 0.75).abs() < 0.01, "{} {}", half.4, half.13);
        assert_eq!((size(&format!("/{}", half.13)), size("")), ((150, 200), (300, 200)));
        assert_ne!(keep(Some(Edit { crop: Some(Crop { w: 0.6, ..Crop::FULL }), ..Edit::default() })).13, half.13);
        assert_eq!(keep(None).13, 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Kopiowanie w miejsce wskazane w oknie Windows: nic nie jest nadpisywane, a biblioteka go nie widzi.
    #[test]
    fn photos_are_copied_outside_the_library() {
        let dir = std::env::temp_dir().join(format!("photoselector-lib-obok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (place, away) = (dir.join("zdjecia"), dir.join("Pendrive"));
        std::fs::create_dir_all(&place).unwrap();
        std::fs::create_dir_all(&away).unwrap();
        for (name, data) in [("a.jpg", photo(false, 1)), ("a.raf", photo(true, 1)), ("b.jpg", photo(false, 2)), ("c.jpg", photo(false, 3))] {
            std::fs::write(place.join(name), data).unwrap();
        }
        // to samo zdjęcie już tam jest, a pod drugą nazwą leży zupełnie inny plik
        std::fs::copy(place.join("c.jpg"), away.join("c.jpg")).unwrap();
        std::fs::write(away.join("b.jpg"), "cudzy plik").unwrap();
        let app = App::new(store::Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        app.library
            .change(&app, |s| {
                s.add(&place);
            })
            .unwrap();
        app.library.scan(&app);
        let ids: Vec<u32> = lock(&app.library.view).data.shots.iter().map(|r| r.0).collect();
        let order = |moves| Order { ids: ids.clone(), target: None, place: Some(away.clone()), name: String::new(), moves, outside: true };
        // miejsce spoza biblioteki musi być najpierw wskazane, a zdjęć nie da się tam przenieść
        assert!(plan(&app, &order(false)).is_err());
        use_spot(&app, away.clone());
        assert!(plan(&app, &order(true)).is_err() && plan(&app, &Order { outside: false, name: "x".into(), ..order(false) }).is_err());
        let p = plan(&app, &order(false)).unwrap();
        assert!((p.go.len(), p.skip, p.outside, p.fresh) == (2, 1, true, false) && p.need > 0);
        run(&app, p, true);
        let read = |p: PathBuf| std::fs::read(p).unwrap();
        assert_eq!(read(away.join("b.jpg")), b"cudzy plik");
        assert!(read(away.join("b (2).jpg")) == read(place.join("b.jpg")) && read(away.join("a.raf")) == read(place.join("a.raf")));
        assert_eq!((std::fs::read_dir(&away).unwrap().count(), std::fs::read_dir(&place).unwrap().count()), (5, 4));
        // drugi raz nie ma już czego kopiować oprócz pliku, który dostał inną nazwę
        assert_eq!(plan(&app, &order(false)).unwrap().skip, 2);
        assert_eq!(spots(&app), [away]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Wybrana okładka zostaje po ponownym wczytaniu i idzie za sesją, której folder zmienił nazwę.
    #[test]
    fn chosen_cover_is_kept_and_follows_a_renamed_folder() {
        let dir = std::env::temp_dir().join(format!("photoselector-lib-cover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("zdjecia");
        std::fs::create_dir_all(place.join("Lato")).unwrap();
        // drugie nie ma daty, więc program rozpoznaje je po ścieżce
        for (name, data) in [("a.jpg", photo(false, 1)), ("b.jpg", vec![0xff, 0xd8, 0xff, 0xda, 0, 0, 0xff, 0xd9]), ("c.jpg", photo(false, 3))] {
            std::fs::write(place.join("Lato").join(name), data).unwrap();
        }
        let app = App::new(store::Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        app.library
            .change(&app, |s| {
                s.add(&place);
            })
            .unwrap();
        app.library.scan(&app);
        let id = |name: &str| lock(&app.library.view).data.shots.iter().find(|x| x.1 == name).unwrap().0;
        let chosen = || {
            let v = lock(&app.library.view).clone();
            v.data.sessions[0].chosen.map(|c| v.data.shots.iter().find(|x| x.0 == c).unwrap().1.clone())
        };
        assert_eq!(chosen(), None);
        for name in ["c", "b"] {
            set_cover(&app, id(name), true).unwrap();
            app.library.build(&app);
            assert_eq!(chosen().as_deref(), Some(name));
            // selekcja wczytuje sesję sama i ma wskazać to samo zdjęcie
            let (root, (shots, _)) = (place.join("Lato"), scan::session(&place.join("Lato")));
            assert_eq!(cover_in(&app, &root, &shots).map(|i| shots[i].name.as_str()), Some(name));
        }
        std::fs::rename(place.join("Lato"), place.join("Lato 2026")).unwrap();
        app.library.scan(&app);
        assert_eq!(app.library.adopt(&app).unwrap(), 3);
        app.library.build(&app);
        assert_eq!(chosen().as_deref(), Some("b"));
        set_cover(&app, id("a"), false).unwrap();
        app.library.build(&app);
        assert_eq!(chosen(), None);
        app.library.finish();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Prawdziwy Kosz, ale wyłącznie na plikach utworzonych przez test w katalogu tymczasowym.
    #[test]
    fn rejected_from_two_sessions_go_to_the_bin_and_come_back() {
        let dir = std::env::temp_dir().join(format!("photoselector-lib-{}-{}", std::process::id(), now()));
        let place = dir.join("zdjecia");
        let write = |session: &str, name: &str| {
            std::fs::create_dir_all(place.join(session)).unwrap();
            std::fs::write(
                place.join(session).join(name),
                photo(
                    name.ends_with("raf"),
                    if session == "a" {
                        1
                    } else if name.starts_with('x') {
                        2
                    } else {
                        3
                    },
                ),
            )
            .unwrap();
        };
        // te same nazwy w obu sesjach, a w drugiej także zdjęcie, które ma zostać
        for (s, n) in [("a", "x.jpg"), ("a", "x.raf"), ("b", "x.jpg"), ("b", "x.raf"), ("b", "zostaje.jpg")] {
            write(s, n);
        }
        let store = store::Store::new(dir.join("dane")).unwrap();
        let app = App::new(store, 1, false).unwrap();
        app.library
            .change(&app, |s| {
                s.add(&place);
            })
            .unwrap();
        app.library.scan(&app);
        let shown = |mark: Option<Mark>| -> Vec<u32> { lock(&app.library.view).data.shots.iter().filter(|r| r.7 == mark).map(|r| r.0).collect() };
        assert_eq!(shown(None).len(), 3);
        for s in ["a", "b"] {
            let files: Vec<PathBuf> = ["x.jpg", "x.raf"].iter().map(|n| place.join(s).join(n)).collect();
            app.store.place_marks(&place.join(s), &[(files[0].clone(), Some(placed(Mark::Drop, &files)))]).unwrap();
        }
        app.library.build(&app);
        let (drop, keep) = (shown(Some(Mark::Drop)), shown(None));
        assert_eq!((drop.len(), keep.len()), (2, 1));
        let there = || ["a/x.jpg", "a/x.raf", "b/x.jpg", "b/x.raf", "b/zostaje.jpg"].map(|f| place.join(f).exists());

        // lista z nieodrzuconym zdjęciem nie rusza niczego
        assert!(purge(&app, &[drop[0], keep[0]], true).is_err() && there() == [true; 5]);
        // RAW zostaje, gdy tak wybrano, i nie jest już odrzucony
        let rep = purge(&app, &drop, false).unwrap();
        assert!(rep.moved.len() == 2 && rep.failed.is_empty() && rep.warnings.is_empty(), "{rep:?}");
        assert_eq!(there(), [false, true, false, true, true]);
        assert_eq!((shown(Some(Mark::Drop)).len(), shown(None).len()), (0, 3));
        assert_eq!(unbin(&app).unwrap(), (2, None));
        app.library.scan(&app);
        assert!(there() == [true; 5] && shown(Some(Mark::Drop)).len() == 2 && unbin(&app).is_err());
        // domyślnie para idzie razem
        let rep = purge(&app, &shown(Some(Mark::Drop)), true).unwrap();
        assert_eq!((rep.moved.len(), there()), (4, [false, false, false, false, true]));
        assert_eq!((shown(Some(Mark::Drop)).len(), shown(None).len()), (0, 1));
        assert_eq!(unbin(&app).unwrap(), (4, None));
        app.library.scan(&app);
        assert!(there() == [true; 5] && shown(Some(Mark::Drop)).len() == 2);

        // same RAW-y z par: JPG zostaje razem ze swoim oznaczeniem, a „Do edycji” i sam JPG nie wchodzą w grę
        let b: Vec<PathBuf> = ["x.jpg", "x.raf"].iter().map(|n| place.join("b").join(n)).collect();
        app.store.place_marks(&place.join("b"), &[(b[0].clone(), Some(placed(Mark::Edit, &b)))]).unwrap();
        app.library.build(&app);
        let (pair, edit, single) = (shown(Some(Mark::Drop))[0], shown(Some(Mark::Edit))[0], shown(None)[0]);
        for wrong in [edit, single] {
            assert!(purge_raws(&app, &[pair, wrong]).is_err() && there() == [true; 5]);
        }
        let rep = purge_raws(&app, &[pair]).unwrap();
        assert!(rep.moved.len() == 1 && rep.failed.is_empty() && rep.warnings.is_empty(), "{rep:?}");
        assert_eq!((there(), shown(Some(Mark::Drop)).len()), ([true, false, true, true, true], 1));
        // oznaczenie zmienione przed przywróceniem zostaje
        let jpg = place.join("a").join("x.jpg");
        app.store.place_marks(&place.join("a"), &[(jpg.clone(), Some(placed(Mark::Keep, std::slice::from_ref(&jpg))))]).unwrap();
        assert_eq!(unbin(&app).unwrap(), (1, None));
        app.library.scan(&app);
        assert_eq!((there(), shown(Some(Mark::Keep)).len(), shown(Some(Mark::Drop)).len()), ([true; 5], 1, 0));
        // RAW, którego JPG zniknął w międzyczasie, zostaje
        std::fs::remove_file(&jpg).unwrap();
        let rep = purge_raws(&app, &shown(Some(Mark::Keep))).unwrap();
        assert!(rep.moved.is_empty() && rep.failed.len() == 1 && place.join("a").join("x.raf").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Cała sesja znika razem z kopiami i XMP, a wraca z oznaczeniami. Cudze pliki i inne sesje zostają.
    #[test]
    fn a_whole_session_goes_to_the_bin_and_comes_back() {
        let dir = std::env::temp_dir().join(format!("photoselector-ses-{}-{}", std::process::id(), now()));
        let place = dir.join("zdjecia");
        let write = |rel: &str, second: u8| {
            let path = place.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, if rel.ends_with("xmp") || rel.ends_with("mp4") { b"x".to_vec() } else { photo(rel.ends_with("raf"), second) }).unwrap();
        };
        let own = ["las/JPG/1.jpg", "las/RAW/1.raf", "las/RAW/1.xmp", "las/JPG/1.jpg.xmp", "las/Kopia/1.jpg", "las/JPG/1_korekta.jpg", "las/JPG/2.jpg"];
        for f in own {
            write(f, if f.ends_with("2.jpg") { 2 } else { 1 });
        }
        write("inna/3.jpg", 3);
        std::fs::create_dir_all(place.join("las/Pusty")).unwrap();
        let app = App::new(store::Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        app.library
            .change(&app, |s| {
                s.add(&place);
            })
            .unwrap();
        app.library.scan(&app);
        let id = |name: &str| lock(&app.library.view).sessions.iter().find(|s| s.root.ends_with(name)).map(|s| s.id);
        let there = || own.iter().filter(|f| place.join(f).exists()).count();
        let pair = ["las/JPG/1.jpg", "las/RAW/1.raf"].map(|f| place.join(f.replace('/', "\\")));
        app.store.place_marks(&place.join("las"), &[(pair[0].clone(), Some(placed(Mark::Edit, &pair)))]).unwrap();
        app.library.build(&app);
        let las = id("las").unwrap();
        let w = whole(&app, las).unwrap().0;
        assert_eq!((w.shots, w.files, w.keep, w.edit, w.others, w.inner, w.folder), (3, 7, 0, 1, 0, 0, true));
        // bez zgody na te same liczby nic się nie dzieje
        assert!(purge_session(&app, las, 6, w.size).is_err() && purge_session(&app, las, 7, w.size + 1).is_err() && there() == 7);

        let rep = purge_session(&app, las, w.files, w.size).unwrap();
        assert!(rep.moved.len() == 7 && rep.failed.is_empty() && rep.warnings.is_empty(), "{rep:?}");
        assert!(!place.join("las").exists() && place.join("inna/3.jpg").exists() && id("las").is_none());
        assert_eq!(unbin(&app).unwrap(), (7, None));
        app.library.scan(&app);
        assert_eq!((there(), id("las")), (7, Some(las)));
        assert_eq!(whole(&app, las).unwrap().0, w);

        // film i sesja w podfolderze zostają, więc folder też
        write("las/film.mp4", 0);
        write("las/Wybrane/4.jpg", 4);
        app.library.scan(&app);
        let w = whole(&app, las).unwrap().0;
        assert_eq!((w.files, w.others, w.inner, w.folder), (7, 1, 1, false));
        // plik zmieniony od czasu wczytania listy też
        std::fs::write(place.join("las/JPG/2.jpg"), b"nowsze").unwrap();
        let rep = purge_session(&app, las, w.files, w.size).unwrap();
        assert_eq!((rep.moved.len(), rep.failed.len(), there()), (6, 1, 1));
        assert!(
            place.join("las/film.mp4").exists()
                && place.join("las/Wybrane/4.jpg").exists()
                && place.join("las/JPG/2.jpg").exists()
                && !place.join("las/RAW").exists()
        );
        assert_eq!(unbin(&app).unwrap(), (6, None));
        assert_eq!(there(), 7);

        // zdjęcia wprost w folderze biblioteki: sam folder zostaje
        write("5.jpg", 5);
        app.library.scan(&app);
        let top = lock(&app.library.view).sessions.iter().find(|s| s.root == place).unwrap().id;
        let w = whole(&app, top).unwrap().0;
        assert_eq!((w.files, w.inner, w.folder), (1, 3, false));
        purge_session(&app, top, 1, w.size).unwrap();
        assert!(!place.join("5.jpg").exists() && place.join("inna/3.jpg").exists() && there() == 7);
        assert_eq!(unbin(&app).unwrap(), (1, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
