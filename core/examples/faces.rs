//! Kontrola wykrywania twarzy, oczu i ostrości twarzy na prawdziwych zdjęciach. Tylko czyta zdjęcia.
//!
//!     cargo run --release -p photoselector-core --example faces -- <katalog> <arkusz.jpg> [liczba zdjęć]
//!
//! Arkusz pokazuje wycięte twarze od najmniejszego do największego „oko zamknięte”, po 12 w rzędzie.
use image::{DynamicImage, RgbImage, imageops};
use photoselector_core::{analyze::*, faces, meta, scan};
use rayon::prelude::*;
use std::time::Instant;

fn blur(g: &Gray, r: usize) -> Gray {
    // rozmycie pudełkowe w obu kierunkach, przy brzegu krótsze okno
    let pass = |src: &[f32], w: usize, h: usize, step: usize, other: usize| {
        let mut out = vec![0.0; src.len()];
        let (len, lines) = if step == 1 { (w, h) } else { (h, w) };
        for l in 0..lines {
            let mut sum = 0.0;
            let mut n = 0.0;
            let at = |i: usize| l * other + i * step;
            for i in 0..len + r {
                if i < len {
                    sum += src[at(i)];
                    n += 1.0;
                }
                if i > 2 * r {
                    sum -= src[at(i - 2 * r - 1)];
                    n -= 1.0;
                }
                if i >= r {
                    out[at(i - r)] = sum / n;
                }
            }
        }
        out
    };
    let a = pass(&g.px, g.w, g.h, 1, g.w);
    Gray { w: g.w, h: g.h, px: pass(&a, g.w, g.h, g.w, 1) }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::absolute(&a[1]).unwrap();
    let limit: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(24);
    let (shots, _) = scan::scan(&root);
    let step = (shots.len() / limit.max(1)).max(1);
    let shots: Vec<_> = shots.iter().step_by(step).take(limit).collect();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build().unwrap();
    let rows: Vec<_> = pool.install(|| {
        shots
            .par_iter()
            .with_max_len(1)
            .filter_map(|s| {
                let path = root.join(&s.source().rel);
                let b = meta::jpg_bytes(&path).ok()?;
                let o = if meta::is_jpg(&path) { meta::jpg_orientation(&b) } else { meta::read(&path).map(|m| m.orientation).unwrap_or(1) };
                let img = turn(image::load_from_memory(&b).ok()?, o).into_rgb8();
                let t = Instant::now();
                let found = faces::detect(&img).map_err(|e| println!("{}: {e}", s.name)).ok()?;
                let time = t.elapsed();
                let g = gray(&img);
                let k = (3000.0 / g.w.max(g.h) as f64).min(1.0);
                let g = shrink(&g, (g.w as f64 * k) as usize, (g.h as f64 * k) as usize);
                let versions: Vec<Gray> = [1, 2, 4].iter().map(|r| blur(&g, *r)).collect();
                let floor = sharpness_and_floor(&g).1;
                let main = faces::main_faces(&found);
                let list: Vec<_> = main
                    .iter()
                    .map(|f| {
                        let sharp: Vec<Option<f32>> = std::iter::once(&g).chain(&versions).map(|g| faces::face_sharpness(g, f, floor)).collect();
                        let eyes = faces::Gaze::new(&img, f, 1).map(|g| (g.lids().unwrap(), g.blink().unwrap()));
                        let (w, h) = (img.width() as f32, img.height() as f32);
                        let side = (f.w * w).max(f.h * h) * 1.1;
                        let (x, y) = (((f.x + f.w / 2.0) * w - side / 2.0).max(0.0) as u32, ((f.y + f.h / 2.0) * h - side / 2.0).max(0.0) as u32);
                        let crop = imageops::resize(&*imageops::crop_imm(&img, x, y, side as u32, side as u32), 128, 128, imageops::FilterType::Triangle);
                        (f.clone(), sharp, eyes, crop)
                    })
                    .collect();
                Some((s.name.clone(), found.len(), time, sharpness(&g), list))
            })
            .collect()
    });
    let mut crops: Vec<(f32, String, RgbImage)> = Vec::new();
    for (name, n, time, whole, list) in rows {
        println!("{name}: twarze {n}, główne {}, wykrywanie {time:.0?}, ostrość kadru {whole:.0}", list.len());
        for (i, (f, sharp, eyes, crop)) in list.into_iter().enumerate() {
            let s: Vec<String> = sharp.iter().map(|v| v.map_or("–".into(), |v| format!("{v:.0}"))).collect();
            println!(
                "   {i}: szer. {:.1}% pewność {:.2} ostrość {} (rozmycie 1/2/4: {}) oczy zamknięte {}",
                f.w * 100.0,
                f.score,
                s[0],
                s[1..].join("/"),
                eyes.map_or("–".into(), |e| format!("{:.2}, mimika {:.2}", e.0, e.1))
            );
            if let Some(e) = eyes {
                crops.push((e.1, format!("{name}#{i}"), crop));
            }
        }
    }
    crops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut sheet = RgbImage::new(12 * 130, crops.len().div_ceil(12).max(1) as u32 * 130);
    println!("\narkusz:");
    for (i, (p, name, c)) in crops.iter().enumerate() {
        imageops::replace(&mut sheet, c, (i % 12 * 130) as i64, (i / 12 * 130) as i64);
        print!("{name} {p:.2}{}", if i % 12 == 11 { "\n" } else { " | " });
    }
    println!();
    DynamicImage::from(sheet).save(&a[2]).unwrap();
}
