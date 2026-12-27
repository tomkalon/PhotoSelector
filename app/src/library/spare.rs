//! „Usuń oryginały”: które zdjęcia sesji mają już gotową wersję, więc ich pierwszy plik nie jest potrzebny.
//! Zapisane ustawienia najpierw stają się gotowym plikiem. Bez niego oryginał zostaje na miejscu.
use super::{Binned, Changes, Shown, placed, refresh, tell, unlist};
use crate::{App, Shared, edits, log, originals};
use photoselector_core::{
    analyze,
    edit::Edit,
    kept, library, lock, meta,
    scan::{self, FileRef, Shot},
    store::{Fate, Mark},
    trashing,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Tyle kolejnych wersji jednego zdjęcia najwyżej sprawdzamy.
const DEEP: usize = 20;

/// Oryginał i to, co z niego powstało.
struct Origin {
    /// Miejsca ujęć na liście sesji: samego oryginału, o ile go widać, i jego wersji, od najstarszej.
    shot: Option<usize>,
    versions: Vec<usize>,
    /// Pliki do usunięcia. Przy nadpisanym zdjęciu to wszystkie jego ukryte wersje, a pierwszy jest oryginał.
    files: Vec<FileRef>,
    /// Ujęcia z zapisanymi ustawieniami liczonymi od tego oryginału.
    waiting: Vec<(usize, Edit)>,
}

#[derive(Serialize)]
struct Version {
    /// Numer zdjęcia w bibliotece.
    id: u32,
    edit: Option<Edit>,
    signed: bool,
}
#[derive(Serialize)]
pub struct Row {
    /// Numer, pod którym okno prosi o jego usunięcie i miniaturę.
    id: u32,
    name: String,
    files: usize,
    size: u64,
    hidden: bool,
    /// Zostanie po nim plik RAW.
    raw: bool,
    mark: Option<Mark>,
    versions: Vec<Version>,
    /// Z tych ustawień powstanie gotowy plik.
    waiting: Vec<Edit>,
    /// Numer zdjęcia, na którym te ustawienia widać.
    shown: Option<u32>,
}
#[derive(Serialize)]
pub struct Rows {
    rows: Vec<Row>,
    /// Wszystkie razem nie zmieszczą się w Koszu bez usunięcia z niego najstarszych plików.
    crowded: bool,
}
/// To, na co zgodził się użytkownik.
#[derive(Deserialize)]
pub struct Pick {
    id: u32,
    files: usize,
    size: u64,
}

/// Oryginał spod ścieżki, dopisany przy pierwszym użyciu.
fn place(all: &mut BTreeMap<String, (PathBuf, Origin)>, path: PathBuf, shot: Option<usize>) -> &mut Origin {
    &mut all.entry(library::low(&path)).or_insert_with(|| (path, Origin { shot, versions: vec![], files: vec![], waiting: vec![] })).1
}

/// Sesja, jej oryginały i numery zdjęć.
type Found = (PathBuf, Vec<Shot>, BTreeMap<String, Mark>, Vec<(u32, Origin)>);

fn find(app: &App, session: u32) -> Result<Found, String> {
    if app.library.working() {
        return Err("Poczekaj na koniec przenoszenia zdjęć.".into());
    }
    let v = lock(&app.library.view).clone();
    let Shown { root, shots, marks, .. } = v.sessions.iter().find(|s| s.id == session).ok_or("Nie ma już tej sesji")?;
    if !root.is_dir() {
        return Err("Dysk z tą sesją jest odłączony".into());
    }
    let at: BTreeMap<String, usize> = shots.iter().enumerate().filter_map(|(i, s)| Some((library::low(&root.join(&s.jpg.as_ref()?.rel)), i))).collect();
    // cofamy się po przepisach do pierwszego zdjęcia, które nadal jest w tej sesji
    let first = |s: &Shot| -> Option<PathBuf> {
        let (mut dir, mut file) = (root.clone(), s.jpg.clone().filter(|_| s.recipe)?);
        let mut out = None;
        for _ in 0..DEEP {
            let Some((d, f)) = app.original(&dir, &file).filter(|(d, _)| d.starts_with(root)) else { break };
            let p = d.join(&f.rel);
            if out.as_ref() == Some(&p) {
                break;
            }
            out = Some(p);
            (dir, file) = (d, f);
        }
        out
    };
    // przepis jest w pliku, więc każdą kopię trzeba raz przeczytać
    let from: Vec<Option<PathBuf>> = app.thumb_pool.install(|| shots.par_iter().with_max_len(1).map(first).collect());
    let mut all: BTreeMap<String, (PathBuf, Origin)> = BTreeMap::new();
    for (i, s) in shots.iter().enumerate().filter(|(_, s)| s.jpg.is_some()) {
        let file = s.jpg.as_ref().ok_or("")?;
        let edit = app.store.edit(root, file).filter(Edit::valid);
        match &from[i] {
            None => {
                let o = place(&mut all, root.join(&file.rel), Some(i));
                o.waiting.extend(edit.filter(|e| !e.is_none()).map(|e| (i, e)));
            }
            Some(p) => {
                let o = place(&mut all, p.clone(), at.get(&library::low(p)).copied());
                o.versions.push(i);
                o.waiting.extend(edit.filter(|e| e.origin).map(|e| (i, e)));
            }
        }
    }
    let refer = |p: &Path| -> Option<FileRef> {
        let (size, mtime) = scan::stat(p).ok()?;
        Some(FileRef { rel: p.strip_prefix(root).ok()?.to_string_lossy().into_owned(), size, mtime })
    };
    let mut out = Vec::new();
    for (path, mut o) in all.into_values() {
        o.files = match o.shot {
            Some(i) => shots[i].jpg.iter().cloned().collect(),
            None => {
                let mut seen = HashSet::new();
                let between = o.versions.iter().filter_map(|i| shots[*i].jpg.as_ref()).flat_map(|f| kept::files(root, &f.rel));
                refer(&path).into_iter().chain(between).filter(|f| seen.insert(library::low(Path::new(&f.rel)))).collect()
            }
        };
        if !o.files.is_empty() {
            out.push((app.library.id(format!("o|{}", library::low(&path))), o));
        }
    }
    // ukryty oryginał nie jest na liście biblioteki, a okno ma pokazać jego miniaturę
    *lock(&app.library.hidden) = out.iter().map(|(id, o)| (*id, (root.clone(), o.files[0].clone()))).collect();
    Ok((root.clone(), shots.clone(), marks.clone(), out))
}

#[tauri::command(async)]
pub fn library_originals(id: u32, app: Shared) -> Result<Rows, String> {
    list(&app, id)
}
fn list(app: &App, session: u32) -> Result<Rows, String> {
    let (root, shots, marks, all) = find(app, session)?;
    let row = |(id, o): &(u32, Origin)| {
        let version = |i: &usize| {
            let (s, file) = (&shots[*i], shots[*i].jpg.as_ref()?);
            Some(Version { id: app.library.number(&root, file), edit: app.recipe(&root, file).map(|r| r.edit.clone()), signed: s.signed })
        };
        let path = Path::new(&o.files[0].rel);
        Row {
            id: *id,
            name: path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            files: o.files.len(),
            size: o.files.iter().map(|f| f.size).sum(),
            hidden: o.shot.is_none(),
            raw: o.shot.is_some_and(|i| shots[i].raw.is_some()),
            mark: o.shot.and_then(|i| marks.get(&shots[i].source().rel).copied()),
            versions: o.versions.iter().filter_map(version).collect(),
            waiting: o.waiting.iter().map(|w| w.1.clone()).collect(),
            shown: o.waiting.first().and_then(|w| Some(app.library.number(&root, shots[w.0].jpg.as_ref()?))),
        }
    };
    let rows: Vec<Row> = all.iter().map(row).collect();
    let crowded = trashing::crowded(&root, rows.iter().filter(|r| !r.versions.is_empty() || !r.waiting.is_empty()).map(|r| r.size).sum())?;
    Ok(Rows { rows, crowded })
}

/// Gotowy plik z zapisanych ustawień. Sprawdzamy, czy da się go otworzyć, zanim oryginał zniknie.
fn finish(app: &App, root: &Path, shot: &Shot, edit: &Edit) -> Result<PathBuf, String> {
    let file = shot.jpg.as_ref().ok_or("To zdjęcie nie ma pliku JPG")?;
    let from = edits::source(app, root, file, edit)?;
    let new = edit.save_near(&from, &root.join(&file.rel), &edits::kit(app, edit)?)?;
    let good =
        std::fs::read(&new).map_err(|e| e.to_string()).and_then(|b| analyze::upright(&b)).is_ok_and(|(img, _)| img.width() > 0) && meta::read(&new).is_ok();
    if !good {
        let _ = std::fs::remove_file(&new);
        return Err(format!("{}: gotowy plik nie zapisał się poprawnie, więc oryginał został.", shot.name));
    }
    let (size, mtime) = scan::stat(&new).map_err(|e| e.to_string())?;
    let copy = FileRef { rel: new.strip_prefix(root).unwrap_or(&new).to_string_lossy().into_owned(), size, mtime };
    if let Some(r) = app.recipe(root, &copy) {
        app.store.saw_origin(&r.from, &from);
    }
    // te ustawienia są już w pliku
    app.store.keep_edits(root, &[(file.clone(), None)])?;
    Ok(new)
}

/// Przenosi wskazane oryginały do Kosza Windows. RAW-y zostają.
#[tauri::command(async)]
pub fn library_purge_originals(id: u32, picks: Vec<Pick>, app: Shared) -> Result<trashing::Report, String> {
    let rep = purge(&app, id, &picks)?;
    refresh(app.inner());
    Ok(rep)
}

fn purge(app: &App, session: u32, picks: &[Pick]) -> Result<trashing::Report, String> {
    let _operation = lock(&app.operation);
    let (root, shots, marks, all) = find(app, session)?;
    let mut go: Vec<&Origin> = Vec::new();
    for p in picks {
        let same = |o: &Origin| o.files.len() == p.files && o.files.iter().map(|f| f.size).sum::<u64>() == p.size;
        go.push(all.iter().find(|(id, o)| *id == p.id && same(o)).map(|x| &x.1).ok_or("Sesja zmieniła się w międzyczasie. Niczego nie usunięto.")?);
    }
    let _task = log::task(format!("usuwanie oryginałów, zdjęć {}", go.len()));
    // „Przerwij” zostawia oryginały, do których jeszcze nie doszło
    let made = edits::crew(app, &go, |o| o.waiting.iter().map(|(i, e)| finish(app, &root, &shots[*i], e)).collect::<Result<Vec<_>, _>>());
    let (mut ready, mut failed): (Vec<(&Origin, Vec<PathBuf>)>, Vec<String>) = (vec![], vec![]);
    for (i, r) in made {
        match r {
            Ok(new) => ready.push((go[i], new)),
            Err(e) => failed.push(e),
        }
    }
    let groups: Vec<Vec<FileRef>> = ready.iter().map(|(o, _)| o.files.clone()).collect();
    let mut rep = trashing::to_bin_all(&[(&root, &groups)])?;
    let moved: HashSet<PathBuf> = rep.moved.iter().map(PathBuf::from).collect();
    if !moved.is_empty() {
        let (mut gone, mut changes, mut hearts) = (vec![], Changes::new(), vec![]);
        for (o, new) in ready.iter().filter(|(o, _)| moved.contains(&root.join(&o.files[0].rel))) {
            let Some(s) = o.shot.map(|i| &shots[i]) else { continue };
            gone.extend(s.identity());
            // wybór przechodzi na to, co zostaje; odrzucony oryginał nie odrzuca swojej kopii
            let old: Vec<&Shot> = o.versions.iter().map(|i| &shots[*i]).collect();
            if let Some(m) = marks.get(&s.source().rel).copied().filter(|m| *m != Mark::Drop) {
                let bare = old.iter().filter(|s| !marks.contains_key(&s.source().rel)).map(|s| root.join(&s.source().rel));
                changes.extend(bare.chain(new.iter().cloned()).map(|p| (p.clone(), Some(placed(m, &[p])))));
            }
            hearts.push((
                library::heart(&root, s),
                old.iter()
                    .map(|s| library::heart(&root, s))
                    .chain(new.iter().filter_map(|p| Some(library::heart(&root, &scan::one(&root, p).ok()?))))
                    .collect::<Vec<_>>(),
            ));
        }
        if !changes.is_empty()
            && let Err(e) = app.store.place_marks(&root, &changes)
        {
            rep.warnings.push(e);
        }
        let liked = lock(&app.library.saved).as_ref().map(|s| s.photos.clone()).unwrap_or_default();
        let add: Vec<String> = hearts.into_iter().filter(|h| liked.contains(&h.0)).flat_map(|h| h.1).collect();
        if !add.is_empty()
            && let Err(e) = app.library.change(app, |s| s.photos.extend(add))
        {
            rep.warnings.push(e);
        }
        originals::tidy(&moved);
        // oznaczenia oryginałów zostają zapisane przy ścieżkach, więc wrócą razem z nimi
        *lock(&app.library.binned) =
            (!rep.items.is_empty()).then(|| Binned { items: std::mem::take(&mut rep.items), raws: false, shots: vec![], gone: gone.clone() });
        if let Err(e) = app.store.change_history(|h| h.extend(gone.into_iter().map(|i| (i, Fate::Gone)))) {
            rep.warnings.push(e);
        }
        unlist(app, &moved);
    }
    rep.failed.extend(failed);
    tell(&rep);
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use photoselector_core::{RgbImage, light::Light, sign::Sign, store};

    #[test]
    fn originals_with_a_finished_version_go_to_the_bin() {
        let dir = std::env::temp_dir().join(format!("photoselector-lib-oryginaly-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let place = dir.join("Las");
        std::fs::create_dir_all(&place).unwrap();
        for (n, name) in ["a", "b", "c", "d"].iter().enumerate() {
            let img = RgbImage::from_fn(300, 200, |x, y| [(x / 2) as u8, y as u8, 60 * n as u8].into());
            std::fs::write(place.join(format!("{name}.jpg")), analyze::encode_copy(&img, None, None).unwrap()).unwrap();
        }
        let app = App::new(store::Store::new(dir.join("dane")).unwrap(), 1, false).unwrap();
        app.library
            .change(&app, |s| {
                s.add(&place);
            })
            .unwrap();
        let file = |name: &str| {
            let (size, mtime) = scan::stat(&place.join(name)).unwrap();
            FileRef { rel: name.into(), size, mtime }
        };
        let light = |exposure| Edit { light: Light { exposure, ..Light::default() }, ..Edit::default() };
        let kit = photoselector_core::edit::Kit::default();
        // a: kopia, b: nadpisane dwa razy, c: tylko ustawienia, d: nic
        light(0.5).save(&place.join("a.jpg"), &kit).unwrap();
        light(0.5).overwrite(&place, &file("b.jpg"), &kit).unwrap();
        light(0.2).overwrite(&place, &file("b.jpg"), &kit).unwrap();
        app.store.keep_edits(&place, &[(file("c.jpg"), Some(light(-0.4)))]).unwrap();
        app.library.scan(&app);
        let session = lock(&app.library.view).sessions[0].id;
        let rows = list(&app, session).unwrap().rows;
        let row = |name: &str| rows.iter().find(|r| r.name == name).unwrap();
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.versions.len(), r.waiting.len(), r.hidden, r.files)).collect::<Vec<_>>().len(), 4);
        assert!((row("a").versions.len(), row("a").hidden, row("b").versions.len(), row("b").hidden, row("b").files) == (1, false, 1, true, 2));
        assert!((row("c").waiting.len(), row("c").versions.len(), row("d").waiting.len(), row("d").versions.len()) == (1, 0, 0, 0));
        // miniatura ukrytego oryginału też się wczyta
        assert!(crate::image(&app, &format!("/lthumb/1/{}", row("b").id)).is_some());

        let pick = |name: &str| Pick { id: row(name).id, files: row(name).files, size: row(name).size };
        assert!(purge(&app, session, &[Pick { size: 1, ..pick("a") }]).is_err() && place.join("a.jpg").is_file());
        // brakujący znak: gotowy plik nie powstanie, więc oryginał zostaje
        let lost = Edit { sign: Some(Sign { name: "Nie ma".into(), x: 1.0, y: 1.0, size: 0.2, power: 1.0, back: Default::default() }), ..Edit::default() };
        app.store.keep_edits(&place, &[(file("d.jpg"), Some(lost))]).unwrap();
        let rep = purge(&app, session, &["a", "b", "c", "d"].map(pick)).unwrap();
        let there = |name: &str| place.join(name).is_file();
        assert!(rep.failed.len() == 1 && rep.moved.len() == 4, "{:?} {:?}", rep.moved, rep.failed);
        assert!(!there("a.jpg") && there("a_korekta.jpg") && there("b.jpg") && !there("c.jpg") && there("c_korekta.jpg") && there("d.jpg"));
        assert!(!place.join(kept::DIR).exists() && app.store.edit(&place, &FileRef { rel: "c.jpg".into(), ..file("d.jpg") }).is_none());
        // gotowe zdjęcia są teraz oryginałami, a po przywróceniu z Kosza znów mają swoje
        app.library.scan(&app);
        assert!(list(&app, session).unwrap().rows.iter().all(|r| r.versions.is_empty()));
        super::super::unbin(&app).unwrap();
        app.library.scan(&app);
        let rows = list(&app, session).unwrap().rows;
        assert_eq!(rows.iter().filter(|r| !r.versions.is_empty()).count(), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
