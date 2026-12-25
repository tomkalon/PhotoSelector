//! Zdjęcia, które zmieniły folder poza programem, na przykład w Eksploratorze.
//! Plik rozpoznajemy po nazwie, rozmiarze i dacie zmiany, bo przeniesienie i zmiana nazwy folderu ich nie zmieniają.
use crate::scan::{FileRef, Shot};
use crate::store::Mark;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Dyski FAT zaokrąglają datę zmiany do dwóch sekund.
const ROUNDING: u64 = 2000;

/// Ujęcie, które zniknęło ze swojego miejsca, i to, co o nim zapisano.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lost {
    /// Sesja, w której było.
    pub session: PathBuf,
    /// Pełne ścieżki, rozmiary i daty, najpierw JPG.
    pub files: Vec<(PathBuf, u64, u64)>,
    pub mark: Option<Mark>,
    /// Ulubione zapamiętane według ścieżki, bo zdjęcie nie ma daty EXIF.
    pub heart: bool,
    /// Cała sesja była ulubiona i już jej nie ma.
    pub star: bool,
    /// Takie same pliki, które już wcześniej leżały gdzie indziej. To kopie, a nie przeniesione zdjęcie.
    pub copies: Vec<PathBuf>,
}

pub fn files(root: &Path, s: &Shot) -> Vec<(PathBuf, u64, u64)> {
    s.files().map(|f| (root.join(&f.rel), f.size, f.mtime)).collect()
}

fn low(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}
fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Ujęcia z wielu sesji, wyszukiwane po plikach.
pub struct Shots<'a> {
    list: Vec<(&'a Path, &'a [Shot])>,
    by: HashMap<(String, u64), Vec<(usize, usize)>>,
    paths: HashSet<String>,
}

impl<'a> Shots<'a> {
    pub fn new(sessions: impl IntoIterator<Item = (&'a Path, &'a [Shot])>) -> Self {
        let mut s = Self { list: sessions.into_iter().collect(), by: HashMap::new(), paths: HashSet::new() };
        for (n, (root, shots)) in s.list.iter().enumerate() {
            for (i, shot) in shots.iter().enumerate() {
                for f in shot.files() {
                    let path = root.join(&f.rel);
                    s.by.entry((name(&path), f.size)).or_default().push((n, i));
                    s.paths.insert(low(&path));
                }
            }
        }
        s
    }
    pub fn at(&self, (n, i): (usize, usize)) -> (&'a Path, &'a Shot) {
        let (root, shots) = self.list[n];
        (root, &shots[i])
    }
    pub fn roots(&self) -> impl Iterator<Item = &'a Path> + '_ {
        self.list.iter().map(|s| s.0)
    }
    /// Wszystkie ujęcia z tej samej sesji.
    pub fn session(&self, at: (usize, usize)) -> &'a [Shot] {
        self.list[at.0].1
    }
    pub fn has(&self, path: &Path) -> bool {
        self.paths.contains(&low(path))
    }
    /// Ujęcia, które zawierają wszystkie podane pliki. RAW dograny później nie przeszkadza.
    pub fn same(&self, wanted: &[(PathBuf, u64, u64)]) -> Vec<(usize, usize)> {
        let Some((first, size, _)) = wanted.first() else { return vec![] };
        let fits = |f: &FileRef, w: &(PathBuf, u64, u64)| f.size == w.1 && f.mtime.abs_diff(w.2) <= ROUNDING && name(Path::new(&f.rel)) == name(&w.0);
        self.by
            .get(&(name(first), *size))
            .into_iter()
            .flatten()
            .copied()
            .filter(|at| wanted.iter().all(|w| self.at(*at).1.files().any(|f| fits(f, w))))
            .collect()
    }
    /// Gdzie teraz jest zagubione ujęcie. Więcej niż jedno miejsce znaczy, że nie wiadomo, które jest właściwe.
    pub fn find(&self, l: &Lost) -> Vec<(usize, usize)> {
        let mut found = self.same(&l.files);
        found.retain(|at| {
            let path = low(&self.source(*at));
            !l.copies.iter().any(|c| low(c) == path)
        });
        // po zmianie nazwy całego folderu głównego kopie też są w nowych miejscach, ale nazwa sesji się zgadza
        let same_folders = |at: &(usize, usize)| {
            let tail = |p: &Path| p.components().rev().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
            tail(&l.session).into_iter().zip(tail(self.list[at.0].0)).take_while(|(a, b)| a == b).count()
        };
        if found.len() > 1 {
            let most = found.iter().map(&same_folders).max().unwrap_or(0);
            let best: Vec<_> = found.iter().copied().filter(|at| most > 0 && same_folders(at) == most).collect();
            if best.len() == 1 {
                return best;
            }
        }
        found
    }
    /// Plik, według którego zapisujemy oznaczenie ujęcia.
    pub fn source(&self, at: (usize, usize)) -> PathBuf {
        let (root, shot) = self.at(at);
        root.join(&shot.source().rel)
    }
    /// Ujęcia, których żadnego pliku nie ma już na dawnym miejscu.
    pub fn missing_in(&self, now: &Shots) -> Vec<(usize, usize)> {
        self.list
            .iter()
            .enumerate()
            .flat_map(|(n, (root, shots))| {
                shots.iter().enumerate().filter(move |(_, s)| s.files().all(|f| !now.has(&root.join(&f.rel)))).map(move |(i, _)| (n, i))
            })
            .collect()
    }
    /// Inne ujęcia z tymi samymi plikami, czyli kopie.
    pub fn copies(&self, at: (usize, usize)) -> Vec<PathBuf> {
        let (root, shot) = self.at(at);
        self.same(&files(root, shot)).into_iter().filter(|o| *o != at).map(|o| self.source(o)).collect()
    }
}

/// Czy folderu nie ma, chociaż jego dysk jest podłączony. Wtedy ktoś go przeniósł, przemianował albo usunął.
pub fn vanished(dir: &Path) -> bool {
    !dir.exists() && dir.ancestors().last().is_some_and(Path::is_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        meta::Meta,
        scan::{Found, pair},
    };

    fn shots(files: &[(&str, u64, u64)]) -> Vec<Shot> {
        pair(
            files
                .iter()
                .map(|(rel, size, mtime)| Found {
                    path: rel.into(),
                    file: FileRef { rel: (*rel).into(), size: *size, mtime: *mtime },
                    meta: Meta { camera: "X".into(), time: Some(*size as i64 % 100), ..Default::default() },
                })
                .collect(),
        )
    }

    #[test]
    fn finds_moved_shots_but_not_copies() {
        let (las, bor, kopia) = (Path::new("D:\\Z\\Las"), Path::new("D:\\Z\\Bór"), Path::new("D:\\Z\\Zapas"));
        let old = shots(&[("JPG\\1.JPG", 105, 9000), ("RAW\\1.RAF", 205, 9000), ("JPG\\2.JPG", 107, 9000)]);
        let spare = shots(&[("2.JPG", 107, 9000)]);
        // folder „Las” nazywa się teraz „Bór”, a dysk zaokrąglił daty
        let new = shots(&[("JPG\\1.jpg", 105, 10_000), ("RAW\\1.raf", 205, 8000), ("JPG\\2.JPG", 107, 9000)]);
        let before = Shots::new([(las, &old[..]), (kopia, &spare[..])]);
        let now = Shots::new([(bor, &new[..]), (kopia, &spare[..])]);
        let gone = before.missing_in(&now);
        assert_eq!(gone.len(), 2);
        let lost = |at| {
            let (root, s) = before.at(at);
            Lost { session: root.into(), files: files(root, s), mark: Some(Mark::Keep), heart: false, star: false, copies: before.copies(at) }
        };
        for at in &gone {
            let l = lost(*at);
            let found = now.find(&l);
            assert_eq!(found.len(), 1, "{l:?}");
            assert_eq!(now.at(found[0]).0, bor);
        }
        // zdjęcie usunięte, a jego dawna kopia została: to nie jest przeniesienie
        let only = Shots::new([(kopia, &spare[..])]);
        let l = lost(gone[1]);
        assert!(l.copies == [kopia.join("2.JPG")] && only.find(&l).is_empty() && only.same(&l.files).len() == 1);
        // dwie nowe kopie: nie zgadujemy
        let two = Shots::new([(bor, &new[..]), (Path::new("D:\\Z\\Dąb"), &new[..])]);
        assert_eq!(two.find(&lost(gone[0])).len(), 2);
        // cały folder główny pod nową nazwą razem z kopią: rozstrzyga nazwa sesji
        let (las2, kopia2) = (Path::new("D:\\Nowy\\Las"), Path::new("D:\\Nowy\\Zapas"));
        let own = shots(&[("JPG\\2.JPG", 107, 9000)]);
        let all = Shots::new([(las2, &own[..]), (kopia2, &spare[..])]);
        let found = all.find(&lost(gone[1]));
        assert!(found.len() == 1 && all.at(found[0]).0 == las2);
        // sam RAW bez JPG to za mało, a inny rozmiar to inne zdjęcie
        let raw = shots(&[("1.raf", 205, 9000)]);
        let other = shots(&[("1.jpg", 106, 9000), ("1.raf", 206, 9000)]);
        assert!(Shots::new([(bor, &raw[..])]).find(&lost(gone[0])).is_empty() && Shots::new([(bor, &other[..])]).find(&lost(gone[0])).is_empty());
    }
}
