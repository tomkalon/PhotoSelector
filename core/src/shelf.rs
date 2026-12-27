//! Pliki użytkownika skopiowane do danych programu: style LUT, znaki wodne, efekty i presety. Oryginał można potem przenieść albo usunąć.
use crate::{lock, store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Shelf {
    dir: PathBuf,
    ext: &'static str,
    /// Czego dotyczą komunikaty, w dopełniaczu: „stylu”, „znaku”.
    noun: &'static str,
    /// Ostatnio usunięty plik. Cofnięcie działa nawet po opróżnieniu Kosza.
    gone: Mutex<Option<(String, Vec<u8>)>>,
}

/// Czy nazwa z kopii danych może być nazwą pliku. Nie może wskazać innego miejsca.
pub(crate) fn is_name(n: &str) -> bool {
    !n.is_empty()
        && n.chars().count() <= 120
        && !n.starts_with(['.', ' '])
        && !n.ends_with(['.', ' '])
        && !n.contains(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c))
}
/// Pliki z katalogu z podaną końcówką, według nazw bez niej.
pub(crate) fn files(dir: &Path, ext: &str) -> BTreeMap<String, PathBuf> {
    store::files(dir).filter_map(|(n, e)| Some((n.strip_suffix(ext)?.strip_suffix('.')?.to_string(), e.path()))).collect()
}

impl Shelf {
    pub(crate) fn new(dir: PathBuf, ext: &'static str, noun: &'static str) -> Self {
        Self { dir, ext, noun, gone: Mutex::default() }
    }
    fn files(&self) -> BTreeMap<String, PathBuf> {
        files(&self.dir, self.ext)
    }
    /// Nazwy alfabetycznie.
    pub(crate) fn list(&self) -> Vec<String> {
        let mut all: Vec<_> = self.files().into_keys().collect();
        all.sort_by_key(|n| n.to_lowercase());
        all
    }
    /// Szuka na liście, więc nazwa z interfejsu nie wskaże pliku spoza katalogu.
    pub(crate) fn path(&self, name: &str) -> Result<PathBuf, String> {
        self.files().remove(name).ok_or_else(|| format!("Nie ma już {} „{name}”.", self.noun))
    }
    pub(crate) fn write(&self, name: &str, data: &[u8]) -> Result<(), String> {
        store::write(&self.dir.join(format!("{name}.{}", self.ext)), data).map_err(|e| format!("Nie udało się zapisać {}: {e}", self.noun))
    }
    /// Zapisuje plik pod podaną nazwą i zwraca nazwę, którą dostał. Ten sam plik dodany drugi raz nie tworzy drugiego.
    pub(crate) fn add(&self, name: &str, other: &str, data: &[u8]) -> Result<String, String> {
        let base: String = name.chars().take(100).collect();
        let base = Some(base.trim_matches(['.', ' '])).filter(|n| is_name(n)).unwrap_or(other);
        let same = |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| m.len() == data.len() as u64) && std::fs::read(p).is_ok_and(|b| b == data);
        if let Some((name, _)) = self.files().into_iter().find(|(_, p)| same(p)) {
            return Ok(name);
        }
        let name = self.free(base);
        self.write(&name, data)?;
        Ok(name)
    }
    /// Zapisuje nowy plik, także taki sam jak inny. Zajęta nazwa dostaje numer.
    pub(crate) fn create(&self, name: &str, data: &[u8]) -> Result<String, String> {
        let name = name.trim();
        if !is_name(name) {
            return Err("Tej nazwy nie da się użyć. Nie może mieć znaków / \\ : * ? \" < > | ani kropki na końcu.".into());
        }
        let name = self.free(name);
        self.write(&name, data)?;
        Ok(name)
    }
    /// Przenosi plik do Kosza Windows. Do zamknięcia programu ostatnie usunięcie da się cofnąć.
    pub(crate) fn remove(&self, name: &str) -> Result<(), String> {
        let path = self.path(name)?;
        let data = std::fs::read(&path).map_err(|e| format!("Nie udało się usunąć {}: {e}", self.noun))?;
        trash::delete(path).map_err(|e| format!("Nie udało się usunąć {}: {e}", self.noun))?;
        *lock(&self.gone) = Some((name.into(), data));
        Ok(())
    }
    /// Przywraca ostatnio usunięty plik i zwraca jego nazwę. Kopia w Koszu zostaje.
    pub(crate) fn undo(&self, name: &str) -> Result<String, String> {
        let mut gone = lock(&self.gone);
        let (name, data) = gone
            .as_ref()
            .filter(|(n, _)| n == name)
            .ok_or_else(|| format!("Nie da się już przywrócić {} „{name}”. Poszukaj go w Koszu Windows.", self.noun))?;
        let name = self.free(name);
        self.write(&name, data)?;
        *gone = None;
        Ok(name)
    }
    /// To samo bez podawania nazwy.
    pub(crate) fn undo_last(&self) -> Result<String, String> {
        let name = lock(&self.gone).as_ref().map(|(n, _)| n.clone());
        self.undo(&name.unwrap_or_default())
    }
    /// Podana nazwa albo, gdy jest zajęta, ta sama z numerem.
    fn free(&self, base: &str) -> String {
        let old: Vec<String> = self.files().into_keys().map(|n| n.to_lowercase()).collect();
        std::iter::once(base.to_string()).chain((2..).map(|i| format!("{base} ({i})"))).find(|n| !old.contains(&n.to_lowercase())).unwrap_or_default()
    }
}
