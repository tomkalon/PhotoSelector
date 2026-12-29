//! Poprawki, które czekają na zatwierdzenie: zapamiętanie, pokazanie na zdjęciach, zapis wielu naraz i dopasowanie do wzoru.
use crate::{App, Shared, append, jpg, log, recipe::Source};
use photoselector_core::{
    analyze,
    color::{Color, Cubes},
    edit::{Edit, Kit},
    effect::{Effects, Over},
    export::{Format, Ready},
    light::Light,
    lock,
    pattern::{self, Look, Measure, Parts},
    scan::{self, FileRef, Shot},
    steps::{MOST, Step},
    store::SavedMark,
    trashing,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Manager;

#[derive(Default)]
pub struct Edits {
    /// Pomiary zdjęć do dopasowania. Klucz zmienia się razem z plikiem.
    measures: Mutex<HashMap<String, Arc<Measure>>>,
    done: AtomicUsize,
    total: AtomicUsize,
    stop: AtomicBool,
    /// Ostatni plik na stronę, do pokazania w Eksploratorze.
    web: Mutex<Option<PathBuf>>,
}

/// Poprawki otwartego katalogu według numerów ujęć.
pub fn load(app: &App, root: &Path, shots: &[Shot]) -> Result<HashMap<usize, Edit>, String> {
    app.store.edits()?;
    Ok(shots.iter().filter_map(|s| Some((s.id, app.store.edit(root, s.jpg.as_ref()?).filter(Edit::valid)?))).collect())
}

/// Zapamiętuje poprawki. Pliki zdjęć się nie zmieniają.
#[tauri::command(async)]
pub fn set_edits(turn: u64, changes: Vec<(usize, Option<Edit>)>, app: Shared) -> Result<(), String> {
    let _operation = lock(&app.operation);
    if changes.iter().any(|(_, e)| e.as_ref().is_some_and(|e| !e.valid())) {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    keep(&app, turn, changes)
}

/// Historia korekty zdjęcia, od najstarszego kroku.
#[tauri::command(async)]
pub fn steps(turn: u64, id: usize, app: Shared) -> Result<Vec<Step>, String> {
    let (root, file) = jpg(&app, turn, id)?;
    Ok(app.store.steps(&root, &file))
}

/// Zapamiętuje historię razem z ustawieniami zdjęcia.
#[tauri::command(async)]
pub fn keep_steps(turn: u64, id: usize, steps: Vec<Step>, app: Shared) -> Result<(), String> {
    if steps.len() > MOST || steps.iter().any(|s| !s.valid()) {
        return Err("Nieprawidłowa historia zmian".into());
    }
    let _operation = lock(&app.operation);
    let (root, file) = jpg(&app, turn, id)?;
    app.store.keep_steps(&root, &file, steps)
}

pub fn keep(app: &App, turn: u64, changes: Vec<(usize, Option<Edit>)>) -> Result<(), String> {
    let mut p = lock(&app.project);
    let p = p.as_mut().filter(|_| app.turn.load(Ordering::SeqCst) == turn).ok_or("Katalog jest właśnie wczytywany ponownie")?;
    let files: Vec<_> = changes
        .iter()
        .map(|(id, e)| Ok((p.shots.get(*id).and_then(|s| s.jpg.clone()).ok_or("To ujęcie nie ma JPG")?, e.clone())))
        .collect::<Result<_, String>>()?;
    app.store.keep_edits(&p.root, &files)?;
    for (id, e) in changes {
        match e.filter(|e| !e.is_none()) {
            Some(e) => p.edits.insert(id, e),
            None => p.edits.remove(&id),
        };
    }
    Ok(())
}

/// Poprawka ujęcia z adresu obrazu.
pub fn of(app: &App, turn: u64, id: usize) -> Option<Edit> {
    lock(&app.project).as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn)?.edits.get(&id).cloned()
}

/// Style, znak wodny, własne tło i RAW z poprawki.
pub fn kit(app: &App, e: &Edit) -> Result<Kit, String> {
    Ok(Kit {
        raw: e.raw.map(|_| crate::raw::find(app)),
        luts: app.luts.of(&e.color)?,
        sign: e.sign.as_ref().map(|s| app.signs.get(&s.name, s.back)).transpose()?,
        card: e.effects.card().map(|id| app.cards.get(id)).transpose()?,
    })
}

/// To samo do podglądu na żywo: usunięty znak nie może go zabrać, a o braku powie dopiero zapis.
pub fn live_kit(app: &App, e: &Edit) -> Result<Kit, String> {
    let sign = e.sign.as_ref().and_then(|s| app.signs.get(&s.name, s.back).ok());
    Ok(Kit { sign, ..kit(app, &Edit { sign: None, ..e.clone() })? })
}

/// Gotowy obraz z poprawką. `bytes` to zdjęcie `path` w dowolnym rozmiarze. `full`: w jakości zapisu, do oglądania w skali 100%.
pub fn show(app: &App, (path, bytes): (&Path, &[u8]), mut e: Edit, full: bool) -> Result<Vec<u8>, String> {
    // usunięty styl albo znak nie może zabrać podglądu; o braku powie dopiero zapis
    let some = |style: &mut String| {
        app.luts.one(style).unwrap_or_else(|_| {
            style.clear();
            None
        })
    };
    let kit = Kit {
        luts: Cubes(e.color.styles_mut().map(some).collect()),
        sign: e.sign.as_ref().and_then(|s| app.signs.get(&s.name, s.back).ok()),
        card: e.effects.card().and_then(|id| app.cards.get(id).ok()),
        raw: None,
    };
    let (img, icc) = crate::raw::base(app, path, bytes, &mut e, full)?;
    let img = e.apply(img, &kit)?;
    if full { analyze::encode_copy(&img, icc.as_deref(), None) } else { analyze::encode_live(&img, icc.as_deref()) }
}

const WEB: &str = "export.json";
/// Folder, do którego ostatnio trafił plik na stronę.
#[derive(Serialize, Deserialize)]
struct Web {
    dir: PathBuf,
}
/// Zapisany plik na stronę.
#[derive(Serialize)]
pub struct Exported {
    name: String,
    bytes: usize,
    size: (u32, u32),
}

/// Zdjęcie, na które trzeba nałożyć poprawkę: plik ujęcia albo oryginał kopii.
pub fn source(app: &App, root: &Path, file: &FileRef, edit: &Edit) -> Result<PathBuf, String> {
    if !edit.origin {
        return Ok(root.join(&file.rel));
    }
    app.original(root, file).map(|(root, file)| root.join(file.rel)).ok_or_else(|| {
        let name = app.recipe(root, file).map(|r| format!(" ({})", r.name)).unwrap_or_default();
        format!("Nie ma już oryginału tego zdjęcia{name}, więc tych ustawień nie da się zapisać w pliku.")
    })
}

/// Pyta o miejsce i zapisuje tam plik na stronę internetową. Zdjęcie i biblioteka się nie zmieniają, a bez
/// wybranego miejsca nie dzieje się nic.
#[tauri::command(async)]
pub fn export(turn: u64, id: usize, edit: Edit, format: Format, side: u32, app: Shared, window: tauri::AppHandle) -> Result<Option<Exported>, String> {
    let (root, file) = jpg(&app, turn, id)?;
    let path = root.join(&file.rel);
    let ext = format.ext();
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let Some(to) = pick(&app, window.path().desktop_dir().ok(), "Zapisz plik na stronę", &name, ext)? else { return Ok(None) };
    let ready = web(&app, &root, &file, &edit, format, side)?;
    ready.save(&to)?;
    log::write("ZAPIS", &format!("{} na stronę: {}", file.rel, to.display()));
    let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    saved(&app, to);
    Ok(Some(Exported { name, bytes: ready.data.len(), size: ready.size }))
}
/// Pyta w oknie Windows, gdzie zapisać plik. Zaczyna od folderu, w którym zapisano ostatni.
pub fn pick(app: &App, desktop: Option<PathBuf>, title: &str, name: &str, ext: &str) -> Result<Option<PathBuf>, String> {
    // zły zapis folderu nie może zatrzymać zapisu zdjęcia
    let last = app.store.read_file::<Web>(WEB).ok().flatten().map(|w| w.dir).filter(|d| d.is_dir());
    let mut dialog = rfd::FileDialog::new().set_title(title).add_filter(format!("Obraz {} (.{ext})", ext.to_uppercase()), &[ext]);
    if let Some(d) = last.or(desktop) {
        dialog = dialog.set_directory(d);
    }
    dialog.set_file_name(format!("{name}.{ext}")).save_file().map(|to| with_ext(to, ext)).transpose()
}
fn web(app: &App, root: &Path, file: &FileRef, edit: &Edit, format: Format, side: u32) -> Result<Ready, String> {
    let kit = kit(app, edit)?;
    match app.recipe(root, file) {
        // kopia nie ma już przezroczystych miejsc, ale jej przepis wie, gdzie były
        Some(r) if !edit.origin => r.export(edit, &root.join(&file.rel), &kit, format, side),
        _ => edit.export(&source(app, root, file, edit)?, &kit, format, side),
    }
}
/// Zapamiętuje folder na następny raz, a plik do „Pokaż”.
pub fn saved(app: &App, to: PathBuf) {
    if let Some(dir) = to.parent() {
        let _ = app.store.save_file(WEB, &Web { dir: dir.into() }, false);
    }
    *lock(&app.edits.web) = Some(to);
}
/// Dopisuje brakujące rozszerzenie. O zastąpienie takiego pliku okno zapisu nie pytało, więc musi go jeszcze nie być.
pub fn with_ext(path: PathBuf, ext: &str) -> Result<PathBuf, String> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        return Ok(path);
    }
    let mut full = path.into_os_string();
    full.push(format!(".{ext}"));
    let path = PathBuf::from(full);
    if path.exists() { Err(format!("Plik {} już istnieje. Podaj inną nazwę.", path.display())) } else { Ok(path) }
}
/// Pokazuje w Eksploratorze ostatni plik na stronę.
#[tauri::command(async)]
pub fn export_show(app: Shared) -> Result<(), String> {
    let Some(path) = lock(&app.edits.web).clone() else { return Ok(()) };
    crate::shell::reveal(&[path]).map(|_| ())
}

/// Kafelek z poprawką, która nie jest jeszcze zapamiętana.
#[tauri::command(async)]
pub fn edit_view(turn: u64, id: usize, edit: Edit, app: Shared) -> Result<tauri::ipc::Response, String> {
    if !edit.valid() {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let (root, file) = jpg(&app, turn, id)?;
    let (root, file, edit) = app.seen(root, file, Some(edit));
    let small = app.store.small(&root, &file)?;
    let path = root.join(&file.rel);
    Ok(tauri::ipc::Response::new(edit.map_or(Ok(small.clone()), |e| show(&app, (&path, &small), e, false))?))
}

fn measure(app: &App, (root, file, _): Source) -> Result<Arc<Measure>, String> {
    let key = app.store.stamp(&root, &file);
    if let Some(m) = lock(&app.edits.measures).get(&key) {
        return Ok(m.clone());
    }
    let m = Arc::new(Measure::new(&analyze::upright(&app.store.small(&root, &file)?)?.0));
    let mut all = lock(&app.edits.measures);
    if all.len() > 20_000 {
        all.clear();
    }
    all.insert(key, m.clone());
    Ok(m)
}

/// Ustawienia, z którymi podane zdjęcia wyglądają jak wzór `id`. Zdjęcie, którego nie da się odczytać, nie dostaje żadnych.
/// `work`: kopie, których ustawienia dotyczą oryginału, na przykład otwarta teraz w Korekcie.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)] // to pola wysyłane z okna
pub fn match_plan(
    turn: u64,
    id: usize,
    look: Look,
    ids: Vec<usize>,
    parts: Parts,
    power: f32,
    work: Option<Vec<usize>>,
    app: Shared,
) -> Result<Vec<Option<Look>>, String> {
    if !look.light.valid() || !look.color.valid() || !power.is_finite() {
        return Err("Nieprawidłowe ustawienia wzoru".into());
    }
    let app: &App = &app;
    let from = |x: usize| if work.as_ref().is_some_and(|w| w.contains(&x)) { app.work(turn, x) } else { app.shown(turn, x) };
    let model = measure(app, from(id)?)?;
    Ok(app.thumb_pool.install(|| {
        ids.into_par_iter()
            .with_max_len(1)
            .map(|x| {
                let m = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| measure(app, from(x)?))).unwrap_or_else(|_| Err("uszkodzony plik".into()));
                m.inspect_err(|e| log::write("BŁĄD", &format!("dopasowanie do wzoru: {e}"))).ok().map(|m| pattern::fit(&model, &look, &m, &parts, power))
            })
            .collect()
    }))
}

#[derive(Serialize)]
pub struct Outcome {
    id: usize,
    rel: String,
    /// Kopia albo zdjęcie po nadpisaniu.
    shot: Option<Shot>,
    error: Option<String>,
}

/// Zapisuje poprawki na dysku: jako kopie obok oryginałów albo w ich miejscu. Zapisane przestają czekać.
#[tauri::command(async)]
pub fn approve(turn: u64, jobs: Vec<(usize, Edit)>, over: bool, app: Shared) -> Result<Vec<Outcome>, String> {
    let _operation = lock(&app.operation);
    save(&app, turn, &jobs, over)
}

/// Kilka zdjęć naraz, z postępem i przyciskiem „Przerwij”. Wynik to miejsce na liście i to, co wyszło, w kolejności listy.
pub fn crew<J: Sync, T: Send>(app: &App, jobs: &[J], f: impl Fn(&J) -> Result<T, String> + Sync) -> Vec<(usize, Result<T, String>)> {
    let e = &app.edits;
    e.done.store(0, Ordering::SeqCst);
    e.total.store(jobs.len(), Ordering::SeqCst);
    e.stop.store(false, Ordering::SeqCst);
    let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    // każde zdjęcie jest w pamięci w pełnej rozdzielczości, więc tylko kilka naraz
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 3).min(jobs.len());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while !e.stop.load(Ordering::SeqCst) {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(j) = jobs.get(i) else { break };
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(j)))
                        .unwrap_or_else(|_| Err("Nie udało się zapisać zdjęcia: uszkodzony plik".into()));
                    lock(&out).push((i, r));
                    e.done.fetch_add(1, Ordering::SeqCst);
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap_or_default();
    out.sort_by_key(|x| x.0);
    out
}

fn save(app: &App, turn: u64, jobs: &[(usize, Edit)], over: bool) -> Result<Vec<Outcome>, String> {
    let _task = log::task(format!("zapis poprawek, zdjęć {}", jobs.len()));
    let started = std::time::Instant::now();
    let out: Vec<Outcome> = crew(app, jobs, |(id, edit)| one(app, turn, *id, edit, over))
        .into_iter()
        .map(|(i, r)| match r {
            Ok((rel, shot)) => Outcome { id: jobs[i].0, rel, shot: Some(shot), error: None },
            Err(e) => {
                log::write("BŁĄD", &format!("zapis poprawki: {e}"));
                Outcome { id: jobs[i].0, rel: String::new(), shot: None, error: Some(e) }
            }
        })
        .collect();
    log::write(
        "POPRAWKI",
        &format!(
            "{}: {} z {} w {:.1} s",
            if over { "nadpisano" } else { "zapisano kopie" },
            out.iter().filter(|o| o.shot.is_some()).count(),
            jobs.len(),
            started.elapsed().as_secs_f32()
        ),
    );
    Ok(out)
}

fn one(app: &App, turn: u64, id: usize, edit: &Edit, over: bool) -> Result<(String, Shot), String> {
    if edit.is_none() {
        return Err("To zdjęcie nie ma poprawek".into());
    }
    let kit = kit(app, edit)?;
    let (root, file) = jpg(app, turn, id)?;
    let mut from = source(app, &root, &file, edit)?;
    let done = if over {
        let done = overwrite(app, &root, &file, id, edit, (&from, &kit))?;
        from = done.2;
        (done.0, done.1)
    } else {
        let saved = append(app, root.clone(), edit.save_near(&from, &root.join(&file.rel), &kit)?)?;
        (saved.rel, saved.shot)
    };
    // oryginału szukamy potem w tym miejscu, także gdy kopia trafi do innego folderu
    if let Some(r) = done.1.jpg.as_ref().and_then(|f| app.recipe(&root, f)) {
        app.store.saw_origin(&r.from, &from);
    }
    // po nadpisaniu poprawka dotyczyłaby już poprawionego zdjęcia
    keep(app, turn, vec![(id, None)])?;
    Ok(done)
}

fn overwrite(app: &App, root: &Path, file: &FileRef, id: usize, edit: &Edit, (from, kit): (&Path, &Kit)) -> Result<(String, Shot, PathBuf), String> {
    let path = root.join(&file.rel);
    // ocena w tle nie może później wpisać wyniku starego pliku
    let before = lock(&app.project).as_ref().and_then(|p| p.info.get(id)?.clone()).ok_or("To zdjęcie nie ma jeszcze oceny. Spróbuj za chwilę.")?;
    let original = edit.overwrite_from(from, root, file, kit)?;
    log::write("KOREKTA", &format!("nadpisano {}, oryginał: {}", path.display(), original.display()));
    let (rel, shot) = replaced(app, root, file, id, |new| app.store.corrected(root, new, &before))?;
    Ok((rel, shot, original))
}

/// Pod nazwą zdjęcia `id` jest już inny plik. Lista, ocena i oznaczenie mają dotyczyć jego.
pub fn replaced(
    app: &App,
    root: &Path,
    file: &FileRef,
    id: usize,
    rate: impl FnOnce(&FileRef) -> Result<analyze::Analysis, String>,
) -> Result<(String, Shot), String> {
    let path = root.join(&file.rel);
    // nowy plik to nowe zdjęcie: jego historia zaczyna się od zera
    if let Err(e) = app.store.keep_steps(root, file, Vec::new()) {
        log::write("BŁĄD", &e);
    }
    let (size, mtime) = scan::stat(&path).map_err(|e| format!("Zdjęcie jest zapisane, ale nie udało się go wczytać: {e}"))?;
    let new = FileRef { size, mtime, ..file.clone() };
    let rated = rate(&new);
    let mut p = lock(&app.project);
    let p = p.as_mut().ok_or("Nie otwarto katalogu")?;
    let old = p.shots[id].clone();
    let meta = photoselector_core::meta::read(&path).unwrap_or_default();
    let shot = Shot { jpg: Some(new.clone()), signed: meta.signed, recipe: meta.recipe, collage: meta.collage, ..old.clone() };
    Arc::make_mut(&mut p.shots)[id] = shot.clone();
    p.pairs.forget(id);
    match rated {
        Ok(a) => p.info[id] = Some(a),
        Err(e) => {
            log::write("BŁĄD", &format!("ocena {}: {e}", path.display()));
            p.info[id] = None;
            p.failed.insert(id, e);
        }
    }
    // oznaczenie dotyczyło starego pliku, a zdjęcie jest to samo
    if let Some(mark) = p.marks.get(&new.rel).and_then(|m| m.for_shot(&old)) {
        p.marks.insert(new.rel.clone(), SavedMark::new(&shot, mark));
        if let Err(e) = app.store.save_marks(root, &p.marks, [&p.shots[id].source().rel]) {
            log::write("BŁĄD", &format!("oznaczenie po nadpisaniu: {e}"));
        }
    }
    Ok((new.rel, shot))
}

/// Ile zdjęć jest już zapisanych i ile ma być.
#[tauri::command(async)]
pub fn approve_state(app: Shared) -> (usize, usize) {
    (app.edits.done.load(Ordering::SeqCst), app.edits.total.load(Ordering::SeqCst))
}

/// Kończy po zdjęciach, które się właśnie zapisują.
#[tauri::command(async)]
pub fn approve_stop(app: Shared) {
    app.edits.stop.store(true, Ordering::SeqCst);
}

/// Czy poprzednie wersje zmieszczą się w Koszu. `true`: tak, ale wypchną z niego najstarsze pliki.
#[tauri::command(async)]
pub fn approve_check(turn: u64, ids: Vec<usize>, app: Shared) -> Result<bool, String> {
    let files: Vec<_> = ids.iter().map(|id| jpg(&app, turn, *id)).collect::<Result<_, _>>()?;
    let Some((root, _)) = files.first() else { return Ok(false) };
    trashing::crowded(root, files.iter().map(|f| f.1.size).sum())
}

/// Samo zdjęcie, na którym stawia się znak: ramki, tło i znak są poza nim.
pub fn unframed(e: Edit) -> Edit {
    let over = e.effects.over.map(|o| Over { frame: None, ..o });
    Edit { effects: Effects { frame: None, over, page: None, back: None, caption: None, ..e.effects }, sign: None, ..e }
}

/// Które części poprawki pokazać przy danym rodzaju obrazu: „o” żadnej, „c” sam kadr, „t” same tony i kolor, „m” wszystko oprócz znaku i ramki.
pub fn part(kind: &str, e: Option<Edit>) -> (&str, Option<Edit>) {
    let (kind, e) = match kind {
        "oview" | "othumb" => (&kind[1..], None),
        "cview" => (&kind[1..], e.map(|e| Edit { light: Light::default(), color: Color::default(), effects: Effects::default(), sign: None, ..e })),
        "tview" | "tthumb" => (&kind[1..], e.map(|e| Edit { crop: None, effects: Effects::default(), sign: None, ..e })),
        "mview" | "mthumb" => (&kind[1..], e.map(unframed)),
        _ => (kind, e),
    };
    (kind, e.filter(|e| !e.is_none()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Project;
    use photoselector_core::{
        RgbImage,
        crop::Crop,
        store::{Mark, Store},
    };

    fn open(app: &App, place: &Path) -> u64 {
        let (shots, _) = scan::scan(place);
        let info = shots.iter().map(|s| app.store.analysis(place, s.source()).ok()).collect();
        *lock(&app.project) = Some(Project {
            root: place.into(),
            info,
            edits: load(app, place, &shots).unwrap(),
            shots: Arc::new(shots),
            failed: Default::default(),
            marks: Default::default(),
            pairs: Default::default(),
        });
        app.turn.load(Ordering::SeqCst)
    }

    #[test]
    fn many_edits_are_saved_at_once_and_stop_waiting() {
        let dir = std::env::temp_dir().join(format!("photoselector-app-poprawki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("Las");
        std::fs::create_dir_all(&place).unwrap();
        let img = RgbImage::from_raw(300, 200, (0..60_000u32).flat_map(|i| [(i % 300 / 2) as u8, (i / 300) as u8, 90]).collect()).unwrap();
        for n in 0..5 {
            std::fs::write(place.join(format!("{n}.jpg")), analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        }
        let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        let turn = open(&app, &place);
        let light = Edit { light: Light { exposure: 0.8, ..Light::default() }, ..Edit::default() };
        let crop = Edit { crop: Some(Crop { w: 0.5, h: 0.5, ..Crop::FULL }), ..Edit::default() };
        keep(
            &app,
            turn,
            vec![(0, Some(light.clone())), (1, Some(crop.clone())), (2, Some(Edit { crop: crop.crop, ..light.clone() })), (3, Some(Edit::default()))],
        )
        .unwrap();
        // poprawki przeżywają ponowne otwarcie katalogu, a zdjęcie na dysku jest nietknięte
        let turn = open(&app, &place);
        let waiting = |app: &App| {
            let mut v: Vec<usize> = lock(&app.project).as_ref().unwrap().edits.keys().copied().collect();
            v.sort_unstable();
            v
        };
        assert_eq!(waiting(&app), [0, 1, 2]);
        let (small, _) =
            analyze::upright(&show(&app, (&place.join("1.jpg"), &std::fs::read(place.join("1.jpg")).unwrap()), of(&app, turn, 1).unwrap(), false).unwrap())
                .unwrap();
        assert_eq!(small.dimensions(), (150, 100));
        assert!(
            part("oview", of(&app, turn, 1)) == ("view", None)
                && part("tthumb", of(&app, turn, 1)) == ("thumb", None)
                && part("cview", of(&app, turn, 2)) == ("view", Some(crop.clone()))
        );

        let jobs: Vec<_> = [0, 1, 2].map(|i| (i, of(&app, turn, i).unwrap())).into_iter().chain([(9, light.clone())]).collect();
        let out = save(&app, turn, &jobs, false).unwrap();
        let mut names: Vec<_> = out.iter().filter_map(|o| o.shot.as_ref().map(|_| o.rel.clone())).collect();
        names.sort();
        assert_eq!(names, ["0_korekta.jpg", "1_kadr.jpg", "2_korekta.jpg"]);
        // zdjęcia, którego nie ma, nie da się zapisać, ale nie zatrzymuje to pozostałych
        assert_eq!(out.iter().filter(|o| o.error.is_some()).map(|o| o.id).collect::<Vec<_>>(), [9]);
        assert!(waiting(&app).is_empty() && app.store.edits().unwrap().is_empty());
        {
            let p = lock(&app.project);
            let p = p.as_ref().unwrap();
            assert!(p.shots.len() == 8 && p.info.len() == 8 && p.shots.iter().enumerate().all(|(i, s)| s.id == i) && p.info.iter().all(Option::is_some));
        }

        // nadpisanie zostawia oznaczenie, a oryginał jest obok, w ukrytym folderze
        let old = std::fs::read(place.join("4.jpg")).unwrap();
        let shot = lock(&app.project).as_ref().unwrap().shots[4].clone();
        lock(&app.project).as_mut().unwrap().marks.insert("4.jpg".into(), SavedMark::new(&shot, Mark::Keep));
        let out = save(&app, turn, &[(4, crop)], true).unwrap();
        let new = out[0].shot.clone().unwrap_or_else(|| panic!("{:?}", out[0].error));
        assert!(new.id == 4 && new.jpg != shot.jpg);
        assert_eq!(lock(&app.project).as_ref().unwrap().marks["4.jpg"].for_shot(&new), Some(Mark::Keep));
        assert_eq!(analyze::upright(&std::fs::read(place.join("4.jpg")).unwrap()).unwrap().0.dimensions(), (150, 100));
        assert_eq!(std::fs::read(&photoselector_core::kept::all(&place.join("4.jpg"))[0]).unwrap(), old);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_overwritten_photo_goes_back_to_its_original() {
        use photoselector_core::kept;
        let dir = std::env::temp_dir().join(format!("photoselector-app-oryginal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("Las");
        std::fs::create_dir_all(&place).unwrap();
        let img = RgbImage::from_raw(300, 200, (0..60_000u32).flat_map(|i| [(i % 300 / 2) as u8, (i / 300) as u8, 90]).collect()).unwrap();
        let path = place.join("a.jpg");
        std::fs::write(&path, analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        let old = std::fs::read(&path).unwrap();
        let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        let turn = open(&app, &place);
        let edit = Edit { light: Light { exposure: 0.8, ..Light::default() }, crop: Some(Crop { w: 0.5, h: 0.5, ..Crop::FULL }), ..Edit::default() };
        let copy = save(&app, turn, &[(0, edit.clone())], false).unwrap()[0].shot.clone().unwrap();
        lock(&app.project).as_mut().unwrap().marks.insert("a.jpg".into(), SavedMark::new(&Shot { id: 0, ..scan::one(&place, &path).unwrap() }, Mark::Keep));
        save(&app, turn, &[(0, edit)], true).unwrap();
        // suwaki nadpisanego zdjęcia i zapisanej wcześniej kopii nadal zaczynają od oryginału
        for id in [0, copy.id] {
            let (root, file, start) = app.work(turn, id).unwrap();
            assert!(start.unwrap().origin && std::fs::read(root.join(&file.rel)).unwrap() == old);
        }
        let start = app.work(turn, 0).unwrap().2.unwrap();
        save(&app, turn, &[(0, Edit { light: Light { exposure: -0.5, ..Light::default() }, ..start })], true).unwrap();
        let second = std::fs::read(&path).unwrap();
        assert_eq!(kept::all(&path).len(), 1);

        // przywrócenie oddaje identyczny plik i oznaczenie, a obecna wersja zostaje jako kopia, którą można dalej zmieniać
        let r = crate::originals::back(&app, turn, 0, true).unwrap();
        assert!(std::fs::read(&path).unwrap() == old && !r.shot.recipe && r.shot.id == 0);
        assert_eq!(lock(&app.project).as_ref().unwrap().marks["a.jpg"].for_shot(&r.shot), Some(Mark::Keep));
        let kept_copy = r.copy.unwrap();
        assert_eq!(r.copy_rel.as_deref(), Some("a_korekta2.jpg"));
        assert_eq!(photoselector_core::recipe::print(&std::fs::read(place.join("a_korekta2.jpg")).unwrap()), photoselector_core::recipe::print(&second));
        for id in [copy.id, kept_copy.id] {
            assert_eq!(app.work(turn, id).unwrap().1.rel, "a.jpg");
        }
        assert!(kept::all(&path).is_empty() && !place.join(kept::DIR).exists());
        // drugi raz nie ma czego przywracać i nic się nie zmienia
        assert!(crate::originals::back(&app, turn, 0, false).is_err() && std::fs::read(&path).unwrap() == old);
        // zatrzymana wersja jest zwykłą kopią i nie sięga po oryginał nadpisanego później zdjęcia
        save(&app, turn, &[(0, Edit { light: Light { exposure: 0.2, ..Light::default() }, ..Edit::default() })], true).unwrap();
        assert!(kept::all(&place.join("a_korekta2.jpg")).is_empty() && kept::all(&path).len() == 1);
        assert_eq!(crate::originals::of(&place, &lock(&app.project).as_ref().unwrap().shots[0]).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn copies_can_be_changed_again_from_their_original() {
        let dir = std::env::temp_dir().join(format!("photoselector-app-przepis-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("Las");
        std::fs::create_dir_all(&place).unwrap();
        let img = RgbImage::from_raw(300, 200, (0..60_000u32).flat_map(|i| [(i % 300 / 2) as u8, (i / 300) as u8, 90]).collect()).unwrap();
        std::fs::write(place.join("a.jpg"), analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        let turn = open(&app, &place);
        let light = Light { exposure: 0.8, ..Light::default() };
        let first = Edit { light, crop: Some(Crop { w: 0.5, h: 0.5, ..Crop::FULL }), ..Edit::default() };
        let copy = save(&app, turn, &[(0, first.clone())], false).unwrap()[0].shot.clone().unwrap();
        let (root, file, start) = app.work(turn, copy.id).unwrap();
        // Korekta kopii zaczyna od jej ustawień na oryginale, a lista zdjęć nadal pokazuje sam plik
        assert!(copy.recipe && file.rel == "a.jpg" && app.wide(&place, copy.jpg.as_ref().unwrap()) == Some([300, 200]));
        assert_eq!(start, Some(Edit { origin: true, ..first.clone() }));
        assert_eq!(app.shown(turn, copy.id).unwrap().1.rel, copy.jpg.as_ref().unwrap().rel);

        // kopia kopii powstaje z oryginału, więc kadr nie nakłada się drugi raz
        let more = Edit { light: Light { exposure: -0.4, ..light }, ..start.unwrap() };
        keep(&app, turn, vec![(copy.id, Some(more.clone()))]).unwrap();
        assert_eq!(app.shown(turn, copy.id).unwrap(), (root, file, Some(more.clone())));
        let out = save(&app, turn, &[(copy.id, more.clone())], false).unwrap();
        let second = out[0].shot.clone().unwrap_or_else(|| panic!("{:?}", out[0].error));
        assert_eq!(out[0].rel, "a_korekta2.jpg");
        assert_eq!(analyze::upright(&std::fs::read(place.join(&out[0].rel)).unwrap()).unwrap().0.dimensions(), (150, 100));

        // bez pierwszej kopii i po przeniesieniu oryginału druga działa dalej
        std::fs::remove_file(place.join(&copy.jpg.unwrap().rel)).unwrap();
        let away = dir.join("b.jpg");
        std::fs::rename(place.join("a.jpg"), &away).unwrap();
        assert!(app.original(&place, second.jpg.as_ref().unwrap()).is_none());
        let r = app.recipe(&place, second.jpg.as_ref().unwrap()).unwrap();
        app.store.saw_origin(&r.from, &away);
        assert_eq!(app.work(turn, second.id).unwrap().1.rel, "b.jpg");

        // bez oryginału widać gotową kopię, a zapis mówi, czego brakuje, i niczego nie zmienia
        std::fs::remove_file(&away).unwrap();
        let (_, file, edit) = app.work(turn, second.id).unwrap();
        assert!(edit.is_none() && Some(&file) == second.jpg.as_ref());
        for over in [false, true] {
            let out = save(&app, turn, &[(second.id, more.clone())], over).unwrap();
            assert!(out[0].error.as_ref().unwrap().contains("a.jpg"), "{:?}", out[0].error);
        }
        assert_eq!(std::fs::read_dir(&place).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Znak dodany do zdjęcia jest w każdym następnym pliku: z Korekty i z dyskietki, w kopii i w zdjęciu nadpisanym.
    #[test]
    fn the_sign_stays_in_every_next_file() {
        use crate::{clip, collage::Kind};
        use photoselector_core::sign::Sign;
        let dir = std::env::temp_dir().join(format!("photoselector-app-znak-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("Las");
        std::fs::create_dir_all(&place).unwrap();
        let flat = |w: u32, h: u32, p: [u8; 3]| analyze::encode_copy(&RgbImage::from_raw(w, h, p.repeat((w * h) as usize)).unwrap(), None, None).unwrap();
        std::fs::write(dir.join("znak.jpg"), flat(80, 40, [250, 10, 10])).unwrap();
        for n in ["a.jpg", "b.jpg"] {
            std::fs::write(place.join(n), flat(300, 200, [40, 90, 60])).unwrap();
        }
        let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        let png = Edit::default().export(&dir.join("znak.jpg"), &Kit::default(), Format::Png, 0).unwrap().data;
        let name = app.signs.add("znak", &png).unwrap();
        let turn = open(&app, &place);
        let sign = Some(Sign { name, x: 1.0, y: 1.0, size: 0.3, power: 1.0, back: Default::default() });
        let red = |data: &[u8]| {
            let img = if data.starts_with(b"\x89PNG") { image::load_from_memory(data).unwrap().into_rgb8() } else { analyze::upright(data).unwrap().0 };
            img.pixels().filter(|p| p.0[0] > 150 && p.0[1] < 90).count() * 100 / img.pixels().count()
        };
        let crop = Some(Crop { w: 0.8, h: 0.8, ..Crop::FULL });
        for (id, over) in [(0, false), (1, true)] {
            // najpierw kadr, a znak dopiero na gotowym pliku, tak jak przy zwykłej pracy
            let cut = save(&app, turn, &[(id, Edit { crop, ..Edit::default() })], over).unwrap()[0].shot.clone().unwrap();
            let done = save(&app, turn, &[(cut.id, Edit { sign: sign.clone(), ..Edit::default() })], over).unwrap()[0].shot.clone().unwrap();
            let file = done.jpg.clone().unwrap();
            let start = app.work(turn, done.id).unwrap().2.unwrap();
            assert!(start.sign.is_some() && red(&std::fs::read(place.join(&file.rel)).unwrap()) >= 3, "{over}");
            let lighter = Edit { light: Light { exposure: 0.3, ..Light::default() }, ..start };
            for side in [0, 150] {
                assert!(red(&web(&app, &place, &file, &lighter, Format::Png, side).unwrap().data) >= 3, "Korekta {over} {side}");
                for kind in [Kind::Jpg, Kind::Png] {
                    assert!(red(&clip::file_of(&app, place.clone(), file.clone(), kind, side).unwrap()) >= 3, "dyskietka {over} {side}");
                }
            }
            keep(&app, turn, vec![(done.id, Some(lighter))]).unwrap();
            assert!(red(&clip::file_of(&app, place.clone(), file, Kind::Png, 0).unwrap()) >= 3, "z poprawką {over}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
