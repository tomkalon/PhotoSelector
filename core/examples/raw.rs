//! Wywołanie RAW-a z pomiarem czasu: `raw <katalog wyników> <plik RAW>...`
use photoselector_core::{
    RgbImage, analyze, color, imageops,
    light::Light,
    meta,
    raw::{Negative, Raw},
};
use std::path::Path;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for f in &a[1..] {
        let path = Path::new(f);
        let name = path.file_stem().unwrap().to_string_lossy();
        let mut t = Instant::now();
        let mut step = |n: &str| {
            println!("{name} {n:<34}{:>6} ms", t.elapsed().as_millis());
            t = Instant::now();
        };
        let n = Negative::open(path).unwrap();
        step("otwarcie");
        let (r, l) = (Raw::default(), Light::default());
        let clean = Raw { recipe: false, ..r };
        let recipe = n.view(&r, &l, false);
        step("podgląd z odszumianiem");
        let pure = n.view(&clean, &l, false);
        step("podgląd czysty");
        n.view(&r, &Light { exposure: 0.4, shadows: 0.3, highlights: -0.3 }, true);
        step("ruch suwaka");
        let low = n.view(&r, &Light { exposure: 0.0, shadows: 1.0, highlights: -1.0 }, false);
        step("cienie i światła do końca");
        let jpg = analyze::upright(&meta::jpg_bytes(path).unwrap()).unwrap().0;
        let small = |i: &RgbImage| imageops::thumbnail(i, 900, 900 * i.height() / i.width());
        let mut sheet = RgbImage::new(1806, 2 * small(&jpg).height() + 6);
        for (i, p) in [&jpg, &pure, &recipe, &low].into_iter().enumerate() {
            let p = small(p);
            imageops::replace(&mut sheet, &p, (i % 2 * 906) as i64, (i / 2) as i64 * (i64::from(p.height()) + 6));
        }
        sheet.save(format!("{}/{name}-silnik.jpg", a[0])).unwrap();
        t = Instant::now();
        let mut step = |n: &str| {
            println!("{name} {n:<34}{:>6} ms", t.elapsed().as_millis());
            t = Instant::now();
        };
        let lift = Light { exposure: 1.0, shadows: 0.8, highlights: 0.0 };
        let soft = n.full(&r, &lift).unwrap();
        step("pełny obraz");
        n.full(&r, &l).unwrap();
        step("pełny drugi raz");
        let rough = n.full(&Raw { denoise: 0.0, sharp: 0.0, ..r }, &lift).unwrap();
        println!("pełny {:?}, JPG {:?}", soft.dimensions(), jpg.dimensions());
        let (w, h) = (900, 620);
        let mut sheet = RgbImage::new(2 * w + 6, 2 * h + 6);
        for (i, img) in [&rough, &soft].into_iter().enumerate() {
            for (j, (x, y)) in [(0.02, 0.62), (0.62, 0.3)].into_iter().enumerate() {
                let c = imageops::crop_imm(img, (x * img.width() as f32) as u32, (y * img.height() as f32) as u32, w, h).to_image();
                imageops::replace(&mut sheet, &c, i as i64 * i64::from(w + 6), j as i64 * i64::from(h + 6));
            }
        }
        sheet.save(format!("{}/{name}-szum.png", a[0])).unwrap();
        analyze_luts(&n, &r, &a[0], &name);
    }
}
/// LUT-y do RAW-ów na czystym RAW-ie i na recipe z aparatu.
fn analyze_luts(n: &Negative, r: &Raw, dir: &str, name: &str) {
    let img = |recipe| {
        let i = n.view(&Raw { recipe, ..*r }, &Light::default(), true);
        imageops::thumbnail(&i, 640, 640 * i.height() / i.width())
    };
    let h = img(true).height();
    let styles = [""].into_iter().chain(color::RAWS);
    for recipe in [false, true] {
        let mut sheet = RgbImage::new(646 * 4, (h + 6) * 2);
        for (x, style) in styles.clone().enumerate() {
            let mut i = img(recipe);
            let c = color::Color { style: style.into(), ..Default::default() };
            photoselector_core::light::develop(&mut i, &Light::default(), &c.grade(None));
            imageops::replace(&mut sheet, &i, (x % 4) as i64 * 646, (x / 4) as i64 * i64::from(h + 6));
        }
        sheet.save(format!("{dir}/{name}-luty-{}.jpg", if recipe { "recipe" } else { "czysty" })).unwrap();
    }
}
