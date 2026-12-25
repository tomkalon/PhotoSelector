//! Czas poszczególnych etapów na jednym zdjęciu: `speed <zdjęcie.jpg>`. Nic nie zapisuje.
use photoselector_core::{
    analyze,
    color::Color,
    light::{self, Light, Scene},
    meta,
};
use std::path::Path;
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let path = Path::new(&path);
    // najlepszy z trzech pomiarów, żeby nie liczyć innych programów
    fn best<T>(name: &str, mut f: impl FnMut() -> T) -> T {
        let mut out = None;
        let ms = (0..3)
            .map(|_| {
                let t = Instant::now();
                out = Some(f());
                t.elapsed().as_millis()
            })
            .min()
            .unwrap();
        println!("{name:<34}{ms:>6} ms");
        out.unwrap()
    }
    let b = best("odczyt pliku", || std::fs::read(path).unwrap());
    let (img, icc) = best("dekodowanie i obrót", || analyze::upright(&b).unwrap());
    println!("  {} × {}", img.width(), img.height());
    let view = best("zmniejszenie do podglądu", || analyze::screen(&img).unwrap()).unwrap();
    best("pomiar światła z twarzami", || Scene::new(&view, None));
    let l = Light { exposure: 0.6, shadows: 0.2, ..Light::default() };
    let c = Color { style: "film".into(), clarity: 0.3, vignette: 0.3, ..Color::default() };
    best("tablica koloru", || c.grade(None));
    let g = c.grade(None);
    best("kopiowanie zdjęcia", || img.clone());
    best("światło i kolor, całe zdjęcie", || {
        let mut i = img.clone();
        light::develop(&mut i, &l, &g);
    });
    best("światło i kolor, podgląd", || {
        let mut i = view.clone();
        light::develop(&mut i, &l, &g);
    });
    for (name, l, c) in [
        ("  samo światło", l, Color::default()),
        ("  sam styl", Light::default(), Color { style: "film".into(), ..Color::default() }),
        ("  sama klarowność", Light::default(), Color { clarity: 0.3, ..Color::default() }),
        ("  sama winieta", Light::default(), Color { vignette: 0.3, ..Color::default() }),
    ] {
        let g = c.grade(None);
        best(name, || {
            let mut i = view.clone();
            light::develop(&mut i, &l, &g);
        });
    }
    let map = best("mapa okolicy", || light::Around::new(&view));
    best("światło i kolor, gotowa mapa", || {
        let mut i = view.clone();
        light::develop_with(&mut i, &l, &g, Some(&map));
    });
    best("JPG podglądu", || analyze::encode_live(&view, icc.as_deref()).unwrap());
    let exif = meta::exif_for_copy(&b, img.width(), img.height());
    best("JPG kopii, najwyższa jakość", || analyze::encode_copy(&img, icc.as_deref(), exif.as_deref()).unwrap());
    best("ocena zdjęcia z podglądem", || analyze::analyze(path, true).unwrap());
}
