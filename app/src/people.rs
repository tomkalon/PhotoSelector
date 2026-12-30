//! Twarze do okna obok decyzji. Liczone dopiero, gdy ktoś to okno otworzy, i trzymane tylko w pamięci.
use crate::{App, Shared, lock, log};
use photoselector_core::{analyze, faces};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::Ordering;

/// Tyle zdjęć pamiętamy naraz. Jedno to najwyżej kilkaset kilobajtów.
const KEPT: usize = 600;

/// Wycinki twarzy zdjęć z otwartego katalogu.
#[derive(Default)]
pub struct People {
    turn: u64,
    cuts: HashMap<usize, Vec<Vec<u8>>>,
}

#[derive(Serialize)]
pub struct Person {
    /// Środek i szerokość twarzy, w częściach dłuższego boku zdjęcia.
    spot: [f32; 3],
    /// Oczy: `open`, `maybe`, `closed`, a przy zbyt małej twarzy `small`.
    eyes: &'static str,
}

fn eyes(closed: Option<f32>) -> &'static str {
    match closed {
        None => "small",
        Some(v) if v > faces::CLOSED => "closed",
        Some(v) if v > faces::MAYBE => "maybe",
        Some(_) => "open",
    }
}

/// Główne osoby na zdjęciu, od lewej. Same wycinki są pod adresem `/face/<tura>/<numer>/<która>`.
#[tauri::command(async)]
pub fn people(turn: u64, id: usize, app: Shared) -> Result<Vec<Person>, String> {
    let path = crate::paths(&app, turn, &[id], false)?.remove(0);
    let _task = log::task(format!("twarze {}", path.display()));
    let found = std::panic::catch_unwind(|| analyze::portraits(&path)).unwrap_or_else(|_| Err("uszkodzony plik".into()));
    let found = found.inspect_err(|e| log::write("BŁĄD", &format!("twarze {}: {e}", path.display())))?;
    let (list, cuts) = found.into_iter().map(|p| (Person { spot: p.spot, eyes: eyes(p.closed) }, p.jpg)).unzip();
    let mut all = lock(&app.people);
    if app.turn.load(Ordering::SeqCst) != turn {
        return Err("Katalog jest właśnie wczytywany ponownie".into());
    }
    if all.turn != turn || all.cuts.len() >= KEPT {
        *all = People { turn, cuts: HashMap::new() };
    }
    all.cuts.insert(id, cuts);
    Ok(list)
}

/// Wycinek z adresu `<tura>/<numer>/<która>`.
pub fn cut(app: &App, at: &str) -> Option<Vec<u8>> {
    let mut at = at.split('/');
    let (turn, id, n): (u64, usize, usize) = (at.next()?.parse().ok()?, at.next()?.parse().ok()?, at.next()?.parse().ok()?);
    let all = lock(&app.people);
    (all.turn == turn).then(|| all.cuts.get(&id)?.get(n).cloned()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_are_closed_only_when_the_rating_says_so() {
        assert_eq!([None, Some(0.1), Some(0.5), Some(0.7), Some(0.8), Some(0.81)].map(eyes), ["small", "open", "open", "maybe", "maybe", "closed"]);
    }
}
