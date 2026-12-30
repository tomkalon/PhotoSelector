//! Import z aparatu w oknie: polecenia, folder docelowy i kolejka. Z aparatem rozmawia `photoselector_camera::import`.
use crate::{App, Shared, library, log};
use photoselector_camera::import::{Air, Import, Radio, Run, Task, View};
use photoselector_camera::makes::{self, MAKES, Make};
use photoselector_camera::nikon::{self, Direct, Home, Own};
use photoselector_camera::vault::Vault;
use photoselector_core::{analyze, lock, scan, scan::FileRef, store::Fate, store::Store, transfer};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct Camera {
    pub import: Arc<Import>,
    trip: Mutex<Option<Trip>>,
    /// Ostatnia droga do aparatu, do dokończenia przerwanej kolejki.
    route: Mutex<Route>,
    /// Zapamiętana sieć aparatu.
    vault: Arc<Vault>,
}

/// Marka, sposób łączenia i początek nazw zdjęć w aparacie.
#[derive(Clone, Default, Deserialize)]
pub struct Route {
    make: String,
    way: String,
    prefix: String,
}

/// Dokąd idzie bieżąca kolejka.
#[derive(Clone, Serialize)]
struct Trip {
    name: String,
    /// Pusty, gdy RAW-y wracają do kilku różnych sesji.
    root: Option<PathBuf>,
}

#[derive(Serialize)]
pub struct Answer {
    #[serde(flatten)]
    view: View,
    trip: Option<Trip>,
    /// Nazwa i czas zdjęć usuniętych kiedyś w programie. Tylko na początku połączenia.
    gone: Vec<(String, i64)>,
    /// Hasło do Wi-Fi aparatu jest zapamiętane.
    saved: bool,
}

#[derive(Deserialize)]
pub struct Order {
    items: Vec<Item>,
    /// Istniejąca sesja albo nowy folder `name` w `place`.
    target: Option<u32>,
    place: Option<PathBuf>,
    name: String,
    /// Przybliżony rozmiar. Dokładny aparat podaje dopiero przy pobieraniu.
    need: u64,
}
#[derive(Deserialize)]
struct Item {
    handle: u32,
    jpg: bool,
    raw: bool,
    /// Sesja, w której leży już JPG. RAW trafi obok niego.
    session: Option<u32>,
}

impl Camera {
    pub fn new(store: &Store) -> Self {
        Self { import: Arc::default(), trip: Mutex::default(), route: Mutex::default(), vault: Arc::new(Vault::new(store.camera())) }
    }
    pub fn working(&self) -> bool {
        self.import.working()
    }
    /// Pobrany plik pod adresem `/d…/<kolejka>/<numer>`.
    pub fn file(&self, serial: u32, n: usize) -> Option<(PathBuf, FileRef)> {
        let (dir, rel) = self.import.file(serial, n)?;
        let (size, mtime) = scan::stat(&dir.join(&rel)).ok()?;
        Some((dir, FileRef { rel, size, mtime }))
    }
}

fn connect<A: Air>(app: &Arc<App>, air: impl FnOnce() -> A + Send + 'static) -> Result<(), String> {
    if app.phone.working() {
        return Err("Najpierw zakończ odbieranie zdjęć z telefonu.".into());
    }
    app.phone.inbox.end();
    log::write("APARAT", "łączenie");
    let own = app.clone();
    app.camera.import.connect(
        air,
        |t| {
            // pytanie o zdarzenia co kilka sekund tylko zaśmiecałoby dziennik
            if !(t.starts_with("1015 d212") && t.contains(" B, ")) {
                match t.strip_prefix("BŁĄD: ") {
                    Some(e) => log::write("BŁĄD", &format!("aparat: {e}")),
                    None => log::write("APARAT", t),
                }
            }
        },
        move || library::refresh(&own),
    )
}

/// Stan importu. `from`: ile zdjęć z połączenia `link` okno już zna, `want`: jakich miniatur potrzebuje.
#[tauri::command(async)]
pub fn camera(link: u32, from: usize, want: Vec<u32>, open: bool, app: Shared) -> Answer {
    answer(&app, link, from, want, open)
}
fn answer(app: &App, link: u32, from: usize, want: Vec<u32>, open: bool) -> Answer {
    let view = app.camera.import.view(link, from, want, open);
    let gone = if view.link == link {
        vec![]
    } else {
        app.store
            .history()
            .unwrap_or_default()
            .iter()
            .filter(|(_, f)| **f == Fate::Gone)
            .filter_map(|(id, _)| {
                let mut parts = id.split('|');
                Some((parts.next()?.to_string(), parts.next()?.parse().ok()?))
            })
            .collect()
    };
    Answer { view, trip: lock(&app.camera.trip).clone(), gone, saved: app.camera.vault.saved() }
}

/// Marki do wyboru, także te, które program dopiero będzie obsługiwał.
#[tauri::command]
pub fn camera_makes() -> &'static [Make] {
    &MAKES
}
#[tauri::command(async)]
pub fn camera_connect(route: Route, app: Shared) -> Result<(), String> {
    go(app.inner(), &route)?;
    *lock(&app.camera.route) = route;
    Ok(())
}
/// Tu rozdzielają się marki i drogi do aparatu.
fn go(app: &Arc<App>, route: &Route) -> Result<(), String> {
    let way = makes::way(&route.make, &route.way)?;
    if route.make != "nikon" {
        return connect(app, Radio::default);
    }
    let prefix = match nikon::prefix(&route.prefix) {
        Some(p) => p,
        None if way.names => return Err("Początek nazwy ma trzy litery albo cyfry, tak jak w aparacie, na przykład DSC.".into()),
        None => String::new(),
    };
    let own = Own { guid: app.store.computer().map_err(|e| e.to_string())?, prefix, polish: analyze::tile };
    if way.moves {
        let vault = app.camera.vault.clone();
        connect(app, || Direct::new(own, vault))
    } else {
        connect(app, || Home::new(own))
    }
}
#[tauri::command(async)]
pub fn camera_choose(which: Option<usize>, app: Shared) {
    app.camera.import.choose(which);
}
/// Hasło z ekranu aparatu albo zgoda na parowanie. Nie trafia do dziennika.
#[tauri::command(async)]
pub fn camera_answer(text: String, app: Shared) {
    app.camera.import.answer(text);
}
#[tauri::command(async)]
pub fn camera_forget(app: Shared) -> Result<(), String> {
    app.camera.vault.forget().map_err(|e| format!("Nie udało się usunąć hasła: {e}"))
}
#[tauri::command(async)]
pub fn camera_leave(app: Shared) {
    app.camera.import.leave();
}
#[tauri::command(async)]
pub fn camera_halt(app: Shared) {
    log::write("APARAT", "użytkownik przerwał pobieranie");
    app.camera.import.halt();
}
/// Dokańcza przerwaną kolejkę. Gdy trzeba, najpierw łączy się z aparatem.
#[tauri::command(async)]
pub fn camera_resume(app: Shared) -> Result<(), String> {
    if !app.camera.import.resume()? {
        let route = lock(&app.camera.route).clone();
        go(app.inner(), &route).inspect_err(|_| app.camera.import.leave())?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn camera_fetch(order: Order, app: Shared) -> Result<(), String> {
    fetch(&app, order)
}
fn fetch(app: &App, order: Order) -> Result<(), String> {
    if app.camera.import.view(0, 0, vec![], true).queue.is_some_and(|q| q.run == Run::Going) {
        return Err("Poprzednie pobieranie jeszcze trwa".into());
    }
    let main =
        if order.items.iter().any(|i| i.session.is_none()) { Some(library::room(app, order.target, order.place.as_deref(), &order.name)?) } else { None };
    let mut homes = HashMap::new();
    for id in order.items.iter().filter_map(|i| i.session) {
        if let std::collections::hash_map::Entry::Vacant(e) = homes.entry(id) {
            e.insert(library::room(app, Some(id), None, "")?);
        }
    }
    let free = main.iter().chain(homes.values()).filter_map(|r| transfer::free(&r.disk)).min();
    if let Some(free) = free.filter(|f| *f < order.need) {
        let gb = |n: u64| format!("{:.1} GB", n as f64 / 1e9).replace('.', ",");
        return Err(format!("Za mało miejsca na dysku. Potrzeba około {}, a wolne jest {}.", gb(order.need), gb(free)));
    }

    let photos: HashMap<u32, _> =
        app.camera.import.photos(&order.items.iter().map(|i| i.handle).collect::<Vec<_>>()).into_iter().map(|p| (p.handle, p)).collect();
    let mut items = order
        .items
        .iter()
        .map(|i| photos.get(&i.handle).map(|p| (p, i)))
        .collect::<Option<Vec<_>>>()
        .ok_or("Lista zdjęć zmieniła się w międzyczasie. Zaznacz je jeszcze raz.")?;
    // od najstarszych, żeby serie przychodziły w całości
    items.sort_by(|a, b| (&a.0.taken, a.0.handle).cmp(&(&b.0.taken, b.0.handle)));
    // najpierw wszystkie JPG, bo od nich zaczyna się selekcję
    let mut tasks = vec![];
    for raw in [false, true] {
        for (p, i) in items.iter().filter(|(_, i)| if raw { i.raw } else { i.jpg }) {
            let room = i.session.and_then(|id| homes.get(&id)).or(main.as_ref()).ok_or("Wybierz folder")?;
            let (handle, name, dir) = if raw {
                let (handle, name) = p.raw.zip(p.raw_name.clone()).ok_or_else(|| format!("{} nie ma RAW", p.name))?;
                (handle, name, &room.homes.1)
            } else {
                (p.handle, p.name.clone(), &room.homes.0)
            };
            tasks.push(Task { handle, photo: p.handle, name, raw, dir: dir.clone() });
        }
    }
    if tasks.is_empty() {
        return Err("Te pliki już są w tym folderze".into());
    }
    let trip = match (&main, homes.len()) {
        (Some(r), _) => Trip { name: r.name.clone(), root: Some(r.root.clone()) },
        (None, 1) => homes.values().next().map(|r| Trip { name: r.name.clone(), root: Some(r.root.clone()) }).ok_or("Wybierz folder")?,
        (None, _) => Trip { name: "RAW do Twoich sesji".into(), root: None },
    };
    let fresh = main.as_ref().filter(|r| r.fresh).map(|r| r.root.clone());
    if let Some(root) = &fresh {
        std::fs::create_dir(root).map_err(|e| format!("Nie udało się utworzyć folderu: {e}"))?;
    }
    log::write("APARAT", &format!("pobieranie plików: {}, do {}", tasks.len(), trip.root.as_deref().map_or("kilku sesji".into(), |r| r.display().to_string())));
    app.camera.import.start(tasks).inspect_err(|_| {
        if let Some(root) = &fresh {
            // pusty folder tylko by przeszkadzał
            let _ = std::fs::remove_dir(root);
        }
    })?;
    *lock(&app.camera.trip) = Some(trip);
    Ok(())
}

#[cfg(test)]
#[path = "../../camera/tests/fake/mod.rs"]
mod fake;

#[cfg(test)]
mod tests {
    use super::fake::{Card, camera, folder, photo};
    use super::*;
    use photoselector_camera::import::{Desk, Phase, Step, fuji};
    use photoselector_camera::talk::Talk;
    use photoselector_camera::{Result as Got, session::Dial};
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    struct Wire(Option<Dial>);
    impl Air for Wire {
        fn find(&mut self, _: &AtomicBool) -> Got<Vec<String>> {
            Ok(vec!["X-S20".into()])
        }
        fn open(&mut self, _: usize, desk: &Desk) -> Got<Box<dyn Talk>> {
            fuji(self.0.take().unwrap(), desk)
        }
        fn back(&mut self, _: u64) -> bool {
            true
        }
    }
    fn until(app: &App, what: &str, f: impl Fn(&Answer) -> bool) -> Answer {
        let start = Instant::now();
        loop {
            let a = answer(app, 0, 0, vec![], true);
            if f(&a) {
                return a;
            }
            assert!(start.elapsed().as_secs() < 30, "{what}: {:?} {:?}", a.view.phase, a.view.error);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    /// Prawdziwy JPG z EXIF byłby zbędny: biblioteka potrzebuje tylko obrazu, który da się otworzyć.
    fn picture() -> Vec<u8> {
        photoselector_core::analyze::encode_view(photoselector_core::RgbImage::from_fn(640, 480, |x, y| [x as u8, y as u8, (x ^ y) as u8].into()), None, 1)
            .unwrap()
    }

    #[test]
    fn photos_land_in_a_new_session_and_raws_next_to_their_jpgs() {
        let (data, place) = (folder("app-dane"), folder("app-zdjecia"));
        let app = Arc::new(App::new(Store::new(data.clone()).unwrap(), 7, false).unwrap());
        library::add(&app, &place).unwrap();
        let card = || {
            let mut c = Card { hidden: vec![1, 3, 5], ..Default::default() };
            for (n, name) in ["DSCF0301", "DSCF0302", "DSCF0303"].into_iter().enumerate() {
                c.files.push((n as u32 * 2 + 1, &*Box::leak(format!("{name}.RAF").into_boxed_str()), photo(true, 1_300_000)));
                c.files.push((n as u32 * 2 + 2, &*Box::leak(format!("{name}.JPG").into_boxed_str()), picture()));
            }
            c
        };
        let order = |items: &[(u32, bool, bool, Option<u32>)], name: &str, need| Order {
            items: items.iter().map(|&(handle, jpg, raw, session)| Item { handle, jpg, raw, session }).collect(),
            target: None,
            place: Some(place.clone()),
            name: name.into(),
            need,
        };
        assert!(fetch(&app, order(&[(2, true, false, None)], "Ferie", 0)).is_err());
        let dial = camera(card()).1;
        connect(&app, || Wire(Some(dial))).unwrap();
        let a = until(&app, "lista", |a| a.view.phase == Phase::On && a.view.seen == 3);
        assert_eq!(a.view.photos.iter().map(|p| (p.handle, p.raw)).collect::<Vec<_>>(), [(6, Some(5)), (4, Some(3)), (2, Some(1))]);

        // zła nazwa, brak miejsca i nieznane zdjęcie niczego nie zakładają
        for (o, part) in [
            (order(&[(2, true, false, None)], "a?b", 0), "Nazwa"),
            (order(&[(2, true, false, None)], "Ferie", u64::MAX), "Za mało miejsca"),
            (order(&[(99, true, false, None)], "Ferie", 0), "Lista zdjęć"),
            (order(&[], "Ferie", 0), "Wybierz"),
        ] {
            let e = fetch(&app, o).err().unwrap_or_default();
            assert!(e.contains(part) || e.contains("Te pliki"), "{part}: {e}");
        }
        assert!(!place.join("Ferie").exists());
        fetch(&app, order(&[(6, true, false, None), (2, true, false, None)], "Ferie", 1)).unwrap();
        let a = until(&app, "koniec", |a| a.view.phase == Phase::Off);
        let q = a.view.queue.unwrap();
        assert_eq!(
            (q.run, q.done, q.tape.iter().map(|t| (&*t.1, t.3)).collect::<Vec<_>>()),
            (Run::Done, [2, 0], vec![("DSCF0301.JPG", Step::Done), ("DSCF0303.JPG", Step::Done)])
        );
        assert_eq!(a.trip.unwrap().root.unwrap(), place.join("Ferie"));
        // podgląd pobranego pliku i miniatura pod adresami, o które prosi okno
        assert!(
            crate::image(&app, &format!("/dview/{}/1", q.serial)).is_some()
                && crate::image(&app, &format!("/dthumb/{}/0", q.serial)).is_some()
                && crate::image(&app, &format!("/dthumb/{}/0", q.serial + 1)).is_none()
        );

        // biblioteka sama zauważa nową sesję, a RAW wraca do niej
        let start = Instant::now();
        let id = loop {
            if let Some(id) = library::session_at(&app, &place.join("Ferie")).filter(|s| s.1 == 2) {
                break id.0;
            }
            assert!(start.elapsed().as_secs() < 20);
            std::thread::sleep(Duration::from_millis(20));
        };
        let dial = camera(card()).1;
        connect(&app, || Wire(Some(dial))).unwrap();
        until(&app, "druga lista", |a| a.view.phase == Phase::On && a.view.seen == 3);
        fetch(&app, order(&[(2, false, true, Some(id))], "", 0)).unwrap();
        let a = until(&app, "drugi koniec", |a| a.view.phase == Phase::Off);
        assert_eq!((a.view.queue.unwrap().done, a.trip.unwrap().name), ([0, 1], "Ferie".to_string()));
        assert_eq!(std::fs::read(place.join("Ferie").join("DSCF0301.RAF")).unwrap(), photo(true, 1_300_000));
        app.camera.import.finish();
        app.library.finish();
        std::thread::sleep(Duration::from_millis(300));
        let _ = (std::fs::remove_dir_all(&data), std::fs::remove_dir_all(&place));
    }

    #[test]
    fn a_route_is_checked_before_the_radio_starts() {
        let data = folder("app-droga");
        let app = Arc::new(App::new(Store::new(data.clone()).unwrap(), 7, false).unwrap());
        let route = |make: &str, way: &str, prefix: &str| Route { make: make.into(), way: way.into(), prefix: prefix.into() };
        assert!(go(&app, &route("canon", "home", "DSC")).unwrap_err().contains("obsługiwany"));
        assert!(go(&app, &route("nikon", "bluetooth", "DSC")).unwrap_err().contains("sposobu"));
        assert!(go(&app, &route("nikon", "home", "D/C")).unwrap_err().contains("trzy litery"));
        assert!(!app.camera.working());
        // numer komputera jest stały, bo aparat zna go z parowania
        assert_eq!(app.store.computer().unwrap(), Store::new(data.clone()).unwrap().computer().unwrap());
        app.library.finish();
        let _ = std::fs::remove_dir_all(&data);
    }
}
