//! Historia korekty zdjęcia: kolejne ustawienia światła, koloru i efektów, do których można wrócić.
//!
//! Dotyczy konkretnego pliku. Nadpisany JPG ma inny rozmiar i datę, więc zaczyna bez historii.
use crate::color::Color;
use crate::effect::Effects;
use crate::light::Light;
use crate::lock;
use crate::raw::Raw;
use crate::scan::FileRef;
use crate::store::{Store, write};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Jeden krok: co zmieniono, na co i jak wygląda po nim cała korekta.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    /// Kiedy, w milisekundach od 1970 roku.
    pub at: u64,
    pub what: String,
    pub how: String,
    pub light: Light,
    pub color: Color,
    #[serde(skip_serializing_if = "Effects::is_none")]
    pub effects: Effects,
    /// Krok na RAW-ie. Bez tego dotyczy JPG.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<Raw>,
    /// Stan okna Korekty z włączonym presetem: który to i co było przed nim. Rozumie go tylko okno, a ma go tylko ostatni krok.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
}

impl Step {
    pub fn valid(&self) -> bool {
        self.light.valid()
            && self.color.valid()
            && self.effects.valid()
            && self.raw.is_none_or(|r| r.valid())
            && self.state.len() <= STATE
            && [&self.what, &self.how].iter().all(|t| t.chars().count() <= 200)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Past {
    size: u64,
    mtime: u64,
    steps: Vec<Step>,
}
/// Historie według pełnych ścieżek małymi literami.
type Pasts = BTreeMap<String, Past>;

pub const FILE: &str = "steps.json";
/// Tyle bajtów ma najwyżej stan okna. Tak samo liczy `ui/past.js`.
const STATE: usize = 30_000;
/// Tyle kroków ma najwyżej jedno zdjęcie.
pub const MOST: usize = 60;
/// Tyle zdjęć ma historię. Potem znikają te, których najdawniej nikt nie zmieniał.
const PHOTOS: usize = 1000;

fn name(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl Store {
    /// Kroki zdjęcia od najstarszego. Uszkodzony plik historii nie może przeszkodzić w korekcie.
    pub fn steps(&self, root: &Path, f: &FileRef) -> Vec<Step> {
        let _one = lock(&self.steps);
        let all: Pasts = self.read_file(FILE).ok().flatten().unwrap_or_default();
        let past = all.get(&name(&root.join(&f.rel))).filter(|p| (p.size, p.mtime) == (f.size, f.mtime));
        past.map(|p| p.steps.iter().filter(|s| s.valid()).cloned().collect()).unwrap_or_default()
    }
    fn change_steps(&self, f: impl FnOnce(&mut Pasts)) -> Result<(), String> {
        let _one = lock(&self.steps);
        // z uszkodzonego pliku i tak nic nie da się odczytać, a to tylko wygoda
        let mut all: Pasts = self.read_file(FILE).ok().flatten().unwrap_or_default();
        let old = all.clone();
        f(&mut all);
        while all.len() > PHOTOS {
            let last = all.iter().min_by_key(|(_, p)| p.steps.last().map(|s| s.at)).map(|(k, _)| k.clone());
            last.and_then(|k| all.remove(&k));
        }
        if all == old {
            return Ok(());
        }
        let data = serde_json::to_vec(&all).map_err(|e| e.to_string())?;
        write(&self.path(FILE), &data).map_err(|e| format!("Nie udało się zapisać historii zmian: {e}"))
    }
    /// Zapamiętuje kroki zdjęcia. Pusta lista usuwa jego historię.
    pub fn keep_steps(&self, root: &Path, f: &FileRef, steps: Vec<Step>) -> Result<(), String> {
        self.change_steps(|all| {
            let key = name(&root.join(&f.rel));
            if steps.is_empty() {
                all.remove(&key);
            } else {
                all.insert(key, Past { size: f.size, mtime: f.mtime, steps });
            }
        })
    }
    /// Historia idzie za przeniesionym plikiem. Skopiowany plik to osobne zdjęcie i zaczyna bez niej.
    pub(crate) fn carry_steps(&self, from: (&Path, u64), to: (&Path, u64), size: u64) {
        // bez historii nie ma po co ruszać pliku przy każdym przenoszonym zdjęciu
        if !self.path(FILE).exists() {
            return;
        }
        let _ = self.change_steps(|all| {
            if let Some(p) = all.get(&name(from.0)).filter(|p| (p.size, p.mtime) == (size, from.1)).cloned() {
                all.remove(&name(from.0));
                all.insert(name(to.0), Past { mtime: to.1, ..p });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_belong_to_one_version_of_the_file() {
        let dir = std::env::temp_dir().join(format!("photoselector-kroki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone()).unwrap();
        let (root, file) = (Path::new("C:\\Las"), |mtime| FileRef { rel: "A.JPG".into(), size: 5, mtime });
        let step = |at| Step { at, what: "Ekspozycja".into(), light: Light { exposure: 0.5, ..Light::default() }, ..Step::default() };
        assert!(store.steps(root, &file(1)).is_empty());
        let worn = Step { state: r#"{"preset":"preset:album"}"#.into(), ..step(2) };
        store.keep_steps(root, &file(1), vec![step(1), worn.clone()]).unwrap();
        // zostaje po ponownym uruchomieniu
        let store = Store::new(dir.clone()).unwrap();
        assert_eq!(store.steps(root, &file(1)), vec![step(1), worn]);
        // nadpisany plik zaczyna od nowa, a przeniesiony zabiera historię ze sobą
        assert!(store.steps(root, &file(2)).is_empty());
        store.carry((&root.join("a.jpg"), 1), (Path::new("C:\\Inne\\A.JPG"), 7), 5, false);
        assert!(store.steps(root, &file(1)).is_empty());
        assert_eq!(store.steps(Path::new("C:\\inne"), &file(7)).len(), 2);
        store.carry((Path::new("C:\\Inne\\a.jpg"), 7), (&root.join("a.jpg"), 8), 5, true);
        assert!(store.steps(root, &file(8)).is_empty() && store.steps(Path::new("C:\\inne"), &file(7)).len() == 2);
        store.keep_steps(Path::new("C:\\inne"), &file(7), Vec::new()).unwrap();
        assert!(store.steps(Path::new("C:\\inne"), &file(7)).is_empty());
        // zdjęć nie przybywa bez końca, a najnowsze zostają
        let many = |n: usize| FileRef { rel: format!("{n}.jpg"), size: 5, mtime: 1 };
        store
            .change_steps(|all| {
                all.extend((0..PHOTOS).map(|n| (name(&root.join(format!("{n}.jpg"))), Past { size: 5, mtime: 1, steps: vec![step(n as u64)] })))
            })
            .unwrap();
        store.keep_steps(root, &file(1), vec![step(5000)]).unwrap();
        assert!(store.steps(root, &many(0)).is_empty() && store.steps(root, &many(1)).len() == 1 && store.steps(root, &file(1)).len() == 1);
        // uszkodzony plik nie przeszkadza
        std::fs::write(dir.join(FILE), "{").unwrap();
        assert!(store.steps(root, &file(1)).is_empty() && store.keep_steps(root, &file(1), vec![step(1)]).is_ok());
        assert!(!Step { what: "x".repeat(201), ..Step::default() }.valid());
        assert!(!Step { state: "x".repeat(STATE + 1), ..Step::default() }.valid());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
