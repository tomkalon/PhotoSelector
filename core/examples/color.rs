//! Style na prawdziwych zdjęciach: `color <katalog> <arkusz.jpg> [co ile zdjęć] [plik.cube]`. Wiersz to jedno zdjęcie:
//! bez stylu, wszystkie style, automat, klarowność ±, winieta.
use image::{RgbImage, imageops};
use photoselector_core::{
    analyze,
    color::{self, Color, Cube, Cubes, STYLES},
    light::{self, Light},
    meta,
};
use rayon::prelude::*;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let every = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1);
    let lut = a.get(4).map(|p| Cubes(vec![Some(Arc::new(Cube::parse(&std::fs::read_to_string(p).unwrap()).unwrap()))]));
    let mut files: Vec<_> = walkdir::WalkDir::new(&a[1]).into_iter().flatten().map(|e| e.into_path()).filter(|p| meta::is_jpg(p)).collect();
    files.sort();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build().unwrap();
    let rows: Vec<Vec<RgbImage>> = pool.install(|| {
        files
            .par_iter()
            .step_by(every)
            .filter_map(|p| {
                let (img, _) = analyze::upright(&meta::jpg_bytes(p).ok()?).ok()?;
                let view = analyze::screen(&img).ok()?.unwrap_or(img);
                let own = color::auto(&view);
                println!("{:<18} auto: ciepło {:+.2} odcień {:+.2} kontrast {:+.2}", p.file_name()?.to_string_lossy(), own.warm, own.tint, own.contrast);
                let base = Color::default();
                let mut all = vec![base.clone()];
                all.extend(STYLES.map(|s| Color { style: s.into(), ..base.clone() }));
                all.extend([own, Color { clarity: 0.7, ..base.clone() }, Color { clarity: -0.7, ..base.clone() }, Color { vignette: 0.6, ..base.clone() }]);
                if lut.is_some() {
                    all.push(Color { style: "lut:x".into(), ..base });
                }
                Some(
                    all.iter()
                        .map(|c| {
                            let mut out = view.clone();
                            let t = std::time::Instant::now();
                            light::develop(&mut out, &Light::default(), &c.grade(lut.as_ref().filter(|_| c.style.starts_with("lut:"))));
                            if p == &files[0] {
                                println!("  {:<6} {} ms", c.style, t.elapsed().as_millis());
                            }
                            imageops::thumbnail(&out, 360 * out.width() / out.width().max(out.height()), 360 * out.height() / out.width().max(out.height()))
                        })
                        .collect(),
                )
            })
            .collect()
    });
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1) as u32;
    let mut sheet = RgbImage::new(cols * 366, rows.len().max(1) as u32 * 366);
    for (y, row) in rows.iter().enumerate() {
        for (x, t) in row.iter().enumerate() {
            imageops::replace(&mut sheet, t, x as i64 * 366, y as i64 * 366);
        }
    }
    sheet.save(&a[2]).unwrap();
}
