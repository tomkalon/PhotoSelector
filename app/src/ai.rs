//! Praca z Claude Code: przygotowanie folderu wymiany, wczytanie ocen i propozycji, dzienniki i zapis kopii „… AI”.
//!
//! Program nie uruchamia Claude i nie zna jego danych logowania. Biblioteki pilnuje tak: AI dostaje tylko małe
//! kopie bez miejsca na dysku, a jedyny zapis zdjęć robi program, zawsze w nowym folderze.
use crate::{App, Shared, edits, library, log, shell};
use photoselector_core::{
    RgbImage,
    ai::{self, Effort, Entry, Eye, Kind, Model, Note, Photo, Plan, Rates, Setup, Tasks},
    analyze, collage,
    crop::{self, Pattern},
    edit::{Edit, Kit},
    lock,
    scan::{self, FileRef},
    series, store,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FILE: &str = "ai.json";
/// Tyle ostatnich zadań pamięta program.
const JOBS: usize = 40;

/// Dane AI. Tylko program wie, które zdjęcie z zadania jest którym plikiem.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Data {
    setup: Setup,
    jobs: Vec<Job>,
    /// Uwagi z rozmów, które użytkownik uznał za trafne albo nietrafne.
    notes: BTreeMap<String, bool>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Job {
    id: String,
    kind: Kind,
    session: String,
    root: PathBuf,
    /// Czas przygotowania, na przykład 2026-12-27 10:15:00.
    time: String,
    words: String,
    tasks: Tasks,
    model: Model,
    #[serde(default)]
    eye: Option<Eye>,
    photos: Vec<Item>,
    /// Zdania użytkownika o ocenie techniki, zdjęcia i o radach.
    #[serde(default)]
    mine: BTreeMap<usize, bool>,
    #[serde(default)]
    photo: BTreeMap<usize, bool>,
    #[serde(default)]
    fixes: BTreeMap<usize, bool>,
    /// Folder z gotowymi kopiami.
    #[serde(default)]
    saved: Option<PathBuf>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Item {
    name: String,
    file: FileRef,
    rates: Option<Rates>,
    tilt: Option<f32>,
}

fn read(app: &App) -> Result<Data, String> {
    Ok(app.store.read_file(FILE)?.unwrap_or_default())
}
/// Zmienia zapisane dane. Dwa zapisy naraz nie mogą się nadpisać.
fn change<T>(app: &App, f: impl FnOnce(&mut Data) -> Result<T, String>) -> Result<T, String> {
    let _one = lock(&app.ai);
    let mut d = read(app)?;
    let out = f(&mut d)?;
    app.store.save_file(FILE, &d, true)?;
    Ok(out)
}
/// Folder wymiany. Domyślny leży w folderze użytkownika, bo tam otwiera się wiersz poleceń.
fn home(setup: &Setup) -> Result<PathBuf, String> {
    setup
        .dir
        .clone()
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("PhotoSelector").join("ai")))
        .ok_or_else(|| "Wybierz folder wymiany.".into())
}
/// Claude czyta cały folder wymiany, więc nie może to być miejsce ze zdjęciami.
fn safe(app: &App, dir: &Path) -> Result<(), String> {
    if library::has(app, dir) || library::holds(app, dir) {
        Err("Tu są zdjęcia z biblioteki. Wybierz folder poza nią, żeby AI ich nie widziało.".into())
    } else {
        Ok(())
    }
}

#[derive(Serialize)]
pub struct State {
    dir: PathBuf,
    log: PathBuf,
    setup: Setup,
    /// Czy zasady oceniania zmienił użytkownik.
    own: bool,
    jobs: Vec<JobRow>,
    notes: usize,
}
#[derive(Serialize)]
struct JobRow {
    id: String,
    kind: Kind,
    eye: Option<Eye>,
    words: String,
    session: String,
    /// Numer sesji w bibliotece, jeśli nadal w niej jest.
    sid: Option<u32>,
    time: String,
    total: usize,
    ready: usize,
    saved: Option<String>,
}

fn ready(dir: &Path, j: &Job) -> usize {
    let n = j.photos.len();
    let done = j.kind == Kind::Wybor && ai::picks(dir, &j.id, n).is_some();
    if done {
        return n;
    }
    let mut nrs: Vec<usize> = ai::answers(dir, &j.id)
        .iter()
        .flat_map(|a| match j.kind {
            Kind::Ocena => ai::scores(a, n).into_iter().map(|s| s.nr).collect::<Vec<_>>(),
            Kind::Przerobka => ai::plans(a, n, j.tasks).into_iter().map(|p| p.nr).collect(),
            Kind::Wybor => ai::seen(a, n),
        })
        .collect();
    nrs.sort_unstable();
    nrs.dedup();
    // po obejrzeniu wszystkiego zostaje jeszcze sam wybór
    if j.kind == Kind::Wybor { nrs.len().min(n - 1) } else { nrs.len() }
}
fn rules(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(ai::SKILL)).map_or_else(|_| ai::criteria().into(), |t| t.trim_start_matches('\u{feff}').into())
}

#[tauri::command(async)]
pub fn ai_state(app: Shared) -> Result<State, String> {
    let d = read(&app)?;
    let dir = home(&d.setup)?;
    if let Err(e) = write_logs(&d, &dir) {
        log::write("BŁĄD", &format!("dziennik AI: {e}"));
    }
    let row = |j: &Job| JobRow {
        id: j.id.clone(),
        kind: j.kind,
        eye: j.eye,
        words: j.words.clone(),
        session: j.session.clone(),
        sid: library::session_at(&app, &j.root).map(|s| s.0),
        time: j.time.clone(),
        total: j.photos.len(),
        ready: ready(&dir, j),
        saved: j.saved.as_ref().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())),
    };
    let own = rules(&dir).replace("\r\n", "\n").trim() != ai::criteria().replace("\r\n", "\n").trim();
    Ok(State {
        log: d.setup.log.clone().unwrap_or_else(|| dir.clone()),
        own,
        jobs: d.jobs.iter().map(row).collect(),
        notes: ai::notes(&dir).len(),
        setup: d.setup,
        dir,
    })
}

#[tauri::command(async)]
pub fn ai_setup(five: u8, week: u8, model: Model, effort: Effort, app: Shared) -> Result<(), String> {
    change(&app, |d| {
        let s = Setup { five, week, model, effort, ..d.setup.clone() };
        if !s.valid() {
            return Err("Nieprawidłowy próg limitu".into());
        }
        d.setup = s;
        let dir = home(&d.setup)?;
        // próg ma działać od razu, także w trakcie zadania
        if dir.join(ai::MARKER).is_file() { ai::prepare(&dir, &d.setup) } else { Ok(()) }
    })
}

/// Pyta o folder: `log` to miejsce dziennika, a bez niego folder wymiany. Bez wyboru nic się nie zmienia.
#[tauri::command(async)]
pub fn ai_folder(log: bool, app: Shared) -> Result<bool, String> {
    let now = read(&app)?;
    let mut dialog = rfd::FileDialog::new().set_title(if log { "Gdzie zapisywać dziennik AI?" } else { "Folder wymiany z Claude Code" });
    if let Some(p) = home(&now.setup).ok().and_then(|p| p.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf)) {
        dialog = dialog.set_directory(p);
    }
    let Some(path) = dialog.pick_folder() else { return Ok(false) };
    set_folder(&app, log, path)?;
    Ok(true)
}
fn set_folder(app: &App, log: bool, path: PathBuf) -> Result<(), String> {
    // w folderze z innymi plikami powstaje własny podfolder
    let path = if log || ai::usable(&path) { path } else { path.join("PhotoSelector AI") };
    if !log {
        safe(app, &path)?;
        if !ai::usable(&path) {
            return Err("Ten folder nie jest pusty. Wybierz pusty albo nowy.".into());
        }
    }
    change(app, |d| {
        if log {
            d.setup.log = Some(path);
        } else {
            // zadania ze starego folderu tam zostają i nie da się ich już wczytać
            if home(&d.setup).ok().as_ref() != Some(&path) {
                d.jobs.clear();
            }
            ai::prepare(&path, &d.setup)?;
            d.setup.dir = Some(path);
        }
        Ok(())
    })
}

/// Zasady oceniania do pokazania w okienku.
#[tauri::command(async)]
pub fn ai_rules(app: Shared) -> Result<String, String> {
    Ok(rules(&home(&read(&app)?.setup)?).chars().take(12_000).collect())
}
/// Otwiera plik albo folder: `rules`, `dir`, `log` albo `notes`.
#[tauri::command(async)]
pub fn ai_open(what: String, app: Shared) -> Result<(), String> {
    let d = read(&app)?;
    let dir = home(&d.setup)?;
    if !dir.join(ai::MARKER).is_file() {
        safe(&app, &dir)?;
        ai::prepare(&dir, &d.setup)?;
    }
    match what.as_str() {
        "rules" => shell::open(&dir.join(ai::SKILL)),
        "log" | "notes" => {
            let at = d.setup.log.clone().unwrap_or_else(|| dir.clone()).join(if what == "log" { LOG } else { NOTES });
            write_logs(&d, &dir)?;
            if !at.exists() {
                return Err("Dziennik jest jeszcze pusty.".into());
            }
            shell::reveal(&[at]).map(|_| ())
        }
        _ => shell::reveal(&[dir.join(ai::MARKER)]).map(|_| ()),
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Order {
    kind: Kind,
    ids: Vec<u32>,
    words: String,
    tasks: Tasks,
    model: Model,
    effort: Effort,
    eye: Eye,
    /// Ile zdjęć wybrać do wpisu.
    count: usize,
}
/// Przygotowuje zadanie. Zdjęcia są tylko czytane.
#[tauri::command(async)]
pub fn ai_prepare(order: Order, app: Shared) -> Result<String, String> {
    prepare(&app, order)
}
fn prepare(app: &App, o: Order) -> Result<String, String> {
    if o.ids.is_empty() || o.ids.len() > ai::MOST {
        return Err(format!("Wybierz od 1 do {} zdjęć.", ai::MOST));
    }
    if o.kind == Kind::Przerobka && !(o.tasks.style || o.tasks.light || o.tasks.crop) {
        return Err("Zaznacz, co AI ma zrobić.".into());
    }
    if o.kind == Kind::Wybor && !(1..=ai::MOST_PICKS).contains(&o.count) {
        return Err(format!("Można wybrać od 1 do {} zdjęć.", ai::MOST_PICKS));
    }
    let mut spots = app.library.spots(&o.ids);
    let (root, shots, on) = spots.pop().filter(|_| spots.is_empty()).ok_or("Lista zdjęć zmieniła się w międzyczasie. Otwórz okienko jeszcze raz.")?;
    // przerobić da się tylko JPG, a ocenić także RAW
    let mut go: Vec<_> = shots.into_iter().enumerate().filter(|(i, s)| on.contains(i) && (o.kind != Kind::Przerobka || s.jpg.is_some())).map(|x| x.1).collect();
    go.sort_by(scan::order);
    if go.is_empty() {
        return Err("Żadne z tych zdjęć nie ma pliku JPG, a tylko taki da się przerobić.".into());
    }
    let session = root.file_name().unwrap_or(root.as_os_str()).to_string_lossy().into_owned();
    let _task = log::task(format!("przygotowanie dla AI, zdjęć {}", go.len()));
    let mut setup = read(app)?.setup;
    (setup.model, setup.effort, setup.eye) = (o.model, o.effort, o.eye);
    let dir = home(&setup)?;
    safe(app, &dir)?;
    ai::prepare(&dir, &setup)?;
    let time: String = log::now().chars().take(19).collect();
    let stamp = time.replace([':', '-'], "").replace(' ', "-");
    let id = (1..100)
        .map(|n| if n == 1 { format!("{}-{stamp}", o.kind.word()) } else { format!("{}-{stamp}-{n}", o.kind.word()) })
        .find(|id| !ai::job_dir(&dir, id).exists())
        .ok_or("Nie udało się nazwać zadania")?;
    let place = ai::job_dir(&dir, &id);
    std::fs::create_dir_all(place.join("podglady")).map_err(|e| format!("Nie udało się utworzyć folderu zadania: {e}"))?;
    let clean = |e: String| {
        // niedokończone zadanie jest całe nasze i nikt go jeszcze nie widział
        let _ = std::fs::remove_dir_all(&place);
        e
    };
    let jobs: Vec<(usize, &scan::Shot)> = go.iter().enumerate().collect();
    let done = edits::crew(app, &jobs, |(i, s)| {
        let f = s.source();
        let bytes = app.store.view(&root, f)?.0;
        std::fs::write(place.join("podglady").join(format!("{:03}.jpg", i + 1)), small(&bytes)?).map_err(|e| format!("Nie udało się zapisać podglądu: {e}"))?;
        Ok(app.store.analysis(&root, f).ok())
    });
    if done.len() < jobs.len() {
        return Err(clean("Przerwano. Zadanie nie powstało.".into()));
    }
    let mut info = Vec::new();
    for (i, r) in done {
        info.push(r.map_err(|e| clean(format!("{}: {e}", go[i].name)))?);
    }
    let rows = series::group(&go, &info, series::level(1), &mut Default::default());
    let mut row = vec![None; go.len()];
    for (n, r) in rows.iter().filter(|r| r.len() > 1).enumerate() {
        r.iter().for_each(|i| row[*i] = Some(n + 1));
    }
    let rates = |a: &analyze::Analysis| Rates {
        razem: a.total.round(),
        ostrosc: a.sharp.round(),
        ekspozycja: a.expo.round(),
        twarze: a.face.map(f32::round),
        szum: a.noise.map(|v| (v * 10.0).round() / 10.0),
        przepalenia_procent: (a.blown * 1000.0).round() / 10.0,
        czern_procent: (a.crushed * 1000.0).round() / 10.0,
    };
    let photos: Vec<Photo> = go
        .iter()
        .enumerate()
        .map(|(i, s)| Photo {
            nr: i + 1,
            nazwa: s.name.clone(),
            plik: format!("podglady/{:03}.jpg", i + 1),
            seria: row[i],
            aparat: s.settings.words(),
            program: info[i].as_ref().map(rates),
        })
        .collect();
    let words: String = o.words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(600).collect();
    let brief = ai::Brief { kind: o.kind, session: &session, words: &words, tasks: o.tasks, eye: o.eye, count: o.count };
    ai::write_job(&dir, &id, brief, &photos).map_err(clean)?;
    let photos = go
        .iter()
        .zip(&info)
        .map(|(s, a)| Item { name: s.name.clone(), file: s.source().clone(), rates: a.as_ref().map(rates), tilt: a.as_ref().map(|a| a.tilt) })
        .collect();
    let job = Job {
        id: id.clone(),
        kind: o.kind,
        session,
        root,
        time,
        words,
        tasks: o.tasks,
        model: o.model,
        eye: (o.kind != Kind::Przerobka).then_some(o.eye),
        photos,
        mine: BTreeMap::new(),
        photo: BTreeMap::new(),
        fixes: BTreeMap::new(),
        saved: None,
    };
    change(app, |d| {
        (d.setup.model, d.setup.effort, d.setup.eye) = (o.model, o.effort, o.eye);
        d.jobs.insert(0, job);
        d.jobs.truncate(JOBS);
        Ok(())
    })?;
    log::write("AI", &format!("przygotowano {id}, zdjęć {}", go.len()));
    Ok(id)
}
/// Mała kopia bez EXIF, więc także bez miejsca wykonania zdjęcia.
fn small(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let img = collage::photo((Path::new(""), bytes), &Edit::default(), None, &Kit::default(), ai::SIDE)?;
    let flat = RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y).0;
        photoselector_core::Rgb([p[0], p[1], p[2]])
    });
    analyze::encode_live(&flat, None)
}

/// Zadanie, którego odpowiedzi czytamy, i folder wymiany.
fn job(app: &App, id: &str) -> Result<(Job, PathBuf), String> {
    let d = read(app)?;
    let dir = home(&d.setup)?;
    d.jobs.into_iter().find(|j| j.id == id && ai::is_job(id)).map(|j| (j, dir)).ok_or_else(|| "Nie ma już tego zadania.".into())
}
/// Numer zdjęcia w bibliotece, jeśli plik się nie zmienił.
fn number(app: &App, j: &Job, it: &Item) -> Option<u32> {
    let id = app.library.number(&j.root, &it.file);
    app.library.file(id).is_some().then_some(id)
}

#[derive(Serialize)]
pub struct Scored {
    id: Option<u32>,
    name: String,
    program: Option<Rates>,
    #[serde(flatten)]
    ai: ai::Score,
    /// Zdania użytkownika: o zdjęciu, technice i radach.
    mine: [Option<bool>; 3],
}
fn scored(j: &Job, dir: &Path) -> BTreeMap<usize, ai::Score> {
    ai::answers(dir, &j.id).iter().flat_map(|a| ai::scores(a, j.photos.len())).map(|s| (s.nr, s)).collect()
}
/// Nad czym popracować po całej sesji. Przy przykładach są numery z biblioteki.
#[derive(Serialize)]
pub struct Lesson {
    #[serde(flatten)]
    lesson: ai::Lesson,
    ids: BTreeMap<usize, Option<u32>>,
}
#[tauri::command(async)]
pub fn ai_lesson(id: String, app: Shared) -> Result<Option<Lesson>, String> {
    let (j, dir) = job(&app, &id)?;
    let Some(lesson) = ai::lesson(&dir, &j.id, j.photos.len()) else { return Ok(None) };
    let ids = lesson.work.iter().flat_map(|w| &w.photos).map(|nr| (*nr, number(&app, &j, &j.photos[nr - 1]))).collect();
    Ok(Some(Lesson { lesson, ids }))
}
#[tauri::command(async)]
pub fn ai_scores(id: String, app: Shared) -> Result<Vec<Scored>, String> {
    let (j, dir) = job(&app, &id)?;
    let one = |s: ai::Score| {
        let it = &j.photos[s.nr - 1];
        let mine = [&j.photo, &j.mine, &j.fixes].map(|m| m.get(&s.nr).copied());
        Scored { id: number(&app, &j, it), name: it.name.clone(), program: it.rates, mine, ai: s }
    };
    Ok(scored(&j, &dir).into_values().map(one).collect())
}
#[derive(Serialize)]
pub struct Picked {
    #[serde(flatten)]
    pick: ai::Pick,
    id: Option<u32>,
    name: String,
}
/// Zdjęcia wybrane do wpisu, w kolejności publikacji.
#[tauri::command(async)]
pub fn ai_picks(id: String, app: Shared) -> Result<Vec<Picked>, String> {
    let (j, dir) = job(&app, &id)?;
    let one = |pick: ai::Pick| {
        let it = &j.photos[pick.nr - 1];
        Picked { id: number(&app, &j, it), name: it.name.clone(), pick }
    };
    Ok(ai::picks(&dir, &j.id, j.photos.len()).unwrap_or_default().into_iter().map(one).collect())
}

/// Część oceny, do której użytkownik daje kciuk.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Photo,
    Tech,
    Fixes,
}
/// Zdanie użytkownika o ocenie AI. `None` je zdejmuje.
#[tauri::command(async)]
pub fn ai_mark(id: String, nr: usize, part: Part, good: Option<bool>, app: Shared) -> Result<(), String> {
    change(&app, |d| {
        let j = d.jobs.iter_mut().find(|j| j.id == id).ok_or("Nie ma już tego zadania.")?;
        if nr == 0 || nr > j.photos.len() {
            return Err("Nie ma takiego zdjęcia w zadaniu.".into());
        }
        let said = match part {
            Part::Photo => &mut j.photo,
            Part::Tech => &mut j.mine,
            Part::Fixes => &mut j.fixes,
        };
        match good {
            Some(g) => said.insert(nr, g),
            None => said.remove(&nr),
        };
        Ok(())
    })?;
    let d = read(&app)?;
    write_logs(&d, &home(&d.setup)?)
}

fn planned(j: &Job, dir: &Path) -> BTreeMap<usize, Plan> {
    ai::answers(dir, &j.id).iter().flat_map(|a| ai::plans(a, j.photos.len(), j.tasks)).map(|p| (p.nr, p)).collect()
}
#[derive(Serialize)]
pub struct Planned {
    nr: usize,
    id: Option<u32>,
    name: String,
    edit: Edit,
    crop: bool,
    reason: String,
    /// Czy propozycja w ogóle coś zmienia.
    plain: bool,
}
#[tauri::command(async)]
pub fn ai_plans(id: String, app: Shared) -> Result<Vec<Planned>, String> {
    let (j, dir) = job(&app, &id)?;
    let one = |p: Plan| {
        let it = &j.photos[p.nr - 1];
        Planned { nr: p.nr, id: number(&app, &j, it), name: it.name.clone(), plain: !p.crop && p.edit.is_plain(), edit: p.edit, crop: p.crop, reason: p.reason }
    };
    Ok(planned(&j, &dir).into_values().map(one).collect())
}
/// Pełna poprawka. Kadr zawsze liczy program, a AI mówi tylko, czy jest potrzebny.
fn full(p: &Plan, it: &Item, img: &RgbImage) -> Edit {
    let crop = p.crop.then(|| crop::suggest(img, it.tilt, None, Pattern::default()).crop);
    Edit { crop, auto_crop: crop.is_some(), ..p.edit.clone() }
}
/// Zdjęcie z zadania: `after` z propozycją AI, a bez tego takie, jakie widział Claude.
#[tauri::command(async)]
pub fn ai_view(id: String, nr: usize, after: bool, app: Shared) -> Result<tauri::ipc::Response, String> {
    let (j, dir) = job(&app, &id)?;
    let it = nr.checked_sub(1).and_then(|i| j.photos.get(i)).ok_or("Nie ma takiego zdjęcia w zadaniu.")?;
    let bytes =
        std::fs::read(ai::job_dir(&dir, &j.id).join("podglady").join(format!("{nr:03}.jpg"))).map_err(|e| format!("Nie ma podglądu tego zdjęcia: {e}"))?;
    if !after {
        return Ok(tauri::ipc::Response::new(bytes));
    }
    let p = planned(&j, &dir).remove(&nr).ok_or("AI nie przygotowało jeszcze tego zdjęcia.")?;
    let img = analyze::upright(&bytes)?.0;
    let edit = full(&p, it, &img);
    let kit = edits::kit(&app, &edit)?;
    Ok(tauri::ipc::Response::new(analyze::encode_live(&edit.apply(img, &kit)?, None)?))
}

#[derive(Serialize)]
pub struct Saved {
    folder: String,
    done: usize,
    failed: usize,
    error: Option<String>,
}
/// Zapisuje zaznaczone propozycje jako kopie w nowym folderze obok sesji. Oryginały zostają bez zmian.
#[tauri::command(async)]
pub fn ai_save(id: String, nrs: Vec<usize>, app: Shared) -> Result<Saved, String> {
    let out = save(&app, &id, &nrs)?;
    library::refresh(app.inner());
    Ok(out)
}
fn save(app: &App, id: &str, nrs: &[usize]) -> Result<Saved, String> {
    let (j, dir) = job(app, id)?;
    let mut plans = planned(&j, &dir);
    let go: Vec<(Plan, &Item)> = nrs.iter().filter_map(|nr| Some((plans.remove(nr)?, j.photos.get(nr - 1)?))).collect();
    if go.is_empty() {
        return Err("Zaznacz co najmniej jedno zdjęcie.".into());
    }
    if app.library.working() {
        return Err("Poczekaj, aż skończy się przenoszenie zdjęć.".into());
    }
    let above = j.root.parent().filter(|p| library::has(app, p)).unwrap_or(&j.root);
    // sesja wprost w folderze biblioteki dostaje folder obok, a gdy nie ma miejsca wyżej, w środku
    let room = (1..100)
        .map(|n| if n == 1 { format!("{} AI", j.session) } else { format!("{} AI {n}", j.session) })
        .find(|n| !above.join(n).exists())
        .ok_or("Jest już bardzo dużo folderów o tej nazwie.")?;
    let room = library::room(app, None, Some(above), &room)?;
    let _task = log::task(format!("kopie AI, zdjęć {}", go.len()));
    let _operation = lock(&app.operation);
    std::fs::create_dir(&room.root).map_err(|e| format!("Nie udało się utworzyć folderu: {e}"))?;
    let out = edits::crew(app, &go, |(p, it)| {
        let from = j.root.join(&it.file.rel);
        if scan::stat(&from).ok() != Some((it.file.size, it.file.mtime)) {
            return Err(format!("{}: plik zmienił się od przygotowania", it.name));
        }
        let img = analyze::upright(&app.store.view(&j.root, &it.file)?.0)?.0;
        let edit = full(p, it, &img);
        let name = from.file_name().unwrap_or_default();
        if edit.is_plain() {
            // bez zmian: zwykła kopia, żeby folder był kompletny
            let to = room.root.join(name);
            if to.exists() {
                return Err(format!("{}: taki plik już tu jest", it.name));
            }
            return std::fs::copy(&from, &to).map(|_| ()).map_err(|e| format!("{}: {e}", it.name));
        }
        let kit = edits::kit(app, &edit)?;
        edit.save_near(&from, &room.root.join(name), &kit).map_err(|e| format!("{}: {e}", it.name))?;
        // dzięki temu Korekta w nowym folderze znajdzie oryginał
        if let Some(print) = app.store.print_of(&from) {
            app.store.saw_origin(&print, &from);
        }
        Ok(())
    });
    let done = out.iter().filter(|r| r.1.is_ok()).count();
    let errors: Vec<&String> = out.iter().filter_map(|r| r.1.as_ref().err()).collect();
    for e in &errors {
        log::write("BŁĄD", &format!("kopia AI: {e}"));
    }
    if done == 0 {
        let _ = std::fs::remove_dir(&room.root);
        return Err(errors.first().map_or_else(|| "Przerwano. Nic nie zapisano.".into(), |e| (*e).clone()));
    }
    log::write("AI", &format!("zapisano {done} z {} w {}", go.len(), room.root.display()));
    let folder = room.name.clone();
    let first = errors.first().map(|e| (*e).clone());
    let failed = errors.len();
    change(app, |d| {
        if let Some(j) = d.jobs.iter_mut().find(|x| x.id == id) {
            j.saved = Some(room.root);
        }
        Ok(())
    })?;
    Ok(Saved { folder, done, failed, error: first })
}

/// Usuwa zadanie razem z jego małymi kopiami. Zdjęć i zapisanych folderów nie rusza.
#[tauri::command(async)]
pub fn ai_forget(id: String, app: Shared) -> Result<(), String> {
    let (j, dir) = job(&app, &id)?;
    let at = ai::job_dir(&dir, &j.id);
    if at.is_dir() {
        std::fs::remove_dir_all(&at).map_err(|e| format!("Nie udało się usunąć zadania: {e}"))?;
    }
    change(&app, |d| {
        d.jobs.retain(|x| x.id != id);
        Ok(())
    })
}

#[derive(Serialize)]
pub struct NoteRow {
    #[serde(flatten)]
    note: Note,
    /// Zdjęcie w bibliotece i jego ocena, jeśli je znamy.
    shot: Option<u32>,
    program: Option<Rates>,
    good: Option<bool>,
}
fn note_rows(app: &App, d: &Data, dir: &Path) -> Vec<NoteRow> {
    let find = |n: &Note| {
        let same = |i: &&Item| i.name.eq_ignore_ascii_case(n.photo.trim_end_matches(".jpg").trim_end_matches(".JPG"));
        let jobs = d.jobs.iter().filter(|j| n.job.is_empty() || j.id == n.job);
        jobs.flat_map(|j| j.photos.iter().map(move |i| (j, i))).find(|(_, i)| same(i))
    };
    ai::notes(dir)
        .into_iter()
        .map(|n| {
            let hit = find(&n);
            NoteRow { shot: hit.and_then(|(j, i)| number(app, j, i)), program: hit.and_then(|(_, i)| i.rates), good: d.notes.get(&n.id).copied(), note: n }
        })
        .collect()
}
#[tauri::command(async)]
pub fn ai_notes(app: Shared) -> Result<Vec<NoteRow>, String> {
    let d = read(&app)?;
    let dir = home(&d.setup)?;
    Ok(note_rows(&app, &d, &dir))
}
#[tauri::command(async)]
pub fn ai_note(id: String, good: Option<bool>, app: Shared) -> Result<(), String> {
    change(&app, |d| {
        if !ai::notes(&home(&d.setup)?).iter().any(|n| n.id == id) {
            return Err("Nie ma już tej uwagi.".into());
        }
        match good {
            Some(g) => d.notes.insert(id, g),
            None => d.notes.remove(&id),
        };
        Ok(())
    })?;
    let d = read(&app)?;
    write_logs(&d, &home(&d.setup)?)
}

const LOG: &str = "Dziennik AI.md";
const LOG_DATA: &str = "dziennik-ai.json";
const NOTES: &str = "Dziennik uwag.md";

fn entries(d: &Data, dir: &Path) -> Vec<(Vec<Entry>, Option<ai::Lesson>)> {
    let jobs = d.jobs.iter().filter(|j| j.kind == Kind::Ocena);
    jobs.map(|j| {
        let all = scored(j, dir).into_values().map(|s| {
            let it = &j.photos[s.nr - 1];
            Entry {
                data: j.time.chars().take(16).collect(),
                sesja: j.session.clone(),
                okiem: j.eye.map(Eye::word),
                zdjecie: it.name.clone(),
                program: it.rates,
                ocena_zdjecia: s.photo,
                opis: s.story,
                technika: s.tech,
                powod: s.reason,
                poprawki: s.fixes,
                model: j.model.word().into(),
                trafne_zdjecie: j.photo.get(&s.nr).copied(),
                trafna_technika: j.mine.get(&s.nr).copied(),
                trafne_poprawki: j.fixes.get(&s.nr).copied(),
            }
        });
        (all.collect(), ai::lesson(dir, &j.id, j.photos.len()))
    })
    .collect()
}
/// Dzienniki powstają od nowa z odpowiedzi, więc przerwana praca niczego w nich nie psuje.
fn write_logs(d: &Data, dir: &Path) -> Result<(), String> {
    let all = entries(d, dir);
    let to = d.setup.log.as_deref().unwrap_or(dir);
    let put = |name: &str, data: Vec<u8>| {
        let at = to.join(name);
        if std::fs::read(&at).is_ok_and(|old| old == data) {
            Ok(())
        } else {
            store::write(&at, &data).map_err(|e| format!("Nie udało się zapisać pliku {name}: {e}"))
        }
    };
    let flat: Vec<&Entry> = all.iter().flat_map(|j| &j.0).collect();
    if !flat.is_empty() {
        put(LOG, ai::journal(&all).into_bytes())?;
        put(LOG_DATA, serde_json::to_vec_pretty(&flat).map_err(|e| e.to_string())?)?;
    }
    let notes = ai::notes(dir);
    if !notes.is_empty() {
        let mut t = String::from("# Dziennik uwag\n\nUwagi do ocen programu, zapisane podczas rozmów w Claude Code.\n");
        let mut topics: Vec<&str> = Vec::new();
        for n in &notes {
            if !topics.contains(&n.topic.as_str()) {
                topics.push(&n.topic);
            }
        }
        for topic in topics {
            t += &format!("\n## {topic}\n\n");
            for n in notes.iter().filter(|n| n.topic == topic) {
                let mine = d.notes.get(&n.id).map_or("", |g| if *g { " (trafne)" } else { " (nietrafne)" });
                t += &format!("- {}: {}. {}{mine}\n", if n.photo.is_empty() { "bez zdjęcia" } else { &n.photo }, n.text.trim_end_matches('.'), n.reason);
            }
        }
        put(NOTES, t.into_bytes())?;
    }
    Ok(())
}

/// Zapisuje w jednym pliku wszystko, czego trzeba do poprawiania algorytmów. Zdjęć w nim nie ma.
#[tauri::command(async)]
pub fn ai_export(app: Shared, window: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri::Manager;
    let d = read(&app)?;
    let dir = home(&d.setup)?;
    let data = serde_json::json!({ "program": env!("CARGO_PKG_VERSION"), "oceny": entries(&d, &dir).into_iter().flat_map(|j| j.0).collect::<Vec<_>>(), "uwagi": note_rows(&app, &d, &dir) });
    let mut dialog = rfd::FileDialog::new().set_title("Zapisz do poprawek").add_filter("Plik JSON", &["json"]).set_file_name("photoselector-poprawki.json");
    if let Ok(p) = window.path().desktop_dir() {
        dialog = dialog.set_directory(p);
    }
    let Some(to) = dialog.save_file() else { return Ok(None) };
    let to = edits::with_ext(to, "json")?;
    store::write(&to, &serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?).map_err(|e| format!("Nie udało się zapisać pliku: {e}"))?;
    Ok(Some(to.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use photoselector_core::{meta, store::Store};

    fn picture(path: &Path, tint: u8) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let img = RgbImage::from_raw(600, 400, (0..240_000u32).flat_map(|i| [(i % 600 / 3) as u8, (i / 600 / 2) as u8, tint]).collect()).unwrap();
        std::fs::write(path, analyze::encode_copy(&img, None, meta::exif_with_time(1_790_000_000 + i64::from(tint) * 100, 600, 400).as_deref()).unwrap())
            .unwrap();
    }
    struct Room {
        dir: PathBuf,
        app: App,
    }
    impl Room {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("photoselector-app-ai-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            for (i, n) in ["Las/a.jpg", "Las/JPG/b.jpg", "Las/c.jpg", "Morze/d.jpg"].iter().enumerate() {
                picture(&dir.join("Biblioteka").join(n), 60 + 50 * i as u8);
            }
            let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
            app.library.start(&app, &dir.join("Biblioteka"));
            set_folder(&app, false, dir.join("wymiana")).unwrap();
            Self { dir, app }
        }
        fn id(&self, rel: &str) -> u32 {
            let path = self.dir.join("Biblioteka").join(rel);
            self.app.library.reach(&path).unwrap()
        }
        fn order(&self, kind: Kind, all: &[&str]) -> Order {
            Order {
                kind,
                ids: all.iter().map(|r| self.id(r)).collect(),
                words: "Jednolite\n retro".into(),
                tasks: Tasks { style: true, light: true, crop: false },
                model: Model::Haiku,
                effort: Effort::Medium,
                eye: Eye::Family,
                count: 3,
            }
        }
        fn answer(&self, id: &str, text: &str) {
            std::fs::write(ai::job_dir(&self.dir.join("wymiana"), id).join("wyniki").join("01.json"), text).unwrap();
        }
        /// Wszystkie pliki z biblioteki z treścią.
        fn library(&self) -> BTreeMap<PathBuf, Vec<u8>> {
            fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
                for e in std::fs::read_dir(dir).unwrap().flatten() {
                    if e.path().is_dir() {
                        walk(&e.path(), out)
                    } else {
                        out.insert(e.path(), std::fs::read(e.path()).unwrap());
                    }
                }
            }
            let mut out = BTreeMap::new();
            walk(&self.dir.join("Biblioteka"), &mut out);
            out
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_rating_job_hides_places_and_reads_answers() {
        let r = Room::new("ocena");
        let before = r.library();
        let id = prepare(&r.app, r.order(Kind::Ocena, &["Las/a.jpg", "Las/JPG/b.jpg", "Las/c.jpg"])).unwrap();
        let home = ai::job_dir(&r.dir.join("wymiana"), &id);
        for f in ["zadanie.json", "porcje/01.json"] {
            let t = std::fs::read_to_string(home.join(f)).unwrap();
            assert!(t.contains("\"Las\"") != f.starts_with("porcje") && !t.contains("Biblioteka") && !t.contains("JPG/b"), "{f}: {t}");
        }
        // mała kopia nie ma żadnych danych o zdjęciu
        let small = std::fs::read(home.join("podglady/001.jpg")).unwrap();
        assert!(!small.windows(4).any(|w| w == b"Exif") && analyze::upright(&small).unwrap().0.dimensions() == (600, 400));
        r.answer(&id, r#"[{"nr":1,"zdjecie":90,"opis":"Mgła.","technika":82,"powod":"Ostre."},{"nr":3,"ocena":40,"powod":"Ciemne."},{"nr":9,"ocena":40}]"#);
        let (j, dir) = job(&r.app, &id).unwrap();
        assert_eq!((ready(&dir, &j), scored(&j, &dir)[&3].tech, j.words.as_str()), (2, Some(40.0), "Jednolite retro"));
        assert_eq!(number(&r.app, &j, &j.photos[0]), Some(r.id("Las/a.jpg")));
        change(&r.app, |d| {
            d.jobs[0].mine.insert(1, true);
            d.jobs[0].photo.insert(1, false);
            Ok(())
        })
        .unwrap();
        write_logs(&read(&r.app).unwrap(), &dir).unwrap();
        let log = std::fs::read_to_string(dir.join(LOG)).unwrap();
        assert!(log.contains("**Zdjęcie 90** (nietrafne): Mgła.") && log.contains("**Technika 82** (trafne): Ostre.") && dir.join(LOG_DATA).is_file());
        assert_eq!(r.library(), before);
    }

    #[test]
    fn a_choice_is_ready_only_with_the_final_list() {
        let r = Room::new("wybor");
        let id = prepare(&r.app, r.order(Kind::Wybor, &["Las/a.jpg", "Las/JPG/b.jpg", "Las/c.jpg"])).unwrap();
        r.answer(&id, r#"[{"nr":1,"pasuje":82},{"nr":2,"pasuje":5},{"nr":3,"pasuje":40}]"#);
        let (j, dir) = job(&r.app, &id).unwrap();
        assert_eq!(ready(&dir, &j), 2);
        std::fs::write(ai::job_dir(&dir, &id).join("wyniki/wybor.json"), r#"[{"nr":3,"powod":"Na początek."}]"#).unwrap();
        assert_eq!((ready(&dir, &j), j.eye), (3, Some(Eye::Family)));
        for (count, fits) in [(0, false), (ai::MOST_PICKS, true), (ai::MOST_PICKS + 1, false)] {
            assert_eq!(prepare(&r.app, Order { count, ..r.order(Kind::Wybor, &["Las/a.jpg"]) }).is_ok(), fits, "{count}");
        }
    }

    #[test]
    fn a_rework_lands_only_in_a_new_folder() {
        let r = Room::new("przerobka");
        let before = r.library();
        let id = prepare(&r.app, r.order(Kind::Przerobka, &["Las/a.jpg", "Las/JPG/b.jpg", "Las/c.jpg"])).unwrap();
        r.answer(&id, r#"[{"nr":1,"styl":"mono","sila":1,"ekspozycja":0.5},{"nr":2,"styl":"","ekspozycja":0},{"nr":3,"styl":"mono","sila":1}]"#);
        let s = save(&r.app, &id, &[1, 2]).unwrap();
        assert_eq!((s.folder.as_str(), s.done, s.failed), ("Las AI", 2, 0));
        let made = r.dir.join("Biblioteka").join("Las AI");
        let files: Vec<PathBuf> = std::fs::read_dir(&made).unwrap().flatten().map(|e| e.path()).collect();
        assert_eq!(files.len(), 2);
        // czarno-białe z ustawień i zwykła kopia zdjęcia bez zmian
        let grey = files
            .iter()
            .filter(|f| analyze::upright(&std::fs::read(f).unwrap()).unwrap().0.get_pixel(300, 200).0.windows(2).all(|p| p[0].abs_diff(p[1]) < 4))
            .count();
        assert_eq!((grey, std::fs::read(made.join("b.jpg")).unwrap() == before[&r.dir.join("Biblioteka/Las/JPG/b.jpg")]), (1, true));
        // drugi zapis nie dopisuje do pierwszego, a biblioteka poza nowymi folderami jest taka sama
        assert_eq!(save(&r.app, &id, &[3]).unwrap().folder, "Las AI 2");
        let mut now = r.library();
        now.retain(|p, _| !p.to_string_lossy().contains("Las AI"));
        assert_eq!(now, before);
        // zmieniony plik nie dostaje starej propozycji
        picture(&r.dir.join("Biblioteka/Las/a.jpg"), 3);
        assert!(save(&r.app, &id, &[1]).is_err() && !r.dir.join("Biblioteka/Las AI 3").exists());
    }

    #[test]
    fn the_exchange_folder_stays_away_from_photos() {
        let r = Room::new("folder");
        for bad in ["Biblioteka", "Biblioteka/Las/ai"] {
            assert!(set_folder(&r.app, false, r.dir.join(bad)).is_err(), "{bad}");
        }
        std::fs::create_dir_all(r.dir.join("inny")).unwrap();
        std::fs::write(r.dir.join("inny/list.txt"), "x").unwrap();
        set_folder(&r.app, false, r.dir.join("inny")).unwrap();
        assert!(home(&read(&r.app).unwrap().setup).unwrap().ends_with("PhotoSelector AI"));
        assert!(prepare(&r.app, r.order(Kind::Ocena, &["Las/a.jpg", "Morze/d.jpg"])).is_err());
        assert!(prepare(&r.app, Order { tasks: Tasks::default(), ..r.order(Kind::Przerobka, &["Las/a.jpg"]) }).is_err());
    }
}
