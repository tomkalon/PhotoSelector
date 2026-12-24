//! Serie podobnych zdjęć: kolejne ujęcia z jednego aparatu, bliskie w czasie i podobne.
use crate::analyze::Analysis;
use crate::crop;
use crate::scan::{self, Shot};

#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub gap: i64,
    pub same: f32,
}

/// 0 = tylko niemal identyczne, 1 = zwykłe, 2 = luźne.
pub fn level(n: u8) -> Level {
    match n {
        0 => Level { gap: 10, same: 0.95 },
        2 => Level { gap: 180, same: 0.70 },
        _ => Level { gap: 45, same: 0.85 },
    }
}

pub fn similarity(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Zwraca serie jako listy numerów ujęć, w kolejności czasu. Każde ujęcie jest w dokładnie jednej.
/// Zapisany kadr zawsze trafia do serii swojego oryginału, nawet gdy po obrocie nie jest już podobny.
pub fn group(shots: &[Shot], info: &[Option<Analysis>], l: Level) -> Vec<Vec<usize>> {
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
            let near = matches!((s.time, shots[j].time), (Some(a), Some(b)) if a - b <= l.gap);
            let alike = |j: usize| matches!((&info[i], &info[j]), (Some(a), Some(b)) if similarity(&a.sig, &b.sig) >= l.same);
            near && alike(j)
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
    use crate::{meta::Meta, scan::{FileRef, Found, pair}};
    use std::path::Path;

    #[test]
    fn crop_stays_with_its_original_and_does_not_break_the_series() {
        let shot = |rel: &str, time| Found { path: Path::new("root").join(rel), file: FileRef { rel: rel.into(), size: 1, mtime: 1 }, meta: Meta { time: Some(time), camera: "X".into(), ..Meta::default() } };
        let look = |sig: [f32; 2]| Some(Analysis { sig: sig.to_vec(), ..Analysis::default() });
        // kadr dopisany na końcu i zupełnie niepodobny, a zdjęcie 2 podobne do 1
        let mut shots = pair(vec![shot("1.jpg", 5), shot("1.raf", 5), shot("2.jpg", 6), shot("3.jpg", 900)]);
        shots.extend(pair(vec![shot("1_kadr.jpg", 5)]));
        shots.extend(pair(vec![shot("1_kadr_kadr.jpg", 5)]));
        let info = [look([1.0, 0.0]), look([1.0, 0.0]), look([1.0, 0.0]), look([0.0, 1.0]), None];
        assert_eq!(group(&shots, &info, level(0)), [vec![0, 3, 4, 1], vec![2]]);
        // bez oryginału kadr jest zwykłym zdjęciem
        assert_eq!(group(&shots[3..4], &info[3..4], level(1)), [vec![0]]);
    }
}
