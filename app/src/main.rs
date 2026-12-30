#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Okno PhotoSelector: polecenia dla interfejsu i podawanie obrazów.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented, clippy::dbg_macro))]
mod ai;
mod backup;
mod camera;
mod card;
mod clip;
mod collage;
mod color;
mod edits;
mod library;
mod log;
mod originals;
mod people;
mod phone;
mod preset;
mod raw;
mod recipe;
mod shell;
mod shop;
mod sign;
mod update;
use photoselector_core::{
    alike,
    analyze::{self, Analysis},
    card::Cards,
    color::{Color, Luts},
    crop::{self, Crop},
    edit::Edit,
    effect::{self, Effects},
    light::{self, Light, Scene, Tones},
    lock,
    preset::Presets,
    raw::Raw,
    scan::{self, FileRef, Shot},
    series,
    sign::{Sign, Signs},
    store::{self, Fate, Mark, Marks, Resolved, SavedMark, Store},
    trashing::{self, Report},
};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State, http};

struct Project {
    root: PathBuf,
    shots: Arc<Vec<Shot>>,
    info: Vec<Option<Analysis>>,
    failed: BTreeMap<usize, String>,
    marks: Marks,
    pairs: alike::Pairs,
    /// Poprawki, których użytkownik jeszcze nie zatwierdził.
    edits: HashMap<usize, Edit>,
}

struct App {
    store: Store,
    library: library::Library,
    camera: camera::Camera,
    phone: phone::Phone,
    /// Inny numer w każdym uruchomieniu.
    session: u64,
    project: Mutex<Option<Project>>,
    /// Rośnie przy każdym otwarciu katalogu; stara analiza po tym poznaje, że ma się skończyć.
    turn: AtomicU64,
    /// Otwieranie, zapis decyzji i operacje na Koszu nie mogą się przeplatać.
    operation: Mutex<()>,
    moved: Mutex<Option<Moved>>,
    /// Czekające podglądy, najnowszy na końcu.
    views: Mutex<Vec<Job>>,
    /// Czekające miniatury biblioteki. Przy szybkim przewijaniu najstarsze odpadają.
    thumbs: Mutex<Vec<Job>>,
    /// Dokładne miniatury zdjęć, które na razie mają podgląd z aparatu. Robione dopiero, gdy na nic innego się nie czeka.
    later: Mutex<Vec<Job>>,
    /// Osobna, mała pula: tworzenie podglądu dekoduje całe zdjęcie w pamięci.
    view_pool: rayon::ThreadPool,
    thumb_pool: rayon::ThreadPool,
    /// Poprzednie uruchomienie skończyło się awarią. Pokazujemy to raz.
    crashed: AtomicBool,
    /// Zdjęcie otwarte w poprawianiu światła, już zdekodowane.
    lit: Mutex<Option<Arc<Lit>>>,
    /// RAW otwarty w Korekcie i ostatni obraz wywołany z niego.
    raw: photoselector_core::raw::Slot,
    /// Osobno bez zmian w świetle, bo z niego program mierzy zdjęcie.
    grown: [Mutex<Option<Arc<Lit>>>; 2],
    /// Gotowe podglądy zdjęć, których poprawka zaczyna od RAW-a.
    baked: Mutex<raw::Baked>,
    /// To samo zdjęcie w pełnej rozdzielczości, tylko na czas powiększenia: JPG i RAW.
    big: [Mutex<Option<Arc<Big>>>; 2],
    luts: Luts,
    presets: Presets,
    signs: Signs,
    cards: Cards,
    edits: edits::Edits,
    recipes: recipe::Recipes,
    films: Mutex<photoselector_core::film::Films>,
    desk: collage::Desk,
    /// Twarze pokazane w oknie obok decyzji.
    people: Mutex<people::People>,
    /// Zapis danych AI, jeden naraz.
    ai: Mutex<()>,
    /// Wybrana i sprawdzona kopia danych, która czeka na zgodę.
    backup: Mutex<Option<photoselector_core::backup::Backup>>,
    /// Nowsza wersja znaleziona przy starcie.
    release: Mutex<Option<update::Release>>,
}

/// `false`: obraz nie jest już potrzebny, trzeba tylko odpowiedzieć.
type Job = Box<dyn FnOnce(bool) + Send>;
/// Tyle miniatur naraz mieści się na bardzo dużym ekranie.
const THUMBS: usize = 400;

impl App {
    fn new(store: Store, session: u64, crashed: bool) -> Result<Self, rayon::ThreadPoolBuildError> {
        let view_pool = rayon::ThreadPoolBuilder::new().num_threads(2).build()?;
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(2, 6);
        let thumb_pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
        Ok(App {
            views: Mutex::default(),
            thumbs: Mutex::default(),
            later: Mutex::default(),
            view_pool,
            thumb_pool,
            session,
            library: library::Library::new(&store),
            luts: Luts::new(&store),
            presets: Presets::new(&store),
            signs: Signs::new(&store),
            cards: Cards::new(&store),
            edits: Default::default(),
            recipes: Default::default(),
            films: Mutex::new(photoselector_core::film::Films::new(store.films())),
            desk: Default::default(),
            people: Mutex::default(),
            ai: Mutex::default(),
            camera: camera::Camera::new(&store),
            phone: Default::default(),
            store,
            project: Mutex::new(None),
            turn: AtomicU64::new(session),
            operation: Mutex::new(()),
            moved: Mutex::new(None),
            crashed: AtomicBool::new(crashed),
            release: Mutex::new(None),
            lit: Mutex::new(None),
            raw: Default::default(),
            grown: Default::default(),
            baked: Default::default(),
            big: Default::default(),
            backup: Mutex::new(None),
        })
    }
    fn queue(&self, small: bool) -> &Mutex<Vec<Job>> {
        if small { &self.thumbs } else { &self.views }
    }
}

struct Lit {
    file: FileRef,
    /// Kadr, który czeka na zatwierdzenie. Światło i kolor dobieramy do tego, co z niego zostanie.
    crop: Option<Crop>,
    root: PathBuf,
    img: photoselector_core::RgbImage,
    /// Mniejszy obraz na czas przesuwania suwaka.
    small: photoselector_core::RgbImage,
    icc: Option<Vec<u8>>,
    noise: Option<f32>,
    /// Pomiar szuka twarzy, więc robimy go tylko wtedy, gdy program ma sam dobrać światło.
    scene: std::sync::OnceLock<Scene>,
    around: light::Around,
    raw: Option<raw::Grown>,
}
impl Lit {
    fn scene(&self) -> &Scene {
        self.scene.get_or_init(|| Scene::new(&self.img, self.noise))
    }
}

struct Big {
    file: FileRef,
    crop: Option<Crop>,
    root: PathBuf,
    img: photoselector_core::RgbImage,
    small: photoselector_core::RgbImage,
    icc: Option<Vec<u8>>,
    around: light::Around,
    raw: Option<raw::Grown>,
}

struct Moved {
    root: PathBuf,
    items: trashing::Items,
    marks: Marks,
    /// Ujęcia zapisane w historii jako usunięte JPG.
    gone: Vec<String>,
}
type Shared<'a> = State<'a, Arc<App>>;

#[derive(Serialize)]
struct Opened {
    root: String,
    turn: u64,
    shots: Arc<Vec<Shot>>,
    errors: Vec<String>,
    marks: BTreeMap<String, Mark>,
    edits: HashMap<usize, Edit>,
    /// Rozmiary oryginałów, których dotyczą poprawki kopii.
    from: HashMap<usize, [u32; 2]>,
    restorable: bool,
    legacy: Vec<String>,
    stale: usize,
    /// Same RAW-y, których JPG usunięto wcześniej w PhotoSelectorze.
    gone: Vec<usize>,
    /// Oznaczone do usunięcia, zanim dograno RAW.
    grown: usize,
    crashed: bool,
    /// Okładka tej sesji wybrana ręcznie.
    cover: Option<usize>,
}

#[derive(Serialize)]
struct Score {
    sharp: f32,
    expo: f32,
    ev: f32,
    total: f32,
    noise: Option<f32>,
    clarity: Option<f32>,
    width: u32,
    height: u32,
    blown: f32,
    crushed: f32,
    faces: u32,
    face: Option<f32>,
    closed: u32,
    frame: f32,
    tilt: f32,
    cut: u32,
    spot: [f32; 2],
    /// Samo zdjęcie w pliku z ramką.
    photo: Option<[u32; 4]>,
}

/// Dane do wykresów, pobierane tylko dla zdjęć na ekranie.
#[derive(Serialize)]
struct Charts {
    hist: Vec<u8>,
    map: Vec<u8>,
    cols: u32,
}

#[derive(Serialize)]
struct Snapshot {
    turn: u64,
    series: Vec<Vec<usize>>,
    info: Vec<Option<Score>>,
    failed: BTreeMap<usize, String>,
}

#[tauri::command(async)]
fn pick(app: Shared) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title("Wybierz katalog ze zdjęciami");
    if let Some(main) = app.library.saved().ok().and_then(|s| s.main).filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(main);
    }
    dialog.pick_folder().map(|p| p.to_string_lossy().into_owned())
}

/// Katalog z wiersza poleceń. Bez niego program zaczyna od biblioteki.
#[tauri::command(async)]
fn initial() -> Option<String> {
    std::env::args_os().nth(1).map(PathBuf::from).filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command(async)]
fn open(path: String, session: Option<bool>, app: Shared) -> Result<Opened, String> {
    let _operation = lock(&app.operation);
    let _task = log::task(format!("wczytywanie katalogu {path}"));
    let started = std::time::Instant::now();
    let root = std::path::absolute(&path).map_err(|e| e.to_string())?;
    if !root.is_dir() {
        return Err(format!("Nie ma katalogu {path}"));
    }
    // sesja z biblioteki to jej własne zdjęcia, bez innych sesji leżących w podfolderach
    let (shots, mut errors) = if session == Some(true) { scan::session(&root) } else { scan::scan(&root) };
    let mut saved = app.store.marks_in(&root, &shots, &mut app.store.mark_files())?;
    let history = app.store.history().unwrap_or_else(|e| {
        errors.insert(0, e);
        Default::default()
    });
    let edits = edits::load(&app, &root, &shots).unwrap_or_else(|e| {
        errors.insert(0, e);
        Default::default()
    });
    let from = edits.iter().filter(|(_, e)| e.origin).filter_map(|(id, _)| Some((*id, app.wide(&root, shots[*id].jpg.as_ref()?)?))).collect();
    let shots = Arc::new(shots);
    let Resolved { marks, legacy, stale, grown, gone } = store::resolve(&shots, &mut saved, &history);
    let restorable = lock(&app.moved).as_ref().is_some_and(|m| m.root == root);
    let turn;
    {
        let mut p = lock(&app.project);
        turn = app.turn.fetch_add(1, Ordering::SeqCst) + 1;
        *p = Some(Project {
            root: root.clone(),
            info: vec![None; shots.len()],
            shots: shots.clone(),
            failed: BTreeMap::new(),
            marks: saved,
            pairs: Default::default(),
            edits: edits.clone(),
        });
    }
    app.store.set_last_root(&root);
    app.library.opened(&app, &root);
    log::write(
        "KATALOG",
        &format!(
            "{}: ujęć {}, samych RAW-ów po usuniętych JPG {}, błędów {}, wczytano w {:.1} s",
            root.display(),
            shots.len(),
            gone.len(),
            errors.len(),
            started.elapsed().as_secs_f32()
        ),
    );
    for e in &errors {
        log::write("BŁĄD", &format!("odczyt: {e}"));
    }
    let path = root.to_string_lossy().into_owned();
    let (a, list) = (app.inner().clone(), shots.clone());
    let of = list.clone();
    std::thread::spawn(move || run_analysis(&a, turn, &root, &of));
    let crashed = app.crashed.swap(false, Ordering::SeqCst);
    let cover = library::cover_in(&app, std::path::Path::new(&path), &list);
    Ok(Opened { cover, root: path, turn, shots, errors, marks, edits, from, restorable, legacy, stale, gone, grown, crashed })
}

fn run_analysis(app: &App, turn: u64, root: &std::path::Path, shots: &[Shot]) {
    // Ograniczamy równoczesne dekodowanie zdjęć w pełnej rozdzielczości.
    let n = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2)).clamp(1, 6);
    let started = std::time::Instant::now();
    if let Err(e) = photoselector_core::faces::check() {
        log::write("BŁĄD", &format!("wykrywanie twarzy nie działa, ocena bez twarzy: {e}"));
    }
    let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(n).build() else {
        log::write("BŁĄD", "Nie udało się uruchomić wątków analizy");
        let mut p = lock(&app.project);
        if app.turn.load(Ordering::SeqCst) == turn
            && let Some(p) = p.as_mut()
        {
            p.failed.extend(shots.iter().map(|s| (s.id, "Brak zasobów do analizy".into())));
        }
        return;
    };
    pool.install(|| {
        shots.par_iter().with_max_len(1).for_each(|s| {
            if app.turn.load(Ordering::SeqCst) != turn {
                return;
            }
            let _task = log::task(format!("ocena {}", root.join(&s.source().rel).display()));
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.store.analysis(root, s.source())))
                .unwrap_or_else(|_| Err("uszkodzony plik".into()));
            if let Err(e) = &r {
                log::write("BŁĄD", &format!("ocena {}: {e}", root.join(&s.source().rel).display()));
            }
            let mut p = lock(&app.project);
            if app.turn.load(Ordering::SeqCst) != turn {
                return;
            }
            if let Some(p) = p.as_mut() {
                match r {
                    Ok(a) => p.info[s.id] = Some(a),
                    Err(e) => {
                        p.failed.insert(s.id, e);
                    }
                }
            }
        });
    });
    if app.turn.load(Ordering::SeqCst) == turn {
        log::write("OCENA", &format!("{} ujęć w {:.1} s, wątki: {n}", shots.len(), started.elapsed().as_secs_f32()));
    }
}

#[tauri::command(async)]
fn snapshot(level: u8, app: Shared) -> Option<Snapshot> {
    // porównania zdjęć liczymy obok, bo na `project` czekają obrazy, oznaczenia i oceny
    loop {
        let turn = app.turn.load(Ordering::SeqCst);
        let jobs = {
            let p = lock(&app.project);
            let p = p.as_ref()?;
            series::missing(&p.shots, &p.info, series::level(level), &p.pairs)
        };
        // kilka świeżo ocenionych zdjęć nie jest warte kolejnego obiegu
        if jobs.len() < 8 {
            break;
        }
        let done: Vec<f32> = app.thumb_pool.install(|| jobs.par_iter().map(alike::Job::run).collect());
        let mut p = lock(&app.project);
        if let Some(p) = p.as_mut().filter(|_| app.turn.load(Ordering::SeqCst) == turn) {
            jobs.iter().zip(done).for_each(|(j, v)| p.pairs.put(j, v));
        }
    }
    let mut p = lock(&app.project);
    let p = p.as_mut()?;
    Some(Snapshot {
        turn: app.turn.load(Ordering::SeqCst),
        series: series::group(&p.shots, &p.info, series::level(level), &mut p.pairs),
        info: p
            .info
            .iter()
            .map(|a| {
                a.as_ref().map(|a| Score {
                    sharp: a.sharp,
                    expo: a.expo,
                    ev: a.ev,
                    total: a.total,
                    blown: a.blown,
                    crushed: a.crushed,
                    faces: a.faces,
                    face: a.face,
                    closed: a.closed,
                    frame: a.frame,
                    tilt: a.tilt,
                    cut: a.cut,
                    spot: a.spot,
                    photo: a.photo,
                    noise: a.noise,
                    clarity: a.clarity(),
                    width: a.width,
                    height: a.height,
                })
            })
            .collect(),
        failed: p.failed.clone(),
    })
}

#[tauri::command(async)]
fn charts(turn: u64, id: usize, app: Shared) -> Option<Charts> {
    let p = lock(&app.project);
    let a = p.as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn)?.info.get(id)?.as_ref()?;
    Some(Charts { hist: a.hist.clone(), map: a.map.clone(), cols: a.map_cols })
}

/// Ustawia lub zdejmuje oznaczenie i od razu zapisuje je na dysku.
#[tauri::command(async)]
fn mark(turn: u64, changes: Vec<(usize, Option<Mark>)>, app: Shared) -> Result<(), String> {
    let _operation = lock(&app.operation);
    let mut p = lock(&app.project);
    let p = p.as_mut().ok_or("Nie otwarto katalogu")?;
    if app.turn.load(Ordering::SeqCst) != turn {
        return Err("Katalog jest właśnie wczytywany ponownie".into());
    }
    let mut next = p.marks.clone();
    let mut edits = Vec::new();
    let mut keys = Vec::new();
    for (id, m) in changes {
        let shot = p.shots.get(id).ok_or("Nieznane zdjęcie")?;
        let key = &shot.source().rel;
        edits.extend(shot.identity().map(|i| (i, m == Some(Mark::Edit))));
        match m {
            Some(m) => next.insert(key.clone(), SavedMark::new(shot, m)),
            None => next.remove(key),
        };
        keys.push(key.clone());
    }
    app.store.save_marks(&p.root, &next, &keys)?;
    let saved = app.store.change_history(|h| {
        for (id, edit) in edits {
            if edit {
                h.insert(id, Fate::Edit);
            } else if h.get(&id) == Some(&Fate::Edit) {
                h.remove(&id);
            }
        }
    });
    if let Err(e) = saved {
        // oba zapisy razem albo żaden
        app.store.save_marks(&p.root, &p.marks, &keys)?;
        return Err(e);
    }
    p.marks = next;
    Ok(())
}

/// Przenosi do Kosza dokładnie te ujęcia, które interfejs pokazał na liście do usunięcia. Bez `raw` RAW-y z par zostają.
#[tauri::command(async)]
fn purge(turn: u64, ids: Vec<usize>, raw: bool, app: Shared) -> Result<Report, String> {
    let _operation = lock(&app.operation);
    let (root, shots) = {
        let p = lock(&app.project);
        let p = p.as_ref().ok_or("Nie otwarto katalogu")?;
        let marked = |s: &Shot| p.marks.get(&s.source().rel).and_then(|m| m.for_shot(s)) == Some(Mark::Drop);
        let shots: Vec<Shot> = ids.iter().filter_map(|i| p.shots.get(*i)).filter(|s| marked(s)).cloned().collect();
        if app.turn.load(Ordering::SeqCst) != turn || shots.len() != ids.len() {
            return Err("Lista zmieniła się w międzyczasie. Niczego nie usunięto.".into());
        }
        (p.root.clone(), shots)
    };
    let _task = log::task(format!("przenoszenie do Kosza, ujęć {}", shots.len()));
    let files: Vec<_> = shots.iter().map(|s| s.doomed(raw).cloned().chain(originals::of(&root, s)).collect()).collect();
    let mut rep = trashing::to_bin(&root, &files)?;
    if !rep.moved.is_empty() {
        originals::tidy(&rep.moved.iter().map(|rel| root.join(rel)).collect());
        let mut p = lock(&app.project);
        let p = p.as_mut().ok_or("Nie otwarto katalogu")?;
        let moved: HashSet<_> = rep.moved.iter().collect();
        let mut marks = Marks::new();
        for shot in shots.iter().filter(|s| s.files().any(|f| moved.contains(&f.rel))) {
            let key = &shot.source().rel;
            p.marks.remove(key);
            marks.insert(key.clone(), SavedMark::new(shot, Mark::Drop));
        }
        let gone: Vec<String> = shots.iter().filter(|s| s.jpg.as_ref().is_some_and(|f| moved.contains(&f.rel))).filter_map(Shot::identity).collect();
        // Po przeniesieniu nawet błąd zapisu oznaczeń nie może zgubić opcji przywracania.
        let keys: Vec<String> = marks.keys().cloned().collect();
        *lock(&app.moved) = (!rep.items.is_empty()).then(|| Moved { root: root.clone(), items: std::mem::take(&mut rep.items), marks, gone: gone.clone() });
        if let Err(e) = app.store.change_history(|h| h.extend(gone.into_iter().map(|i| (i, Fate::Gone)))) {
            rep.warnings.push(e);
        }
        if let Err(e) = app.store.save_marks(&root, &p.marks, &keys) {
            rep.warnings.push(e);
        }
    }
    log::write("KOSZ", &format!("przeniesiono plików {}, pominięto {}", rep.moved.len(), rep.failed.len()));
    for e in rep.failed.iter().chain(&rep.warnings) {
        log::write("BŁĄD", &format!("Kosz: {e}"));
    }
    Ok(rep)
}

/// Przywraca ostatnio usunięte pliki i ich oznaczenia.
#[tauri::command(async)]
fn restore(turn: u64, app: Shared) -> Result<(usize, Option<String>), String> {
    let _operation = lock(&app.operation);
    let mut p = lock(&app.project);
    let p = p.as_mut().ok_or("Nie otwarto katalogu")?;
    let mut moved = lock(&app.moved);
    let batch = moved.as_ref().filter(|m| m.root == p.root && app.turn.load(Ordering::SeqCst) == turn).ok_or("Nie ma czego przywracać w tym katalogu")?;
    let _task = log::task("przywracanie z Kosza".into());
    let n = trashing::restore(&batch.items)?;
    log::write("KOSZ", &format!("przywrócono plików {n}"));
    let forget = app
        .store
        .change_history(|h| {
            batch.gone.iter().for_each(|i| {
                h.remove(i);
            })
        })
        .err();
    let keys: Vec<String> = batch.marks.keys().cloned().collect();
    for (key, m) in &batch.marks {
        p.marks.entry(key.clone()).or_insert_with(|| m.clone());
    }
    *moved = None;
    Ok((n, app.store.save_marks(&p.root, &p.marks, &keys).err().or(forget)))
}

/// Pełne ścieżki podanych ujęć: z `raw` RAW-y, a gdy RAW-a nie ma, JPG-i; bez `raw` pliki, które widać. Interfejs podaje tylko numery.
fn paths(app: &App, turn: u64, ids: &[usize], raw: bool) -> Result<Vec<PathBuf>, String> {
    let p = lock(&app.project);
    let p = p.as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn).ok_or("Katalog jest właśnie wczytywany ponownie")?;
    ids.iter()
        .map(|i| {
            let s = p.shots.get(*i).ok_or("Nieznane zdjęcie")?;
            Ok(p.root.join(&s.raw.as_ref().filter(|_| raw).unwrap_or(s.source()).rel))
        })
        .collect()
}

#[tauri::command(async)]
fn reveal(turn: u64, ids: Vec<usize>, raw: bool, app: Shared) -> Result<usize, String> {
    shell::reveal(&paths(&app, turn, &ids, raw)?)
}

#[tauri::command(async)]
fn edit(turn: u64, id: usize, app: Shared) -> Result<(), String> {
    paths(&app, turn, &[id], true)?.first().map_or(Ok(()), |p| shell::open(p))
}

/// Propozycja kadru, liczona z podglądu dopiero po otwarciu kadrowania.
#[tauri::command(async)]
fn frame(turn: u64, id: usize, ratio: Option<f32>, pattern: crop::Pattern, app: Shared) -> Result<crop::Suggestion, String> {
    let (img, tilt) = framed(&app, app.work(turn, id)?)?;
    Ok(crop::suggest(&img, tilt, ratio, pattern))
}

/// Kadry do wyboru na pasku pod zdjęciem. `work`: dla otwartego kadrowania, które w kopii zaczyna od oryginału.
#[tauri::command(async)]
fn crop_ideas(turn: u64, id: usize, pattern: crop::Pattern, work: Option<bool>, app: Shared) -> Result<crop::Ideas, String> {
    let (img, tilt) = framed(&app, if work == Some(true) { app.work(turn, id)? } else { app.shown(turn, id)? })?;
    Ok(crop::ideas(&img, tilt, pattern))
}

/// Podgląd zdjęcia do kadrowania i przechył zmierzony przy ocenie.
fn framed(app: &App, (root, file, _): recipe::Source) -> Result<(photoselector_core::RgbImage, Option<f32>), String> {
    let _task = log::task(format!("propozycja kadru {}", root.join(&file.rel).display()));
    // ocena jest już policzona przy wczytaniu katalogu, więc zwykle to tylko odczyt
    let tilt = app.store.analysis(&root, &file).ok().map(|a| a.tilt);
    Ok((analyze::upright(&app.store.view(&root, &file)?.0)?.0, tilt))
}

#[derive(Serialize)]
struct Saved {
    rel: String,
    shot: Shot,
}

/// Dopisuje zapisaną kopię do otwartego katalogu razem z oceną. Wołający trzyma blokadę `operation`.
fn append(app: &App, root: PathBuf, path: PathBuf) -> Result<Saved, String> {
    let rel = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().into_owned();
    log::write("KOPIA", &format!("zapisano {}", path.display()));
    let mut shot = scan::one(&root, &path).map_err(|e| format!("Kopia jest zapisana jako {rel}, ale nie udało się go wczytać: {e}"))?;
    let rated = app.store.analysis(&root, shot.source());
    // blokada `operation` pilnuje, że katalogu nie wczytano w tym czasie od nowa
    let mut p = lock(&app.project);
    let p = p.as_mut().ok_or("Nie otwarto katalogu")?;
    shot.id = p.shots.len();
    Arc::make_mut(&mut p.shots).push(shot.clone());
    if let Err(e) = &rated {
        log::write("BŁĄD", &format!("ocena {}: {e}", path.display()));
        p.failed.insert(shot.id, e.clone());
    }
    p.info.push(rated.ok());
    Ok(Saved { rel, shot })
}

/// Dłuższy bok podglądu, który ma nadążać za suwakiem.
const QUICK: u32 = 1360;

/// Podgląd i pomiar światła, liczone raz na zdjęcie.
fn lit(app: &App, turn: u64, id: usize) -> Result<Arc<Lit>, String> {
    let (root, file, edit) = app.work(turn, id)?;
    let crop = edit.and_then(|e| e.crop);
    let mut last = lock(&app.lit);
    if let Some(l) = last.as_ref().filter(|l| l.root == root && l.file == file && l.crop == crop) {
        return Ok(l.clone());
    }
    let noise = app.store.analysis(&root, &file).ok().and_then(|a| a.noise);
    let (img, icc) = analyze::upright(&app.store.view(&root, &file)?.0)?;
    let img = analyze::screen(&img)?.unwrap_or(img);
    let img = if let Some(c) = &crop { crop::cut(&img, c)? } else { img };
    let small = analyze::shrink_to(&img, QUICK)?.unwrap_or_else(|| img.clone());
    let l = Arc::new(Lit { scene: Default::default(), noise, around: light::Around::new(&img), file, crop, root, img, small, icc, raw: None });
    *last = Some(l.clone());
    Ok(l)
}

#[derive(Serialize)]
struct Plan {
    exposure: f32,
    light: Light,
    faces: usize,
}

/// Ustawienia dla podanej ekspozycji. Bez niej program sam ocenia, ile potrzeba.
#[tauri::command(async)]
fn light_plan(turn: u64, id: usize, raw: Option<Raw>, exposure: Option<f32>, tones: Tones, app: Shared) -> Result<Plan, String> {
    let (l, _) = raw::seen(&app, turn, id, raw, Light::default())?;
    let scene = l.scene();
    let exposure = exposure.unwrap_or_else(|| (scene.wanted() * 20.0).round() / 20.0);
    let light = scene.link(exposure, tones);
    if light.valid() { Ok(Plan { exposure, light, faces: scene.faces }) } else { Err("Nieprawidłowe ustawienia światła".into()) }
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)] // to pola wysyłane z okna
fn light_view(
    turn: u64,
    id: usize,
    raw: Option<Raw>,
    light: Light,
    color: Color,
    effects: Option<Effects>,
    sign: Option<Sign>,
    quick: bool,
    app: Shared,
) -> Result<tauri::ipc::Response, String> {
    let e = Edit { raw, light, color, effects: effects.unwrap_or_default(), sign, ..Edit::default() };
    if !e.valid() {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let kit = edits::live_kit(&app, &e)?;
    let l = match raw {
        Some(r) => raw::grown(&app, turn, id, (r, light), quick)?,
        None => lit(&app, turn, id)?,
    };
    let img = e.view(if quick { &l.small } else { &l.img }.clone(), &kit, Some(&l.around))?;
    Ok(tauri::ipc::Response::new(analyze::encode_live(&img, l.icc.as_deref())?))
}

/// Od czego zaczynają się hasła, które nie mieszczą się na stronie leksykonu ze zdjęciem o proporcjach `ratio`.
#[tauri::command]
fn page_cut(effects: Effects, ratio: f32) -> Option<String> {
    (effects.valid() && (0.01..=100.0).contains(&ratio)).then(|| effects.cut(ratio)).flatten()
}

/// Pełne zdjęcie do powiększenia, dekodowane raz.
fn big(app: &App, turn: u64, id: usize, raw: Option<raw::Grown>) -> Result<Arc<Big>, String> {
    let (root, file, edit) = app.work(turn, id)?;
    let crop = edit.and_then(|e| e.crop);
    let mut last = lock(&app.big[usize::from(raw.is_some())]);
    if let Some(b) = last.as_ref().filter(|b| b.root == root && b.file == file && b.crop == crop && b.raw == raw) {
        return Ok(b.clone());
    }
    // najpierw zwalniamy pamięć po poprzednim
    *last = None;
    let path = root.join(&file.rel);
    let (img, icc) = match &raw {
        Some((r, light)) => (raw::find(app).of(&path)?.full(r, light)?, None),
        None => analyze::upright(&std::fs::read(&path).map_err(|e| e.to_string())?)?,
    };
    let img = if let Some(c) = &crop { crop::cut(&img, c)? } else { img };
    let b = Arc::new(Big { small: effect::faint(&img), around: light::Around::new(&img), file, crop, root, img, icc, raw });
    *last = Some(b.clone());
    Ok(b)
}

/// Największy wycinek, w punktach. Tyle mieści ekran 8K.
const PART: u32 = 8192;

/// Wycinek poprawionego zdjęcia w pełnej rozdzielczości, ze środkiem w `at` (0..1) i o rozmiarze `size` w punktach.
/// `bare`: zdjęcie bez korekty w tym samym miejscu, `quick`: za ruchem suwaka, w trochę słabszej jakości. Przed obrazem jest sześć liczb: położenie i rozmiar wycinka oraz rozmiar całości.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)] // to pola wysyłane z okna
fn light_part(
    turn: u64,
    id: usize,
    raw: Option<Raw>,
    light: Light,
    color: Color,
    effects: Option<Effects>,
    sign: Option<Sign>,
    at: [f32; 2],
    size: [u32; 2],
    bare: bool,
    quick: bool,
    app: Shared,
) -> Result<tauri::ipc::Response, String> {
    let e = Edit { raw, light, color, effects: effects.unwrap_or_default(), sign, ..Edit::default() };
    if !e.valid() || !at.iter().all(|v| v.is_finite()) || size.iter().any(|v| !(1..=PART).contains(v)) {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let kit = if bare { None } else { Some(edits::live_kit(&app, &e)?) };
    // RAW porównuje się z JPG z aparatu
    let b = big(&app, turn, id, raw.filter(|_| !bare).map(|r| (r, light)))?;
    let (w, h) = b.img.dimensions();
    let all: [u32; 2] = e.effects.size(w, h).into();
    let long: [u32; 2] = std::array::from_fn(|i| size[i].min(all[i]));
    let from: [u32; 2] =
        std::array::from_fn(|i| ((at[i].clamp(0.0, 1.0) * all[i] as f32 - long[i] as f32 / 2.0).round().max(0.0) as u32).min(all[i] - long[i]));
    let img = if bare {
        let mut out = photoselector_core::RgbImage::from_pixel(long[0], long[1], photoselector_core::Rgb([23, 24, 28]));
        // na tle zdjęcie jest mniejsze, więc w tym samym miejscu leży środek jego części, a nie każdy punkt
        let [x, y, pw, ph] = e.effects.place(w, h, [0, 0, w, h]);
        let at = |from: u32, long: u32, x: u32, part: u32, all: u32| {
            let half = f64::from(long) / 2.0;
            (half - (f64::from(from) + half - f64::from(x)) * f64::from(all) / f64::from(part)).round() as i64
        };
        photoselector_core::imageops::replace(&mut out, &b.img, at(from[0], long[0], x, pw, w), at(from[1], long[1], y, ph, h));
        out
    } else {
        e.look_part(&effect::Whole { img: &b.img, small: &b.small, around: &b.around }, kit.as_ref(), [from[0], from[1], long[0], long[1]])
    };
    let mut out: Vec<u8> = [from[0], from[1], long[0], long[1], all[0], all[1]].iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend(if quick { analyze::encode_live(&img, b.icc.as_deref()) } else { analyze::encode_copy(&img, b.icc.as_deref(), None) }?);
    Ok(tauri::ipc::Response::new(out))
}

/// Pełne zdjęcie zajmuje dużo pamięci, więc po zamknięciu korekty znika.
#[tauri::command(async)]
fn light_end(app: Shared) {
    app.big.iter().for_each(|b| *lock(b) = None);
    app.grown.iter().for_each(|g| *lock(g) = None);
    if let Some(n) = lock(&app.raw).as_ref() {
        n.rest();
    }
}

#[tauri::command(async)]
fn version() -> &'static str {
    update::VERSION
}

/// Program ze Sklepu Microsoft aktualizuje Sklep.
#[tauri::command(async)]
fn from_store() -> bool {
    shop::family().is_some()
}

/// Numer nowszej wersji na GitHubie albo nic. O braku internetu mówi tylko wtedy, gdy ktoś sam o to zapytał.
#[tauri::command(async)]
fn check_update(asked: Option<bool>, app: Shared) -> Result<Option<String>, String> {
    if from_store() {
        return Ok(None);
    }
    let r = match update::check() {
        Ok(r) => r,
        Err(e) => {
            log::write("AKTUALIZACJA", &format!("nie udało się sprawdzić: {e}"));
            return if asked == Some(true) { Err(e) } else { Ok(None) };
        }
    };
    let version = r.as_ref().map(|r| r.version.clone());
    *lock(&app.release) = r;
    Ok(version)
}

/// Pobiera nową wersję, robi kopię oznaczeń, podmienia plik programu i zamyka okno. Nowe otworzy się samo.
#[tauri::command(async)]
fn install_update(app: Shared, handle: AppHandle) -> Result<(), String> {
    if app.library.working() {
        return Err("Poczekaj, aż skończy się przenoszenie zdjęć.".into());
    }
    if app.camera.working() {
        return Err("Najpierw rozłącz aparat.".into());
    }
    if app.phone.working() {
        return Err("Najpierw zakończ odbieranie zdjęć z telefonu.".into());
    }
    let release = lock(&app.release).clone().ok_or("Nie znaleziono nowszej wersji")?;
    let _task = log::task(format!("aktualizacja do {}", release.version));
    let data = update::download(&release).inspect_err(|e| log::write("BŁĄD", &format!("aktualizacja: {e}")))?;
    // po uzyskaniu blokady nic już nie zapisuje oznaczeń ani nie przenosi plików
    let operation = lock(&app.operation);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    app.store
        .backup(update::VERSION)
        .and_then(|_| update::replace(&exe, &data, |new| update::try_out(new, &release.version, std::time::Duration::from_secs(60))))
        .inspect_err(|e| log::write("BŁĄD", &format!("aktualizacja: {e}")))?;
    log::write("AKTUALIZACJA", &format!("z {} do {}", update::VERSION, release.version));
    let _ = update::NEXT.set(exe);
    // do zamknięcia okna nikt nie może zacząć nowego zapisu
    std::mem::forget(operation);
    handle.exit(0);
    Ok(())
}

#[tauri::command(async)]
fn release_page() -> Result<(), String> {
    shell::browse(&format!("https://github.com/{}/releases/latest", update::REPO))
}

fn jpg(app: &App, turn: u64, id: usize) -> Result<(PathBuf, FileRef), String> {
    let p = lock(&app.project);
    let p = p.as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn).ok_or("Katalog jest właśnie wczytywany ponownie")?;
    let file = p.shots.get(id).and_then(|s| s.jpg.clone()).ok_or("To ujęcie nie ma JPG")?;
    Ok((p.root.clone(), file))
}

#[tauri::command(async)]
fn fullscreen(on: bool, window: tauri::WebviewWindow) -> Result<bool, String> {
    window.set_fullscreen(on).map_err(|e| e.to_string())?;
    Ok(on)
}

/// Błędy interfejsu trafiają do tego samego dziennika.
#[tauri::command(async)]
fn report(text: String) {
    log::write("INTERFEJS", &text.chars().take(4000).collect::<String>());
}

#[tauri::command(async)]
fn show_log() -> Result<usize, String> {
    let dir = log::dir().ok_or("Dziennik nie działa")?;
    shell::reveal(&[dir.join("photoselector.log")])
}

/// `/<rodzaj>/<tura>/<numer>`, rodzaj to `thumb`, `view` (rozmiar ekranu) lub `full`, z poprawką, która czeka na zatwierdzenie.
/// Przedrostki `o`, `c`, `t` i `m` opisuje `edits::part`, a `r` przed nimi to zdjęcie z otwartej Korekty albo kadrowania.
/// Z literą `l` na początku to zdjęcia z biblioteki, a zamiast tury jest numer uruchomienia. Czwarta część adresu mówi, że zdjęcie ma zapisane ustawienia.
/// Z literą `d` to pliki pobrane z aparatu albo telefonu, a zamiast tury jest numer kolejki.
fn locate<'a>(app: &App, path: &'a str) -> Option<(&'a str, PathBuf, FileRef)> {
    let mut it = path.trim_start_matches('/').split('/');
    let (kind, turn, id) = (it.next()?, it.next()?.parse::<u64>().ok()?, it.next()?.parse::<usize>().ok()?);
    if kind.starts_with('l') {
        return app.library.file(id as u32).filter(|_| turn == app.session).map(|(root, f)| (kind, root, f));
    }
    if kind.starts_with('d') {
        return if phone::is_phone(turn) { app.phone.file(turn as u32, id) } else { app.camera.file(turn as u32, id) }.map(|(root, f)| (kind, root, f));
    }
    let p = lock(&app.project);
    let p = p.as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn)?;
    Some((kind, p.root.clone(), p.shots.get(id)?.source().clone()))
}

fn image(app: &App, path: &str) -> Option<Vec<u8>> {
    // miniatury z karty aparatu są tylko w pamięci
    if let Some(at) = path.strip_prefix("/cthumb/") {
        return app.camera.import.thumb(at.parse().ok()?).map(|b| b.to_vec());
    }
    if let Some(at) = path.strip_prefix("/face/") {
        return people::cut(app, at);
    }
    let (work, path) = path.strip_prefix("/r").map_or((false, path), |p| (true, p));
    let (kind, root, file) = locate(app, path)?;
    let mut at = path.trim_start_matches('/').split('/').skip(1);
    let edit = if kind.starts_with('l') {
        at.nth(2).and_then(|_| app.store.edit(&root, &file)).filter(photoselector_core::edit::Edit::valid)
    } else if kind.starts_with('d') {
        None
    } else {
        let (turn, id) = (at.next()?.parse().ok()?, at.next()?.parse().ok()?);
        if work { app.work(turn, id).ok()?.2 } else { edits::of(app, turn, id) }
    };
    let (root, file, edit) = app.seen(root, file, edit);
    let (kind, edit) = edits::part(kind, edit);
    let path = root.join(&file.rel);
    let _task = log::task(format!("obraz {kind} {}", path.display()));
    let r = match kind {
        "thumb" => std::fs::read(app.store.thumb(&root, &file)).map_err(|e| e.to_string()),
        "lthumb" | "dthumb" => app.store.small(&root, &file),
        "view" | "lview" | "dview" => app.store.view(&root, &file).map(|(b, warning)| {
            if let Some(e) = warning {
                log::write("BŁĄD", &format!("podgląd {}: {e}, pokazano oryginał", path.display()));
            }
            b
        }),
        "full" | "lfull" => analyze::full(&path),
        _ => return None,
    };
    let r = r.and_then(|b| match edit {
        Some(e) => edits::show(app, (&path, &b), e, kind == "full"),
        None => Ok(b),
    });
    r.map_err(|e| log::write("BŁĄD", &format!("obraz {kind} {}: {e}", path.display()))).ok()
}

/// Miniatura biblioteki z podglądu zapisanego przez aparat. Zdjęcie z poprawką czeka na dokładną.
fn quick(app: &App, path: &str) -> Option<Vec<u8>> {
    if path.starts_with("/lthumb/") && path.split('/').nth(4).is_some() {
        return None;
    }
    let (_, root, file) = locate(app, path)?;
    std::panic::catch_unwind(|| analyze::quick(&root.join(&file.rel))).ok().flatten()
}

/// Bez okna i konsoli błąd startu byłby niewidoczny.
fn fatal(e: &str) -> ! {
    log::write("AWARIA", &format!("nie udało się uruchomić programu: {e}"));
    let log = log::dir().map_or_else(String::new, |d| format!("\n\nDziennik: {}", d.join("photoselector.log").display()));
    let text = format!("Nie udało się uruchomić programu.\n\n{e}{log}");
    // osobny wątek: nieudane okno zostawia w kolejce głównego sygnał końca, który od razu zamyka komunikat
    let _ = std::thread::spawn(|| rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Gemma PhotoSelector").set_description(text).show())
        .join();
    std::process::exit(1)
}

fn main() {
    if let Some(code) = update::checked() {
        std::process::exit(code);
    }
    let window = tauri::Builder::default()
        .setup(|t| {
            let start = || -> Result<(), Box<dyn std::error::Error>> {
                let own = std::env::var_os("PHOTOSELECTOR_DATA").map(PathBuf::from);
                let old = t.path().app_local_data_dir()?;
                let store = shop::family().filter(|_| own.is_none()).and_then(|f| shop::home(&old, &f));
                let moved = store
                    .as_ref()
                    .map_or(Ok(false), |new| shop::bring(&old, new))
                    .map_err(|e| format!("Nie udało się przejąć oznaczeń z poprzedniej wersji programu. Zamknij ją i otwórz program jeszcze raz.\n\n{e}"))?;
                let dir = own.or_else(|| store.clone()).unwrap_or_else(|| old.clone());
                let crashed = log::start(dir.join("logs"));
                let session = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
                let app = Arc::new(App::new(Store::new(dir.clone())?, session, crashed)?);
                t.manage(app.clone());
                std::thread::spawn(move || {
                    if moved {
                        log::write("SKLEP", &format!("przejęto dane poprzedniej wersji i {} plików pamięci podręcznej", shop::link_cache(&old, &dir)));
                    }
                    let n = app.store.tidy();
                    if n > 0 {
                        log::write("PAMIĘĆ", &format!("usunięto {n} niepotrzebnych plików pamięci podręcznej"));
                    }
                });
                // okno dopiero teraz (`create: false` w konfiguracji), żeby jego błąd trafił do dziennika
                for w in &t.config().app.windows {
                    let mut w = tauri::WebviewWindowBuilder::from_config(t.handle(), w)?;
                    if let Some(dir) = &store {
                        w = w.data_directory(dir.clone());
                    }
                    w.build()?;
                }
                Ok(())
            };
            if let Err(e) = start() {
                fatal(&e.to_string());
            }
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("photo", |ctx, req, reply| {
            let app = ctx.app_handle().state::<Arc<App>>().inner().clone();
            let path = req.uri().path().to_string();
            rayon::spawn(move || {
                // gotowy obraz to tylko odczyt pliku; na utworzenie nowego czeka się w kolejce
                let small = path.starts_with("/lthumb/") || path.starts_with("/dthumb/");
                let make = (small || ["/view/", "/oview/", "/cview/", "/mview/", "/tview/", "/lview/", "/dview/"].iter().any(|k| path.starts_with(k)))
                    && locate(&app, &path)
                        .is_some_and(|(_, root, f)| if small { !app.store.thumb(&root, &f).exists() } else { !app.store.has_view(&root, &f) });
                let fast = if make && small { quick(&app, &path) } else { None };
                let state = app.clone();
                // awaria dekodera ma dać brak obrazu, a nie zapytanie bez odpowiedzi
                let made = move || std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| image(&app, &path))).ok().flatten();
                let answer = move |b: Option<Vec<u8>>, last: bool| {
                    let r = http::Response::builder()
                        .status(if b.is_some() { 200 } else { 404 })
                        .header("Content-Type", "image/jpeg")
                        .header("Cache-Control", if b.is_some() && last { "max-age=3600" } else { "no-store" });
                    if let Ok(r) = r.body(b.unwrap_or_default()) {
                        reply.respond(r);
                    }
                };
                if !make {
                    return answer(made(), true);
                }
                let (line, job): (_, Job) = if fast.is_some() {
                    answer(fast, false);
                    let exact = move |wanted: bool| {
                        if wanted {
                            made();
                        }
                    };
                    (&state.later, Box::new(exact))
                } else {
                    (state.queue(small), Box::new(move |wanted| answer(wanted.then(made).flatten(), true)))
                };
                // najpierw najnowsze: przy szybkim przewijaniu starsze już nikogo nie interesują
                let late = {
                    let mut queue = lock(line);
                    queue.push(job);
                    (small && queue.len() > THUMBS).then(|| queue.remove(0))
                };
                if let Some(job) = late {
                    job(false);
                }
                let next = state.clone();
                let pool = if small { &state.thumb_pool } else { &state.view_pool };
                pool.spawn(move || {
                    let mut job = lock(next.queue(small)).pop();
                    if small && job.is_none() {
                        job = lock(&next.later).pop();
                    }
                    if let Some(job) = job {
                        job(true);
                    }
                });
            });
        })
        .invoke_handler(tauri::generate_handler![
            pick,
            initial,
            open,
            snapshot,
            charts,
            mark,
            purge,
            restore,
            reveal,
            edit,
            frame,
            crop_ideas,
            people::people,
            light_plan,
            light_view,
            light_part,
            page_cut,
            light_end,
            raw::raw_open,
            raw::film,
            edits::steps,
            edits::keep_steps,
            edits::set_edits,
            edits::edit_view,
            clip::clip_holes,
            clip::clip_copy,
            clip::clip_save,
            clip::photo_size,
            clip::photo_save,
            recipe::recipe,
            collage::collage_sheet,
            collage::collage_ground,
            collage::collage_save,
            collage::collage_clip,
            collage::collage_open,
            collage::collage_show,
            collage::collage_close,
            ai::ai_state,
            ai::ai_setup,
            ai::ai_folder,
            ai::ai_rules,
            ai::ai_open,
            ai::ai_prepare,
            ai::ai_scores,
            ai::ai_mark,
            ai::ai_plans,
            ai::ai_picks,
            ai::ai_lesson,
            ai::ai_view,
            ai::ai_save,
            ai::ai_forget,
            ai::ai_notes,
            ai::ai_note,
            ai::ai_export,
            originals::original_back,
            recipe::copies,
            recipe::library_copies,
            edits::export,
            edits::export_show,
            edits::match_plan,
            edits::approve,
            edits::approve_state,
            edits::approve_stop,
            edits::approve_check,
            sign::sign_list,
            sign::sign_file,
            sign::sign_add,
            sign::sign_remove,
            sign::sign_undo,
            sign::sign_ground,
            card::card_list,
            card::card_add,
            card::card_remove,
            card::card_undo,
            color::color_styles,
            color::color_sheet,
            color::color_plan,
            preset::look_load,
            preset::look_sheet,
            preset::preset_list,
            preset::preset_use,
            preset::preset_save,
            preset::preset_keep,
            preset::preset_unkeep,
            preset::preset_copy,
            preset::preset_file,
            preset::preset_remove,
            preset::preset_undo,
            color::lut_remove,
            color::lut_undo,
            fullscreen,
            version,
            from_store,
            check_update,
            install_update,
            release_page,
            report,
            show_log,
            library::library,
            library::library_refresh,
            library::library_add,
            library::library_main,
            library::library_remove,
            library::library_heart,
            library::library_star,
            library::library_cover,
            library::session_cover,
            library::library_shot,
            library::library_reveal,
            library::library_adopt,
            library::library_forget,
            library::transfer_check,
            library::transfer,
            library::transfer_undo,
            library::transfer_show,
            library::spare::library_originals,
            library::spare::library_purge_originals,
            library::outside_list,
            library::outside_pick,
            library::transfer_close,
            library::library_purge,
            library::library_purge_raws,
            library::library_session,
            library::library_purge_session,
            library::library_restore,
            library::library_undrop,
            backup::backup_save,
            backup::backup_open,
            backup::backup_load,
            camera::camera,
            camera::camera_makes,
            camera::camera_connect,
            camera::camera_choose,
            camera::camera_answer,
            camera::camera_forget,
            camera::camera_leave,
            camera::camera_halt,
            camera::camera_resume,
            camera::camera_fetch,
            phone::phone,
            phone::phone_open,
            phone::phone_aim,
            phone::phone_code,
            phone::phone_end
        ])
        .build(tauri::generate_context!());
    match window {
        Ok(w) => w.run(|handle, e| {
            if matches!(e, tauri::RunEvent::Exit) {
                if let Some(app) = handle.try_state::<Arc<App>>() {
                    // komputer ma wrócić do swojej sieci, zanim program zniknie
                    app.camera.import.finish();
                    // przerwany w połowie plik ma zniknąć, a nie zostać w folderze
                    app.phone.inbox.end();
                    app.library.finish();
                }
                log::stop();
                // dopiero po zamknięciu dziennika, żeby nowe okno nie uznało tego za awarię
                if let Some(exe) = update::NEXT.get()
                    && let Err(e) = std::process::Command::new(exe).spawn()
                {
                    rfd::MessageDialog::new()
                        .set_title("Gemma PhotoSelector")
                        .set_description(format!("Aktualizacja jest gotowa, ale program nie uruchomił się sam. Otwórz go ponownie.\n\n{e}"))
                        .show();
                }
            }
        }),
        Err(e) => fatal(&e.to_string()),
    }
}
