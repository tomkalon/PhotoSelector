//! Sprawdzian „oczy otwarte czy zamknięte”. Tylko czyta zdjęcia.
//!
//!     cargo run --release -p photoselector-core --example eyes -- <zamknięte> <otwarte> [co które zdjęcie]
//!     cargo run --release -p photoselector-core --example eyes -- <zdjęcia> - > wynik.csv
//!
//! Dwa katalogi to ciasne wycinki po jednej twarzy, jak w zbiorze CEW. Jeden to zwykłe zdjęcia: wypisuje wtedy
//! każdą główną twarz.
use photoselector_core::{RgbImage, analyze::*, faces, imageops, meta};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

fn jpgs(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| meta::is_jpg(p)).collect();
    v.sort();
    v
}

/// Wycinek z miejscem wokół głowy, którego potrzebuje wykrywanie, i nie mniejszy niż zwykłe zdjęcie z daleka.
fn padded(src: &RgbImage) -> RgbImage {
    let (w, h) = src.dimensions();
    let (px, py) = (w * 2 / 5, h * 2 / 5);
    let wide = RgbImage::from_fn(w + 2 * px, h + 2 * py, |x, y| *src.get_pixel(x.saturating_sub(px).min(w - 1), y.saturating_sub(py).min(h - 1)));
    let k = (360.0 / wide.width() as f32).max(1.0);
    imageops::resize(&wide, (wide.width() as f32 * k) as u32, (wide.height() as f32 * k) as u32, imageops::FilterType::Triangle)
}

/// Główne twarze: wycinki oczu, mimika i wynik. Puste, gdy twarz jest za mała.
fn faces_of(path: &Path, tight: bool) -> Vec<Option<(f32, f32, faces::Eyes)>> {
    let img = upright(&std::fs::read(path).unwrap()).unwrap().0;
    let img = if tight { padded(&img) } else { img };
    let found = faces::detect(&img).unwrap();
    let main = faces::main_faces(&found);
    let main = &main[..main.len().min(if tight { 1 } else { 12 })];
    main.iter().map(|f| faces::Gaze::new(&img, f, 1).map(|g| (g.lids().unwrap(), g.blink().unwrap(), g.eyes().unwrap()))).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[2] == "-" {
        let rows: Vec<String> = jpgs(&a[1])
            .par_iter()
            .with_max_len(1)
            .flat_map_iter(|p| {
                let name = p.file_name().unwrap().to_string_lossy().replace(',', "_");
                faces_of(p, false)
                    .into_iter()
                    .enumerate()
                    .map(move |(n, e)| e.map_or(format!("{name}#{n},,,"), |(l, b, e)| format!("{name}#{n},{l:.4},{b:.4},{e:?}")))
            })
            .collect();
        println!("twarz,wycinki,mimika,oczy\n{}", rows.join("\n"));
        return;
    }
    let every = a.get(3).map_or(1, |v| v.parse().unwrap());
    for (what, dir) in [("zamknięte", &a[1]), ("otwarte", &a[2])] {
        let files: Vec<_> = jpgs(dir).into_iter().step_by(every).collect();
        let all: Vec<_> = files.par_iter().with_max_len(1).flat_map_iter(|p| faces_of(p, true)).flatten().map(|v| v.2).collect();
        let n = |e| all.iter().filter(|v| **v == e).count();
        println!(
            "{what}: {} z {} ocenionych: zamknięte {}, może {}, otwarte {}",
            all.len(),
            files.len(),
            n(faces::Eyes::Closed),
            n(faces::Eyes::Maybe),
            n(faces::Eyes::Open)
        );
    }
}
