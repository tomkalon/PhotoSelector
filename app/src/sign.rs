//! Znaki wodne: lista, dodawanie i to, co interfejs musi wiedzieć o zdjęciu, żeby wybrać znak dzienny albo nocny.
use crate::{App, Shared, edits, log};
use photoselector_core::{analyze, sign::Back};
use rayon::prelude::*;

#[tauri::command(async)]
pub fn sign_list(app: Shared) -> Vec<String> {
    app.signs.list()
}

/// Obraz znaku, z cieniem, obrysem albo tłem, jeśli podano.
#[tauri::command(async)]
pub fn sign_file(name: String, back: Option<Back>, app: Shared) -> Result<tauri::ipc::Response, String> {
    app.signs.file(&name, back.unwrap_or_default()).map(tauri::ipc::Response::new)
}

/// Zapisuje znak przygotowany w oknie programu: wczytane logo albo napis, zawsze jako PNG.
#[tauri::command(async)]
pub fn sign_add(name: String, data: Vec<u8>, app: Shared) -> Result<String, String> {
    let name = app.signs.add(&name, &data)?;
    log::write("ZNAK", &format!("dodano {name}"));
    Ok(name)
}

/// Usuwa znak. Plik trafia do Kosza Windows.
#[tauri::command(async)]
pub fn sign_remove(name: String, app: Shared) -> Result<(), String> {
    app.signs.remove(&name)?;
    log::write("ZNAK", &format!("usunięto {name}"));
    Ok(())
}

/// Cofa ostatnie usunięcie znaku.
#[tauri::command(async)]
pub fn sign_undo(name: String, app: Shared) -> Result<String, String> {
    let name = app.signs.undo(&name)?;
    log::write("ZNAK", &format!("przywrócono {name}"));
    Ok(name)
}

/// Bok siatki jasności.
const GRID: usize = 24;

/// Jasność zdjęć z poprawkami w siatce 24 × 24, od lewego górnego rogu. Zdjęcie, którego nie da się odczytać, nie ma siatki.
/// `work` to kopie liczone od oryginału: bez znaku, który już na nich jest.
#[tauri::command(async)]
pub fn sign_ground(turn: u64, ids: Vec<usize>, work: Option<Vec<usize>>, app: Shared) -> Vec<Option<Vec<u8>>> {
    let app: &App = &app;
    let work = work.unwrap_or_default();
    app.thumb_pool.install(|| {
        ids.into_par_iter()
            .with_max_len(1)
            .map(|id| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ground(app, turn, id, work.contains(&id))))
                    .unwrap_or_else(|_| Err("uszkodzony plik".into()))
                    .inspect_err(|e| log::write("BŁĄD", &format!("jasność pod znakiem: {e}")))
                    .ok()
            })
            .collect()
    })
}

fn ground(app: &App, turn: u64, id: usize, work: bool) -> Result<Vec<u8>, String> {
    let (root, file, edit) = if work { app.work(turn, id)? } else { app.shown(turn, id)? };
    let mut bytes = app.store.small(&root, &file)?;
    if let Some(e) = edit.map(edits::unframed).filter(|e| !e.is_none()) {
        bytes = edits::show(app, (&root.join(&file.rel), &bytes), e, false)?;
    }
    let (img, _) = analyze::upright(&bytes)?;
    Ok(analyze::shrink_gray(&img, GRID, GRID).px.iter().map(|v| (v * 255.0) as u8).collect())
}
