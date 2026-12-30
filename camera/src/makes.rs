//! Marki aparatów, które zna okno importu. Nową dodaje się tutaj, razem z jej drogą do aparatu (`import::Air`)
//! i rozmową. Teksty zależne od marki są tylko tutaj, okno niczego o niej nie zakłada.
use crate::import::Phase;
use serde::Serialize;

/// Krok łączenia na ekranie i etapy, w których trwa.
#[derive(Debug, PartialEq, Serialize)]
pub struct Step {
    pub name: &'static str,
    pub during: &'static [Phase],
}

/// Jedna droga do aparatu. Gdy marka ma ich kilka, użytkownik wybiera.
#[derive(Debug, PartialEq, Serialize)]
pub struct Way {
    pub id: &'static str,
    pub name: &'static str,
    /// Co zrobić przed połączeniem i co się stanie z siecią komputera.
    pub before: &'static str,
    /// Napis na głównym przycisku.
    pub act: &'static str,
    /// Aparat nie podaje nazw plików, więc trzeba znać ich początek.
    pub names: bool,
    /// Potrzebne jest hasło, które program może zapamiętać.
    pub locked: bool,
    /// Na czas pobierania komputer przechodzi do sieci aparatu.
    pub moves: bool,
    pub steps: &'static [Step],
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Make {
    pub id: &'static str,
    pub name: &'static str,
    /// Jedno zdanie pod nazwą marki.
    pub about: &'static str,
    /// `false`: marka jest na liście, ale nie da się jej jeszcze wybrać.
    pub ready: bool,
    pub ways: &'static [Way],
    /// Co zrobić, gdy aparat pyta o zgodę.
    pub consent: &'static str,
}

pub const MAKES: [Make; 2] = [
    Make {
        id: "fujifilm",
        name: "Fujifilm",
        about: "Sprawdzony X-S20, inne modele do wypróbowania",
        ready: true,
        ways: &[Way {
            id: "bluetooth",
            name: "Bluetooth i Wi-Fi",
            before: "Włącz aparat i zamknij aplikację Fujifilm na telefonie. Na czas pobierania komputer przejdzie na Wi-Fi aparatu, więc internet może nie działać. Potem wróci do Twojej sieci.",
            act: "Połącz przez Bluetooth",
            names: false,
            locked: false,
            moves: true,
            steps: &[
                Step { name: "Bluetooth", during: &[Phase::Search, Phase::Choose, Phase::Bluetooth] },
                Step { name: "Wi-Fi aparatu", during: &[Phase::Wifi] },
                Step { name: "Zgoda aparatu", during: &[Phase::Consent] },
                Step { name: "Lista zdjęć", during: &[Phase::List] },
            ],
        }],
        consent: "Jeśli aparat zapyta o połączenie, potwierdź przyciskiem MENU/OK.",
    },
    Make {
        id: "nikon",
        name: "Nikon",
        about: "Sprawdzony Z5II, inne modele do wypróbowania",
        ready: true,
        ways: &[
            Way {
                id: "home",
                name: "Domowa sieć",
                before: "W aparacie: Menu sieciowe, Połącz z komputerem. Wybierz tę samą sieć, w której jest komputer, najlepiej 5 GHz. Internet działa cały czas.",
                act: "Znajdź aparat",
                names: true,
                locked: false,
                moves: false,
                steps: &[
                    Step { name: "Szukanie", during: &[Phase::Search, Phase::Choose] },
                    Step { name: "Połączenie", during: &[Phase::Join, Phase::Pair] },
                    Step { name: "Lista zdjęć", during: &[Phase::List] },
                ],
            },
            Way {
                id: "direct",
                name: "Wi-Fi aparatu",
                before: "W aparacie: Menu sieciowe, Połącz z urz. intelig., Połączenie Wi-Fi. Na czas pobierania internet może nie działać, a potem komputer wróci do Twojej sieci.",
                act: "Pokaż sieci",
                names: false,
                locked: true,
                moves: true,
                steps: &[
                    Step { name: "Sieć aparatu", during: &[Phase::Search, Phase::Network, Phase::Password] },
                    Step { name: "Połączenie", during: &[Phase::Wifi] },
                    Step { name: "Lista zdjęć", during: &[Phase::List] },
                ],
            },
        ],
        consent: "Jeśli aparat o coś zapyta, potwierdź przyciskiem OK.",
    },
];

/// Marka i droga, którymi da się połączyć.
pub fn way(make: &str, way: &str) -> Result<&'static Way, String> {
    let make = MAKES.iter().find(|m| m.id == make && m.ready).ok_or("Ten aparat nie jest jeszcze obsługiwany")?;
    make.ways.iter().find(|w| w.id == way).ok_or("Tego sposobu łączenia nie ma".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_shows_where_it_is() {
        for w in MAKES.iter().filter(|m| m.ready).flat_map(|m| m.ways) {
            for p in [Phase::Search, Phase::List] {
                assert_eq!(w.steps.iter().filter(|s| s.during.contains(&p)).count(), 1, "{} {p:?}", w.id);
            }
        }
        assert!(way("nikon", "home").unwrap().names && way("fujifilm", "home").is_err() && way("canon", "home").is_err());
    }
}
