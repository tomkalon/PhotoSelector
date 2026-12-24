//! Marki aparatów, które zna okno importu. Nową dodaje się tutaj, razem z jej drogą do aparatu (`import::Air`)
//! i rozmową. Teksty zależne od marki są tylko tutaj, okno niczego o niej nie zakłada.
use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
pub struct Make {
    pub id: &'static str,
    pub name: &'static str,
    /// Jedno zdanie pod nazwą marki.
    pub about: &'static str,
    /// `false`: marka jest na liście, ale nie da się jej jeszcze wybrać.
    pub ready: bool,
    /// Co zrobić przed połączeniem.
    pub before: &'static str,
    /// Co zrobić, gdy aparat pyta o zgodę.
    pub consent: &'static str,
}

pub const MAKES: [Make; 2] = [
    Make {
        id: "fujifilm",
        name: "Fujifilm",
        about: "Sprawdzony X-S20, inne modele do wypróbowania",
        ready: true,
        before: "Włącz aparat i zamknij aplikację Fujifilm na telefonie.",
        consent: "Jeśli aparat zapyta o połączenie, potwierdź przyciskiem MENU/OK.",
    },
    Make { id: "nikon", name: "Nikon", about: "Jeszcze nieobsługiwany", ready: false, before: "", consent: "" },
];

/// Marka, z którą da się połączyć.
pub fn ready(id: &str) -> Result<&'static Make, String> {
    MAKES.iter().find(|m| m.id == id && m.ready).ok_or("Ten aparat nie jest jeszcze obsługiwany".into())
}
