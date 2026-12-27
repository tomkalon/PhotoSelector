//! Ukryte oryginały nadpisanych zdjęć: przywracanie oraz przenoszenie i usuwanie razem ze zdjęciem.
use crate::{App, Shared, append, edits, jpg, log};
use photoselector_core::{
    crop, kept, lock,
    recipe::Recipe,
    scan::{self, FileRef, Shot},
    transfer, trashing,
};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Ukryte wersje JPG tego ujęcia, do usunięcia razem z nim.
pub fn of(root: &Path, shot: &Shot) -> Vec<FileRef> {
    shot.jpg.as_ref().filter(|_| shot.recipe).map(|f| kept::files(root, &f.rel)).unwrap_or_default()
}
/// Sprząta puste foldery po oryginałach, które właśnie zniknęły.
pub fn tidy(moved: &HashSet<PathBuf>) {
    let dirs: HashSet<&Path> = moved.iter().filter(|p| kept::is_hidden(p)).filter_map(|p| p.ancestors().nth(3)).collect();
    dirs.into_iter().for_each(kept::tidy);
}
/// Po przeniesieniu zdjęcia kopie muszą wiedzieć, gdzie jest teraz ich wspólny oryginał.
pub fn follow(app: &App, from: &Path, to: &Path) -> Result<(), String> {
    for p in kept::carry(from, to)? {
        if let Some(print) = p.parent().and_then(Path::file_name) {
            app.store.saw_origin(&print.to_string_lossy(), &p);
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Back {
    pub shot: Shot,
    /// Dotychczasowa wersja jako osobne zdjęcie.
    pub copy: Option<Shot>,
    pub copy_rel: Option<String>,
}

/// Przywraca oryginał nadpisanego zdjęcia. Obecna wersja zostaje obok jako kopia albo trafia do Kosza Windows.
#[tauri::command(async)]
pub fn original_back(turn: u64, id: usize, keep: bool, app: Shared) -> Result<Back, String> {
    let _operation = lock(&app.operation);
    back(&app, turn, id, keep)
}

pub fn back(app: &App, turn: u64, id: usize, keep: bool) -> Result<Back, String> {
    let (root, file) = jpg(app, turn, id)?;
    let path = root.join(&file.rel);
    if scan::stat(&path).ok() != Some((file.size, file.mtime)) {
        return Err("Plik zmienił się lub zniknął od czasu wczytania. Niczego nie zmieniono.".into());
    }
    let mut hidden = kept::files(&root, &file.rel);
    let original = hidden.pop().ok_or("Nie ma już zachowanego oryginału tego zdjęcia.")?;
    let from = root.join(&original.rel);
    let _task = log::task(format!("przywracanie oryginału {}", path.display()));
    let copy = if keep {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let copy = crop::beside(&path, &Recipe::beside(bytes), crop::LIGHT_SUFFIX)?;
        // obecna wersja znika spod swojej nazwy dopiero wtedy, gdy kopia ma ten sam obraz
        let same = |p: &Path| std::fs::read(p).ok().as_deref().and_then(photoselector_core::recipe::print);
        if same(&copy).is_none() || same(&copy) != same(&path) {
            let _ = std::fs::remove_file(&copy);
            return Err("Nie udało się zachować obecnej wersji. Niczego nie zmieniono.".into());
        }
        std::fs::remove_file(&path).map_err(|e| {
            let _ = std::fs::remove_file(&copy);
            format!("Nie udało się zmienić pliku: {e}")
        })?;
        Some(copy)
    } else {
        let r = trashing::to_bin(&root, &[vec![file.clone()]])?;
        if let Some(e) = r.failed.first() {
            return Err(e.clone());
        }
        None
    };
    transfer::rename_new(&from, &path).map_err(|e| format!("Oryginał jest w pliku {}, ale nie udało się go przenieść: {e}", from.display()))?;
    if let Some(print) = from.parent().and_then(Path::file_name) {
        app.store.saw_origin(&print.to_string_lossy(), &path);
    }
    // wersje pośrednie nie są już nikomu potrzebne
    if !hidden.is_empty()
        && let Err(e) = trashing::to_bin(&root, &[hidden])
    {
        log::write("BŁĄD", &format!("wersje pośrednie {}: {e}", path.display()));
    }
    path.parent().into_iter().for_each(kept::tidy);
    let (_, shot) = edits::replaced(app, &root, &file, id, |new| app.store.analysis(&root, new))?;
    // czekająca poprawka dotyczyła nadpisanej wersji
    edits::keep(app, turn, vec![(id, None)])?;
    let copy = copy.map(|p| append(app, root, p)).transpose()?;
    log::write("KOREKTA", &format!("przywrócono oryginał {}", path.display()));
    let (copy_rel, copy) = copy.map(|c| (c.rel, c.shot)).unzip();
    Ok(Back { shot, copy, copy_rel })
}
