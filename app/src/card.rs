//! Własne kartki pod zdjęcie: lista, dodawanie i usuwanie.
use crate::{Shared, log};
use photoselector_core::card::Card;

#[tauri::command(async)]
pub fn card_list(app: Shared) -> Vec<Card> {
    app.cards.list()
}
/// Dodaje obrazek zmniejszony w oknie programu, zawsze jako JPG.
#[tauri::command(async)]
pub fn card_add(name: String, data: Vec<u8>, app: Shared) -> Result<u32, String> {
    let id = app.cards.add(&name, &data)?;
    log::write("TŁO", &format!("dodano {id:08x}"));
    Ok(id)
}
/// Usuwa obrazek. Plik trafia do Kosza Windows.
#[tauri::command(async)]
pub fn card_remove(id: u32, app: Shared) -> Result<(), String> {
    app.cards.remove(id)?;
    log::write("TŁO", &format!("usunięto {id:08x}"));
    Ok(())
}
/// Cofa ostatnie usunięcie.
#[tauri::command(async)]
pub fn card_undo(app: Shared) -> Result<u32, String> {
    let id = app.cards.undo()?;
    log::write("TŁO", &format!("przywrócono {id:08x}"));
    Ok(id)
}
