//! Serie podobnych zdjęć: kolejne ujęcia z jednego aparatu, bliskie w czasie i podobne.
use crate::alike::{Job, Pairs};
use crate::analyze::Analysis;
use crate::crop;
use crate::scan::{self, Shot};

#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub gap: i64,
    /// Zgodność podpisów, gdy kadr się nie zmienił.
    pub same: f32,
    /// Zgodność po dopasowaniu przesunięcia i zbliżenia. `None`: kadr musi być ten sam.
    pub moved: Option<f32>,
}

/// Na sprawdzonych sesjach różne sceny z jednego miejsca dochodziły do 0,61, a ta sama po zmianie kadru miała co najmniej 0,67.
const SCENE: f32 = 0.64;
/// W tylu sekundach mało kto zdąży zmienić temat, więc i na zwykłym poziomie wystarczy ta sama scena.
const BURST: i64 = 2;

/// 0 = tylko niemal identyczne, 1 = zwykłe, 2 = luźne.
pub fn level(n: u8) -> Level {
    match n {
        0 => Level { gap: 10, same: 0.95, moved: None },
        2 => Level { gap: 180, same: 0.85, moved: Some(SCENE) },
        _ => Level { gap: 45, same: 0.85, moved: Some(0.75) },
    }
}

pub fn similarity(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Zwraca serie jako listy numerów ujęć, w kolejności czasu. Każde ujęcie jest w dokładnie jednej.
/// Zapisany kadr zawsze trafia do serii swojego oryginału, nawet gdy po obrocie nie jest już podobny.
pub fn group(shots: &[Shot], info: &[Option<Analysis>], l: Level, pairs: &mut Pairs) -> Vec<Vec<usize>> {
    walk(shots, info, l, &mut |i, j| pairs.get(info, i, j))
}

/// Porównania, których `group` będzie potrzebować, a nikt ich jeszcze nie policzył. Można je policzyć wcześniej i na wielu wątkach.
pub fn missing(shots: &[Shot], info: &[Option<Analysis>], l: Level, pairs: &Pairs) -> Vec<Job> {
    let mut out = Vec::new();
    // każde zdjęcie porównujemy z poprzednim z tego samego aparatu, bez względu na wynik wcześniejszych porównań
    walk(shots, info, l, &mut |i, j| {
        out.extend(pairs.job(info, i, j));
        0.0
    });
    out
}

fn walk(shots: &[Shot], info: &[Option<Analysis>], l: Level, alike: &mut dyn FnMut(usize, usize) -> f32) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    // ostatnia seria danego aparatu, żeby zdjęcia z dwóch aparatów się nie rozcinały
    let mut last: std::collections::HashMap<&str, (usize, usize)> = Default::default();
    let mut home: std::collections::HashMap<(String, Option<i64>, u32, &str), usize> = Default::default();
    // kadry zapisane w trakcie pracy są dopisane na końcu listy
    let mut order: Vec<usize> = (0..shots.len()).collect();
    order.sort_by(|&a, &b| scan::order(&shots[a], &shots[b]));
    for i in order {
        let s = &shots[i];
        let name = s.name.to_lowercase();
        let key = |name: &str| (name.to_string(), s.time, s.subsec, s.camera.as_str());
        let origin = crop::original(&name).filter(|_| s.raw.is_none()).and_then(|n| home.get(&key(n)).copied());
        if let Some(g) = origin {
            // następne zdjęcie porównujemy z prawdziwym ujęciem, a nie z kadrem
            out[g].push(i);
            home.insert(key(&name), g);
            continue;
        }
        let open = last.get(s.camera.as_str()).copied().filter(|&(_, j)| {
            let (Some(a), Some(b), Some(x), Some(y)) = (s.time, shots[j].time, &info[i], &info[j]) else { return false };
            let need = l.moved.map(|m| if a - b <= BURST { SCENE } else { m });
            a - b <= l.gap && (similarity(&x.sig, &y.sig) >= l.same || need.is_some_and(|n| alike(i, j) >= n))
        });
        match open {
            Some((g, _)) => out[g].push(i),
            None => out.push(vec![i]),
        }
        let g = open.map_or(out.len() - 1, |o| o.0);
        last.insert(&s.camera, (g, i));
        home.insert(key(&name), g);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        meta::Meta,
        scan::{FileRef, Found, pair},
    };
    use std::path::Path;

    #[test]
    fn crop_stays_with_its_original_and_does_not_break_the_series() {
        let shot = |rel: &str, time| Found {
            path: Path::new("root").join(rel),
            file: FileRef { rel: rel.into(), size: 1, mtime: 1 },
            meta: Meta { time: Some(time), camera: "X".into(), ..Meta::default() },
        };
        let look = |sig: [f32; 2]| Some(Analysis { sig: sig.to_vec(), ..Analysis::default() });
        // kadr dopisany na końcu i zupełnie niepodobny, a zdjęcie 2 podobne do 1
        let mut shots = pair(vec![shot("1.jpg", 5), shot("1.raf", 5), shot("2.jpg", 6), shot("3.jpg", 900)]);
        shots.extend(pair(vec![shot("1_kadr.jpg", 5)]));
        shots.extend(pair(vec![shot("1_kadr_kadr.jpg", 5)]));
        let info = [look([1.0, 0.0]), look([1.0, 0.0]), look([1.0, 0.0]), look([0.0, 1.0]), None];
        let mut pairs = Pairs::default();
        assert_eq!(group(&shots, &info, level(0), &mut pairs), [vec![0, 3, 4, 1], vec![2]]);
        // bez oryginału kadr jest zwykłym zdjęciem
        assert_eq!(group(&shots[3..4], &info[3..4], level(1), &mut pairs), [vec![0]]);
    }

    #[test]
    fn a_reframed_scene_joins_and_a_different_one_does_not() {
        use crate::alike::tests::view;
        // to samo 3 s później po przesunięciu, znów po 60 s bliżej, a na końcu inna scena
        let looks = [
            (0, view(1, 0.0, 0.0, 1.0, false)),
            (3, view(1, 7.0, -4.0, 1.0, false)),
            (63, view(1, 6.0, -3.0, 1.25, false)),
            (65, view(3, 0.0, 0.0, 1.0, false)),
        ];
        let shots = pair(
            looks
                .iter()
                .map(|(t, _)| {
                    let rel = format!("{t:02}.jpg");
                    Found {
                        path: Path::new("root").join(&rel),
                        file: FileRef { rel, size: 1, mtime: 1 },
                        meta: Meta { time: Some(*t), camera: "X".into(), ..Meta::default() },
                    }
                })
                .collect(),
        );
        let info: Vec<_> =
            looks.into_iter().enumerate().map(|(i, (_, a))| Some(Analysis { sig: (0..4).map(|k| f32::from(u8::from(k == i))).collect(), ..a })).collect();
        // policzone wcześniej daje to samo, a potem nie ma już czego liczyć
        for n in 0..3 {
            let (mut ready, mut plain) = (Pairs::default(), Pairs::default());
            let jobs = missing(&shots, &info, level(n), &ready);
            assert_eq!(jobs.len(), [0, 2, 3][usize::from(n)]);
            jobs.iter().for_each(|j| ready.put(j, j.run()));
            assert!(missing(&shots, &info, level(n), &ready).is_empty());
            assert_eq!(group(&shots, &info, level(n), &mut ready), group(&shots, &info, level(n), &mut plain));
        }
        let mut pairs = Pairs::default();
        let mut sizes = |n| group(&shots, &info, level(n), &mut pairs).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!((sizes(0), sizes(1), sizes(2)), (vec![1, 1, 1, 1], vec![2, 1, 1], vec![3, 1]));
    }
}
