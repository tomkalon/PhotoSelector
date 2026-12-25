//! Porównanie „przed i po” dla automatycznej korekty: `light <katalog> <arkusz.jpg> [co ile zdjęć] [wymuszone EV] [keep]`.
use image::{Rgb, RgbImage, imageops};
use photoselector_core::{
    analyze,
    light::{self, Scene, Tone, Tones},
    meta,
};
use rayon::prelude::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let every = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1);
    let force: Option<f32> = a.get(4).and_then(|v| v.parse().ok());
    // piąty argument: „keep” zostawia światła i cienie, domyślnie „auto”
    let tone = if a.get(5).is_some_and(|v| v == "keep") { Tone::Keep } else { Tone::Auto };
    let tones = Tones { highlights: tone, shadows: tone };
    let mut files: Vec<_> = walkdir::WalkDir::new(&a[1]).into_iter().flatten().map(|e| e.into_path()).filter(|p| meta::is_jpg(p) || meta::is_raw(p)).collect();
    files.sort();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
    let mut done: Vec<_> = pool.install(|| files.par_iter().step_by(every).filter_map(|p| {
        let (img, _) = analyze::upright(&meta::jpg_bytes(p).ok()?).ok()?;
        let view = analyze::screen(&img).ok()?.unwrap_or(img);
        let s = Scene::new(&view, None);
        let ev = force.unwrap_or_else(|| s.wanted());
        let l = s.link(ev, tones);
        let mut out = view.clone();
        let t = std::time::Instant::now();
        light::apply(&mut out, &l);
        let ms = t.elapsed().as_millis();
        let blown = |i: &RgbImage| i.pixels().filter(|p| p.0.contains(&255)).count() as f32 * 100.0 / (i.width() * i.height()) as f32;
        let rated = analyze::analyze(p, false).ok()?.info;
        // po własnej poprawce program nie powinien już niczego chcieć
        println!("ocena {:>3.0} (brakuje {:+.2}), po korekcie brakuje {:+.2} | {:<16} {:.2}/{:.2}/{:.2} twarze {} | {ev:+.2} → eksp {:+.2} światła {:+.2} cienie {:+.2} | biel {:.2}% → {:.2}% | {ms} ms",
            rated.expo, rated.ev, Scene::new(&out, None).need(), p.file_name()?.to_string_lossy(), s.low, s.mid, s.high, s.faces, l.exposure, l.highlights, l.shadows, blown(&view), blown(&out));
        if ev == 0.0 { return None; }
        let mut tile = RgbImage::from_pixel(900, 440, Rgb([20, 20, 24]));
        for (i, x) in [(&view, 5), (&out, 455)] {
            let t = imageops::thumbnail(i, 440.min(430 * i.width() / i.height()), (440 * i.height() / i.width()).min(430));
            imageops::replace(&mut tile, &t, x, 5);
        }
        Some((p.clone(), tile))
    }).collect());
    done.sort_by(|a, b| a.0.cmp(&b.0));
    println!("poprawione: {}", done.len());
    let cols = 2;
    let mut sheet = RgbImage::new(cols * 900, (done.len() as u32).div_ceil(cols).max(1) * 440);
    for (i, (_, t)) in done.iter().enumerate() {
        imageops::replace(&mut sheet, t, i64::from(i as u32 % cols * 900), i64::from(i as u32 / cols * 440));
    }
    sheet.save(&a[2]).unwrap();
}
