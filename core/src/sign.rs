//! Znak wodny: logo albo podpis z przezroczystym tłem, nałożony na gotowe zdjęcie.
use crate::shelf::Shelf;
use crate::{lock, store};
use fast_image_resize as fir;
use image::{RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Znak na zdjęciu. Wszystko jest względne, więc jedno ustawienie pasuje do zdjęć pionowych i poziomych.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sign {
    /// Nazwa wczytanego znaku.
    pub name: String,
    /// Która część wolnego miejsca zostaje z lewej i u góry: 0 to jeden brzeg zdjęcia, 1 przeciwny.
    pub x: f32,
    pub y: f32,
    /// Szerokość jako część boku kwadratu o tej samej powierzchni co zdjęcie.
    pub size: f32,
    /// Krycie.
    pub power: f32,
}

impl Sign {
    pub fn valid(&self) -> bool {
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        !self.name.is_empty() && unit(self.x) && unit(self.y) && unit(self.power) && (0.02..=1.5).contains(&self.size)
    }
    /// Miejsce znaku na zdjęciu: lewy i górny brzeg, szerokość i wysokość. Tak samo liczy to interfejs.
    pub fn place(&self, photo: (u32, u32), mark: (u32, u32)) -> [f32; 4] {
        let ((w, h), (a, b)) = ((photo.0 as f32, photo.1 as f32), (mark.0.max(1) as f32, mark.1.max(1) as f32));
        let k = (self.size * (w * h).sqrt() / a).min(w / a).min(h / b);
        let (mw, mh) = (a * k, b * k);
        [self.x * (w - mw), self.y * (h - mh), mw, mh]
    }
    pub fn draw(&self, img: &mut RgbImage, mark: &RgbaImage) -> Result<(), String> {
        let [x, y, w, h] = self.place(img.dimensions(), mark.dimensions());
        let (w, h) = ((w.round() as u32).clamp(1, img.width()), (h.round() as u32).clamp(1, img.height()));
        let (x, y) = ((x.round() as u32).min(img.width() - w), (y.round() as u32).min(img.height() - h));
        let src = fir::images::ImageRef::new(mark.width(), mark.height(), mark.as_raw(), fir::PixelType::U8x4).map_err(|e| e.to_string())?;
        let mut small = fir::images::Image::new(w, h, fir::PixelType::U8x4);
        // przezroczyste punkty nie wnoszą koloru, więc znak nie dostaje ciemnej obwódki
        fir::Resizer::new().resize(&src, &mut small, &fir::ResizeOptions::new()).map_err(|e| e.to_string())?;
        let row = img.width() as usize * 3;
        for (n, line) in small.buffer().chunks_exact(w as usize * 4).enumerate() {
            let to = &mut img.as_flat_samples_mut().samples[(y as usize + n) * row + x as usize * 3..][..w as usize * 3];
            for (p, m) in to.as_chunks_mut::<3>().0.iter_mut().zip(line.as_chunks::<4>().0) {
                let a = f32::from(m[3]) / 255.0 * self.power;
                for c in 0..3 {
                    p[c] = (f32::from(p[c]) * (1.0 - a) + f32::from(m[c]) * a).round() as u8;
                }
            }
        }
        Ok(())
    }
}

pub(crate) const EXT: &str = "png";
/// Logo jest małe; coś większego to pomyłka.
const MOST: usize = 24_000_000;

fn parse(data: &[u8]) -> Result<RgbaImage, String> {
    const BAD: &str = "Tego pliku nie da się użyć jako znaku.";
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(data), image::ImageFormat::Png);
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height) = (Some(8000), Some(8000));
    r.limits(most);
    let img = r.decode().map_err(|_| BAD)?.into_rgba8();
    if img.pixels().all(|p| p.0[3] == 0) { Err("Ten znak jest całkiem przezroczysty.".into()) } else { Ok(img) }
}

/// Znaki wczytane przez użytkownika.
pub struct Signs {
    shelf: Shelf,
    read: Mutex<HashMap<String, Arc<RgbaImage>>>,
}

impl Signs {
    pub fn new(store: &store::Store) -> Self {
        Self { shelf: Shelf::new(store.signs_dir(), EXT, "znaku"), read: Mutex::default() }
    }
    pub fn list(&self) -> Vec<String> {
        self.shelf.list()
    }
    /// Plik PNG dla interfejsu.
    pub fn file(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.shelf.path(name)?).map_err(|e| format!("Nie udało się odczytać znaku: {e}"))
    }
    pub fn get(&self, name: &str) -> Result<Arc<RgbaImage>, String> {
        let data = || self.file(name);
        self.shelf.path(name)?;
        if let Some(m) = lock(&self.read).get(name) {
            return Ok(m.clone());
        }
        let m = Arc::new(parse(&data()?)?);
        lock(&self.read).insert(name.into(), m.clone());
        Ok(m)
    }
    /// Zapisuje PNG w danych programu i zwraca nazwę znaku.
    pub fn add(&self, name: &str, data: &[u8]) -> Result<String, String> {
        if data.len() > MOST {
            return Err("Ten plik jest za duży na znak.".into());
        }
        parse(data)?;
        self.shelf.add(name, "Znak", data)
    }
    pub fn remove(&self, name: &str) -> Result<(), String> {
        self.shelf.remove(name)?;
        lock(&self.read).remove(name);
        Ok(())
    }
    pub fn undo(&self, name: &str) -> Result<String, String> {
        self.shelf.undo(name)
    }
    /// Po wczytaniu kopii danych pod starą nazwą może być inny plik.
    pub fn forget(&self) {
        lock(&self.read).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(x: f32, y: f32, size: f32, power: f32) -> Sign {
        Sign { name: "logo".into(), x, y, size, power }
    }

    #[test]
    fn sign_lands_in_the_same_corner_of_every_photo() {
        let s = sign(1.0, 1.0, 0.2, 1.0);
        for size in [(600, 400), (400, 600)] {
            let [x, y, w, h] = s.place(size, (200, 100));
            assert!((x + w - size.0 as f32).abs() < 0.01 && (y + h - size.1 as f32).abs() < 0.01 && (w / h - 2.0).abs() < 0.01);
            // na zdjęciu pionowym i poziomym ma tę samą wielkość
            assert!((w - 0.2 * 240_000f32.sqrt()).abs() < 0.01);
        }
        // za duży mieści się w całości
        assert_eq!(sign(0.5, 0.5, 1.5, 1.0).place((400, 600), (100, 300)), [100.0, 0.0, 200.0, 600.0]);
        assert!(s.valid() && !sign(1.1, 0.0, 0.2, 1.0).valid() && !sign(0.0, 0.0, f32::NAN, 1.0).valid() && !Sign { name: String::new(), ..s }.valid());
    }

    #[test]
    fn only_the_sign_changes_the_photo() {
        // białe koło na czarnym, przezroczystym tle
        let mark = RgbaImage::from_fn(100, 100, |x, y| if (x as f32 - 49.5).hypot(y as f32 - 49.5) < 40.0 { image::Rgba([255; 4]) } else { image::Rgba([0; 4]) });
        let photo = RgbImage::from_pixel(300, 200, image::Rgb([100, 120, 140]));
        let mut img = photo.clone();
        sign(0.0, 1.0, 0.25, 0.5).draw(&mut img, &mark).unwrap();
        let side = (0.25 * 60_000f32.sqrt()).round() as u32;
        assert_eq!(img.get_pixel(side / 2, 199 - side / 2).0, [178, 188, 198]);
        for (x, y, p) in img.enumerate_pixels() {
            let inside = x < side && y >= 200 - side;
            // krawędź koła nie robi się ciemniejsza od zdjęcia
            assert!(if inside { p.0[0] >= 99 } else { p == photo.get_pixel(x, y) }, "{x} {y} {p:?}");
        }
        // znak większy od miniatury i zdjęcie w jeden punkt
        let mut dot = RgbImage::new(1, 1);
        sign(0.3, 0.3, 1.5, 1.0).draw(&mut dot, &mark).unwrap();
    }

    #[test]
    fn signs_are_kept_with_the_program_data() {
        let dir = std::env::temp_dir().join(format!("photoselector-znaki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let all = Signs::new(&store::Store::new(dir.clone()).unwrap());
        let png = |v: u8, a: u8| {
            let mut b = std::io::Cursor::new(Vec::new());
            RgbaImage::from_pixel(4, 2, image::Rgba([v, v, v, a])).write_to(&mut b, image::ImageFormat::Png).unwrap();
            b.into_inner()
        };
        assert_eq!((all.add("Logo", &png(255, 255)).unwrap(), all.add("Logo", &png(255, 255)).unwrap(), all.add("logo", &png(0, 255)).unwrap()), ("Logo".into(), "Logo".into(), "logo (2)".into()));
        assert_eq!(all.add("../x", &png(9, 255)).unwrap(), "Znak");
        assert!(all.add("pusty", &png(9, 0)).is_err() && all.add("tekst", b"abc").is_err());
        assert_eq!(all.list(), ["Logo", "logo (2)", "Znak"]);
        assert_eq!((all.get("Logo").unwrap().get_pixel(0, 0).0, all.file("logo (2)").unwrap()), ([255; 4], png(0, 255)));
        assert!(all.get("../Logo").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
