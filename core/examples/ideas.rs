//! Arkusz kadrów do wyboru: `ideas <katalog> <gdzie zapisać arkusz> [co ile zdjęć] [od którego]`.
//! Każdy wiersz to jedno zdjęcie: oryginał i propozycje, polecana w zielonej ramce.
use image::{Rgb, RgbImage, imageops};
use photoselector_core::{
    analyze,
    crop::{Pattern, cut, ideas},
    meta,
};
use rayon::prelude::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut files: Vec<_> = walkdir::WalkDir::new(&a[1]).into_iter().flatten().map(|e| e.into_path()).filter(|p| meta::is_jpg(p) || meta::is_raw(p)).collect();
    files.sort();
    let rows: Vec<_> = files
        .par_iter()
        .skip(num(4, 0))
        .step_by(num(3, 1))
        .filter_map(|p| {
            let (img, _) = analyze::upright(&meta::jpg_bytes(p).ok()?).ok()?;
            let img = analyze::screen(&img).ok()?.unwrap_or(img);
            let t = std::time::Instant::now();
            let r = ideas(&img, None, Pattern::Auto);
            let ms = t.elapsed().as_millis();
            if a.len() > 5 {
                println!("{}", serde_json::to_string(&r).ok()?);
            }
            let mut row = RgbImage::from_pixel(9 * 230, 230, Rgb([20, 20, 24]));
            let mut add = |i: usize, img: &RgbImage, best: bool| {
                let k = 216.0 / img.width().max(img.height()) as f32;
                let (w, h) = ((img.width() as f32 * k) as u32, (img.height() as f32 * k) as u32);
                let x = i as i64 * 230 + 7;
                if best {
                    imageops::replace(&mut row, &RgbImage::from_pixel(w + 10, h + 10, Rgb([90, 240, 160])), x - 5, 2);
                }
                imageops::replace(&mut row, &imageops::thumbnail(img, w, h), x, 7);
            };
            add(0, &img, false);
            for (n, i) in r.list.iter().enumerate() {
                add(n + 1, &cut(&img, &i.crop).ok()?, i.kind == r.best);
            }
            println!(
                "{} twarze {} {ms} ms, poleca {:?} z {:?}",
                p.file_name()?.to_string_lossy(),
                r.faces,
                r.best,
                r.list.iter().map(|i| i.kind).collect::<Vec<_>>()
            );
            Some(row)
        })
        .collect();
    let mut sheet = RgbImage::new(9 * 230, rows.len() as u32 * 230);
    for (i, r) in rows.iter().enumerate() {
        imageops::replace(&mut sheet, r, 0, i as i64 * 230);
    }
    sheet.save(&a[2]).unwrap();
}
