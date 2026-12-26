//! Własne kartki: obrazki użytkownika, na których leży zdjęcie. Poprawka pamięta numer obrazka, a nie nazwę pliku.
use crate::shelf::Shelf;
use crate::{analyze, lock, store};
use image::RgbImage;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(crate) const EXT: &str = "jpg";
/// Okno zmniejsza obrazek przed wysłaniem, więc coś większego to pomyłka.
const MOST: usize = 16_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Card {
    pub id: u32,
    pub name: String,
}
pub struct Cards {
    shelf: Shelf,
    read: Mutex<HashMap<u32, Arc<RgbImage>>>,
}

/// Numer z nazwy pliku: osiem znaków szesnastkowych, a po nich nazwa obrazka.
fn number(file: &str) -> Option<u32> {
    u32::from_str_radix(file.get(..8)?, 16).ok().filter(|n| *n > 0)
}

impl Cards {
    pub fn new(store: &store::Store) -> Self {
        Self { shelf: Shelf::new(store.cards_dir(), EXT, "tła"), read: Mutex::default() }
    }
    pub fn list(&self) -> Vec<Card> {
        let mut all: Vec<_> = self
            .shelf
            .list()
            .iter()
            .filter_map(|f| Some(Card { id: number(f)?, name: f.get(9..).filter(|n| !n.is_empty()).unwrap_or("Moja kartka").into() }))
            .collect();
        all.sort_by_key(|c| c.name.to_lowercase());
        all
    }
    fn file(&self, id: u32) -> Result<String, String> {
        self.shelf.list().into_iter().find(|f| number(f) == Some(id)).ok_or_else(|| "Nie ma już obrazka, który był tłem. Wybierz inne tło.".into())
    }
    pub fn get(&self, id: u32) -> Result<Arc<RgbImage>, String> {
        if let Some(i) = lock(&self.read).get(&id) {
            return Ok(i.clone());
        }
        let data = std::fs::read(self.shelf.path(&self.file(id)?)?).map_err(|e| format!("Nie udało się odczytać tła: {e}"))?;
        let img = Arc::new(analyze::upright(&data)?.0);
        lock(&self.read).insert(id, img.clone());
        Ok(img)
    }
    /// Zapisuje JPG w danych programu i zwraca jego numer. Ten sam obrazek dodany drugi raz nie tworzy drugiego.
    pub fn add(&self, name: &str, data: &[u8]) -> Result<u32, String> {
        if data.len() > MOST {
            return Err("Ten obrazek jest za duży na tło.".into());
        }
        analyze::upright(data).map_err(|_| "Tego pliku nie da się użyć jako tła.")?;
        let id = data.iter().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)).max(1);
        if self.file(id).is_err() {
            let clean: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).take(60).collect();
            self.shelf.add(&format!("{id:08x} {}", clean.trim()), &format!("{id:08x}"), data)?;
        }
        Ok(id)
    }
    /// Przenosi obrazek do Kosza Windows. Do zamknięcia programu ostatnie usunięcie da się cofnąć.
    pub fn remove(&self, id: u32) -> Result<(), String> {
        self.shelf.remove(&self.file(id)?)?;
        self.forget();
        Ok(())
    }
    pub fn undo(&self) -> Result<u32, String> {
        self.shelf.undo_last().map(|f| number(&f).unwrap_or(0))
    }
    /// Po wczytaniu kopii danych pod starym numerem może być inny plik.
    pub fn forget(&self) {
        lock(&self.read).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_a_card_once() {
        let dir = std::env::temp_dir().join(format!("photoselector-kartki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cards = Cards::new(&store::Store::new(dir.clone()).unwrap());
        let jpg = |c: u8| analyze::encode_copy(&RgbImage::from_pixel(40, 30, image::Rgb([c, 90, 60])), None, None).unwrap();
        let id = cards.add("Drewno: stół?", &jpg(200)).unwrap();
        assert_eq!((cards.add("inna nazwa", &jpg(200)).unwrap(), cards.list()), (id, vec![Card { id, name: "Drewno  stół".into() }]));
        assert_eq!(cards.get(id).unwrap().dimensions(), (40, 30));
        let other = cards.add("..", &jpg(20)).unwrap();
        assert_eq!((cards.list().len(), other == id), (2, false));
        assert!(cards.add("tekst", b"to nie obrazek").is_err() && cards.get(5).is_err() && cards.remove(5).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
