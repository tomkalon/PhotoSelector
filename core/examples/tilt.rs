//! Stabilność wykrywania przechyłu: `tilt <katalog> [co ile zdjęć]`. Tylko czyta zdjęcia.
//! To samo zdjęcie mierzy kilka razy, po zmianach niewidocznych dla oka i po obrocie o znany kąt.
use image::RgbImage;
use photoselector_core::{
    analyze,
    crop::{Crop, cut, straighten},
    faces, meta,
};
use rayon::prelude::*;

fn tilt(i: &RgbImage) -> f32 {
    let (w, h) = faces::input_size(i.width(), i.height());
    straighten(&analyze::shrink_gray(i, w as usize, h as usize))
}

fn main() {
    let root = std::env::args().nth(1).expect("podaj katalog ze zdjęciami");
    let every = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut files: Vec<_> = walkdir::WalkDir::new(root).into_iter().flatten().map(|e| e.into_path()).filter(|p| meta::is_jpg(p) || meta::is_raw(p)).collect();
    files.sort();
    let mut spent = std::time::Duration::ZERO;
    let rows: Vec<_> = files
        .par_iter()
        .step_by(every)
        .filter_map(|p| {
            let (img, _) = analyze::upright(&meta::jpg_bytes(p).ok()?).ok()?;
            let img = analyze::screen(&img).ok()?.unwrap_or(img);
            let t = std::time::Instant::now();
            let a = tilt(&img);
            let t = t.elapsed();
            let part = |angle, k| cut(&img, &Crop { angle, x: 0.0, y: 0.0, w: k, h: k }).map(|i| tilt(&i)).ok();
            let (jpg, _) = analyze::upright(&analyze::encode_view(img.clone(), None, 1).ok()?).ok()?;
            let same = [tilt(&jpg), part(0.0, 0.99)?, part(0.0, 0.97)?];
            // zero po obrocie znaczy „nie ma pewności”, a nie błędny kąt
            let turned = [-3.0f32, -1.5, 1.5, 3.0].map(|d| (d, part(d, 0.88).unwrap_or(0.0)));
            Some((p.file_name()?.to_string_lossy().into_owned(), a, same, turned, t))
        })
        .collect();
    let (mut flips, mut jumps, mut sure, mut wrong, mut found) = (0, 0, 0, 0, 0);
    for (name, a, same, turned, t) in &rows {
        spent += *t;
        found += usize::from(*a != 0.0);
        let flip = same.iter().filter(|b| (**b == 0.0) != (*a == 0.0) && b.abs().max(a.abs()) > 0.5).count();
        jumps += same.iter().filter(|b| **b != 0.0 && *a != 0.0 && (**b - a).abs() > 0.5).count();
        flips += flip;
        // dwa obroty tego samego zdjęcia muszą różnić się o tyle, o ile je obrócono
        let v: Vec<f32> = turned.iter().filter(|t| t.1 != 0.0).map(|(d, b)| b + d).collect();
        sure += v.len();
        let mut s = v.clone();
        s.sort_by(f32::total_cmp);
        let bad = s.get(s.len() / 2).map_or(0, |m| v.iter().filter(|x| (**x - m).abs() > 0.6).count());
        wrong += bad;
        if flip > 0 || bad > 0 {
            println!("{name}: {a:+.1} | bez zmian {same:+.1?} | po obrocie {:+.1?}", v);
        }
    }
    println!(
        "{} zdjęć, przechylonych {found}; zmiana zdania {flips}, skok kąta {jumps} (z {}); po obrocie pewnych {sure} z {}, błędnych {wrong}; {:.1} ms na zdjęcie",
        rows.len(),
        rows.len() * 3,
        rows.len() * 4,
        spent.as_secs_f64() * 1e3 / rows.len().max(1) as f64
    );
}
