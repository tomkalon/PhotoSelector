//! Czas łączenia w serie na zmyślonej, dużej sesji: `pairs [ile zdjęć]`.
use photoselector_core::{
    alike::Pairs,
    analyze::Analysis,
    meta::Meta,
    scan::{FileRef, Found, pair},
    series,
};
use rayon::prelude::*;
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(4000);
    let shots = pair(
        (0..n)
            .map(|i| {
                let rel = format!("{i:06}.jpg");
                Found {
                    path: std::path::Path::new("x").join(&rel),
                    file: FileRef { rel, size: 1, mtime: 1 },
                    meta: Meta { time: Some(i as i64 * 3), camera: "X".into(), ..Meta::default() },
                }
            })
            .collect(),
    );
    let info: Vec<_> = (0..n)
        .map(|i| {
            Some(Analysis {
                width: 6000,
                height: 4000,
                sig: vec![0.0; 4],
                look: (0..1800u32).map(|k| ((k * 37 + i as u32 / 4 * 7919) ^ (k * k / 9)) as u8).collect(),
                ..Analysis::default()
            })
        })
        .collect();
    for level in [1, 2] {
        let t = Instant::now();
        let a = series::group(&shots, &info, series::level(level), &mut Pairs::default());
        let one = t.elapsed();
        let (t, mut pairs) = (Instant::now(), Pairs::default());
        let jobs = series::missing(&shots, &info, series::level(level), &pairs);
        let list = t.elapsed();
        let done: Vec<f32> = jobs.par_iter().map(|j| j.run()).collect();
        jobs.iter().zip(done).for_each(|(j, v)| pairs.put(j, v));
        let all = t.elapsed();
        let t = Instant::now();
        assert_eq!(series::group(&shots, &info, series::level(level), &mut pairs), a);
        println!("poziom {level}: {n} zdjęć, dotąd pod blokadą {one:.1?}; teraz razem {all:.1?}, z tego pod blokadą {:.1?}", list + t.elapsed());
    }
}
