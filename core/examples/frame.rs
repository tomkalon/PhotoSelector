//! Podgląd propozycji kadru: `frame <katalog> <gdzie zapisać arkusz> [co ile zdjęć]`.
//! Sprawdza też przechył: obraca zdjęcia o znany kąt i patrzy, czy wykrywanie za nim nadąża.
use image::{Rgb, RgbImage, imageops};
use photoselector_core::{
    analyze,
    crop::{Crop, Pattern, cut, straighten, suggest},
    faces, meta,
};
use rayon::prelude::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let every = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut files: Vec<_> = walkdir::WalkDir::new(&a[1]).into_iter().flatten().map(|e| e.into_path()).filter(|p| meta::is_jpg(p) || meta::is_raw(p)).collect();
    files.sort();
    let done: Vec<_> = files
        .par_iter()
        .step_by(every)
        .filter_map(|p| {
            let (img, _) = analyze::upright(&meta::jpg_bytes(p).ok()?).ok()?;
            let img = analyze::screen(&img).ok()?.unwrap_or(img);
            let t = std::time::Instant::now();
            let s = suggest(&img, None, None, Pattern::Auto);
            let ms = t.elapsed().as_millis();
            let (w, h) = (img.width() as f32, img.height() as f32);
            let tilt = |i: &RgbImage| {
                let (w, h) = faces::input_size(i.width(), i.height());
                straighten(&analyze::shrink_gray(i, w as usize, h as usize))
            };
            let start = tilt(&img);
            // odchyłka od dodanego obrotu; „–”, gdy program nie był pewny i nie obróciłby zdjęcia
            let follow: Vec<String> = [-4.0f32, -2.0, 2.0, 4.0]
                .iter()
                .map(|d| match cut(&img, &Crop { angle: *d, x: 0.0, y: 0.0, w: 0.84, h: 0.84 }).map(|i| tilt(&i)) {
                    Ok(0.0) | Err(_) => "–".into(),
                    Ok(t) => format!("{:+.1}", t + d - start),
                })
                .collect();
            // zdjęcie obrócone, a kadr zaznaczony tak jak w programie
            let k = 420.0 / w.max(h);
            let (sn, cs) = s.crop.angle.to_radians().sin_cos();
            let mut tile = RgbImage::from_pixel(440, 440, Rgb([20, 20, 24]));
            for (x, y, px) in tile.enumerate_pixels_mut() {
                let (qx, qy) = ((x as f32 - 220.0) / k, (y as f32 - 220.0) / k);
                let (ix, iy) = (cs * qx + sn * qy + w / 2.0, cs * qy - sn * qx + h / 2.0);
                if ix < 0.0 || iy < 0.0 || ix >= w || iy >= h {
                    continue;
                }
                let (dx, dy) = ((qx - s.crop.x * w).abs() - s.crop.w * w / 2.0, (qy - s.crop.y * h).abs() - s.crop.h * h / 2.0);
                let p = img.get_pixel(ix as u32, iy as u32);
                let d = dx.max(dy) * k;
                *px = if d > 1.5 {
                    Rgb(p.0.map(|v| v / 3))
                } else if d > -0.5 {
                    Rgb([255, 255, 255])
                } else {
                    *p
                };
            }
            println!(
                "{} {:+.1}° pole {:.0}% twarze {} {ms} ms, nadążanie {}",
                p.file_name()?.to_string_lossy(),
                s.crop.angle,
                s.crop.w * s.crop.h * 100.0,
                s.faces,
                follow.join(" ")
            );
            Some(tile)
        })
        .collect();
    let cols = 5;
    let mut sheet = RgbImage::new(cols * 440, (done.len() as u32).div_ceil(cols) * 440);
    for (i, t) in done.iter().enumerate() {
        imageops::replace(&mut sheet, t, i64::from(i as u32 % cols * 440), i64::from(i as u32 / cols * 440));
    }
    sheet.save(&a[2]).unwrap();
}
