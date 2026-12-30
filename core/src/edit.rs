//! Poprawka zdjęcia: kadr, światło, kolor, efekty i znak wodny razem. Dopóki użytkownik jej nie zatwierdzi, plik zdjęcia się nie zmienia.
use crate::analyze;
use crate::color::{Color, Cubes};
use crate::crop::{self, Crop};
use crate::effect::{self, Effects, Whole};
use crate::kept;
use crate::light::{self, Around, Light};
use crate::meta;
use crate::raw::{Find, Raw};
use crate::recipe::Recipe;
use crate::scan::{self, FileRef};
use crate::sign::Sign;
use crate::store::{Store, write};
use crate::transfer::rename_new;
use crate::under::{Under, least, most};
use crate::{lock, trashing};
use image::{RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Najpierw kadr, potem światło i kolor, więc winieta układa się do gotowego kształtu. Znak na końcu,
/// na samym zdjęciu, a nie na ramce, bez zmiany kolorów.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub crop: Option<Crop>,
    /// Obraz powstaje z RAW-a, a nie z JPG. Światło liczy się wtedy przy wywołaniu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<Raw>,
    pub light: Light,
    pub color: Color,
    #[serde(skip_serializing_if = "Effects::is_none")]
    pub effects: Effects,
    pub sign: Option<Sign>,
    /// Kadr albo wygląd dobrał program dla wielu zdjęć naraz, więc następne dobieranie może je zastąpić.
    pub auto_crop: bool,
    pub auto_look: bool,
    /// Poprawka kopii z przepisem: ustawienia dotyczą oryginału, a nie pliku kopii.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub origin: bool,
}

/// Wczytane pliki, których potrzebuje poprawka.
#[derive(Clone, Default)]
pub struct Kit {
    pub luts: Cubes,
    pub sign: Option<Arc<RgbaImage>>,
    /// Obrazek użytkownika, na którym leży zdjęcie.
    pub card: Option<Arc<RgbImage>>,
    /// Skąd wziąć RAW do pary z JPG, gdy poprawka go potrzebuje.
    pub raw: Option<Find>,
}

impl Edit {
    /// Czy poprawka w ogóle coś zmienia. W kopii z przepisem nawet puste ustawienia to zmiana: powrót do oryginału.
    pub fn is_none(&self) -> bool {
        !self.origin && self.is_plain()
    }
    /// Czy po poprawce zdjęcie wygląda tak samo jak plik, z którego powstaje.
    pub fn is_plain(&self) -> bool {
        self.crop.is_none_or(|c| c == Crop::FULL)
            && self.raw.is_none()
            && self.light == Light::default()
            && self.color.grade(None).is_none()
            && self.effects.is_none()
            && self.sign.is_none()
    }
    /// Znacznik ustawień, nigdy zero. Obraz z innymi ustawieniami ma mieć inny adres.
    pub fn stamp(&self) -> u32 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        serde_json::to_string(self).unwrap_or_default().hash(&mut h);
        h.finish() as u32 | 1
    }
    pub fn valid(&self) -> bool {
        // dokładnie sprawdza to dopiero `cut`, bo tu nie znamy rozmiaru zdjęcia
        let fair = |c: &Crop| {
            [c.angle, c.x, c.y, c.w, c.h].iter().all(|v| v.is_finite()) && c.angle.abs() <= 45.0 && c.w > 0.0 && c.h > 0.0 && c.w <= 1.5 && c.h <= 1.5
        };
        self.raw.is_none_or(|r| r.valid())
            && self.light.valid()
            && self.color.valid()
            && self.effects.valid()
            && self.crop.as_ref().is_none_or(fair)
            && self.sign.as_ref().is_none_or(Sign::valid)
    }
    /// Światło, które trzeba jeszcze nałożyć na obraz. Wywołany RAW już je ma.
    fn lit(&self) -> Light {
        if self.raw.is_some() { Light::default() } else { self.light }
    }
    /// Obraz, od którego zaczyna się poprawka: JPG z pliku `path` o treści `jpg` albo wywołany RAW z tej samej pary.
    pub(crate) fn start(&self, jpg: &[u8], path: &Path, kit: &Kit) -> Result<(RgbImage, Option<Vec<u8>>), String> {
        let Some(r) = &self.raw else { return analyze::upright(jpg) };
        let n = kit.raw.as_ref().ok_or("Nie ma pliku RAW tego zdjęcia")?.of(path)?;
        let img = n.full(r, &self.light);
        // przy zapisie wielu zdjęć pełne obrazy RAW nie mogą zostać w pamięci
        n.rest();
        img.map(|i| (i, None))
    }
    /// Zdjęcie po poprawce, w dowolnym rozmiarze. Poprawka RAW-a potrzebuje obrazu już wywołanego.
    pub fn apply(&self, img: RgbImage, kit: &Kit) -> Result<RgbImage, String> {
        self.apply_with(img, kit, |_| ())
    }
    /// Jak `apply`, a `see` dostaje gotowe zdjęcie tuż przed efektami.
    fn apply_with(&self, img: RgbImage, kit: &Kit, see: impl FnOnce(&RgbImage)) -> Result<RgbImage, String> {
        let mut img = match &self.crop {
            Some(c) => crop::cut(&img, c)?,
            None => img,
        };
        img = self.tone(img, Some(&kit.luts), None);
        see(&img);
        self.print(img, kit)
    }
    /// Podgląd z gotowego kadru, ze znakiem wodnym. `map` to mapa okolicy tego kadru.
    pub fn view(&self, img: RgbImage, kit: &Kit, map: Option<&Around>) -> Result<RgbImage, String> {
        self.print(self.tone(img, Some(&kit.luts), map), kit)
    }
    /// Efekty i znak na zdjęciu, które ma już światło i kolor.
    fn print(&self, mut img: RgbImage, kit: &Kit) -> Result<RgbImage, String> {
        let size = img.dimensions();
        if self.effects.laid() {
            // znak jest na odbitce, więc obraca się i zmniejsza razem z nią
            return Ok(self.effects.lay(&self.signed(self.effects.sheet(&img, 1.0), size, kit)?, kit.card.as_deref()));
        }
        img = self.effects.finish(img, 1.0, None);
        let (Some(s), Some(m)) = (&self.sign, &kit.sign) else { return Ok(img) };
        let ([left, top, ..], (w, h)) = (self.effects.margins(size.0, size.1), img.dimensions());
        s.draw_part::<3>(img.as_flat_samples_mut().samples, [0, 0, w, h], [left, top, size.0, size.1], m)?;
        Ok(img)
    }
    /// Jak `apply` na gotowym kadrze, ale miejsca poza odbitką są przezroczyste.
    pub(crate) fn apply_clear(&self, img: RgbImage, kit: &Kit) -> Result<RgbaImage, String> {
        let sheet = self.sheet(img, kit)?;
        Ok(if !self.effects.laid() { sheet } else { effect::solid(&self.effects.lay(&sheet, kit.card.as_deref())) })
    }
    /// Gotowa odbitka bez tła.
    pub(crate) fn sheet(&self, img: RgbImage, kit: &Kit) -> Result<RgbaImage, String> {
        let size = img.dimensions();
        self.signed(self.effects.sheet(&self.tone(img, Some(&kit.luts), None), 1.0), size, kit)
    }
    /// Znak na zdjęciu `w` × `h` w gotowej odbitce.
    fn signed(&self, mut out: RgbaImage, (w, h): (u32, u32), kit: &Kit) -> Result<RgbaImage, String> {
        let (Some(s), Some(m)) = (&self.sign, &kit.sign) else { return Ok(out) };
        let [left, top, ..] = self.effects.margins(w, h);
        let (ow, oh) = out.dimensions();
        s.draw_part::<4>(out.as_flat_samples_mut().samples, [0, 0, ow, oh], [left, top, w, h], m)?;
        Ok(out)
    }
    /// Światło, kolor i efekty na gotowym kadrze. `map` to mapa okolicy tego kadru, jeśli już jest,
    /// a `zoom` większy niż 1 oznacza, że obraz jest wycinkiem zdjęcia.
    pub fn look(&self, img: RgbImage, kit: Option<&Kit>, map: Option<&Around>, zoom: f32) -> RgbImage {
        self.effects.finish(self.tone(img, kit.map(|k| &k.luts), map), zoom, kit.and_then(|k| k.card.as_deref()))
    }
    /// Poświata, światło i kolor, czyli wszystko przed resztą efektów.
    fn tone(&self, mut img: RgbImage, luts: Option<&Cubes>, map: Option<&Around>) -> RgbImage {
        let grade = self.color.grade(luts);
        // poświata zmienia jasne miejsca, a światło ma być takie samo z nią i bez niej
        let own = (self.effects.glow.is_some() && map.is_none() && (self.lit() != Light::default() || self.color.clarity != 0.0)).then(|| Around::new(&img));
        self.effects.glow(&mut img);
        light::develop_with(&mut img, &self.lit(), &grade, map.or(own.as_ref()));
        img
    }
    /// Wycinek `area` tego, co dałoby `view` na całym zdjęciu, punkt w punkt.
    pub fn look_part(&self, all: &Whole, kit: Option<&Kit>, area: [u32; 4]) -> RgbImage {
        let (grade, card) = (self.color.grade(kit.map(|k| &k.luts)), kit.and_then(|k| k.card.as_deref()));
        let tone = |mut small: RgbImage| {
            self.effects.glow(&mut small);
            light::develop_with(&mut small, &self.lit(), &grade, None);
            small
        };
        self.effects.part(
            all,
            area,
            |img, from| light::develop_part(img, &self.lit(), &grade, Some(all.around), from, all.img.dimensions()),
            tone,
            card,
            self.sign.as_ref().zip(kit.and_then(|k| k.sign.as_deref())),
        )
    }
    /// Gotowy plik JPG w pełnej rozdzielczości.
    fn render(&self, path: &Path, kit: &Kit, over: bool) -> Result<Vec<u8>, String> {
        if !meta::is_jpg(path) {
            return Err("Poprawiać można tylko JPG".into());
        }
        if !self.valid() {
            return Err("Nieprawidłowe ustawienia korekty".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let (img, icc) = self.start(&bytes, path, kit)?;
        let old = Under::read(&bytes, img.dimensions()).filter(|_| self.raw.is_none());
        let long = |(w, h): (u32, u32)| w.max(h);
        // kopia kopii pamięta pierwsze zdjęcie, a o dawnej kopii nie wiadomo, z czego jest
        let from = if old.is_some() { old.and_then(|u| u.from) } else { Some(long(img.dimensions())) };
        let (mut under, mut size) = (Under::default(), (0, 0));
        let img = self.apply_with(img, kit, |photo| {
            size = photo.dimensions();
            under = self.under(photo, old, from);
        })?;
        let exif = meta::exif_for_copy(&bytes, img.width(), img.height());
        let mut out = analyze::encode_copy(&img, icc.as_deref(), exif.as_deref())?;
        under.write(&mut out);
        if let Some(mut r) = path.file_name().and_then(|n| Recipe::new(&n.to_string_lossy(), &bytes, size, self)) {
            r.over = over;
            r.write(&mut out);
        }
        // znak z poprawianego pliku zostaje na zdjęciu, więc i wiadomość o nim
        if self.sign.is_some() || meta::read(path).is_ok_and(|m| m.signed) {
            meta::note_sign(&mut out);
        }
        Ok(out)
    }
    /// Notatka dla oceny: co jest zdjęciem, a co efektem. `old` to notatka z pliku, który poprawiamy,
    /// a `from` to dłuższy bok zdjęcia przed kadrowaniem.
    fn under(&self, photo: &RgbImage, old: Option<Under>, from: Option<u32>) -> Under {
        let effects = Effects { glow: None, ..self.effects };
        if effects.is_none() && old.is_none() {
            // też notatka: nic nie dodano, więc nie trzeba porównywać z oryginałem
            let (w, h) = photo.dimensions();
            return Under { size: [w, h], photo: [0, 0, w, h], from, ..Under::default() };
        }
        let (w, h) = photo.dimensions();
        // po kadrowaniu nie wiadomo, gdzie jest dawna ramka, więc całe zdjęcie jest zdjęciem
        let [x, y, pw, ph] = old.filter(|u| u.size == [w, h] && self.crop.is_none_or(|c| c == Crop::FULL)).map_or([0, 0, w, h], |u| u.photo);
        let full = from.unwrap_or(analyze::EDGE as u32);
        let (sharp, face, noise) =
            if [pw, ph] == [w, h] { analyze::rate(photo, full) } else { analyze::rate(&image::imageops::crop_imm(photo, x, y, pw, ph).to_image(), full) };
        let grain = effects.grain_noise(w, h);
        let clean = most(noise, old.and_then(|u| u.noise));
        Under {
            size: self.effects.size(w, h).into(),
            photo: self.effects.place(w, h, [x, y, pw, ph]),
            sharp: least(Some(sharp), old.and_then(|u| u.sharp)),
            face: least(face, old.and_then(|u| u.face)),
            noise: clean.map(|v| v.hypot(grain)).or((grain > 0.0).then_some(grain)),
            from,
        }
    }
    /// Zapisuje poprawioną kopię obok oryginału i zwraca jej ścieżkę. Oryginału nie zmienia.
    pub fn save(&self, path: &Path, kit: &Kit) -> Result<PathBuf, String> {
        self.save_near(path, path, kit)
    }
    /// Jak `save`, ale kopia trafia do folderu pliku `near`, bo oryginał `path` może leżeć gdzie indziej.
    pub fn save_near(&self, path: &Path, near: &Path, kit: &Kit) -> Result<PathBuf, String> {
        // nazwa mówi, co zmieniono; przy kilku rzeczach naraz to po prostu korekta
        let look = Self { crop: None, sign: None, ..self.clone() };
        let suffix = match (&self.sign, look.is_none()) {
            (None, true) => crop::SUFFIX,
            (Some(_), true) if self.crop.is_none_or(|c| c == Crop::FULL) => crop::SIGN_SUFFIX,
            _ => crop::LIGHT_SUFFIX,
        };
        crop::beside(&near.with_file_name(path.file_name().unwrap_or_default()), &self.render(path, kit, false)?, suffix)
    }
    /// Zastępuje JPG poprawionym i zwraca miejsce, w którym jest teraz oryginał. Gdy nie da się go zachować, nic się nie zmienia.
    pub fn overwrite(&self, root: &Path, file: &FileRef, kit: &Kit) -> Result<PathBuf, String> {
        self.overwrite_from(&root.join(&file.rel), root, file, kit)
    }
    /// Jak `overwrite`, ale obraz powstaje ze zdjęcia `from`, na przykład z oryginału nadpisywanej kopii. Wtedy ten
    /// oryginał zostaje na miejscu, a poprzednia wersja trafia do Kosza Windows.
    pub fn overwrite_from(&self, from: &Path, root: &Path, file: &FileRef, kit: &Kit) -> Result<PathBuf, String> {
        let path = root.join(&file.rel);
        let first = from == path;
        let data = self.render(from, kit, first || kept::over(&path).is_some())?;
        // nowy plik jest w całości na dysku, zanim ruszymy stary
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".nowy");
        let ready = path.with_file_name(name);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&ready).map_err(|e| format!("Nie udało się zapisać zdjęcia: {e}"))?;
        let done = f.write_all(&data).and_then(|()| f.sync_all()).map_err(|e| format!("Nie udało się zapisać zdjęcia: {e}"));
        drop(f);
        // zapis kilku zdjęć trwa równolegle, ale do Kosza idą po kolei
        static BIN: Mutex<()> = Mutex::new(());
        let done = done.and_then(|()| {
            // bez tej samej daty i aparatu JPG straciłby parę z RAW-em
            let id = |p: &Path| meta::read(p).map(|m| (m.time, m.subsec, m.camera)).unwrap_or_default();
            if id(&path) != id(&ready) {
                return Err("Nie da się zachować danych EXIF tego pliku. Zapisz go jako kopię.".into());
            }
            if scan::stat(&path).ok() != Some((file.size, file.mtime)) {
                return Err("Plik zmienił się lub zniknął od czasu wczytania.".into());
            }
            if first {
                return kept::hide(&path);
            }
            let _one = lock(&BIN);
            let r = trashing::to_bin(root, &[vec![file.clone()]])?;
            r.failed.first().map_or(Ok(from.to_path_buf()), |e| Err(e.clone()))
        });
        let original = match done {
            Ok(p) => p,
            Err(e) => {
                let _ = std::fs::remove_file(&ready);
                return Err(e.replace("Niczego nie usunięto.", "Zapisz zdjęcie jako kopię."));
            }
        };
        // miejsce jest wolne; gdyby ktoś zdążył je zająć, poprawiony plik zostaje pod nazwą tymczasową
        if path.exists() {
            return Err(format!("Plik {} pojawił się ponownie. Poprawiona wersja: {}", path.display(), ready.display()));
        }
        if let Err(e) = rename_new(&ready, &path) {
            // schowany oryginał wraca, więc zostaje tak, jak było
            if first && rename_new(&original, &path).is_ok() {
                let _ = std::fs::remove_file(&ready);
                path.parent().into_iter().for_each(kept::tidy);
                return Err(format!("Nie udało się zapisać zdjęcia: {e}"));
            }
            return Err(format!(
                "Poprzednia wersja jest w {}, a poprawiona w pliku {}: {e}",
                if first { original.display().to_string() } else { "Koszu".into() },
                ready.display()
            ));
        }
        Ok(original)
    }
}

/// Poprawka razem z rozmiarem i datą pliku. Zdjęcie zmienione poza programem to już inne zdjęcie.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    size: u64,
    mtime: u64,
    edit: Edit,
}
/// Niezatwierdzone poprawki według pełnych ścieżek małymi literami.
pub type Kepts = BTreeMap<String, Kept>;

pub const FILE: &str = "edits.json";

fn name(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl Store {
    /// Wszystkie poprawki. Uszkodzony plik to błąd, żeby nikt nie zastąpił go pustym.
    pub fn edits(&self) -> Result<Arc<Kepts>, String> {
        let mut now = lock(&self.edits);
        if let Some(e) = now.as_ref() {
            return Ok(e.clone());
        }
        let e: Arc<Kepts> = Arc::new(self.read_file(FILE)?.unwrap_or_default());
        *now = Some(e.clone());
        Ok(e)
    }
    /// Po wczytaniu kopii danych plik na dysku jest inny.
    pub fn forget_edits(&self) {
        *lock(&self.edits) = None;
    }
    pub fn edit(&self, root: &Path, f: &FileRef) -> Option<Edit> {
        self.edits().ok()?.get(&name(&root.join(&f.rel))).filter(|k| (k.size, k.mtime) == (f.size, f.mtime)).map(|k| k.edit.clone())
    }
    fn change_edits(&self, f: impl FnOnce(&mut Kepts)) -> Result<(), String> {
        let old = self.edits()?;
        let mut now = lock(&self.edits);
        let mut new = now.as_ref().unwrap_or(&old).as_ref().clone();
        f(&mut new);
        if now.as_deref() != Some(&new) {
            let data = serde_json::to_vec(&new).map_err(|e| e.to_string())?;
            write(&self.path(FILE), &data).map_err(|e| format!("Nie udało się zapisać poprawek: {e}"))?;
            *now = Some(Arc::new(new));
        }
        Ok(())
    }
    /// Zapamiętuje poprawki zdjęć z jednego katalogu. `None` albo poprawka bez zmian usuwa zapamiętaną.
    pub fn keep_edits(&self, root: &Path, changes: &[(FileRef, Option<Edit>)]) -> Result<(), String> {
        self.change_edits(|all| {
            for (f, e) in changes {
                let key = name(&root.join(&f.rel));
                match e.as_ref().filter(|e| !e.is_none()) {
                    Some(e) => {
                        all.insert(key, Kept { size: f.size, mtime: f.mtime, edit: e.clone() });
                    }
                    None => {
                        all.remove(&key);
                    }
                }
            }
        })
    }
    /// Poprawka idzie za plikiem przeniesionym albo skopiowanym w inne miejsce.
    pub(crate) fn carry_edit(&self, from: (&Path, u64), to: (&Path, u64), size: u64, copy: bool) {
        let old = name(from.0);
        let Some(k) = self.edits().ok().and_then(|e| e.get(&old).filter(|k| (k.size, k.mtime) == (size, from.1)).cloned()) else { return };
        // brak zapisu nie może zatrzymać przenoszenia zdjęć
        let _ = self.change_edits(|all| {
            if !copy {
                all.remove(&old);
            }
            all.insert(name(to.0), Kept { mtime: to.1, ..k });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::caption::{Caption, Form};
    use crate::effect::leaf::Article;
    use crate::effect::{Back, BackKind, Frame, FrameKind, Grain};

    #[test]
    fn edits_follow_the_file_and_forget_a_changed_one() {
        let dir = std::env::temp_dir().join(format!("photoselector-poprawki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone()).unwrap();
        let (root, other) = (Path::new("C:\\Las"), Path::new("C:\\Inne\\A.JPG"));
        let file = |rel: &str, mtime| FileRef { rel: rel.into(), size: 5, mtime };
        let warm = Edit { color: Color { style: "warm".into(), ..Color::default() }, crop: Some(Crop { w: 0.5, ..Crop::FULL }), ..Edit::default() };
        store.keep_edits(root, &[(file("A.JPG", 1), Some(warm.clone())), (file("b.jpg", 1), Some(Edit::default()))]).unwrap();
        // zostaje po ponownym uruchomieniu, a poprawka bez zmian to brak poprawki
        let store = Store::new(dir.clone()).unwrap();
        assert_eq!((store.edit(root, &file("a.jpg", 1)), store.edits().unwrap().len()), (Some(warm.clone()), 1));
        assert_eq!(store.edit(root, &file("a.jpg", 2)), None);
        // styl z siłą zero też niczego nie zmienia
        assert!(Edit { color: Color { style: "warm".into(), power: 0.0, ..Color::default() }, ..Edit::default() }.is_none());
        store.carry((&root.join("a.jpg"), 1), (other, 7), 5, false);
        assert_eq!(store.edit(root, &file("a.jpg", 1)), None);
        assert_eq!(store.edit(Path::new("C:\\inne"), &file("a.jpg", 7)), Some(warm.clone()));
        store.keep_edits(Path::new("C:\\Inne"), &[(file("A.jpg", 7), None)]).unwrap();
        assert!(store.edits().unwrap().is_empty());
        // same efekty też są poprawką
        let fx = Edit { effects: Effects { seed: 3, grain: Some(Grain::default()), ..Effects::default() }, ..Edit::default() };
        assert!(!fx.is_none() && serde_json::from_str::<Edit>(&serde_json::to_string(&fx).unwrap()).unwrap() == fx);
        assert!(!serde_json::to_string(&warm).unwrap().contains("effects"));
        // uszkodzonego pliku nikt nie nadpisze
        std::fs::write(dir.join(FILE), "{").unwrap();
        store.forget_edits();
        assert!(store.keep_edits(root, &[(file("a.jpg", 1), None)]).is_err() && std::fs::read(dir.join(FILE)).unwrap() == b"{");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_part_is_the_same_as_in_the_whole_photo() {
        let img = RgbImage::from_fn(421, 287, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, if x < 200 { 250 } else { 40 }]));
        let (around, small) = (Around::new(&img), crate::effect::faint(&img));
        let all = Whole { img: &img, small: &small, around: &around };
        let color = Color { style: "retro".into(), clarity: 0.5, vignette: 0.6, ..Color::default() };
        let light = Light { exposure: 0.4, highlights: -0.3, shadows: 0.2 };
        let effects = |frame: Option<FrameKind>| Effects {
            seed: 5,
            grain: Some(Grain::default()),
            paper: Some(crate::effect::Paper { kind: crate::effect::FoldKind::Both, ..Default::default() }),
            chips: Some(Default::default()),
            leak: Some(Default::default()),
            glow: Some(Default::default()),
            dust: Some(Default::default()),
            stain: Some(Default::default()),
            frame: frame.map(|kind| Frame { kind, ..Frame::default() }),
            ..Effects::default()
        };
        // te same efekty jeszcze raz na wierzchu; poświatę drugiego poziomu sprawdzamy osobno
        let two = |a, b| Effects { over: Some(Effects { glow: None, ..effects(b) }.into()), ..effects(a) };
        let page = Some(crate::effect::Page { old: Some(Default::default()), ..Default::default() });
        let note = |form| {
            let word = crate::effect::caption::Words::new;
            Some(Caption { title: word("Santa Croce"), author: word("fot. Jan"), form, ..Caption::default() })
        };
        let table = |turn| Some(Back { kind: BackKind::Notebook, turn, size: 0.7, old: Some(Default::default()), ..Back::default() });
        let mark = RgbaImage::from_fn(90, 40, |x, y| image::Rgba([250, 40, 30, if (x / 7 + y / 5) % 2 == 0 { 255 } else { 90 }]));
        let kit = Kit { sign: Some(Arc::new(mark)), ..Kit::default() };
        for e in [
            Edit::default(),
            Edit { light, color: color.clone(), ..Edit::default() },
            Edit { effects: Effects { glow: Some(Default::default()), ..Effects::default() }, ..Edit::default() },
            Edit { light, color: color.clone(), effects: effects(None), ..Edit::default() },
            Edit { light, color, effects: effects(Some(FrameKind::Instant)), ..Edit::default() },
            Edit { effects: effects(Some(FrameKind::Deckle)), ..Edit::default() },
            Edit { effects: effects(Some(FrameKind::Film)), ..Edit::default() },
            Edit {
                effects: Effects {
                    frame: Some(Frame { yellow: 0.8, rim: 0.7, ..Frame::default() }),
                    page: Some(crate::effect::Page { turn: -2.4, ..Default::default() }),
                    ..Effects::default()
                },
                ..Edit::default()
            },
            Edit { effects: Effects { page: Some(crate::effect::Page { turn: 5.0, ..Default::default() }), ..Effects::default() }, ..Edit::default() },
            Edit { light, effects: two(Some(FrameKind::Instant), None), ..Edit::default() },
            Edit { effects: two(None, Some(FrameKind::Deckle)), ..Edit::default() },
            Edit { effects: Effects { back: table(0.0), ..Effects::default() }, ..Edit::default() },
            Edit { effects: Effects { caption: note(Form::Press), ..effects(Some(FrameKind::Print)) }, ..Edit::default() },
            Edit { effects: Effects { ..two(None, None) }, ..Edit::default() },
            Edit { effects: Effects { caption: note(Form::Etching), page, back: table(4.0), ..effects(None) }, ..Edit::default() },
            Edit {
                effects: Effects {
                    caption: note(Form::Lexicon).map(|c| Caption {
                        text: Article::new("BĄK, ptak z rodziny czaplowatych.\nBAZYLIKA, kościół o nawie wyższej od bocznych."),
                        number: 7,
                        ..c
                    }),
                    page,
                    ..effects(None)
                },
                ..Edit::default()
            },
            Edit { effects: Effects { caption: note(Form::Press), page, ..two(Some(FrameKind::Print), None) }, ..Edit::default() },
            Edit { light, effects: Effects { back: table(-7.0), ..two(Some(FrameKind::Instant), Some(FrameKind::Print)) }, ..Edit::default() },
        ] {
            let whole = e.look(img.clone(), None, Some(&around), 1.0);
            let (w, h) = whole.dimensions();
            // środek, rogi, sam brzeg ramki i cały obraz
            for area in [[100, 90, 120, 80], [0, 0, 60, 50], [w - 70, h - 40, 70, 40], [0, 0, w, 3], [w - 1, 0, 1, h], [0, 0, w, h]] {
                let [x, y, aw, ah] = area;
                assert!(e.look_part(&all, None, area) == image::imageops::crop_imm(&whole, x, y, aw, ah).to_image(), "{area:?} {e:?}");
            }
            // ze znakiem wodnym na środku, także gdy wycinek go przecina
            let signed = Edit { sign: Some(Sign { name: "x".into(), x: 0.5, y: 0.5, size: 0.4, power: 0.7, back: Default::default() }), ..e };
            let marked = signed.view(img.clone(), &kit, Some(&around)).unwrap();
            assert!(marked != whole);
            for area in [[w / 2, h / 2, 60, 50], [w / 2 - 50, h / 2 - 40, 55, 45], [0, 0, 20, 20], [0, 0, w, h]] {
                let [x, y, aw, ah] = area;
                assert!(signed.look_part(&all, Some(&kit), area) == image::imageops::crop_imm(&marked, x, y, aw, ah).to_image(), "znak {area:?} {signed:?}");
            }
        }
    }

    #[test]
    fn the_glow_of_the_second_level_fits_in_a_part() {
        let img = RgbImage::from_fn(840, 560, |x, y| image::Rgb([if (x / 90 + y / 80) % 2 == 0 { 252 } else { 60 }, 120, 90]));
        let (around, small) = (Around::new(&img), crate::effect::faint(&img));
        let over = Some(Effects { glow: Some(Default::default()), ..Effects::default() }.into());
        let light = Light { exposure: 0.3, ..Light::default() };
        let e = Edit { light, effects: Effects { frame: Some(Frame::default()), over, ..Effects::default() }, ..Edit::default() };
        let whole = e.look(img.clone(), None, Some(&around), 1.0);
        let part = e.look_part(&Whole { img: &img, small: &small, around: &around }, None, [300, 200, 200, 150]);
        let same = image::imageops::crop_imm(&whole, 300, 200, 200, 150).to_image();
        assert!(part.as_raw().iter().zip(same.as_raw()).all(|(a, b)| a.abs_diff(*b) <= 6));
    }

    #[test]
    fn effects_do_not_make_a_photo_sharper_or_cleaner() {
        let dir = std::env::temp_dir().join(format!("photoselector-pod-efektami-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.jpg");
        // miękkie zdjęcie z delikatnym szumem, na którym rysy i ramka byłyby najostrzejsze
        let img = RgbImage::from_fn(1200, 800, |x, y| {
            let v = 120.0 + 45.0 * (x as f32 / 60.0).sin() * (y as f32 / 170.0).cos() + ((x * 7919 + y * 104_729) % 5) as f32;
            image::Rgb([v as u8; 3])
        });
        std::fs::write(&path, analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        let rated = |p: &Path| analyze::analyze(p, false).unwrap().info;
        let before = rated(&path);
        let save = |from: &Path, e: Effects| Edit { effects: e, ..Edit::default() }.save(from, &Kit::default()).unwrap();
        let frame = Some(Frame { kind: FrameKind::Instant, ..Frame::default() });
        let framed = rated(&save(&path, Effects { frame, dust: Some(Default::default()), chips: Some(Default::default()), ..Effects::default() }));
        assert!(framed.sharp <= before.sharp && (framed.noise.unwrap() - before.noise.unwrap()).abs() < 0.5, "{framed:?}");
        assert!(framed.photo.is_some_and(|p| p[2..] == [1200, 800]) && framed.width > 1200 && before.photo.is_none());
        // ziarno to szum, także pod ramką i po następnej poprawce tej samej kopii
        let grain = save(&path, Effects { grain: Some(Grain { amount: 1.0, ..Grain::default() }), frame, ..Effects::default() });
        let again = save(&grain, Effects { frame, ..Effects::default() });
        for a in [rated(&grain), rated(&again)] {
            assert!(a.sharp <= before.sharp && a.noise.unwrap() > before.noise.unwrap() + 3.0 && a.photo.is_some_and(|p| p[2..] == [1200, 800]), "{a:?}");
        }
        // na tle odbitka jest mniejsza i obrócona, a ocena nadal dotyczy samego zdjęcia
        let back = Some(Back { turn: 6.0, ..Back::default() });
        let on_card = rated(&save(&path, Effects { frame, back, ..Effects::default() }));
        let [x, y, w, h] = on_card.photo.unwrap();
        assert!(on_card.sharp <= before.sharp && x > 100 && y > 60 && x + w < on_card.width - 100 && y + h < on_card.height - 100, "{on_card:?}");
        // kopia z dawnej wersji nie ma notatki, więc zapamiętana ocena liczy się raz jeszcze, z oryginałem dla porównania
        let mut old = std::fs::read(&grain).unwrap();
        let at = old.windows(7).position(|w| w == b"efekty ").unwrap();
        old[at] = b'X';
        std::fs::write(&grain, old).unwrap();
        let store = Store::new(dir.join("dane")).unwrap();
        let shot = |p: &Path| FileRef { rel: p.file_name().unwrap().to_string_lossy().into_owned(), size: 1, mtime: 1 };
        let stale = |p: &Path| {
            store.analysis(&dir, &shot(p)).unwrap();
            let file = dir.join("dane/cache").join(crate::store::VERSION.to_string()).join(store.stamp(&dir, &shot(p))).with_extension("json");
            let text = std::fs::read_to_string(&file).unwrap().replace("\"apart\":true", "\"apart\":false").replace("\"sharp\":", "\"sharp\":99.0,\"_\":");
            std::fs::write(&file, text).unwrap();
            store.analysis(&dir, &shot(p)).unwrap()
        };
        let a = stale(&grain);
        assert!(a.sharp <= before.sharp && a.noise.unwrap() > before.noise.unwrap() + 3.0 && a.photo == rated(&grain).photo && a.photo.is_some(), "{a:?}");
        // zwykłe zdjęcia nie są liczone od nowa
        assert_eq!(stale(&path).sharp, 99.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_small_file_is_not_sharper_and_a_crop_keeps_its_rating() {
        let dir = std::env::temp_dir().join(format!("photoselector-male-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // kratka z miękkimi krawędziami, jak na lekko nieostrym zdjęciu
        let wave = |v: u32| ((v as f32 / 90.0 * std::f32::consts::TAU).sin() * 12.0).clamp(-1.0, 1.0);
        let big = RgbImage::from_fn(3000, 2000, |x, y| image::Rgb([(128.0 + 90.0 * wave(x) * wave(y)) as u8; 3]));
        let put = |name: &str, img: &RgbImage| {
            std::fs::write(dir.join(name), analyze::encode_copy(img, None, None).unwrap()).unwrap();
            dir.join(name)
        };
        let small = analyze::shrink_rgb(&big, 2100, 1400);
        let (large, tiny) = (put("duze.jpg", &big), put("male.jpg", &small));
        let sharp = |p: &Path| analyze::analyze(p, false).unwrap().info.sharp;
        let (a, b) = (sharp(&large), sharp(&tiny));
        let plain = analyze::rate(&small, analyze::EDGE as u32).0;
        // bez wyrównania ten sam obraz w mniejszym pliku dostałby więcej punktów
        assert!(b > 15.0 && b <= a + 1.0 && plain > a + 2.0, "duże {a}, małe {b}, małe bez wyrównania {plain}");
        // kadr z dużego i z małego zdjęcia, także zapisany drugi raz
        let half = Edit { crop: Some(Crop { x: 0.25, y: 0.25, w: 0.5, h: 0.5, ..Crop::FULL }), ..Edit::default() };
        for (path, was) in [(&large, a), (&tiny, b)] {
            let once = half.save(path, &Kit::default()).unwrap();
            let twice = Edit { light: Light { exposure: 0.1, ..Light::default() }, ..Edit::default() }.save(&once, &Kit::default()).unwrap();
            for p in [once, twice] {
                assert!((sharp(&p) - was).abs() < 8.0, "{}: {} zamiast {was}", p.display(), sharp(&p));
            }
        }
        // zapamiętana ocena małego pliku liczy się raz jeszcze, a dużego nie
        let store = Store::new(dir.join("dane")).unwrap();
        let stale = |p: &Path| {
            let f = FileRef { rel: p.file_name().unwrap().to_string_lossy().into_owned(), size: 1, mtime: 1 };
            store.analysis(&dir, &f).unwrap();
            let file = dir.join("dane/cache").join(crate::store::VERSION.to_string()).join(store.stamp(&dir, &f)).with_extension("json");
            let text = std::fs::read_to_string(&file).unwrap().replace("\"even\":true", "\"even\":false").replace("\"sharp\":", "\"sharp\":99.0,\"_\":");
            std::fs::write(&file, text).unwrap();
            [store.analysis(&dir, &f).unwrap().sharp, store.analysis(&dir, &f).unwrap().sharp]
        };
        assert_eq!((stale(&tiny), stale(&large)), ([b; 2], [99.0; 2]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sign_stays_on_the_photo_and_not_on_the_frame() {
        let kit = Kit { sign: Some(Arc::new(RgbaImage::from_pixel(20, 10, image::Rgba([255, 0, 0, 255])))), ..Kit::default() };
        let sign = Some(Sign { name: "x".into(), x: 1.0, y: 1.0, size: 0.2, power: 1.0, back: Default::default() });
        let plain = Edit { sign, ..Edit::default() };
        let framed = Edit { effects: Effects { frame: Some(Frame { kind: FrameKind::Instant, ..Frame::default() }), ..Effects::default() }, ..plain.clone() };
        let src = || RgbImage::from_pixel(300, 200, image::Rgb([90; 3]));
        let (a, b) = (plain.apply(src(), &kit).unwrap(), framed.apply(src(), &kit).unwrap());
        let [l, t, r, low] = framed.effects.margins(300, 200);
        assert_eq!(b.dimensions(), (300 + l + r, 200 + t + low));
        let red = |i: &RgbImage| i.enumerate_pixels().filter(|(_, _, p)| p.0 == [255, 0, 0]).map(|(x, y, _)| (x, y)).min();
        assert_eq!(red(&a).map(|(x, y)| (x + l, y + t)), red(&b));
        // na tle znak zmniejsza się razem ze zdjęciem i leży na nim
        let table = Edit { effects: Effects { back: Some(Back::default()), ..framed.effects }, ..framed.clone() };
        let out = table.apply(src(), &kit).unwrap();
        let [x, y, w, h] = table.effects.place(300, 200, [0, 0, 300, 200]);
        assert_eq!(out.dimensions(), table.effects.size(300, 200));
        let mark: Vec<_> = out.enumerate_pixels().filter(|(_, _, p)| p.0[0] > 240 && p.0[1] < 20).map(|(x, y, _)| (x, y)).collect();
        assert!(mark.len() > 100 && mark.iter().all(|(a, b)| (x - 1..=x + w + 1).contains(a) && (y - 1..=y + h + 1).contains(b)), "{}", mark.len());
    }
}
