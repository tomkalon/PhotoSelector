//! Kopie z przepisem: skąd wziąć obraz, gdy ustawienia dotyczą oryginału, a nie pliku kopii.
use crate::{App, Shared, edits, jpg};
use photoselector_core::{
    edit::Edit,
    kept, lock, meta,
    recipe::Recipe,
    scan::{self, FileRef, Shot},
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Przepisy przeczytanych już plików. Klucz zmienia się razem z plikiem.
pub type Recipes = Mutex<HashMap<String, Option<Arc<Recipe>>>>;
/// Plik, z którego powstaje obraz, i ustawienia do nałożenia na niego.
pub type Source = (PathBuf, FileRef, Option<Edit>);

impl App {
    pub fn recipe(&self, root: &Path, file: &FileRef) -> Option<Arc<Recipe>> {
        let key = self.store.stamp(root, file);
        if let Some(r) = lock(&self.recipes).get(&key) {
            return r.clone();
        }
        let path = root.join(&file.rel);
        // nagłówek czyta się od razu, a cały plik dopiero wtedy, gdy jest po co
        let r = meta::read(&path).is_ok_and(|m| m.recipe).then(|| std::fs::read(&path).ok()).flatten().and_then(|b| Recipe::read(&b)).map(Arc::new);
        let mut all = lock(&self.recipes);
        if all.len() > 20_000 {
            all.clear();
        }
        all.insert(key, r.clone());
        r
    }
    /// Oryginał kopii, o ile nadal gdzieś jest.
    pub fn original(&self, root: &Path, file: &FileRef) -> Option<(PathBuf, FileRef)> {
        let r = self.recipe(root, file)?;
        let path = self.store.origin(&root.join(&file.rel), &r)?;
        let (size, mtime) = scan::stat(&path).ok()?;
        Some((path.parent()?.into(), FileRef { rel: path.file_name()?.to_string_lossy().into_owned(), size, mtime }))
    }
    /// Źródło obrazu dla poprawki. Gdy oryginału już nie ma, zostaje gotowa kopia bez zmian.
    pub fn seen(&self, root: PathBuf, file: FileRef, edit: Option<Edit>) -> Source {
        if !edit.as_ref().is_some_and(|e| e.origin) {
            return (root, file, edit);
        }
        match self.original(&root, &file) {
            Some((root, file)) => (root, file, edit),
            None => (root, file, None),
        }
    }
    /// Ujęcie z poprawką, która na nim czeka.
    pub fn shown(&self, turn: u64, id: usize) -> Result<Source, String> {
        let (root, file) = jpg(self, turn, id)?;
        Ok(self.seen(root, file, edits::of(self, turn, id)))
    }
    /// To samo dla otwartej Korekty i kadrowania: kopia bez poprawki zaczyna od swojego przepisu.
    pub fn work(&self, turn: u64, id: usize) -> Result<Source, String> {
        let (root, file) = jpg(self, turn, id)?;
        let edit = edits::of(self, turn, id).or_else(|| self.recipe(&root, &file).map(|r| start(&r)));
        Ok(self.seen(root, file, edit))
    }
    /// Rozmiar oryginału, do którego odnosi się poprawka.
    pub fn wide(&self, root: &Path, file: &FileRef) -> Option<[u32; 2]> {
        let (root, file) = self.original(root, file)?;
        self.store.analysis(&root, &file).ok().map(|a| [a.width, a.height])
    }
}

fn start(r: &Recipe) -> Edit {
    Edit { origin: true, ..r.edit.clone() }
}

/// Co program wie o kopii.
#[derive(Serialize)]
pub struct Found {
    /// Nazwa pliku oryginału i jego rozmiar. Bez rozmiaru: oryginału już nie ma.
    name: String,
    size: Option<[u32; 2]>,
    /// Czy obok oryginału jest jego RAW.
    raw: bool,
    /// Zdjęcie jest nadpisane, a jego oryginał leży w ukrytym folderze.
    hidden: bool,
    edit: Edit,
    /// Czy z samej kopii powstanie plik z przezroczystym tłem.
    cuts: bool,
    /// Czego brakuje do odtworzenia wyglądu, na przykład usuniętego stylu.
    lacks: Option<String>,
}

#[tauri::command(async)]
pub fn recipe(turn: u64, id: usize, app: Shared) -> Result<Option<Found>, String> {
    let (root, file) = jpg(&app, turn, id)?;
    Ok(app.recipe(&root, &file).map(|r| {
        let edit = start(&r);
        Found {
            name: r.name.clone(),
            size: app.wide(&root, &file),
            raw: app.original(&root, &file).is_some_and(|(root, f)| crate::raw::find(&app).path(&root.join(&f.rel)).is_some()),
            hidden: !kept::files(&root, &file.rel).is_empty(),
            cuts: r.cuts(),
            lacks: edits::kit(&app, &edit).err(),
            edit,
        }
    }))
}

/// Z ilu usuwanych zdjęć są kopie, które straciłyby swój oryginał. `going` to miejsca usuwanych ujęć na liście.
fn left(app: &App, root: &Path, shots: &[Shot], going: &HashSet<usize>) -> usize {
    let stay = shots.iter().enumerate().filter(|(i, s)| s.recipe && !going.contains(i));
    let from: HashSet<String> =
        stay.filter_map(|(_, s)| app.original(root, s.jpg.as_ref()?)).map(|(root, f)| root.join(f.rel).to_string_lossy().to_lowercase()).collect();
    let lost = |rel: &str| from.contains(&root.join(rel).to_string_lossy().to_lowercase());
    // nadpisane zdjęcie zabiera ze sobą także swój ukryty oryginał
    going
        .iter()
        .filter_map(|i| shots.get(*i)?.jpg.as_ref())
        .filter(|f| lost(&f.rel) || !from.is_empty() && kept::files(root, &f.rel).iter().any(|k| lost(&k.rel)))
        .count()
}
#[tauri::command(async)]
pub fn copies(turn: u64, ids: Vec<usize>, app: Shared) -> usize {
    let p = lock(&app.project).as_ref().filter(|_| app.turn.load(Ordering::SeqCst) == turn).map(|p| (p.root.clone(), p.shots.clone()));
    p.map_or(0, |(root, shots)| left(&app, &root, &shots, &ids.into_iter().collect()))
}
/// To samo dla zdjęć z różnych sesji biblioteki.
#[tauri::command(async)]
pub fn library_copies(ids: Vec<u32>, app: Shared) -> usize {
    app.library.spots(&ids).into_iter().map(|(root, shots, going)| left(&app, &root, &shots, &going)).sum()
}
