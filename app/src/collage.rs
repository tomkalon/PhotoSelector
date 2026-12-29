//! Kolaż w oknie: odbitki i tło do podglądu, zapis w wybranym miejscu, schowek i ponowne otwieranie.
use crate::{App, Shared, clip, edits, library, log, shell};
use photoselector_core::{
    RgbaImage, analyze,
    collage::{self, Collage, Ground, MOST, Print},
    edit::Edit,
    export::{Format, Ready},
    lock, meta, scan,
    scan::FileRef,
    store::Mark,
    transfer, trashing,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::Manager;

/// Dłuższy bok zdjęcia trzymanego w pamięci na czas układania, zwykły i dla mocno przyciętego kadru.
const NEAR: [u32; 2] = [1000, 2048];

#[derive(Default)]
pub struct Desk {
    /// Zdjęcia otwartego kolażu bez ramek, od ostatnio użytego.
    photos: Mutex<Vec<(String, Arc<RgbaImage>)>>,
    /// Ostatnio zapisany plik, do pokazania w folderze.
    last: Mutex<Option<PathBuf>>,
}

fn place(app: &App, id: u32) -> Result<(PathBuf, FileRef), String> {
    app.library.file(id).ok_or_else(|| "Lista zdjęć zmieniła się w międzyczasie. Otwórz kolaż jeszcze raz.".into())
}
/// Poprawka, która teraz obowiązuje dla zdjęcia.
fn look(app: &App, root: &Path, file: &FileRef) -> Option<Edit> {
    app.store.edit(root, file).filter(Edit::valid)
}

/// Zdjęcie tak, jak je widać w programie. `fine`: z pełnego pliku, a bez tego wystarcza podgląd.
fn photo(app: &App, id: u32, most: u32, fine: bool) -> Result<RgbaImage, String> {
    let (root, file) = place(app, id)?;
    let bad = |e: String| format!("{}: {e}", file.rel);
    let recipe = app.recipe(&root, &file);
    let edit = look(app, &root, &file);
    let (home, from, edit) = app.seen(root.clone(), file.clone(), edit);
    let edit = edit.unwrap_or_default();
    // brzegi wycina się tylko z całego pliku kopii
    let whole = fine || recipe.as_ref().is_some_and(|r| !edit.origin && r.cuts());
    let bytes = if whole { analyze::full(&home.join(&from.rel)) } else { app.store.view(&home, &from).map(|v| v.0) }.map_err(bad)?;
    collage::photo((&home.join(&from.rel), &bytes), &edit, recipe.as_deref(), &edits::kit(app, &edit)?, most).map_err(bad)
}

/// To samo z pamięci: suwak i przeciąganie nie mogą za każdym razem dekodować zdjęcia od nowa.
fn near(app: &App, id: u32, need: u32) -> Result<Arc<RgbaImage>, String> {
    let (root, file) = place(app, id)?;
    let most = if need > NEAR[0] { NEAR[1] } else { NEAR[0] };
    let key = format!("{most}|{}|{}", app.store.stamp(&root, &file), look(app, &root, &file).map_or(0, |e| e.stamp()));
    {
        let mut all = lock(&app.desk.photos);
        if let Some(i) = all.iter().position(|p| p.0 == key) {
            let hit = all.remove(i);
            all.insert(0, hit.clone());
            return Ok(hit.1);
        }
    }
    let img = Arc::new(photo(app, id, most, false)?);
    let mut all = lock(&app.desk.photos);
    all.insert(0, (key, img.clone()));
    all.truncate(MOST);
    Ok(img)
}

/// Jedna odbitka z przezroczystym tłem, już z ramką i kadrem, a bez obrotu i cienia.
#[tauri::command(async)]
pub fn collage_sheet(id: u32, print: Print, long: u32, app: Shared) -> Result<tauri::ipc::Response, String> {
    let long = long.clamp(32, 2400);
    let sheet = print.sheet(&*near(&app, id, print.need(long))?, long)?;
    Ok(tauri::ipc::Response::new(Format::Webp.quick(&sheet)?))
}
/// Sama kartka, bez zdjęć.
#[tauri::command(async)]
pub fn collage_ground(collage: Collage, side: u32, app: Shared) -> Result<tauri::ipc::Response, String> {
    let only = Collage { prints: vec![], ..collage };
    let img = only.compose(&[], card(&app, &only)?.as_deref(), side.clamp(64, 2400))?;
    Ok(tauri::ipc::Response::new(only.jpg(&img, None, false)?.data))
}
fn card(app: &App, c: &Collage) -> Result<Option<Arc<photoselector_core::RgbImage>>, String> {
    c.card().map(|id| app.cards.get(id)).transpose()
}
/// Zwalnia pamięć po zamknięciu kolażu.
#[tauri::command(async)]
pub fn collage_close(app: Shared) {
    lock(&app.desk.photos).clear();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Jpg,
    Png,
    Webp,
}
impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
}
/// Dokąd zapisać.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "lowercase", tag = "to")]
pub enum Aim {
    /// Sesja z biblioteki.
    Session {
        id: u32,
    },
    /// Nowa sesja `folder` w `place`.
    Fresh {
        place: PathBuf,
        folder: String,
    },
    Desktop,
    /// Folder wskazany w oknie Windows.
    Folder {
        path: PathBuf,
    },
    /// Zamiast kolażu `id`, który trafi do Kosza Windows.
    Replace {
        id: u32,
    },
}
#[derive(Clone, Debug, Deserialize)]
pub struct Order {
    collage: Collage,
    /// Numery zdjęć w bibliotece, po kolei tak jak w `collage`.
    ids: Vec<u32>,
    aim: Aim,
    name: String,
    kind: Kind,
    side: u32,
}
#[derive(Serialize)]
pub struct Done {
    name: String,
    /// Nazwa folderu, do którego trafił plik.
    folder: String,
    bytes: usize,
    size: (u32, u32),
    /// Czy kolaż jest teraz w bibliotece.
    listed: bool,
}

/// Gotowy plik kolażu. `kind` inny niż JPG zachowuje przezroczystość.
fn render(app: &App, mut c: Collage, ids: &[u32], kind: Kind, side: u32) -> Result<Ready, String> {
    if !c.valid() || c.prints.is_empty() || c.prints.len() != ids.len() {
        return Err("Nieprawidłowe ustawienia kolażu".into());
    }
    let side = side.clamp(400, 12_000);
    let (mut time, mut signed) = (None, false);
    for (p, id) in c.prints.iter_mut().zip(ids) {
        let (root, file) = place(app, *id)?;
        let path = root.join(&file.rel);
        let m = meta::read(&path).unwrap_or_default();
        time = time.max(m.time);
        signed |= m.signed || look(app, &root, &file).is_some_and(|e| e.sign.is_some());
        p.name = Path::new(&file.rel).file_name().unwrap_or_default().to_string_lossy().into_owned();
        p.from = mark_of(app, &path, &file);
        if !p.from.is_empty() {
            app.store.saw_origin(&p.from, &path);
        }
    }
    let kept = c.clone();
    let c = if kind == Kind::Jpg { c.flat() } else { c };
    // proporcje odbitek znamy z małych wersji, a pełne powstają od razu w potrzebnym rozmiarze
    let mut shapes = Vec::new();
    for (p, id) in c.prints.iter().zip(ids) {
        let s = p.sheet(&*near(app, *id, 0)?, 400)?;
        shapes.push(s.width() as f32 / s.height() as f32);
    }
    let jobs: Vec<(&Print, u32, u32)> = c.prints.iter().zip(ids).zip(c.sides(&shapes, side)).map(|((p, id), long)| (p, *id, long)).collect();
    let mut sheets = Vec::new();
    for (_, s) in edits::crew(app, &jobs, |(p, id, long)| p.sheet(&photo(app, *id, p.need(*long), true)?, *long)) {
        sheets.push(s?);
    }
    if sheets.len() < jobs.len() {
        return Err("Przerwano. Kolaż nie został zapisany.".into());
    }
    let img = c.compose(&sheets, card(app, &c)?.as_deref(), side)?;
    drop(sheets);
    match kind {
        // w pliku zostaje układ z przezroczystym tłem, choć w samym JPG jest ono białe
        Kind::Jpg => kept.jpg(&img, time, signed),
        Kind::Png => c.pack(&img, Format::Png),
        Kind::Webp => c.pack(&img, Format::Webp),
    }
}
/// Po czym poznać zdjęcie przy ponownym otwarciu: JPG po odcisku obrazu, a RAW po rozmiarze pliku.
fn mark_of(app: &App, path: &Path, file: &FileRef) -> String {
    if meta::is_jpg(path) { app.store.print_of(path).unwrap_or_default() } else { format!("raw-{}", file.size) }
}

fn wrong_name(name: &str) -> Option<String> {
    transfer::wrong_name(name).map(|e| if name.trim().is_empty() { "Podaj nazwę kolażu.".into() } else { e.replace(" folderu", "") })
}
/// Zapisuje pod pierwszą wolną nazwą. Nigdy nie zastępuje istniejącego pliku.
fn put(dir: &Path, name: &str, ext: &str, data: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    for n in 1..1000 {
        let to = dir.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name} ({n}).{ext}") });
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&to) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Nie udało się zapisać kolażu: {e}")),
        };
        if let Err(e) = f.write_all(data).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&to);
            return Err(format!("Nie udało się zapisać kolażu: {e}"));
        }
        return Ok(to);
    }
    Err("W tym folderze jest już bardzo dużo kolaży o tej nazwie.".into())
}

#[tauri::command(async)]
pub fn collage_save(order: Order, app: Shared, window: tauri::AppHandle) -> Result<Done, String> {
    let desktop = window.path().desktop_dir().ok();
    let (done, path) = save(&app, order, desktop)?;
    *lock(&app.desk.last) = Some(path);
    if done.listed {
        library::refresh(app.inner());
    }
    Ok(done)
}
fn save(app: &App, o: Order, desktop: Option<PathBuf>) -> Result<(Done, PathBuf), String> {
    if let Some(e) = wrong_name(&o.name).filter(|_| !matches!(o.aim, Aim::Replace { .. })) {
        return Err(e);
    }
    if app.library.working() {
        return Err("Poczekaj, aż skończy się przenoszenie zdjęć.".into());
    }
    let _task = log::task(format!("zapis kolażu, zdjęć {}", o.ids.len()));
    // miejsce sprawdzamy przed długim liczeniem
    let (dir, folder, fresh, listed) = match &o.aim {
        Aim::Session { id } => {
            let r = library::room(app, Some(*id), None, "")?;
            (r.homes.0, r.name, None, true)
        }
        Aim::Fresh { place, folder } => {
            let r = library::room(app, None, Some(place), folder)?;
            (r.homes.0, r.name, Some(r.root), true)
        }
        Aim::Desktop => (desktop.filter(|d| d.is_dir()).ok_or("Nie udało się znaleźć pulpitu. Wybierz inne miejsce.")?, "Pulpit".into(), None, false),
        Aim::Folder { path } => {
            let path = library::outside(app, path)?;
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            (path, name, None, false)
        }
        Aim::Replace { id } => {
            let (root, file) = place(app, *id)?;
            let name = root.file_name().unwrap_or(root.as_os_str()).to_string_lossy().into_owned();
            (root.join(&file.rel).parent().unwrap_or(&root).to_path_buf(), name, None, true)
        }
    };
    // folder wskazany w oknie Windows może należeć do biblioteki
    let listed = listed || library::has(app, &dir);
    let kind = if matches!(o.aim, Aim::Session { .. } | Aim::Fresh { .. } | Aim::Replace { .. }) { Kind::Jpg } else { o.kind };
    let ready = render(app, o.collage, &o.ids, kind, o.side)?;
    let _operation = lock(&app.operation);
    let path = if let Aim::Replace { id } = o.aim {
        replace(app, id, &ready.data)?
    } else {
        if let Some(f) = &fresh {
            std::fs::create_dir(f).map_err(|e| format!("Nie udało się utworzyć folderu: {e}"))?;
        }
        put(&dir, &o.name, kind.ext(), &ready.data).inspect_err(|_| {
            // pusty folder po nieudanym zapisie nie jest nikomu potrzebny
            if let Some(f) = &fresh {
                let _ = std::fs::remove_dir(f);
            }
        })?
    };
    log::write("KOLAŻ", &format!("zdjęć {}, zapisano {}", o.ids.len(), path.display()));
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok((Done { name, folder, bytes: ready.data.len(), size: ready.size, listed }, path))
}

/// Nowa wersja kolażu w miejscu starej. Poprzednia trafia do Kosza Windows, a oznaczenie zostaje.
fn replace(app: &App, id: u32, data: &[u8]) -> Result<PathBuf, String> {
    let (root, file) = place(app, id)?;
    let path = root.join(&file.rel);
    if scan::stat(&path).ok() != Some((file.size, file.mtime)) {
        return Err("Ten kolaż zmienił się lub zniknął od czasu otwarcia. Zapisz go jako nowy.".into());
    }
    let shot = scan::one(&root, &path)?;
    let mark: Option<Mark> =
        app.store.marks_in(&root, std::slice::from_ref(&shot), &mut app.store.mark_files())?.get(&file.rel).and_then(|m| m.for_shot(&shot));
    let dir = path.parent().unwrap_or(&root);
    // nowy plik jest w całości na dysku, zanim ruszymy stary
    let ready = put(dir, &format!("{}.nowy", path.file_name().unwrap_or_default().to_string_lossy()), "tmp", data)?;
    let binned = trashing::to_bin(&root, &[vec![file.clone()]]).and_then(|r| r.failed.first().map_or(Ok(()), |e| Err(e.clone())));
    if let Err(e) = binned {
        let _ = std::fs::remove_file(&ready);
        return Err(format!("{} Zapisz kolaż jako nowy.", e.replace("Niczego nie usunięto.", "").trim()));
    }
    transfer::rename_new(&ready, &path).map_err(|e| format!("Poprzedni kolaż jest w Koszu, a nowy w pliku {}: {e}", ready.display()))?;
    let _ = app.store.keep_edits(&root, &[(file.clone(), None)]);
    if let (Some(mark), Ok(new)) = (mark, scan::one(&root, &path)) {
        let files = new.files().map(|f| (root.join(&f.rel), f.size, f.mtime)).collect();
        if let Err(e) = app.store.place_marks(&root, &[(path.clone(), Some(photoselector_core::store::Placed { mark, files }))]) {
            log::write("BŁĄD", &format!("oznaczenie kolażu: {e}"));
        }
    }
    Ok(path)
}

/// Pokazuje w Eksploratorze ostatnio zapisany kolaż.
#[tauri::command(async)]
pub fn collage_show(app: Shared) -> Result<(), String> {
    let Some(path) = lock(&app.desk.last).clone() else { return Ok(()) };
    shell::reveal(&[path]).map(|_| ())
}
/// Wkłada gotowy kolaż do schowka jako plik.
#[tauri::command(async)]
pub fn collage_clip(collage: Collage, ids: Vec<u32>, name: String, kind: Kind, side: u32, app: Shared, window: tauri::WebviewWindow) -> Result<usize, String> {
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    let ready = render(&app, collage, &ids, kind, side)?;
    let dir = clip::room(&app)?;
    let name = if wrong_name(&name).is_none() { name } else { "Kolaż".into() };
    let path = put(&dir, &name, kind.ext(), &ready.data)?;
    shell::clip(&[path], owner)?;
    clip::sweep(&app, Some(&dir));
    log::write("SCHOWEK", &format!("kolaż, zdjęć {}", ids.len()));
    Ok(ready.data.len())
}

#[derive(Serialize)]
pub struct Opened {
    collage: Collage,
    /// Numery odnalezionych zdjęć. Puste miejsce: tego zdjęcia już nie ma.
    ids: Vec<Option<u32>>,
    lost: Vec<String>,
}
#[tauri::command(async)]
pub fn collage_open(id: u32, app: Shared) -> Result<Opened, String> {
    open(&app, id)
}
fn open(app: &App, id: u32) -> Result<Opened, String> {
    let (root, file) = place(app, id)?;
    let path = root.join(&file.rel);
    let bytes = std::fs::read(&path).map_err(|e| format!("Nie udało się otworzyć kolażu: {e}"))?;
    let mut collage = Collage::read(&bytes).ok_or("Ten kolaż zmieniono w innym programie, więc nie da się go już poprawić.")?;
    // własna kartka mogła zniknąć albo zostać na innym komputerze
    if collage.card().is_some_and(|id| app.cards.get(id).is_err()) {
        collage.ground = Ground::Card { card: Default::default(), own: 0, old: false };
    }
    let ids: Vec<Option<u32>> = collage.prints.iter().map(|p| find(app, &root, &path, p)).collect();
    let lost = collage.prints.iter().zip(&ids).filter(|(_, id)| id.is_none()).map(|(p, _)| p.name.clone()).collect();
    Ok(Opened { collage, ids, lost })
}
/// Szuka zdjęcia z kolażu: obok niego, w jego sesji i tam, gdzie program widział je ostatnio.
fn find(app: &App, root: &Path, collage: &Path, p: &Print) -> Option<u32> {
    let mut near: Vec<(PathBuf, FileRef)> = app.library.named(root, &p.name);
    let same = |(home, f): &(PathBuf, FileRef)| mark_of(app, &home.join(&f.rel), f) == p.from;
    // nadpisane zdjęcie to nadal to samo zdjęcie, tylko z nowym wyglądem
    let over = |(home, f): &(PathBuf, FileRef)| app.recipe(home, f).is_some_and(|r| r.over && r.from == p.from);
    if let Some(i) = near.iter().position(|f| same(f) || over(f)) {
        let (home, f) = near.swap_remove(i);
        return Some(app.library.number(&home, &f));
    }
    let path = app.store.photo(collage, &p.name, &p.from)?;
    app.library.reach(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use photoselector_core::{RgbImage, collage::Plan, effect::BackKind, light::Light, scan::Shot, store::Store};

    fn picture(path: &Path, tint: u8) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let img = RgbImage::from_raw(600, 400, (0..240_000u32).flat_map(|i| [(i % 600 / 3) as u8, (i / 600 / 2) as u8, tint]).collect()).unwrap();
        std::fs::write(path, analyze::encode_copy(&img, None, meta::exif_with_time(1_790_000_000 + i64::from(tint), 600, 400).as_deref()).unwrap()).unwrap();
    }
    fn print(x: f32) -> Print {
        Print { name: String::new(), from: String::new(), frame: None, seed: 1, slot: 0, x, y: 0.5, size: 0.6, turn: 0.0, ratio: None, zoom: 1.0, at: [0.5; 2] }
    }
    fn collage() -> Collage {
        Collage {
            ratio: 1.5,
            ground: Ground::Card { card: BackKind::Cream, own: 0, old: false },
            shade: 0.5,
            seed: 1,
            plan: Plan::default(),
            prints: vec![print(0.25), print(0.75)],
        }
    }
    struct Room {
        dir: PathBuf,
        app: App,
    }
    impl Room {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("photoselector-app-kolaz-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            for (i, n) in ["Las/a.jpg", "Las/b.jpg", "Morze/c.jpg"].iter().enumerate() {
                picture(&dir.join("Zdjęcia").join(n), 60 + 60 * i as u8);
            }
            let app = App::new(Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
            app.library.start(&app, &dir.join("Zdjęcia"));
            Self { dir, app }
        }
        fn path(&self, rel: &str) -> PathBuf {
            self.dir.join("Zdjęcia").join(rel)
        }
        fn shot(&self, rel: &str) -> (PathBuf, Shot) {
            let path = self.path(rel);
            let root = path.parent().unwrap().to_path_buf();
            let s = scan::one(&root, &path).unwrap();
            (root, s)
        }
        fn id(&self, rel: &str) -> u32 {
            let (root, s) = self.shot(rel);
            self.app.library.number(&root, s.source())
        }
        fn order(&self, aim: Aim, kind: Kind) -> Order {
            Order { collage: collage(), ids: vec![self.id("Las/a.jpg"), self.id("Morze/c.jpg")], aim, name: "Kolaż".into(), kind, side: 900 }
        }
        fn rescan(&self) {
            self.app.library.start(&self.app, &self.dir.join("Zdjęcia"));
        }
    }

    #[test]
    fn a_collage_goes_to_a_session_and_opens_again() {
        let r = Room::new("sesja");
        let las = library::session_at(&r.app, &r.path("Las")).unwrap().0;
        let before = std::fs::read(r.path("Las/a.jpg")).unwrap();
        // korekta, która czeka na zdjęciu, jest też na kolażu
        let (root, a) = r.shot("Las/a.jpg");
        let bright = Edit { light: Light { exposure: 1.0, ..Light::default() }, ..Edit::default() };
        let (plain, _) = save(&r.app, r.order(Aim::Session { id: las }, Kind::Png), None).unwrap();
        r.app.store.keep_edits(&root, &[(a.source().clone(), Some(bright))]).unwrap();
        let (done, path) = save(&r.app, r.order(Aim::Session { id: las }, Kind::Png), None).unwrap();
        // w sesji zawsze JPG i nigdy na miejscu innego pliku
        assert_eq!((plain.name.as_str(), done.name.as_str(), done.folder.as_str(), done.listed), ("Kolaż.jpg", "Kolaż (2).jpg", "Las", true));
        assert_eq!((done.size, path.parent()), ((900, 600), Some(r.path("Las").as_path())));
        let at = |p: &Path| analyze::upright(&std::fs::read(p).unwrap()).unwrap().0.get_pixel(200, 300).0[0];
        assert!(at(&path) > at(&r.path("Las/Kolaż.jpg")) + 15);
        assert_eq!(std::fs::read(r.path("Las/a.jpg")).unwrap(), before);
        // data najnowszego zdjęcia i brak aparatu
        let m = meta::read(&path).unwrap();
        assert!(m.collage && m.camera.is_empty() && m.time == Some(1_790_000_180));

        r.rescan();
        let id = r.id("Las/Kolaż (2).jpg");
        let o = open(&r.app, id).unwrap();
        assert_eq!((o.ids, o.lost.len()), (vec![Some(r.id("Las/a.jpg")), Some(r.id("Morze/c.jpg"))], 0));
        assert!(o.collage.prints[0].name == "a.jpg" && !o.collage.prints[0].from.is_empty());
        // zdjęcie, którego już nie ma, jest wymienione z nazwy
        std::fs::remove_file(r.path("Morze/c.jpg")).unwrap();
        r.rescan();
        let o = open(&r.app, r.id("Las/Kolaż (2).jpg")).unwrap();
        assert_eq!((o.ids[1], o.lost), (None, vec!["c.jpg".to_string()]));
        // zwykłe zdjęcie nie jest kolażem
        assert!(open(&r.app, r.id("Las/b.jpg")).is_err());
        std::fs::remove_dir_all(&r.dir).unwrap();
    }

    #[test]
    fn other_places_take_other_kinds_of_files() {
        let r = Room::new("miejsca");
        let desk = r.dir.join("Pulpit");
        std::fs::create_dir_all(&desk).unwrap();
        for (kind, name) in [(Kind::Png, "Kolaż.png"), (Kind::Webp, "Kolaż.webp"), (Kind::Jpg, "Kolaż.jpg")] {
            let mut o = r.order(Aim::Desktop, kind);
            o.collage.ground = Ground::Clear { trim: false };
            let (done, path) = save(&r.app, o, Some(desk.clone())).unwrap();
            assert_eq!((done.name.as_str(), done.folder.as_str(), done.listed), (name, "Pulpit", false));
            if kind == Kind::Jpg {
                let data = std::fs::read(&path).unwrap();
                assert!(analyze::upright(&data).unwrap().0.get_pixel(3, 3).0.iter().all(|v| *v > 250));
                // układ nadal pamięta, że tło ma być przezroczyste
                assert!(Collage::read(&data).unwrap().is_clear());
            }
        }
        let fresh = Aim::Fresh { place: r.dir.join("Zdjęcia"), folder: "Kolaże".into() };
        let (done, _) = save(&r.app, r.order(fresh.clone(), Kind::Jpg), None).unwrap();
        assert!(done.listed && r.path("Kolaże/Kolaż.jpg").is_file());
        assert!(save(&r.app, r.order(fresh, Kind::Jpg), None).is_err());
        // tylko folder wskazany w oknie Windows, tylko dobra nazwa i tylko istniejący pulpit
        assert!(save(&r.app, r.order(Aim::Folder { path: desk.clone() }, Kind::Jpg), None).is_err());
        assert!(save(&r.app, r.order(Aim::Desktop, Kind::Jpg), None).is_err());
        for name in ["", "a/b", "..", "con"] {
            assert!(save(&r.app, Order { name: name.into(), ..r.order(Aim::Desktop, Kind::Jpg) }, Some(desk.clone())).is_err(), "{name}");
        }
        assert_eq!(std::fs::read_dir(&desk).unwrap().count(), 3);
        std::fs::remove_dir_all(&r.dir).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_better_version_takes_the_place_of_the_old_one() {
        let r = Room::new("zamiana");
        let las = library::session_at(&r.app, &r.path("Las")).unwrap().0;
        save(&r.app, r.order(Aim::Session { id: las }, Kind::Jpg), None).unwrap();
        r.rescan();
        let (root, old) = r.shot("Las/Kolaż.jpg");
        let files = vec![(root.join(&old.source().rel), old.source().size, old.source().mtime)];
        r.app.store.place_marks(&root, &[(files[0].0.clone(), Some(photoselector_core::store::Placed { mark: Mark::Keep, files }))]).unwrap();
        let first = std::fs::read(r.path("Las/Kolaż.jpg")).unwrap();
        let mut o = r.order(Aim::Replace { id: r.id("Las/Kolaż.jpg") }, Kind::Jpg);
        o.collage.shade = 1.0;
        let (done, path) = save(&r.app, o, None).unwrap();
        assert_eq!((done.name.as_str(), path), ("Kolaż.jpg", r.path("Las/Kolaż.jpg")));
        assert!(std::fs::read(r.path("Las/Kolaż.jpg")).unwrap() != first);
        assert_eq!(std::fs::read_dir(r.path("Las")).unwrap().count(), 3);
        let (_, new) = r.shot("Las/Kolaż.jpg");
        let marks = r.app.store.marks_in(&root, std::slice::from_ref(&new), &mut r.app.store.mark_files()).unwrap();
        assert_eq!(marks.get("Kolaż.jpg").and_then(|m| m.for_shot(&new)), Some(Mark::Keep));
        // własny śmieć z Kosza znika razem z próbą
        // Kosz podaje pełne ścieżki, a folder tymczasowy bywa skrócony, jak RUNNER~1 na GitHubie
        let home = trashing::long(&root);
        let mine: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| trashing::long(&i.original_parent) == home).collect();
        assert_eq!(mine.len(), 1);
        trash::os_limited::purge_all(mine).unwrap();
        std::fs::remove_dir_all(&r.dir).unwrap();
    }
}
