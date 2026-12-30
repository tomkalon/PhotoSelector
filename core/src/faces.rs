//! Twarze i oczy. Wszystko liczone na tym komputerze, modele są wbudowane w program.
//!
//! - `face.onnx`: YuNet 2023mar z OpenCV Zoo (MIT, © 2020 Shiqi Yu)
//! - `eye.onnx`: open-closed-eye-0001 z Open Model Zoo (Apache-2.0, © Intel)
use crate::analyze::{Floor, Gray, sharpness_in, shrink_rgb};
use image::RgbImage;
use std::sync::{Arc, OnceLock};
use tract_onnx::prelude::*;

type Plan = Arc<TypedRunnableModel>;

/// Obraz, na którym szukamy twarzy. Mniejszych niż ok. 1% szerokości kadru i tak nie dałoby się ocenić.
const LONG: usize = 960;
const SHORT: usize = 640;
const MIN_SCORE: f32 = 0.7;

/// Położenia są ułamkami szerokości i wysokości zdjęcia.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub eyes: [(f32, f32); 2],
    pub score: f32,
}

fn load(mut bytes: &[u8], shape: [usize; 4]) -> Result<Plan, String> {
    // model zapisano z opisem kształtów dla 640 × 640, a sieć przyjmuje dowolny rozmiar podzielny przez 32
    tract_onnx::onnx()
        .with_ignore_output_shapes(true)
        .with_ignore_value_info(true)
        .model_for_read(&mut bytes)
        .and_then(|m| m.with_input_fact(0, f32::fact(shape).into()))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("model: {e}"))
}

/// Osobny plan na zdjęcia poziome i pionowe: jeden kwadratowy liczyłby puste pola.
fn face_plan(portrait: bool) -> Result<&'static Plan, String> {
    static PLANS: [OnceLock<Result<Plan, String>>; 2] = [const { OnceLock::new() }; 2];
    let (h, w) = if portrait { (LONG, SHORT) } else { (SHORT, LONG) };
    PLANS[usize::from(portrait)].get_or_init(|| load(include_bytes!("../models/face.onnx"), [1, 3, h, w])).as_ref().map_err(Clone::clone)
}

fn eye_plan() -> Result<&'static Plan, String> {
    static PLAN: OnceLock<Result<Plan, String>> = OnceLock::new();
    PLAN.get_or_init(|| load(include_bytes!("../models/eye.onnx"), [1, 3, 32, 32])).as_ref().map_err(Clone::clone)
}

/// Rozmiar, do którego trzeba zmniejszyć zdjęcie przed [`detect`].
pub fn input_size(w: u32, h: u32) -> (u32, u32) {
    let (bw, bh) = if h > w { (SHORT, LONG) } else { (LONG, SHORT) };
    let k = (bw as f32 / w as f32).min(bh as f32 / h as f32).min(1.0);
    (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1))
}

/// Twarze na zdjęciu ustawionym prosto, od największej.
pub fn detect(img: &RgbImage) -> Result<Vec<Face>, String> {
    let (iw, ih) = input_size(img.width(), img.height());
    let small;
    let img = if (iw, ih) == img.dimensions() {
        img
    } else {
        small = shrink_rgb(img, iw, ih);
        &small
    };
    let portrait = ih > iw;
    let (w, h) = if portrait { (SHORT, LONG) } else { (LONG, SHORT) };
    let mut input = vec![0f32; 3 * w * h];
    for (x, y, p) in img.enumerate_pixels() {
        let i = y as usize * w + x as usize;
        // model oczekuje kolejności BGR w skali 0–255
        for c in 0..3 {
            input[c * w * h + i] = f32::from(p.0[2 - c]);
        }
    }
    let input = Tensor::from_shape(&[1, 3, h, w], &input).map_err(|e| e.to_string())?;
    let out = face_plan(portrait)?.run(tvec!(input.into())).map_err(|e| e.to_string())?;
    let get = |i: usize| {
        out.get(i)
            .ok_or("model: brak wyjścia".to_string())
            .and_then(|t| t.to_plain_array_view::<f32>().map_err(|e| e.to_string()))
            .map(|v| v.iter().copied().collect::<Vec<f32>>())
    };
    let mut found = Vec::new();
    for (k, stride) in [8usize, 16, 32].into_iter().enumerate() {
        let (cls, obj, bbox, kps) = (get(k)?, get(k + 3)?, get(k + 6)?, get(k + 9)?);
        let cols = w / stride;
        if cls.len() != cols * (h / stride) || obj.len() != cls.len() || bbox.len() != cls.len() * 4 || kps.len() != cls.len() * 10 {
            return Err("model: nieoczekiwany kształt wyniku".into());
        }
        let s = stride as f32;
        for i in 0..cls.len() {
            let score = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt();
            if score < MIN_SCORE {
                continue;
            }
            let (c, r) = ((i % cols) as f32, (i / cols) as f32);
            let b = &bbox[i * 4..][..4];
            let (fw, fh) = (b[2].exp() * s, b[3].exp() * s);
            let (x, y) = ((c + b[0]) * s - fw / 2.0, (r + b[1]) * s - fh / 2.0);
            let (sx, sy) = (1.0 / iw as f32, 1.0 / ih as f32);
            let eye = |j: usize| ((kps[i * 10 + j * 2] + c) * s * sx, (kps[i * 10 + j * 2 + 1] + r) * s * sy);
            let f = Face { x: x * sx, y: y * sy, w: fw * sx, h: fh * sy, eyes: [eye(0), eye(1)], score };
            if [f.x, f.y, f.w, f.h].iter().all(|v| v.is_finite()) {
                found.push(f);
            }
        }
    }
    Ok(unique(found))
}

/// Czy modele działają na tym komputerze.
pub fn check() -> Result<(), String> {
    detect(&RgbImage::new(LONG as u32, SHORT as u32))?;
    eye_plan().map(|_| ())
}

/// Zostawia najpewniejsze z nakładających się wykryć.
fn unique(mut f: Vec<Face>) -> Vec<Face> {
    f.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut out: Vec<Face> = Vec::new();
    for a in f {
        let overlap = |b: &Face| {
            let w = ((a.x + a.w).min(b.x + b.w) - a.x.max(b.x)).max(0.0);
            let h = ((a.y + a.h).min(b.y + b.h) - a.y.max(b.y)).max(0.0);
            w * h / (a.w * a.h + b.w * b.h - w * h).max(1e-9)
        };
        if out.iter().all(|b| overlap(b) < 0.3) {
            out.push(a);
        }
    }
    out.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    out
}

/// Twarze głównych osób: przypadkowi ludzie w tle są zwykle dużo mniejsi. Lista musi być od największej.
pub fn main_faces(f: &[Face]) -> &[Face] {
    let area = |f: &Face| f.w * f.h;
    let n = f.iter().take(12).take_while(|x| area(x) >= 0.4 * area(&f[0])).count();
    &f[..n]
}

/// Ostrość środka twarzy: oczy, brwi i usta, bez włosów i tła.
pub fn face_sharpness(g: &Gray, f: &Face, floor: Floor) -> Option<f32> {
    let at = |v: f32, n: usize| (v * n as f32).clamp(0.0, n as f32) as usize;
    let (x0, x1) = (at(f.x + 0.08 * f.w, g.w), at(f.x + 0.92 * f.w, g.w));
    let (y0, y1) = (at(f.y + 0.15 * f.h, g.h), at(f.y + 0.95 * f.h, g.h));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let px = (y0..y1).flat_map(|y| &g.px[y * g.w + x0..y * g.w + x1]).copied().collect();
    sharpness_in(&Gray { w: x1 - x0, h: y1 - y0, px }, floor)
}

/// Punkt zdjęcia ustawionego prosto → punkt pliku o orientacji EXIF `o`.
fn unturn(o: u16, (u, v): (f32, f32)) -> (f32, f32) {
    match o {
        2 => (1.0 - u, v),
        3 => (1.0 - u, 1.0 - v),
        4 => (u, 1.0 - v),
        5 => (v, u),
        6 => (v, 1.0 - u),
        7 => (1.0 - v, 1.0 - u),
        8 => (1.0 - v, u),
        _ => (u, v),
    }
}

impl Face {
    /// Położenie w pikselach pliku, który nie został jeszcze obrócony według EXIF.
    pub fn unturned(&self, o: u16) -> Self {
        let (a, b) = (unturn(o, (self.x, self.y)), unturn(o, (self.x + self.w, self.y + self.h)));
        Self { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs(), eyes: self.eyes.map(|e| unturn(o, e)), score: self.score }
    }
}

/// Od tylu oczy uznajemy za zamknięte, a od [`MAYBE`] tylko za podejrzane.
pub const CLOSED: f32 = 0.8;
pub const MAYBE: f32 = 0.5;

/// Podsumowanie głównych twarzy na zdjęciu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub main: u32,
    /// Średnia ostrość głównych twarzy.
    pub sharp: Option<f32>,
    /// Twarze, na których oboje oczu wygląda na zamknięte. Wzrok skierowany w dół daje to samo.
    pub closed: u32,
    /// Wszystkie znalezione twarze, od największej, na zdjęciu ustawionym prosto.
    pub found: Vec<Face>,
}

/// `small` jest ustawione prosto, `g` to większy obraz przed obrotem według `o`.
pub fn look(small: &RgbImage, g: &Gray, o: u16, floor: Floor) -> Result<Look, String> {
    let found = detect(small)?;
    let mut l = Look::default();
    let mut sharp = Vec::new();
    for f in main_faces(&found) {
        let f = f.unturned(o);
        l.main += 1;
        sharp.extend(face_sharpness(g, &f, floor));
        l.closed += u32::from(closed_eyes(g, &f, o)?.is_some_and(|e| e[0].min(e[1]) > CLOSED));
    }
    l.found = found;
    l.sharp = (!sharp.is_empty()).then(|| sharp.iter().sum::<f32>() / sharp.len() as f32);
    Ok(l)
}

/// Prawdopodobieństwo, że oko jest zamknięte, dla obu oczu. `None`, gdy twarz jest za mała.
/// `f` i `g` są w układzie pliku o orientacji `o`.
pub fn closed_eyes(g: &Gray, f: &Face, o: u16) -> Result<Option<[f32; 2]>, String> {
    let at = |e: (f32, f32)| (e.0 * g.w as f32, e.1 * g.h as f32);
    let (a, b) = (at(f.eyes[0]), at(f.eyes[1]));
    let d = (a.0 - b.0).hypot(a.1 - b.1);
    if d < 28.0 {
        return Ok(None);
    }
    let mut r = [0.0; 2];
    for (r, e) in r.iter_mut().zip([a, b]) {
        let side = d * 0.8;
        let (x0, y0) = (e.0 - side / 2.0, e.1 - side / 2.0);
        if x0 < 0.0 || y0 < 0.0 || x0 + side >= g.w as f32 || y0 + side >= g.h as f32 {
            return Ok(None);
        }
        let mut patch = [0f32; 32 * 32];
        for y in 0..32 {
            for x in 0..32 {
                // średnia z pola, żeby duże oko nie traciło szczegółów przypadkowo
                let k = side / 32.0;
                let (ax, bx) = ((x0 + x as f32 * k) as usize, (x0 + (x + 1) as f32 * k) as usize);
                let (ay, by) = ((y0 + y as f32 * k) as usize, (y0 + (y + 1) as f32 * k) as usize);
                let (bx, by) = (bx.max(ax + 1).min(g.w), by.max(ay + 1).min(g.h));
                let s: f32 = (ay..by).map(|y| g.px[y * g.w + ax..y * g.w + bx].iter().sum::<f32>()).sum();
                patch[y * 32 + x] = (s / ((bx - ax) * (by - ay)) as f32 * 255.0 - 127.0) / 255.0;
            }
        }
        // model zna tylko oczy ustawione prosto
        let mut px = vec![0f32; 3 * 32 * 32];
        for i in 0..1024 {
            let (x, y) = unturn(o, (((i % 32) as f32 + 0.5) / 32.0, ((i / 32) as f32 + 0.5) / 32.0));
            let v = patch[(y * 32.0) as usize * 32 + (x * 32.0) as usize];
            (0..3).for_each(|c| px[c * 1024 + i] = v);
        }
        let t = Tensor::from_shape(&[1, 3, 32, 32], &px).map_err(|e| e.to_string())?;
        let out = eye_plan()?.run(tvec!(t.into())).map_err(|e| e.to_string())?;
        let v: Vec<f32> = out[0].to_plain_array_view::<f32>().map_err(|e| e.to_string())?.iter().copied().collect();
        // Opis w Open Model Zoo podaje kolejność [open, closed], ale jest odwrotnie:
        // sprawdzone na 140 twarzach arkuszem z `examples/faces.rs`.
        *r = v.first().copied().unwrap_or(0.0);
    }
    Ok(Some(r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::turn;
    use image::{DynamicImage, GrayImage, Luma};

    #[test]
    fn unturn_agrees_with_image_rotation() {
        // jeden jasny piksel musi trafić w to samo miejsce, które wskazuje `unturn`
        let mut raw = GrayImage::new(8, 4);
        raw.put_pixel(6, 1, Luma([255]));
        for o in 1..=8 {
            let up = turn(DynamicImage::from(raw.clone()), o).into_luma8();
            let (x, y, _) = up.enumerate_pixels().find(|p| p.2.0[0] == 255).unwrap();
            let (u, v) = ((x as f32 + 0.5) / up.width() as f32, (y as f32 + 0.5) / up.height() as f32);
            let (a, b) = unturn(o, (u, v));
            assert_eq!(((a * 8.0) as u32, (b * 4.0) as u32), (6, 1), "orientacja {o}");
        }
    }

    #[test]
    fn models_load_and_empty_image_has_no_faces() {
        for (w, h) in [(960, 640), (300, 900), (40, 30)] {
            assert_eq!(detect(&RgbImage::from_pixel(w, h, image::Rgb([90, 90, 90]))).unwrap(), vec![]);
        }
        let g = Gray { w: 400, h: 400, px: vec![0.5; 160_000] };
        let f = Face { x: 0.25, y: 0.25, w: 0.5, h: 0.5, eyes: [(0.4, 0.45), (0.6, 0.45)], score: 1.0 };
        let e = closed_eyes(&g, &f, 1).unwrap().unwrap();
        assert!(e.iter().all(|v| (0.0..=1.0).contains(v)));
        assert_eq!(main_faces(&[]).len(), 0);
    }
}
