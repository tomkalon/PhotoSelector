//! Poprawka zdjęcia: kadr, światło, kolor i znak wodny razem. Dopóki użytkownik jej nie zatwierdzi, plik zdjęcia się nie zmienia.
use crate::analyze;
use crate::color::{Color, Cube};
use crate::crop::{self, Crop};
use crate::light::{self, Light};
use crate::meta;
use crate::scan::FileRef;
use crate::sign::Sign;
use crate::store::{Store, write};
use crate::{lock, trashing};
use image::{RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Najpierw kadr, potem światło i kolor, więc winieta układa się do gotowego kształtu. Znak na końcu, bez zmiany kolorów.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    pub crop: Option<Crop>,
    pub light: Light,
    pub color: Color,
    pub sign: Option<Sign>,
    /// Kadr albo wygląd dobrał program dla wielu zdjęć naraz, więc następne dobieranie może je zastąpić.
    pub auto_crop: bool,
    pub auto_look: bool,
}

/// Wczytane pliki, których potrzebuje poprawka.
#[derive(Clone, Default)]
pub struct Kit {
    pub lut: Option<Arc<Cube>>,
    pub sign: Option<Arc<RgbaImage>>,
}

impl Edit {
    /// Czy poprawka w ogóle coś zmienia.
    pub fn is_none(&self) -> bool {
        self.crop.is_none_or(|c| c == Crop::FULL) && self.light == Light::default() && self.color.grade(None).is_none() && self.sign.is_none()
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
        self.light.valid() && self.color.valid() && self.crop.as_ref().is_none_or(fair) && self.sign.as_ref().is_none_or(Sign::valid)
    }
    /// Zdjęcie po poprawce, w dowolnym rozmiarze.
    pub fn apply(&self, img: RgbImage, kit: &Kit) -> Result<RgbImage, String> {
        let mut img = match &self.crop {
            Some(c) => crop::cut(&img, c)?,
            None => img,
        };
        light::develop(&mut img, &self.light, &self.color.grade(kit.lut.as_deref()));
        if let (Some(s), Some(m)) = (&self.sign, &kit.sign) {
            s.draw(&mut img, m)?;
        }
        Ok(img)
    }
    /// Gotowy plik JPG w pełnej rozdzielczości.
    fn render(&self, path: &Path, kit: &Kit) -> Result<Vec<u8>, String> {
        if !meta::is_jpg(path) {
            return Err("Poprawiać można tylko JPG".into());
        }
        if !self.valid() {
            return Err("Nieprawidłowe ustawienia korekty".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let (img, icc) = analyze::upright(&bytes)?;
        let img = self.apply(img, kit)?;
        let exif = meta::exif_for_copy(&bytes, img.width(), img.height());
        let mut out = analyze::encode_copy(&img, icc.as_deref(), exif.as_deref())?;
        // znak z poprawianego pliku zostaje na zdjęciu, więc i wiadomość o nim
        if self.sign.is_some() || meta::read(path).is_ok_and(|m| m.signed) {
            meta::note_sign(&mut out);
        }
        Ok(out)
    }
    /// Zapisuje poprawioną kopię obok oryginału i zwraca jej ścieżkę. Oryginału nie zmienia.
    pub fn save(&self, path: &Path, kit: &Kit) -> Result<PathBuf, String> {
        // nazwa mówi, co zmieniono; przy kilku rzeczach naraz to po prostu korekta
        let look = Self { crop: None, sign: None, ..self.clone() };
        let suffix = match (&self.sign, look.is_none()) {
            (None, true) => crop::SUFFIX,
            (Some(_), true) if self.crop.is_none_or(|c| c == Crop::FULL) => crop::SIGN_SUFFIX,
            _ => crop::LIGHT_SUFFIX,
        };
        crop::beside(path, &self.render(path, kit)?, suffix)
    }
    /// Zastępuje JPG poprawionym. Poprzednia wersja trafia do Kosza Windows, a gdy to niemożliwe, nic się nie zmienia.
    pub fn overwrite(&self, root: &Path, file: &FileRef, kit: &Kit) -> Result<(), String> {
        let path = root.join(&file.rel);
        let data = self.render(&path, kit)?;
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
            let _one = lock(&BIN);
            let r = trashing::to_bin(root, &[vec![file.clone()]])?;
            r.failed.first().map_or(Ok(()), |e| Err(e.clone()))
        });
        if let Err(e) = done {
            let _ = std::fs::remove_file(&ready);
            return Err(e.replace("Niczego nie usunięto.", "Zapisz zdjęcie jako kopię."));
        }
        // miejsce jest wolne; gdyby ktoś zdążył je zająć, poprawiony plik zostaje pod nazwą tymczasową
        if path.exists() {
            return Err(format!("Plik {} pojawił się ponownie. Poprawiona wersja: {}", path.display(), ready.display()));
        }
        std::fs::rename(&ready, &path).map_err(|e| format!("Poprzednia wersja jest w Koszu, a poprawiona w pliku {}: {e}", ready.display()))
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
        assert_eq!(store.edit(Path::new("C:\\inne"), &file("a.jpg", 7)), Some(warm));
        store.keep_edits(Path::new("C:\\Inne"), &[(file("A.jpg", 7), None)]).unwrap();
        assert!(store.edits().unwrap().is_empty());
        // uszkodzonego pliku nikt nie nadpisze
        std::fs::write(dir.join(FILE), "{").unwrap();
        store.forget_edits();
        assert!(store.keep_edits(root, &[(file("a.jpg", 1), None)]).is_err() && std::fs::read(dir.join(FILE)).unwrap() == b"{");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
