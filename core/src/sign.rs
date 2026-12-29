//! Znak wodny: logo albo podpis z przezroczystym tłem, nałożony na gotowe zdjęcie.
use crate::shelf::Shelf;
use crate::{lock, store};
use fast_image_resize as fir;
use image::{RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Co jest pod znakiem, żeby był czytelny na każdym zdjęciu. Kolor jest przeciwny do znaku: pod jasnym ciemny, pod ciemnym biały.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Back {
    #[default]
    None,
    Shadow,
    Outline,
    Plate,
}

/// Średnia z sąsiadów w poziomie i w pionie, trzy razy, czyli prawie rozmycie Gaussa.
fn blur(px: &mut [f32], w: usize, h: usize, r: usize) {
    let mut line = vec![0.0; w.max(h)];
    let mut pass = |px: &mut [f32], start: usize, step: usize, n: usize| {
        for (i, v) in line[..n].iter_mut().enumerate() {
            *v = px[start + i * step];
        }
        let mut sum: f32 = line[..n.min(r)].iter().sum();
        for i in 0..n {
            sum += line[..n].get(i + r).copied().unwrap_or(0.0);
            if i > r {
                sum -= line[i - r - 1];
            }
            px[start + i * step] = sum.max(0.0) / (2 * r + 1) as f32;
        }
    };
    for _ in 0..3 {
        (0..h).for_each(|y| pass(px, y * w, 1, w));
        (0..w).for_each(|x| pass(px, x, w, h));
    }
}

/// Znak razem z cieniem, obrysem albo tłem. Obraz jest większy od znaku o miejsce na nie.
fn dress(mark: &RgbaImage, back: Back) -> RgbaImage {
    let (w, h) = (mark.width() as f32, mark.height() as f32);
    // napis jest długi i niski, a logo bywa kwadratowe, i na obu obrys ma wyglądać podobnie
    let unit = w.min(h).min(w.max(h) / 4.0).max(8.0);
    let (r, pad) = match back {
        Back::None => return mark.clone(),
        Back::Shadow => (unit * 0.1, unit * 0.32),
        Back::Outline => (unit * 0.03, unit * 0.12),
        Back::Plate => (0.0, unit * 0.4),
    };
    let (r, pad) = ((r.round() as usize).max(1), (pad.ceil() as u32).max(4));
    let (sum, all) = mark.pixels().fold((0.0, 0.0), |(s, n), p| {
        let a = f32::from(p.0[3]);
        (s + a * (0.299 * f32::from(p.0[0]) + 0.587 * f32::from(p.0[1]) + 0.114 * f32::from(p.0[2])), n + a)
    });
    let under: [f32; 3] = if sum > 128.0 * all { [12.0, 13.0, 16.0] } else { [255.0; 3] };
    let (width, height) = (mark.width() + 2 * pad, mark.height() + 2 * pad);
    let of = |x: u32, y: u32| if x >= pad && y >= pad { mark.get_pixel_checked(x - pad, y - pad).map_or([0; 4], |p| p.0) } else { [0; 4] };
    let mut soft: Vec<f32> = Vec::new();
    if back != Back::Plate {
        soft = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| f32::from(of(x, y)[3]) / 255.0).collect();
        blur(&mut soft, width as usize, height as usize, r);
    }
    let round = unit * 0.45;
    let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
    RgbaImage::from_fn(width, height, |x, y| {
        let v = soft.get((y * width + x) as usize).copied().unwrap_or(0.0);
        let b = match back {
            Back::Shadow => (v * 1.8).min(1.0) * 0.85,
            Back::Outline => ((v - 0.04) / 0.16).clamp(0.0, 1.0),
            _ => {
                let (dx, dy) = (((x as f32 + 0.5 - cx).abs() - cx + round).max(0.0), ((y as f32 + 0.5 - cy).abs() - cy + round).max(0.0));
                (round - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) * 0.62
            }
        };
        let m = of(x, y);
        let top = f32::from(m[3]) / 255.0;
        let a = top + b * (1.0 - top);
        let c = |i: usize| if a > 0.0 { ((f32::from(m[i]) * top + under[i] * b * (1.0 - top)) / a).round() as u8 } else { 0 };
        image::Rgba([c(0), c(1), c(2), (a * 255.0).round() as u8])
    })
}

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
    #[serde(default)]
    pub back: Back,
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
        let (w, h) = img.dimensions();
        self.draw_part::<3>(img.as_flat_samples_mut().samples, [0, 0, w, h], [0, 0, w, h], mark)
    }
    /// To samo na wycinku `area` odbitki, na której zdjęcie zajmuje `photo`. `px` to punkty wycinka, po `N` liczb; przezroczystość się nie zmienia.
    pub(crate) fn draw_part<const N: usize>(&self, px: &mut [u8], area: [u32; 4], photo: [u32; 4], mark: &RgbaImage) -> Result<(), String> {
        let [left, top, pw, ph] = photo;
        let [x, y, w, h] = self.place((pw, ph), mark.dimensions());
        let (w, h) = ((w.round() as u32).clamp(1, pw), (h.round() as u32).clamp(1, ph));
        let (x, y) = (left + (x.round() as u32).min(pw - w), top + (y.round() as u32).min(ph - h));
        let [ax, ay, aw, ah] = area;
        let (x0, x1, y0, y1) = (x.max(ax), (x + w).min(ax + aw), y.max(ay), (y + h).min(ay + ah));
        if x0 >= x1 || y0 >= y1 {
            return Ok(());
        }
        let src = fir::images::ImageRef::new(mark.width(), mark.height(), mark.as_raw(), fir::PixelType::U8x4).map_err(|e| e.to_string())?;
        let mut small = fir::images::Image::new(w, h, fir::PixelType::U8x4);
        // przezroczyste punkty nie wnoszą koloru, więc znak nie dostaje ciemnej obwódki
        fir::Resizer::new().resize(&src, &mut small, &fir::ResizeOptions::new()).map_err(|e| e.to_string())?;
        for row in y0..y1 {
            let line = &small.buffer()[((row - y) * w + x0 - x) as usize * 4..][..(x1 - x0) as usize * 4];
            let to = &mut px[((row - ay) as usize * aw as usize + (x0 - ax) as usize) * N..][..(x1 - x0) as usize * N];
            for (p, m) in to.as_chunks_mut::<N>().0.iter_mut().zip(line.as_chunks::<4>().0) {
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
    read: Mutex<HashMap<(String, Back), Arc<RgbaImage>>>,
}

impl Signs {
    pub fn new(store: &store::Store) -> Self {
        Self { shelf: Shelf::new(store.signs_dir(), EXT, "znaku"), read: Mutex::default() }
    }
    pub fn list(&self) -> Vec<String> {
        self.shelf.list()
    }
    /// Plik PNG dla interfejsu, razem z tym, co jest pod znakiem.
    pub fn file(&self, name: &str, back: Back) -> Result<Vec<u8>, String> {
        if back != Back::None {
            let mut out = std::io::Cursor::new(Vec::new());
            self.get(name, back)?.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
            return Ok(out.into_inner());
        }
        std::fs::read(self.shelf.path(name)?).map_err(|e| format!("Nie udało się odczytać znaku: {e}"))
    }
    pub fn get(&self, name: &str, back: Back) -> Result<Arc<RgbaImage>, String> {
        self.shelf.path(name)?;
        let key = (name.to_string(), back);
        if let Some(m) = lock(&self.read).get(&key) {
            return Ok(m.clone());
        }
        let m = Arc::new(if back == Back::None { parse(&self.file(name, back)?)? } else { dress(&*self.get(name, Back::None)?, back) });
        lock(&self.read).insert(key, m.clone());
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
        lock(&self.read).retain(|k, _| k.0 != name);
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
        Sign { name: "logo".into(), x, y, size, power, back: Back::None }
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
        let mark =
            RgbaImage::from_fn(100, 100, |x, y| if (x as f32 - 49.5).hypot(y as f32 - 49.5) < 40.0 { image::Rgba([255; 4]) } else { image::Rgba([0; 4]) });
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
    fn sign_can_stand_out_from_the_photo() {
        for (v, under) in [(255, 13.0), (0, 255.0)] {
            // pasek jak litera w napisie
            let mark = RgbaImage::from_fn(400, 100, |x, _| image::Rgba([v, v, v, if x % 100 < 30 { 255 } else { 0 }]));
            for back in [Back::Shadow, Back::Outline, Back::Plate] {
                let d = dress(&mark, back);
                let pad = (d.width() - 400) / 2;
                assert!(pad >= 4 && d.height() == 100 + 2 * pad, "{back:?}");
                // sam znak zostaje, a tuż obok niego jest kolor przeciwny
                assert_eq!(d.get_pixel(pad + 15, pad + 50).0, [v, v, v, 255], "{back:?}");
                let near = d.get_pixel(pad + 32, pad + 50).0;
                assert!(near[3] > 100 && (f32::from(near[1]) - under).abs() < 2.0, "{back:?} {near:?}");
                // brzeg obrazu nie jest ucięty: cień i obrys kończą się wcześniej, a tło ma zaokrąglone rogi
                assert!(d.get_pixel(0, 0).0[3] < 8 && (back == Back::Plate || d.get_pixel(pad + 15, 0).0[3] < 16), "{back:?} {:?}", d.get_pixel(pad + 15, 0));
            }
            assert_eq!(dress(&mark, Back::None), mark);
        }
        // poprawka zapisana w 0.8.0 nie ma tego pola
        let old: Sign = serde_json::from_str(r#"{"name":"a","x":0,"y":0,"size":0.2,"power":1}"#).unwrap();
        assert_eq!((old.back, serde_json::to_value(Back::Shadow).unwrap()), (Back::None, "shadow".into()));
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
        assert_eq!(
            (all.add("Logo", &png(255, 255)).unwrap(), all.add("Logo", &png(255, 255)).unwrap(), all.add("logo", &png(0, 255)).unwrap()),
            ("Logo".into(), "Logo".into(), "logo (2)".into())
        );
        assert_eq!(all.add("../x", &png(9, 255)).unwrap(), "Znak");
        assert!(all.add("pusty", &png(9, 0)).is_err() && all.add("tekst", b"abc").is_err());
        assert_eq!(all.list(), ["Logo", "logo (2)", "Znak"]);
        assert_eq!((all.get("Logo", Back::None).unwrap().get_pixel(0, 0).0, all.file("logo (2)", Back::None).unwrap()), ([255; 4], png(0, 255)));
        assert!(all.get("../Logo", Back::None).is_err() && all.file("nie ma", Back::Plate).is_err());
        assert!(parse(&all.file("Logo", Back::Plate).unwrap()).unwrap().width() > 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
