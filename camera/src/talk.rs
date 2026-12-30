//! Rozmowa z połączonym aparatem, taka sama dla każdej marki. Tylko odczyt.
use crate::Result;
use crate::session::Item;
use serde::Serialize;
use std::io;

/// JPG z karty.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Photo {
    pub handle: u32,
    pub name: String,
    pub taken: Option<String>,
    pub raw: Option<u32>,
    /// Pod jaką nazwą zapisać RAW.
    #[serde(skip)]
    pub raw_name: Option<String>,
}

pub trait Talk {
    /// Nazwa aparatu, gdy wiadomo ją dopiero po połączeniu.
    fn name(&self) -> Option<String> {
        None
    }
    /// Numery plików do opisania, najlepiej od najnowszego.
    fn list(&mut self) -> Result<Vec<u32>>;
    /// Opisuje jeden plik z listy. To samo zdjęcie może przyjść drugi raz, gdy znajdzie się jego RAW.
    fn photo(&mut self, handle: u32) -> Result<Option<Photo>>;
    /// Miniatura JPG, ustawiona prosto.
    fn small(&mut self, handle: u32) -> Result<Option<Vec<u8>>>;
    /// Żeby aparat po chwili bezczynności nie zakończył sesji.
    fn beat(&mut self) -> Result<()>;

    /// Przygotowuje pobieranie całych plików.
    fn ready(&mut self) -> Result<()> {
        Ok(())
    }
    /// Opis pliku. `None`, gdy to nie jest zwykły plik albo zniknął z karty.
    fn item(&mut self, handle: u32) -> Result<Option<Item>>;
    /// Najbliższe wcześniejsze miejsce, od którego można wznowić pobieranie.
    fn resume_at(&self, at: u64) -> u64;
    /// Pobiera plik od miejsca `from`, wziętego z `resume_at`.
    fn fetch(&mut self, item: &Item, from: u64, write: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> Result<()>;
    /// Czy ostatnia operacja zostawiła działające połączenie.
    fn alive(&self) -> bool;
    /// Ile razy wznowiono połączenie.
    fn again(&self) -> usize;
    /// Kończy rozmowę po dobroci.
    fn end(self: Box<Self>);
}
