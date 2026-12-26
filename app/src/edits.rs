//! Poprawki, które czekają na zatwierdzenie: zapamiętanie, pokazanie na zdjęciach, zapis wielu naraz i dopasowanie do wzoru.
use crate::{App, Shared, append, jpg, log};
use photoselector_core::{
    analyze,
    color::Color,
    edit::{Edit, Kit},
    effect::Effects,
    export::Format,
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

fn keep(app: &App, turn: u64, changes: Vec<(usize, Option<Edit>)>) -> Result<(), String> {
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

/// Styl i znak wodny z poprawki.
fn kit(app: &App, e: &Edit) -> Result<Kit, String> {
    Ok(Kit { lut: app.luts.of(&e.color)?, sign: e.sign.as_ref().map(|s| app.signs.get(&s.name, s.back)).transpose()? })
}

/// Gotowy obraz z poprawką. `full`: w jakości zapisu, do oglądania w skali 100%.
pub fn show(app: &App, bytes: &[u8], mut e: Edit, full: bool) -> Result<Vec<u8>, String> {
    // usunięty styl albo znak nie może zabrać podglądu; o braku powie dopiero zapis
    let kit = Kit {
        lut: app.luts.of(&e.color).unwrap_or_else(|_| {
            e.color.style.clear();
            None
        }),
        sign: e.sign.as_ref().and_then(|s| app.signs.get(&s.name, s.back).ok()),
    };
    let (img, icc) = analyze::upright(bytes)?;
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

/// Pyta o miejsce i zapisuje tam plik na stronę internetową. Zdjęcie i biblioteka się nie zmieniają, a bez
/// wybranego miejsca nie dzieje się nic.
#[tauri::command(async)]
pub fn export(turn: u64, id: usize, edit: Edit, format: Format, side: u32, app: Shared, window: tauri::AppHandle) -> Result<Option<Exported>, String> {
    let (root, file) = jpg(&app, turn, id)?;
    let path = root.join(&file.rel);
    let kit = kit(&app, &edit)?;
    let ext = format.ext();
    // zły zapis folderu nie może zatrzymać zapisu zdjęcia
    let last = app.store.read_file::<Web>(WEB).ok().flatten().map(|w| w.dir).filter(|d| d.is_dir());
    let mut dialog = rfd::FileDialog::new().set_title("Zapisz plik na stronę").add_filter(format!("Obraz {} (.{ext})", ext.to_uppercase()), &[ext]);
    if let Some(d) = last.or_else(|| window.path().desktop_dir().ok()) {
        dialog = dialog.set_directory(d);
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let Some(to) = dialog.set_file_name(format!("{name}.{ext}")).save_file() else { return Ok(None) };
    let to = with_ext(to, ext)?;
    let ready = edit.export(&path, &kit, format, side)?;
    ready.save(&to)?;
    log::write("ZAPIS", &format!("{} na stronę: {}", file.rel, to.display()));
    if let Some(dir) = to.parent() {
        let _ = app.store.save_file(WEB, &Web { dir: dir.into() }, false);
    }
    let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    *lock(&app.edits.web) = Some(to);
    Ok(Some(Exported { name, bytes: ready.data.len(), size: ready.size }))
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
    Ok(tauri::ipc::Response::new(show(&app, &app.store.small(&root, &file)?, edit, false)?))
}

fn measure(app: &App, turn: u64, id: usize) -> Result<Arc<Measure>, String> {
    let (root, file) = jpg(app, turn, id)?;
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
#[tauri::command(async)]
pub fn match_plan(turn: u64, id: usize, look: Look, ids: Vec<usize>, parts: Parts, power: f32, app: Shared) -> Result<Vec<Option<Look>>, String> {
    if !look.light.valid() || !look.color.valid() || !power.is_finite() {
        return Err("Nieprawidłowe ustawienia wzoru".into());
    }
    let model = measure(&app, turn, id)?;
    let app: &App = &app;
    Ok(app.thumb_pool.install(|| {
        ids.into_par_iter()
            .with_max_len(1)
            .map(|x| {
                let m = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| measure(app, turn, x))).unwrap_or_else(|_| Err("uszkodzony plik".into()));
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

fn save(app: &App, turn: u64, jobs: &[(usize, Edit)], over: bool) -> Result<Vec<Outcome>, String> {
    let _task = log::task(format!("zapis poprawek, zdjęć {}", jobs.len()));
    let started = std::time::Instant::now();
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
                while !e.stop.load(Ordering::SeqCst)
                    && let Some((id, edit)) = jobs.get(next.fetch_add(1, Ordering::SeqCst))
                {
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(app, turn, *id, edit, over)))
                        .unwrap_or_else(|_| Err("Nie udało się zapisać zdjęcia: uszkodzony plik".into()));
                    if let Err(e) = &r {
                        log::write("BŁĄD", &format!("zapis poprawki: {e}"));
                    }
                    lock(&out).push(match r {
                        Ok((rel, shot)) => Outcome { id: *id, rel, shot: Some(shot), error: None },
                        Err(e) => Outcome { id: *id, rel: String::new(), shot: None, error: Some(e) },
                    });
                    e.done.fetch_add(1, Ordering::SeqCst);
                }
            });
        }
    });
    let out = out.into_inner().unwrap_or_default();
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
    let path = root.join(&file.rel);
    let done = if over {
        overwrite(app, &root, &file, id, edit, &kit)?
    } else {
        let saved = append(app, root, edit.save(&path, &kit)?)?;
        (saved.rel, saved.shot)
    };
    // po nadpisaniu poprawka dotyczyłaby już poprawionego zdjęcia
    keep(app, turn, vec![(id, None)])?;
    Ok(done)
}

fn overwrite(app: &App, root: &Path, file: &FileRef, id: usize, edit: &Edit, kit: &Kit) -> Result<(String, Shot), String> {
    let path = root.join(&file.rel);
    // ocena w tle nie może później wpisać wyniku starego pliku
    let before = lock(&app.project).as_ref().and_then(|p| p.info.get(id)?.clone()).ok_or("To zdjęcie nie ma jeszcze oceny. Spróbuj za chwilę.")?;
    edit.overwrite(root, file, kit)?;
    // nowy plik to nowe zdjęcie: jego historia zaczyna się od zera
    if let Err(e) = app.store.keep_steps(root, file, Vec::new()) {
        log::write("BŁĄD", &e);
    }
    log::write("KOREKTA", &format!("nadpisano {}, poprzednia wersja jest w Koszu", path.display()));
    let (size, mtime) = scan::stat(&path).map_err(|e| format!("Zdjęcie jest zapisane, ale nie udało się go wczytać: {e}"))?;
    let new = FileRef { size, mtime, ..file.clone() };
    let rated = app.store.corrected(root, &new, &before);
    let mut p = lock(&app.project);
    let p = p.as_mut().ok_or("Nie otwarto katalogu")?;
    let old = p.shots[id].clone();
    let signed = photoselector_core::meta::read(&path).is_ok_and(|m| m.signed);
    let shot = Shot { jpg: Some(new.clone()), signed, ..old.clone() };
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

/// Samo zdjęcie, na którym stawia się znak: ramka i znak są poza nim.
pub fn unframed(e: Edit) -> Edit {
    Edit { effects: Effects { frame: None, ..e.effects }, sign: None, ..e }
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
        let open = |app: &App| {
            let (shots, _) = scan::scan(&place);
            let info = shots.iter().map(|s| app.store.analysis(&place, s.source()).ok()).collect();
            *lock(&app.project) = Some(Project {
                root: place.clone(),
                info,
                edits: load(app, &place, &shots).unwrap(),
                shots: Arc::new(shots),
                failed: Default::default(),
                marks: Default::default(),
                pairs: Default::default(),
            });
            app.turn.load(Ordering::SeqCst)
        };
        let turn = open(&app);
        let light = Edit { light: Light { exposure: 0.8, ..Light::default() }, ..Edit::default() };
        let crop = Edit { crop: Some(Crop { w: 0.5, h: 0.5, ..Crop::FULL }), ..Edit::default() };
        keep(
            &app,
            turn,
            vec![(0, Some(light.clone())), (1, Some(crop.clone())), (2, Some(Edit { crop: crop.crop, ..light.clone() })), (3, Some(Edit::default()))],
        )
        .unwrap();
        // poprawki przeżywają ponowne otwarcie katalogu, a zdjęcie na dysku jest nietknięte
        let turn = open(&app);
        let waiting = |app: &App| {
            let mut v: Vec<usize> = lock(&app.project).as_ref().unwrap().edits.keys().copied().collect();
            v.sort_unstable();
            v
        };
        assert_eq!(waiting(&app), [0, 1, 2]);
        let (small, _) = analyze::upright(&show(&app, &std::fs::read(place.join("1.jpg")).unwrap(), of(&app, turn, 1).unwrap(), false).unwrap()).unwrap();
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

        // nadpisanie zostawia oznaczenie, a poprzednia wersja jest w Koszu
        let shot = lock(&app.project).as_ref().unwrap().shots[4].clone();
        lock(&app.project).as_mut().unwrap().marks.insert("4.jpg".into(), SavedMark::new(&shot, Mark::Keep));
        let out = save(&app, turn, &[(4, crop)], true).unwrap();
        let new = out[0].shot.clone().unwrap_or_else(|| panic!("{:?}", out[0].error));
        assert!(new.id == 4 && new.jpg != shot.jpg);
        assert_eq!(lock(&app.project).as_ref().unwrap().marks["4.jpg"].for_shot(&new), Some(Mark::Keep));
        assert_eq!(analyze::upright(&std::fs::read(place.join("4.jpg")).unwrap()).unwrap().0.dimensions(), (150, 100));
        let path = place.join("4.jpg");
        let mine: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| i.original_path() == photoselector_core::trashing::long(&path)).collect();
        assert_eq!(mine.len(), 1);
        trash::os_limited::purge_all(mine).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
