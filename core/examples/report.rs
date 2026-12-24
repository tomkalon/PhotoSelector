//! Podsumowanie katalogu bez interfejsu: report <katalog> <pamięć podręczna> [limit] [od]
use photoselector_core::{scan, series, store::Store};
use rayon::prelude::*;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(&a[1]);
    let st = Store::new(a[2].clone().into()).unwrap();
    let limit = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let from = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(0);
    let t = Instant::now();
    let (all, errors) = scan::scan(&root);
    println!("skan {:?}: ujęcia {}, pary {}, sam RAW {}, sam JPG {}, z kopiami {}, ostrzeżenia {}, błędy {}", t.elapsed(), all.len(),
        all.iter().filter(|s| s.jpg.is_some() && s.raw.is_some()).count(), all.iter().filter(|s| s.jpg.is_none()).count(),
        all.iter().filter(|s| s.raw.is_none()).count(), all.iter().filter(|s| !s.copies.is_empty()).count(), all.iter().filter(|s| s.warning.is_some()).count(), errors.len());
    let shots: Vec<_> = all.into_iter().skip(from).take(limit).collect();
    let t = Instant::now();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(5).build().unwrap();
    let info: Vec<_> = pool.install(|| shots.par_iter().map(|s| st.analysis(&root, s.source()).map_err(|e| println!("BŁĄD {}: {e}", s.source().rel)).ok()).collect());
    println!("analiza {} zdjęć: {:?}", shots.len(), t.elapsed());
    for n in 0..3 {
        let g = series::group(&shots, &info, series::level(n));
        println!("poziom {n}: serie {}, w tym 2+ {}, największa {}", g.len(), g.iter().filter(|g| g.len() > 1).count(), g.iter().map(Vec::len).max().unwrap_or(0));
    }
    for g in series::group(&shots, &info, series::level(1)) {
        println!("--");
        for i in g {
            if let Some(a) = &info[i] {
                    let noise = a.noise.map_or_else(|| "–".to_owned(), |v| format!("{v:.1}"));
                    println!("{} ostrość {:.0} ekspozycja {:.0} szum σ {} {}x{} {}", shots[i].name, a.sharp, a.expo, noise, a.width, a.height, st.thumb(&root, shots[i].source()).display());
            }
        }
    }
}
