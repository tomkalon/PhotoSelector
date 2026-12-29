//! RAW w Korekcie: ten sam podgląd, powiększenie i zapis co dla JPG, tylko obraz jest wywołany z pliku RAW.
use crate::{App, Lit, QUICK, Shared, lit, log};
use photoselector_core::{
    RgbImage, analyze, crop,
    edit::Edit,
    film,
    light::{Around, Light},
    lock,
    raw::{Find, Raw},
    scan,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Ustawienia, z którymi wywołano obraz.
pub type Grown = (Raw, Light);

pub fn find(app: &App) -> Find {
    let (root, shots) = lock(&app.project).as_ref().map(|p| (p.root.clone(), p.shots.clone())).unwrap_or_default();
    Find { slot: app.raw.clone(), root, shots }
}

/// Podgląd wywołany z RAW-a z podanym światłem. Zmiana samego koloru korzysta z gotowego.
pub fn grown(app: &App, turn: u64, id: usize, raw: Grown, quick: bool) -> Result<Arc<Lit>, String> {
    let (root, file, edit) = app.work(turn, id)?;
    let crop = edit.and_then(|e| e.crop);
    let good = |l: &Lit| l.root == root && l.file == file && l.crop == crop && l.raw == Some(raw) && (quick || l.img.width().max(l.img.height()) > QUICK);
    let slot = &app.grown[usize::from(raw.1 != Light::default())];
    if let Some(l) = lock(slot).as_ref().filter(|l| good(l)) {
        return Ok(l.clone());
    }
    let img = find(app).of(&root.join(&file.rel))?.view(&raw.0, &raw.1, quick);
    let img = if let Some(c) = &crop { crop::cut(&img, c)? } else { img };
    let small = analyze::shrink_to(&img, QUICK)?.unwrap_or_else(|| img.clone());
    let around = Around::new(&img);
    let l = Arc::new(Lit { file, crop, root, img, small, icc: None, noise: None, scene: Default::default(), around, raw: Some(raw) });
    // w tym czasie katalog mógł się zmienić, a wtedy wynik jest już niepotrzebny
    if app.turn.load(Ordering::SeqCst) == turn {
        *lock(slot) = Some(l.clone());
    }
    Ok(l)
}

/// Obraz do miniatur i pomiarów oraz światło, które trzeba na niego jeszcze nałożyć.
pub fn seen(app: &App, turn: u64, id: usize, raw: Option<Raw>, light: Light) -> Result<(Arc<Lit>, Light), String> {
    match raw {
        None => Ok((lit(app, turn, id)?, light)),
        Some(r) if r.valid() && light.valid() => Ok((grown(app, turn, id, (r, light), true)?, Light::default())),
        Some(_) => Err("Nieprawidłowe ustawienia korekty".into()),
    }
}

/// Obraz pod poprawkę zdjęcia `path`, tak duży jak `bytes`. Bez RAW-a na dysku zostaje JPG, żeby było co pokazać.
pub fn base(app: &App, path: &Path, bytes: &[u8], e: &mut Edit, full: bool) -> Result<(RgbImage, Option<Vec<u8>>), String> {
    let (img, icc) = analyze::upright(bytes)?;
    let Some(r) = e.raw else { return Ok((img, icc)) };
    let side = img.width().max(img.height());
    let key = scan::stat(path).ok().filter(|_| !full).map(|s| (path.to_path_buf(), s, r, e.light, side));
    if let Some(i) = key.as_ref().and_then(|k| lock(&app.baked).get(k)) {
        return Ok(((*i).clone(), None));
    }
    let made = find(app).of(path).and_then(|n| {
        let out = if full { n.full(&r, &e.light)? } else { n.view(&r, &e.light, side <= QUICK) };
        if full {
            n.rest();
        }
        Ok(analyze::shrink_to(&out, side)?.unwrap_or(out))
    });
    match made {
        Ok(out) => {
            if let Some(k) = key {
                lock(&app.baked).put(k, Arc::new(out.clone()));
            }
            Ok((out, None))
        }
        Err(why) => {
            log::write("BŁĄD", &format!("podgląd RAW: {why}"));
            e.raw = None;
            Ok((img, icc))
        }
    }
}

/// Plik, jego rozmiar i data, ustawienia i dłuższy bok.
type Key = (PathBuf, (u64, u64), Raw, Light, u32);
/// Ostatnio wywołane podglądy, najnowsze na końcu. Otwarcie RAW-a trwa około sekundy, a siatka pyta o wiele zdjęć naraz.
#[derive(Default)]
pub struct Baked(Vec<(Key, Arc<RgbImage>)>);
/// Tyle bajtów zajmują najwyżej.
const ROOM: usize = 120_000_000;
impl Baked {
    fn get(&mut self, k: &Key) -> Option<Arc<RgbImage>> {
        let i = self.0.iter().position(|b| b.0 == *k)?;
        let b = self.0.remove(i);
        self.0.push(b);
        self.0.last().map(|b| b.1.clone())
    }
    fn put(&mut self, k: Key, img: Arc<RgbImage>) {
        self.0.push((k, img));
        while self.0.len() > 1 && self.0.iter().map(|b| b.1.as_raw().len()).sum::<usize>() > ROOM {
            self.0.remove(0);
        }
    }
}

/// Co pokazać przy przełączniku RAW.
#[derive(Serialize)]
pub struct Info {
    name: String,
    /// Ustawienia aparatu, na przykład „Classic Neg”, „R+4 B−5”.
    recipe: Vec<String>,
}

/// Recipe z aparatu dla zdjęcia, które jest już na ekranie. Przy skanowaniu folderu i w bibliotece program tego nie szuka,
/// a raz przeczytane bierze z bazy.
#[tauri::command(async)]
pub fn film(turn: u64, id: usize, app: Shared) -> Vec<(&'static str, String)> {
    let shot = lock(&app.project).as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn).and_then(|p| Some((p.root.clone(), p.shots.get(id)?.clone())));
    let Some((root, shot)) = shot else { return Vec::new() };
    // inny program mógł usunąć te dane z JPG, a w RAW nadal są
    let read = || shot.files().map(|f| film::of(&root.join(&f.rel))).find(|f| *f != film::Film::default()).unwrap_or_default();
    lock(&app.films).get(&app.store.stamp(&root, shot.source()), read).rows()
}

/// Wczytuje RAW zdjęcia otwartego w Korekcie, więc pierwszy podgląd nie czeka już na dysk.
#[tauri::command(async)]
pub fn raw_open(turn: u64, id: usize, app: Shared) -> Result<Info, String> {
    let (root, file, _) = app.work(turn, id)?;
    let jpg = root.join(&file.rel);
    let find = find(&app);
    let path = find.path(&jpg).ok_or_else(|| format!("Nie ma pliku RAW zdjęcia {}", file.rel))?;
    let _task = log::task(format!("RAW {}", path.display()));
    find.open(&path)?;
    Ok(Info { name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(), recipe: film::of(&path).words() })
}
