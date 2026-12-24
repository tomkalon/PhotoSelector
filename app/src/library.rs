//! Biblioteka w oknie: lista sesji i zdjęć, odświeżanie w tle oraz przenoszenie do innych folderów.
use crate::{App, Shared, log, shell};
use photoselector_core::{library::{self, Index, Progress, Saved}, lock, moves::{self, Lost, Shots}, scan::{self, FileRef, Shot}, store::{self, Mark, Placed}, transfer::{self, Put}, trashing};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const SAVED: &str = "library.json";
const INDEX: &str = "index.json";
const SCORES: &str = "scores.json";
const LOST: &str = "moves.json";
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
    stop: AtomicBool,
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
}

/// numer, nazwa, sesja, czas, proporcje, aparat, obiektyw, oznaczenie, ulubione, ocena, bajty, rodzaje plików
type Row = (u32, String, usize, i64, f32, usize, usize, Option<Mark>, bool, Option<u8>, u64, u8);

#[derive(Default, Serialize)]
struct Data {
    places: Vec<PlaceRow>,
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
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Library {
    pub fn new(app: &store::Store) -> Self {
        let saved = app.read_file::<Saved>(SAVED).map(|s| s.unwrap_or_else(|| {
            // pierwsze uruchomienie z biblioteką: zaczynamy od folderu, na którym skończono
            let mut s = Saved::default();
            if let Some(p) = app.last_root() {
                s.add(&p);
                s.opened(&p, now());
            }
            s
        }));
        if let Err(e) = &saved {
            log::write("BŁĄD", &format!("biblioteka: {e}"));
        }
        let scores = app.read_file::<(u32, BTreeMap<String, f32>)>(SCORES).ok().flatten().filter(|s| s.0 == store::VERSION).map(|s| s.1).unwrap_or_default();
        Self {
            saved: Mutex::new(saved), index: Mutex::new(app.read_file(INDEX).ok().flatten().unwrap_or_default()), scores: Mutex::new(scores),
            offline: Mutex::default(), gone: Mutex::default(), lost: Mutex::new(app.read_file(LOST).unwrap_or_else(|e| { log::write("BŁĄD", &e); None }).unwrap_or_default()), offer: Mutex::default(), view: Mutex::default(), rev: AtomicU64::new(0), building: Mutex::new(()), refreshing: AtomicBool::new(false), again: AtomicBool::new(false),
            progress: Mutex::default(), ids: Mutex::default(), job: Mutex::new(None), stop: AtomicBool::new(false),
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
    /// Plik do pokazania pod adresem z numerem zdjęcia.
    pub fn file(&self, id: u32) -> Option<(PathBuf, FileRef)> {
        let v = lock(&self.view).clone();
        let (s, i) = *v.spots.get(&id)?;
        Some((v.sessions[s].root.clone(), v.sessions[s].shots[i].source().clone()))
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
    fn build(&self, app: &App) {
        let _one = lock(&self.building);
        let (saved, mut errors) = match &*lock(&self.saved) { Ok(s) => (s.clone(), vec![]), Err(e) => (Saved::default(), vec![e.clone()]) };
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
        let mut v = View::default();
        for (place, sessions) in parts.into_iter().enumerate() {
            v.data.places.push(PlaceRow { path: saved.places[place].clone(), offline: offline.contains(&saved.places[place]), gone: gone.contains(&saved.places[place]) });
            for s in sessions {
                let mut known = app.store.marks_in(&s.root, &s.shots, &mut marks).unwrap_or_else(|e| {
                    if !errors.contains(&e) {
                        errors.push(e);
                    }
                    Default::default()
                });
                let known = store::resolve(&s.shots, &mut known, &history).marks;
                let at = v.sessions.len();
                for shot in &s.shots {
                    let f = shot.source();
                    let id = self.id(format!("{}|{}|{}", library::low(&s.root.join(&f.rel)), f.size, f.mtime));
                    v.spots.insert(id, (at, shot.id));
                    let kinds = shot.files().fold(0, |k, f| k | match photoselector_core::meta::ext(Path::new(&f.rel)).as_str() { "raf" => 2, "nef" => 4, "arw" => 8, _ => 1 });
                    v.data.shots.push((id, shot.name.clone(), at, shot.time.unwrap_or(f.mtime as i64 / 1000), shot.ratio.unwrap_or(1.5).clamp(0.3, 4.0), number(0, &shot.camera), number(1, &shot.lens),
                        known.get(&f.rel).copied(), saved.photos.contains(&library::heart(&s.root, shot)), scores.get(&app.store.stamp(&s.root, f)).map(|v| v.round() as u8), shot.files().map(|f| f.size).sum(), kinds));
                }
                let (id, low) = (self.session_id(&s.root), library::low(&s.root));
                v.data.sessions.push(SessionRow { id, root: s.root.clone(), place, star: saved.sessions.contains(&low), opened: opened.get(&low).copied().unwrap_or(0) });
                v.sessions.push(Shown { id, root: s.root, shots: s.shots, marks: known });
            }
        }
        let [cams, lenses] = names.map(|m| {
            let mut list: Vec<_> = m.into_iter().collect();
            list.sort_by_key(|x| x.1);
            list.into_iter().map(|x| x.0).collect()
        });
        (v.data.cams, v.data.lenses, v.data.errors) = (cams, lenses, errors);
        *lock(&self.view) = Arc::new(v);
        self.rev.fetch_add(1, Ordering::SeqCst);
    }

    /// Dopisuje oceny zdjęć, które oceniono od ostatniego razu.
    fn rate(&self, app: &App) -> bool {
        let rated = app.store.rated();
        let v = lock(&self.view).clone();
        let known = lock(&self.scores).clone();
        let new: Vec<(String, f32)> = v.sessions.iter().flat_map(|s| s.shots.iter().map(|x| app.store.stamp(&s.root, x.source())))
            .filter(|k| rated.contains(k) && !known.contains_key(k)).filter_map(|k| app.store.score(&k).map(|s| (k, s))).collect();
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
            if let Some(new) = new && new != old && wanted(p) {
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
        let split = |index: &Index, keep: &dyn Fn(&PathBuf) -> bool| -> Vec<library::Session> { index.iter().filter(|(p, _)| keep(p)).flat_map(|(p, f)| library::sessions(p, f)).collect() };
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
                session: root.to_path_buf(), files: moves::files(root, shot), mark: marks.get(&shot.source().rel).copied(), heart: heart.starts_with('|') && saved.photos.contains(&heart),
                star: saved.sessions.contains(&library::low(root)) && !still.contains(root), copies: old.copies(at),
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
        let places = if found.is_empty() { vec![] } else {
            v.data.places.iter().filter(|p| p.offline && moves::vanished(&p.path) && found.iter().any(|(l, ..)| l.session.starts_with(&p.path))).map(|p| p.path.clone()).collect()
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
        let found: Vec<_> = found.into_iter().filter(|(l, root, shot)| l.files.iter().all(|f| !f.0.exists()) && shot.files().all(|f| scan::stat(&root.join(&f.rel)).is_ok_and(|s| s == (f.size, f.mtime)))).collect();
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
        let still: HashSet<String> = v.sessions.iter().zip(&v.data.sessions).filter(|(_, r)| !v.data.places[r.place].offline).map(|(s, _)| library::low(&s.root)).collect();
        self.change(app, |s| {
            for (l, root, shot) in found.iter().filter(|f| f.0.heart) {
                s.photos.remove(&format!("|{}", library::low(&l.files[0].0)));
                s.photos.insert(library::heart(root, shot));
            }
            for (from, to) in votes.iter().filter(|(f, _)| !still.contains(&library::low(f))).filter_map(|(f, t)| Some((*f, *t.iter().max_by_key(|x| x.1)?.0))) {
                if s.sessions.remove(&library::low(from)) {
                    s.sessions.insert(library::low(to));
                }
                if let Some(i) = s.recent.iter().position(|r| library::low(&r.0) == library::low(from)) {
                    let time = s.recent.remove(i).1;
                    if !s.recent.iter().any(|r| library::low(&r.0) == library::low(to)) {
                        s.recent.insert(i, (to.clone(), time));
                    }
                }
            }
            s.places.retain(|p| !places.contains(p));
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
fn refresh(app: &Arc<App>) {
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
        rev: new, stamp: app.session, data: (new != rev).then(|| serde_json::to_value(&v.data).ok()).flatten(),
        scan: lock(&l.progress).as_ref().map(|p| (p.done.load(Ordering::Relaxed), p.total.load(Ordering::Relaxed))),
        refreshing: l.refreshing.load(Ordering::SeqCst), job: lock(&l.job).as_ref().map(|j| j.row.clone()), moved: lock(&l.offer).clone(),
    }
}

/// Nowe oznaczenia widać od razu, a zmiany na dysku po chwili.
#[tauri::command(async)]
pub fn library_refresh(app: Shared) {
    app.library.build(&app);
    refresh(app.inner());
}

#[tauri::command(async)]
pub fn library_add(path: String, app: Shared) -> Result<bool, String> {
    let place = std::path::absolute(&path).map_err(|e| e.to_string())?;
    if !place.is_dir() {
        return Err(format!("Nie ma folderu {path}"));
    }
    let mut added = false;
    app.library.change(&app, |s| added = s.add(&place))?;
    if added {
        log::write("BIBLIOTEKA", &format!("dodano {}", place.display()));
        app.library.build(&app);
    }
    refresh(app.inner());
    Ok(added)
}

/// Usuwa folder z biblioteki. Zdjęcia, oznaczenia i ulubione zostają.
#[tauri::command(async)]
pub fn library_remove(path: PathBuf, app: Shared) -> Result<(), String> {
    app.library.change(&app, |s| s.places.retain(|p| *p != path))?;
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
    app.library.change(&app, |s| if on { s.photos.insert(key); } else { s.photos.remove(&key); })
}

#[tauri::command(async)]
pub fn library_star(id: u32, on: bool, app: Shared) -> Result<(), String> {
    let v = lock(&app.library.view).clone();
    let key = library::low(&v.sessions.iter().find(|s| s.id == id).ok_or("Nieznana sesja")?.root);
    app.library.change(&app, |s| if on { s.sessions.insert(key); } else { s.sessions.remove(&key); })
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

struct Plan {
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
}

fn plan(app: &App, o: &Order) -> Result<Plan, String> {
    let v = lock(&app.library.view).clone();
    let away = lock(&app.library.offline).clone();
    let gone = lock(&app.library.gone).clone();
    let (target, disk, name, there) = match o.target {
        Some(id) => {
            let s = v.sessions.iter().find(|s| s.id == id).ok_or("Nie ma już tego folderu")?;
            (s.root.clone(), s.root.clone(), s.root.file_name().unwrap_or(s.root.as_os_str()).to_string_lossy().into_owned(), Some(s))
        }
        None => {
            let place = o.place.clone().ok_or("Wybierz folder")?;
            // interfejs może wskazać tylko miejsce w bibliotece
            if !v.data.places.iter().any(|p| place.starts_with(&p.path)) || place.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return Err("Tego folderu nie ma w bibliotece".into());
            }
            if let Some(e) = transfer::wrong_name(&o.name) {
                return Err(e.into());
            }
            // takie zdjęcia należałyby do sesji z folderu wyżej, a nie do nowej
            if scan::is_part(&o.name) {
                return Err(format!("„{}” to nazwa podfolderu z rodzajem plików. Dodaj do niej coś własnego, np. „{} Wyjazd”.", o.name, o.name));
            }
            (place.join(&o.name), place, o.name.clone(), None)
        }
    };
    if gone.iter().any(|p| target.starts_with(p)) || moves::vanished(&disk) {
        return Err("Nie ma już tego folderu".into());
    }
    if away.iter().any(|p| target.starts_with(p)) || !disk.is_dir() {
        return Err("Dysk z tym folderem jest odłączony".into());
    }
    if there.is_none() && target.exists() {
        return Err("Taki folder już tu jest. Wybierz go w zakładce „Istniejący folder”.".into());
    }
    let sign = |s: &Shot| s.identity().unwrap_or_else(|| format!("{}|{}", s.name.to_lowercase(), s.source().size));
    let mut present: HashSet<String> = there.iter().flat_map(|s| s.shots.iter().map(sign)).collect();
    let mut p = Plan { homes: there.map_or_else(|| (target.clone(), target.clone()), |s| transfer::homes(&target, &s.shots)), free: transfer::free(&disk), target, name, fresh: there.is_none(), go: vec![], skip: 0, need: 0 };
    for id in &o.ids {
        let (s, i) = *v.spots.get(id).ok_or("Lista zdjęć zmieniła się w międzyczasie. Zaznacz je jeszcze raz.")?;
        let (s, shot) = (&v.sessions[s], &v.sessions[s].shots[i]);
        if gone.iter().any(|p| s.root.starts_with(p)) {
            return Err("Folderu z częścią tych zdjęć już nie ma".into());
        }
        if away.iter().any(|p| s.root.starts_with(p)) {
            return Err("Część zdjęć jest na odłączonym dysku".into());
        }
        if !present.insert(sign(shot)) {
            p.skip += 1;
            continue;
        }
        if !o.moves || !transfer::same_disk(&s.root, &disk) {
            p.need += shot.files().map(|f| f.size).sum::<u64>();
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
        let row = JobRow { name: p.name.clone(), moves: order.moves, total: p.go.len(), to: Some(app.library.session_id(&p.target)), ..Default::default() };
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
            log::write("PRZENOSZENIE", &format!("koniec{}: ujęć {} z {}, błędów {}{}", if j.row.undo { " cofania" } else { "" }, j.row.done, j.row.total, j.row.failed, if j.row.stopped { ", przerwane przez użytkownika" } else { "" }));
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
}

fn placed(mark: Mark, files: &[PathBuf]) -> Placed {
    Placed { mark, files: files.iter().filter_map(|p| scan::stat(p).ok().map(|(s, t)| (p.clone(), s, t))).collect() }
}

type Changes = Vec<(PathBuf, Option<Placed>)>;

fn flush(app: &App, root: &Path, changes: &mut Changes) {
    if !changes.is_empty() && let Err(e) = app.store.place_marks(root, changes) {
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
        if copy { undo_copy(app, &steps, &target) } else { undo_move(app, steps) }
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
    let files: Vec<Vec<FileRef>> = steps.iter().map(|s| s.puts.iter().filter_map(|p| {
        let (size, mtime) = scan::stat(&p.to).ok()?;
        Some(FileRef { rel: p.to.strip_prefix(target).ok()?.to_string_lossy().into_owned(), size, mtime })
    }).collect()).collect();
    match trashing::to_bin(target, &files) {
        Err(e) => problem(app, format!("{e} Kopie zostały w folderze.")),
        Ok(rep) => {
            rep.failed.into_iter().for_each(|e| problem(app, e));
            let gone: HashSet<PathBuf> = rep.moved.iter().map(|rel| target.join(rel)).collect();
            for (place, files) in lock(&app.library.index).iter_mut() {
                files.retain(|e| !gone.contains(&place.join(&e.file.rel)));
            }
            let mut changes: Changes = steps.iter().filter(|s| s.mark.is_some()).filter_map(|s| s.puts.iter().find(|p| p.from == s.old[0])).filter(|p| gone.contains(&p.to)).map(|p| (p.to.clone(), None)).collect();
            flush(app, target, &mut changes);
        }
    }
    steps.iter().for_each(|_| step(app));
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
