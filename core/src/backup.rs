//! Kopia danych programu w jednym pliku: ustawienia, oznaczenia, ulubione, wczytane style i znaki oraz lista folderów. Nigdy zdjęcia.
use crate::edit::{self, Kepts};
use crate::library::{Index, Saved};
use crate::moves::Lost;
use crate::shelf;
use crate::store::{self, History, Marks, Store};
use crate::{card, color, preset, sign};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

pub const SAVED: &str = "library.json";
pub const INDEX: &str = "index.json";
pub const SCORES: &str = "scores.json";
pub const LOST: &str = "moves.json";
const HISTORY: &str = "history.json";
const LAST: &str = "last.txt";

const PROGRAM: &str = "PhotoSelector";
/// Podnieść, gdy starszy program nie poradzi sobie z nowym plikiem.
const FORMAT: u32 = 1;

/// Oceny z numerem sposobu oceniania.
pub type Scores = (u32, BTreeMap<String, f32>);

/// Oznaczenia jednego katalogu. Czas zmiany rozstrzyga, które są nowsze, gdy katalogi się pokrywają.
#[derive(Serialize, Deserialize)]
struct Page {
    changed: u64,
    marks: Marks,
}

#[derive(Serialize, Deserialize)]
pub struct Backup {
    program: String,
    format: u32,
    /// Wersja programu, który zapisał kopię.
    pub version: String,
    /// Kiedy, w sekundach.
    pub time: u64,
    /// Ustawienia interfejsu, nazwa i treść.
    pub settings: BTreeMap<String, String>,
    pub library: Saved,
    history: History,
    pages: BTreeMap<String, Page>,
    lost: Vec<Lost>,
    index: Index,
    scores: Scores,
    last: Option<String>,
    /// Wczytane pliki LUT. Starsze kopie ich nie mają.
    #[serde(default)]
    luts: BTreeMap<String, String>,
    /// Znaki wodne: pliki PNG zapisane szesnastkowo. Starsze kopie ich nie mają.
    #[serde(default)]
    signs: BTreeMap<String, String>,
    /// Własne kartki pod zdjęcie: pliki JPG, zapisane tak samo.
    #[serde(default)]
    cards: BTreeMap<String, String>,
    /// Własne efekty i presety, czyli pliki tekstowe. Starsze kopie ich nie mają.
    #[serde(default)]
    effects: BTreeMap<String, String>,
    #[serde(default)]
    presets: BTreeMap<String, String>,
    /// Niezatwierdzone poprawki. Starsze kopie ich nie mają.
    #[serde(default)]
    edits: Kepts,
}

/// Tyle da się sprawdzić, zanim wiadomo, czy reszta pliku jest zrozumiała.
#[derive(Deserialize)]
struct Head {
    program: String,
    format: u32,
}

/// Nazwa pliku oznaczeń bez końcówki. Kopia mogła powstać poza programem, więc nie może wskazać innego miejsca.
fn is_page(name: &str) -> bool {
    name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

fn hex(data: &[u8]) -> String {
    data.iter().flat_map(|b| [b >> 4, b & 15]).map(|d| char::from_digit(d.into(), 16).unwrap_or('0')).collect()
}
fn unhex(text: &str) -> Option<Vec<u8>> {
    let d = text.chars().map(|c| c.to_digit(16)).collect::<Option<Vec<_>>>()?;
    d.len().is_multiple_of(2).then(|| d.as_chunks::<2>().0.iter().map(|[a, b]| (a << 4 | b) as u8).collect())
}

/// Obrazy z katalogu, według nazw.
fn pictures(dir: &Path, ext: &str, noun: &str) -> Result<BTreeMap<String, String>, String> {
    let one = |(n, p): (String, _)| std::fs::read(p).map(|d| (n.clone(), hex(&d))).map_err(|e| format!("Nie udało się odczytać {noun} „{n}”: {e}"));
    shelf::files(dir, ext).into_iter().map(one).collect()
}
/// Pliki tekstowe z katalogu, według nazw.
fn texts(dir: &Path, ext: &str, noun: &str) -> Result<BTreeMap<String, String>, String> {
    shelf::files(dir, ext)
        .into_iter()
        .map(|(n, p)| {
            let text = std::fs::read(p).map_err(|e| format!("Nie udało się odczytać {noun} „{n}”: {e}"))?;
            Ok((n, String::from_utf8_lossy(&text).into_owned()))
        })
        .collect()
}

impl Backup {
    /// Uszkodzony plik oznaczeń to błąd, żeby kopia nie była niepełna bez wiedzy użytkownika.
    pub fn collect(store: &Store, library: Saved, settings: BTreeMap<String, String>, version: &str, time: u64) -> Result<Self, String> {
        let mut pages = BTreeMap::new();
        for (name, e) in store::files(&store.marks_dir()) {
            let Some(id) = name.strip_suffix(".json").filter(|n| is_page(n)) else { continue };
            let changed = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            let Some(marks) = store.read_file(&format!("marks/{name}"))? else { continue };
            pages.insert(id.to_string(), Page { changed, marks });
        }
        Ok(Self {
            program: PROGRAM.into(),
            format: FORMAT,
            version: version.into(),
            time,
            settings,
            library,
            history: store.history()?,
            pages,
            lost: store.read_file(LOST)?.unwrap_or_default(),
            // z dysku da się je odtworzyć, więc uszkodzone nie przeszkadzają
            index: store.read_file(INDEX).ok().flatten().unwrap_or_default(),
            scores: store.read_file(SCORES).ok().flatten().unwrap_or_default(),
            last: std::fs::read_to_string(store.path(LAST)).ok(),
            edits: store.edits()?.as_ref().clone(),
            signs: pictures(&store.signs_dir(), sign::EXT, "znaku")?,
            cards: pictures(&store.cards_dir(), card::EXT, "tła")?,
            luts: texts(&store.luts_dir(), color::EXT, "stylu")?,
            effects: texts(&store.effects_dir(), preset::EFFECT, "efektu")?,
            presets: texts(&store.presets_dir(), preset::PRESET, "presetu")?,
        })
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
    pub fn read(data: &[u8]) -> Result<Self, String> {
        const OTHER: &str = "To nie jest kopia danych PhotoSelectora albo plik jest uszkodzony.";
        let head: Head = serde_json::from_slice(data).map_err(|_| OTHER)?;
        if head.program != PROGRAM {
            return Err(OTHER.into());
        }
        if head.format > FORMAT {
            return Err("Tę kopię zapisała nowsza wersja programu. Najpierw zaktualizuj PhotoSelector.".into());
        }
        let b: Self = serde_json::from_slice(data).map_err(|e| format!("Plik z kopią jest uszkodzony: {e}"))?;
        if !b.pages.keys().all(|n| is_page(n))
            || !b.luts.keys().chain(b.signs.keys()).chain(b.cards.keys()).chain(b.effects.keys()).chain(b.presets.keys()).all(|n| shelf::is_name(n))
            || !b.signs.values().chain(b.cards.values()).all(|s| unhex(s).is_some())
        {
            return Err("Plik z kopią jest uszkodzony.".into());
        }
        Ok(b)
    }
    /// Zdjęcia z oznaczeniem, każde raz, także gdy oznaczono je z kilku katalogów.
    pub fn marked(&self) -> usize {
        // ta sama nazwa, rozmiar i data to to samo zdjęcie widziane z innego katalogu
        self.pages
            .values()
            .flat_map(|p| &p.marks)
            .map(|(rel, m)| {
                let name = std::path::Path::new(rel).file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                (
                    name,
                    match m {
                        store::SavedMark::Shot { files, .. } => files.first().map(|f| (f.size, f.mtime)),
                        store::SavedMark::Legacy(_) => None,
                    },
                )
            })
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }
    /// Zastępuje dane programu tymi z kopii. Przy błędzie zostają dotychczasowe.
    pub fn restore(&self, store: &Store) -> Result<(), String> {
        fn json<T: Serialize>(v: &T) -> Result<Vec<u8>, String> {
            serde_json::to_vec(v).map_err(|e| e.to_string())
        }
        let page = |id: &str| store.marks_dir().join(id).with_extension("json");
        let extra: Vec<_> = store::files(&store.marks_dir())
            .filter_map(|(n, _)| n.strip_suffix(".json").filter(|n| is_page(n) && !self.pages.contains_key(*n)).map(page))
            .collect();
        let mut files = vec![
            (store.path(SAVED), json(&self.library)?),
            (store.path(HISTORY), json(&self.history)?),
            (store.path(LOST), json(&self.lost)?),
            (store.path(INDEX), json(&self.index)?),
            (store.path(edit::FILE), json(&self.edits)?),
            (store.path(SCORES), json(&self.scores)?),
        ];
        // zbędne pliki najpierw opróżniamy razem z resztą, a kasujemy dopiero po udanym zapisie całości
        files.extend(extra.iter().map(|p| (p.clone(), b"{}".to_vec())));
        for (id, p) in &self.pages {
            files.push((page(id), json(&p.marks)?));
        }
        // stylów, znaków i presetów, których nie ma w kopii, nie usuwamy: nikomu nie przeszkadzają, a drugi raz można ich nie znaleźć
        files.extend(self.luts.iter().map(|(n, t)| (store.luts_dir().join(format!("{n}.cube")), t.clone().into_bytes())));
        files.extend(self.signs.iter().map(|(n, t)| (store.signs_dir().join(format!("{n}.png")), unhex(t).unwrap_or_default())));
        files.extend(self.cards.iter().map(|(n, t)| (store.cards_dir().join(format!("{n}.jpg")), unhex(t).unwrap_or_default())));
        for (dir, ext, all) in [(store.effects_dir(), preset::EFFECT, &self.effects), (store.presets_dir(), preset::PRESET, &self.presets)] {
            files.extend(all.iter().map(|(n, t)| (dir.join(format!("{n}.{ext}")), t.clone().into_bytes())));
        }
        store.commit(files)?;
        store.forget_edits();
        for p in extra {
            let _ = std::fs::remove_file(p);
        }
        for (id, p) in &self.pages {
            let _ = std::fs::File::options().write(true).open(page(id)).and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_millis(p.changed)));
        }
        if let Some(p) = &self.last {
            store.set_last_root(std::path::Path::new(p));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Fate, Mark, SavedMark};
    use std::path::PathBuf;

    fn fresh(name: &str) -> (PathBuf, Store) {
        let dir = std::env::temp_dir().join(format!("photoselector-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (dir.clone(), Store::new(dir).unwrap())
    }
    fn marks(key: &str, mark: Mark) -> Marks {
        Marks::from([(key.into(), SavedMark::Legacy(mark))])
    }

    #[test]
    fn copy_replaces_everything_and_keeps_the_order_of_changes() {
        let ((a, from), (b, to)) = (fresh("kopia-a"), fresh("kopia-b"));
        let (wide, narrow) = (Path::new("C:\\x"), Path::new("C:\\x\\Las"));
        from.save_marks(narrow, &marks("1.jpg", Mark::Keep), []).unwrap();
        from.save_marks(wide, &marks("Las\\1.jpg", Mark::Drop), []).unwrap();
        // starszy zapis nie może po wczytaniu kopii wygrać z nowszym
        let old = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        std::fs::File::options().write(true).open(from.marks_path(wide)).unwrap().set_modified(old).unwrap();
        from.change_history(|h| {
            h.insert("ujęcie".into(), Fate::Edit);
        })
        .unwrap();
        std::fs::write(from.luts_dir().join("Klisza.cube"), "LUT").unwrap();
        std::fs::write(from.signs_dir().join("Logo.png"), [0u8, 7, 255]).unwrap();
        std::fs::write(from.cards_dir().join("0000000a Stół.jpg"), [9u8, 0]).unwrap();
        std::fs::write(from.effects_dir().join("Moje.psfx"), "{}").unwrap();
        std::fs::write(from.presets_dir().join("Lato.pspreset"), "{ }").unwrap();
        std::fs::write(to.luts_dir().join("Własny.cube"), "X").unwrap();
        let library = Saved { places: vec![wide.into()], main: Some(wide.into()), ..Default::default() };
        let settings = BTreeMap::from([("settings".to_string(), "{\"level\":2}".to_string())]);
        let data = Backup::collect(&from, library.clone(), settings.clone(), "9.9.9", 5).unwrap().to_bytes().unwrap();

        to.save_marks(Path::new("D:\\inne"), &marks("2.jpg", Mark::Edit), []).unwrap();
        let copy = Backup::read(&data).unwrap();
        assert_eq!((copy.version.as_str(), copy.time, copy.marked()), ("9.9.9", 5, 1));
        assert_eq!(copy.settings, settings);
        copy.restore(&to).unwrap();
        assert_eq!(to.read_file::<Saved>(SAVED).unwrap(), Some(library));
        assert_eq!(to.history().unwrap()["ujęcie"], Fate::Edit);
        assert_eq!(std::fs::read_to_string(to.luts_dir().join("Klisza.cube")).unwrap(), "LUT");
        assert!(to.luts_dir().join("Własny.cube").exists());
        assert_eq!(std::fs::read(to.signs_dir().join("Logo.png")).unwrap(), [0, 7, 255]);
        assert_eq!(std::fs::read(to.cards_dir().join("0000000a Stół.jpg")).unwrap(), [9, 0]);
        assert_eq!(std::fs::read(to.effects_dir().join("Moje.psfx")).unwrap(), b"{}");
        assert_eq!(std::fs::read(to.presets_dir().join("Lato.pspreset")).unwrap(), b"{ }");
        assert!(to.marks(Path::new("D:\\inne")).unwrap().is_empty() && !to.marks_path(Path::new("D:\\inne")).exists());
        assert!(matches!(to.marks(narrow).unwrap()["1.jpg"], SavedMark::Legacy(Mark::Keep)));
        assert_eq!(std::fs::metadata(to.marks_path(wide)).unwrap().modified().unwrap(), old);
        assert!(std::fs::metadata(to.marks_path(narrow)).unwrap().modified().unwrap() > old);

        // cudze, nowsze i podrobione pliki odrzucamy, zanim cokolwiek zmienią
        for bad in ["", "{}", "[1]", r#"{"program":"Inny","format":1}"#] {
            assert!(Backup::read(bad.as_bytes()).err().unwrap().starts_with("To nie jest"), "{bad}");
        }
        assert!(Backup::read(br#"{"program":"PhotoSelector","format":2}"#).err().unwrap().contains("nowsza wersja"));
        assert!(Backup::read(&data[..data.len() / 2]).is_err());
        let text = String::from_utf8(data).unwrap();
        let id = from.marks_path(wide).file_stem().unwrap().to_string_lossy().into_owned();
        assert!(Backup::read(text.replace(&id, "../../../history").as_bytes()).err().unwrap().contains("uszkodzony"));
        assert!(Backup::read(text.replace("\"Klisza\"", "\"../Klisza\"").as_bytes()).err().unwrap().contains("uszkodzony"));
        // stylu, którego nie da się odczytać, nie pomijamy po cichu
        std::fs::create_dir(from.luts_dir().join("Folder.cube")).unwrap();
        assert!(Backup::collect(&from, Saved::default(), BTreeMap::new(), "", 0).err().unwrap().contains("Folder"));
        std::fs::remove_dir(from.luts_dir().join("Folder.cube")).unwrap();
        // zwykłe skopiowanie plików, gdy dane są uszkodzone, też obejmuje style
        let raw = from.backup_all("próba").unwrap();
        assert_eq!(std::fs::read_to_string(raw.join("luts").join("Klisza.cube")).unwrap(), "LUT");
        assert!(raw.join("presets").join("Lato.pspreset").exists() && raw.join("effects").join("Moje.psfx").exists());
        // uszkodzonych oznaczeń nie pomijamy po cichu
        std::fs::write(from.marks_path(wide), "{").unwrap();
        assert!(Backup::collect(&from, Saved::default(), BTreeMap::new(), "", 0).is_err());
        for d in [a, b] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }
}
