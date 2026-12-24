//! Benchmark silnika. Tylko czyta zdjęcia; wyniki zapisuje w katalogu tymczasowym i sprząta po sobie.
//!
//!     cargo run --release -p photoselector-core --example bench -- <katalog> [liczba zdjęć]
use photoselector_core::{analyze::*, crop, faces, meta, scan, store::Store};
use rayon::prelude::*;
use std::time::{Duration, Instant};

/// Mediana i 95. percentyl w milisekundach.
fn ms(v: &mut [Duration]) -> String {
    v.sort();
    let at = |q: usize| v.get((v.len() * q / 100).min(v.len().saturating_sub(1))).map_or(0.0, |d| d.as_secs_f64() * 1e3);
    format!("mediana {:7.1} ms   p95 {:7.1} ms", at(50), at(95))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::absolute(a.get(1).expect("podaj katalog ze zdjęciami")).unwrap();
    let limit: usize = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(24);
    let mut t: Vec<_> = (0..5).map(|_| { let t = Instant::now(); let r = scan::scan(&root); (t.elapsed(), r) }).collect();
    let (shots, errors) = t.pop().unwrap().1;
    println!("skan: {} ujęć, {} błędów, {}", shots.len(), errors.len(), ms(&mut t.iter().map(|v| v.0).collect::<Vec<_>>()));
    // równomiernie z całego katalogu, żeby próbka nie była jedną serią
    let step = (shots.len() / limit.max(1)).max(1);
    let shots: Vec<_> = shots.iter().step_by(step).take(limit).collect();

    let names = ["odczyt", "dekodowanie", "podgląd: obraz", "podgląd: zapis", "obraz 960 px", "jasność 3000 px", "ostrość", "twarze i oczy", "kadr i przechył"];
    let mut stages: Vec<Vec<Duration>> = vec![vec![]; names.len()];
    faces::check().expect("modele twarzy");
    for s in shots.iter().take(12) {
        let mut k = 0;
        let mut t = Instant::now();
        let mut lap = || { stages[k].push(t.elapsed()); k += 1; t = Instant::now(); };
        let Ok(b) = meta::jpg_bytes(&root.join(&s.source().rel)) else { continue };
        lap();
        let Ok(img) = image::load_from_memory(&b) else { continue };
        let rgb = img.into_rgb8();
        lap();
        let view = screen(&rgb).unwrap().unwrap_or_else(|| rgb.clone());
        lap();
        let _ = std::hint::black_box(encode_view(view.clone(), None, 1));
        lap();
        let (w, h) = faces::input_size(rgb.width(), rgb.height());
        let small = shrink_rgb(&view, w, h);
        lap();
        let f = (3000.0 / rgb.width().max(rgb.height()) as f64).min(1.0);
        let g = shrink_gray(&rgb, (rgb.width() as f64 * f) as usize, (rgb.height() as f64 * f) as usize);
        lap();
        let (_, floor) = std::hint::black_box(sharpness_and_floor(&g));
        lap();
        let look = std::hint::black_box(faces::look(&small, &g, 1, floor)).unwrap_or_default();
        lap();
        let _ = std::hint::black_box(crop::framing(&small, &look.found));
        lap();
    }
    println!("\netapy, jeden wątek:");
    for (n, v) in names.iter().zip(&mut stages) {
        println!("  {n:16} {}", ms(v));
    }

    // to, na co czeka się przy przełączaniu: przeczytać plik i zdekodować obraz
    let dir = std::env::temp_dir().join(format!("photoselector-bench-{}", std::process::id()));
    let st = Store::new(dir.join("view")).unwrap();
    let (mut full, mut view, mut size) = (vec![], vec![], 0);
    for s in shots.iter().take(12) {
        let path = root.join(&s.source().rel);
        if st.view(&root, s.source()).is_err() { continue }
        let t = Instant::now();
        let _ = std::hint::black_box(photoselector_core::analyze::full(&path).map(|b| image::load_from_memory(&b)));
        full.push(t.elapsed());
        let t = Instant::now();
        let b = st.view(&root, s.source()).unwrap().0;
        size += b.len();
        let _ = std::hint::black_box(image::load_from_memory(&b));
        view.push(t.elapsed());
    }
    println!("\nobraz przy przełączaniu:\n  oryginał         {}\n  podgląd          {}   średnio {} kB", ms(&mut full), ms(&mut view), size / view.len().max(1) / 1000);

    println!("\ncała ocena razem z zapisem ({} zdjęć):", shots.len());
    for n in [1, 2, 4, 6] {
        let st = Store::new(dir.join(n.to_string())).unwrap();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap();
        // jeden wątek mierzymy na mniejszej próbce, wynik jest i tak na zdjęcie
        let part = &shots[..if n == 1 { shots.len().min(8) } else { shots.len() }];
        let run = || { let t = Instant::now(); let ok = pool.install(|| part.par_iter().with_max_len(1).filter(|s| st.analysis(&root, s.source()).is_ok()).count()); (t.elapsed(), ok) };
        let (cold, ok) = run();
        let (warm, _) = run();
        println!("  wątki {n}: {:6.1} zdjęć/s   {ok}/{} ocenionych   z pamięci podręcznej {:6.1} ms", part.len() as f64 / cold.as_secs_f64(), part.len(), warm.as_secs_f64() * 1e3);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
