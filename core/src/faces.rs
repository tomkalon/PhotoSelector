//! Twarze i oczy. Wszystko liczone na tym komputerze, modele są wbudowane w program.
//!
//! - `face.onnx`: YuNet 2023mar z OpenCV Zoo (MIT, © 2020 Shiqi Yu)
//! - `eye.onnx`: OCEC, wariant S (MIT, © 2025 Katsuya Hyodo)
//! - `mesh.onnx` i `mimic.onnx`: MediaPipe Face Landmarker, punkty twarzy i mimika (Apache-2.0, © Google)
use crate::analyze::{EDGE, Floor, Gray, sharpness_in, shrink_rgb};
use image::RgbImage;
use rayon::prelude::*;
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

fn load(mut bytes: &[u8], shape: &[usize]) -> Result<Plan, String> {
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
    PLANS[usize::from(portrait)].get_or_init(|| load(include_bytes!("../models/face.onnx"), &[1, 3, h, w])).as_ref().map_err(Clone::clone)
}

/// Model oczu lub twarzy, wczytywany przy pierwszym użyciu.
struct Model {
    bytes: &'static [u8],
    shape: &'static [usize],
    plan: OnceLock<Result<Plan, String>>,
}

static EYE: Model = Model { bytes: include_bytes!("../models/eye.onnx"), shape: &[1, 3, 24, 40], plan: OnceLock::new() };
static MESH: Model = Model { bytes: include_bytes!("../models/mesh.onnx"), shape: &[1, 256, 256, 3], plan: OnceLock::new() };
static MIMIC: Model = Model { bytes: include_bytes!("../models/mimic.onnx"), shape: &[1, 146, 2], plan: OnceLock::new() };

fn plan(m: &'static Model) -> Result<&'static Plan, String> {
    m.plan.get_or_init(|| load(m.bytes, m.shape)).as_ref().map_err(Clone::clone)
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
    // naraz, bo wczytanie największego trwa pół sekundy
    [&EYE, &MESH, &MIMIC].into_par_iter().try_for_each(|m| plan(m).map(|_| ()))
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

/// Od tylu podejrzane są wycinki oczu i mimika. Dobrane na zbiorze CEW i na prawdziwych zdjęciach grupowych.
const LIDS: f32 = 0.7;
const BLINK: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    Open,
    Maybe,
    Closed,
}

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

/// `small` jest ustawione prosto, `g` to większy obraz przed obrotem według `o`, a `rgb` to cały plik.
/// Bez `rgb` nie ocenia oczu.
pub fn look(small: &RgbImage, g: &Gray, rgb: Option<&RgbImage>, o: u16, floor: Floor) -> Result<Look, String> {
    let found = detect(small)?;
    let mut l = Look::default();
    let mut sharp = Vec::new();
    for f in main_faces(&found) {
        l.main += 1;
        sharp.extend(face_sharpness(g, &f.unturned(o), floor));
        l.closed += u32::from(shut(rgb, f, o)?);
    }
    l.found = found;
    l.sharp = (!sharp.is_empty()).then(|| sharp.iter().sum::<f32>() / sharp.len() as f32);
    Ok(l)
}

fn shut(rgb: Option<&RgbImage>, f: &Face, o: u16) -> Result<bool, String> {
    rgb.and_then(|v| Gaze::new(v, f, o)).map_or(Ok(false), |g| g.closed())
}

/// Ile głównych osób ma zamknięte oczy. Tak samo liczy [`look`].
pub fn closed(small: &RgbImage, rgb: &RgbImage, o: u16) -> Result<u32, String> {
    main_faces(&detect(small)?).iter().try_fold(0, |n, f| Ok(n + u32::from(shut(Some(rgb), f, o)?)))
}

/// Punkty twarzy, z których `mimic.onnx` czyta mimikę, po kolei jak w `face_blendshapes_graph.cc` z MediaPipe.
const POINTS: [usize; 146] = [
    0, 1, 4, 5, 6, 7, 8, 10, 13, 14, 17, 21, 33, 37, 39, 40, 46, 52, 53, 54, 55, 58, 61, 63, 65, 66, 67, 70, 78, 80, 81, 82, 84, 87, 88, 91, 93, 95, 103, 105,
    107, 109, 127, 132, 133, 136, 144, 145, 146, 148, 149, 150, 152, 153, 154, 155, 157, 158, 159, 160, 161, 162, 163, 168, 172, 173, 176, 178, 181, 185, 191,
    195, 197, 234, 246, 249, 251, 263, 267, 269, 270, 276, 282, 283, 284, 285, 288, 291, 293, 295, 296, 297, 300, 308, 310, 311, 312, 314, 317, 318, 321, 323,
    324, 332, 334, 336, 338, 356, 361, 362, 365, 373, 374, 375, 377, 378, 379, 380, 381, 382, 384, 385, 386, 387, 388, 389, 390, 397, 398, 400, 402, 405, 409,
    415, 454, 466, 468, 469, 470, 471, 472, 473, 474, 475, 476, 477,
];

/// Kwadrat lub prostokąt wycięty z pliku o orientacji `o`: ustawiony prosto, obrócony razem z głową
/// i zmniejszony do `w` × `h`. Środek i szerokość są w punktach zdjęcia ustawionego prosto, a kolory 0–1.
fn patch(rgb: &RgbImage, o: u16, mid: (f32, f32), dir: (f32, f32), wide: f32, (w, h): (usize, usize)) -> Vec<[f32; 3]> {
    let (fw, fh) = (rgb.width() as f32, rgb.height() as f32);
    let (uw, uh) = if o >= 5 { (fh, fw) } else { (fw, fh) };
    let file = |x: f32, y: f32| {
        let (u, v) = unturn(o, (x / uw, y / uh));
        (u * fw - 0.5, v * fh - 0.5)
    };
    let step = wide / w as f32;
    // przejście z punktów wycinka do pliku jest liniowe, więc wystarczą początek i dwa kroki
    let start = file(mid.0, mid.1);
    let (right, down) = (file(mid.0 + dir.0 * step, mid.1 + dir.1 * step), file(mid.0 - dir.1 * step, mid.1 + dir.0 * step));
    let (right, down) = ((right.0 - start.0, right.1 - start.1), (down.0 - start.0, down.1 - start.1));
    let (cols, raw) = (rgb.width() as usize, rgb.as_raw().as_chunks::<3>().0);
    let n = (step.ceil() as usize).clamp(2, 6);
    let part = 1.0 / (n * n) as f32 / 255.0;
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0; 3];
            for k in 0..n * n {
                let u = x as f32 + ((k % n) as f32 + 0.5) / n as f32 - w as f32 / 2.0;
                let v = y as f32 + ((k / n) as f32 + 0.5) / n as f32 - h as f32 / 2.0;
                // poza zdjęciem powtarza się jego brzeg
                let px = (start.0 + u * right.0 + v * down.0).clamp(0.0, fw - 1.0);
                let py = (start.1 + u * right.1 + v * down.1).clamp(0.0, fh - 1.0);
                let (x0, y0, fx, fy) = (px as usize, py as usize, px.fract(), py.fract());
                let (x1, y1) = ((x0 + 1).min(cols - 1), (y0 + 1).min(rgb.height() as usize - 1));
                let (a, b, c, d) = (raw[y0 * cols + x0], raw[y0 * cols + x1], raw[y1 * cols + x0], raw[y1 * cols + x1]);
                for i in 0..3 {
                    let top = f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx;
                    let low = f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx;
                    sum[i] += (top * (1.0 - fy) + low * fy) * part;
                }
            }
            out.push(sum);
        }
    }
    out
}

fn run(plan: &Plan, shape: &[usize], px: &[f32], len: usize) -> Result<Vec<f32>, String> {
    let t = Tensor::from_shape(shape, px).map_err(|e| e.to_string())?;
    let out = plan.run(tvec!(t.into())).map_err(|e| e.to_string())?;
    let out = out.iter().find(|t| t.len() == len).ok_or("model: brak wyjścia")?;
    out.to_plain_array_view::<f32>().map(|v| v.iter().copied().collect()).map_err(|e| e.to_string())
}

/// Twarz do oceny oczu, w punktach zdjęcia ustawionego prosto.
pub struct Gaze<'a> {
    rgb: &'a RgbImage,
    o: u16,
    eyes: [(f32, f32); 2],
    gap: f32,
    dir: (f32, f32),
    mid: (f32, f32),
    side: f32,
}

impl<'a> Gaze<'a> {
    /// `rgb` to cały plik przed obrotem według `o`, a `f` leży na zdjęciu ustawionym prosto.
    /// `None`, gdy oczy są za małe albo poza kadrem: tam każdy model tylko zgaduje.
    pub fn new(rgb: &'a RgbImage, f: &Face, o: u16) -> Option<Self> {
        let (w, h) = (rgb.width() as f32, rgb.height() as f32);
        let (w, h) = if o >= 5 { (h, w) } else { (w, h) };
        let eyes = f.eyes.map(|e| (e.0 * w, e.1 * h));
        let [a, b] = eyes;
        let gap = (b.0 - a.0).hypot(b.1 - a.1);
        let inside = |p: (f32, f32)| p.0 > gap * 0.2 && p.1 > gap * 0.2 && p.0 < w - gap * 0.2 && p.1 < h - gap * 0.2;
        let measured = gap * (EDGE as f32 / w.max(h)).min(1.0);
        (measured >= 28.0 && inside(a) && inside(b)).then(|| Self {
            rgb,
            o,
            eyes,
            gap,
            dir: ((b.0 - a.0) / gap, (b.1 - a.1) / gap),
            mid: ((f.x + f.w / 2.0) * w, (f.y + f.h / 2.0) * h),
            side: (f.w * w).max(f.h * h),
        })
    }

    /// Na ile zamknięte jest oko bardziej otwarte, z samych wycinków oczu. Szybkie, ale mylą je zmrużone oczy.
    pub fn lids(&self) -> Result<f32, String> {
        let mut least = 1f32;
        for e in self.eyes {
            let p = patch(self.rgb, self.o, e, self.dir, self.gap * 0.55, (40, 24));
            let px: Vec<f32> = (0..3).flat_map(|i| p.iter().map(move |c| c[i])).collect();
            let open = run(plan(&EYE)?, &[1, 3, 24, 40], &px, 1)?;
            least = least.min(1.0 - open.first().copied().unwrap_or(1.0));
        }
        Ok(least)
    }

    /// To samo z mimiki całej twarzy. Pewniejsze, ale ok. 80 ms na twarz.
    pub fn blink(&self) -> Result<f32, String> {
        let px = patch(self.rgb, self.o, self.mid, self.dir, self.side * 1.5, (256, 256));
        let p = run(plan(&MESH)?, &[1, 256, 256, 3], px.as_flattened(), 478 * 3)?;
        let list: Vec<f32> = POINTS.iter().flat_map(|i| [p[i * 3], p[i * 3 + 1]]).collect();
        // 9 i 10 to mrugnięcie lewym i prawym okiem
        run(plan(&MIMIC)?, &[1, 146, 2], &list, 52).map(|v| v[9].min(v[10]))
    }

    /// Zamknięte, gdy zgadzają się oba sposoby. Gdy podejrzewa je sama mimika, to tylko „może”.
    pub fn eyes(&self) -> Result<Eyes, String> {
        Ok(if self.blink()? <= BLINK {
            Eyes::Open
        } else if self.lids()? > LIDS {
            Eyes::Closed
        } else {
            Eyes::Maybe
        })
    }

    /// To samo co [`Eyes::Closed`], ale wolniejszy model dostaje tylko podejrzane twarze.
    pub fn closed(&self) -> Result<bool, String> {
        Ok(self.lids()? > LIDS && self.blink()? > BLINK)
    }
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
    fn a_patch_is_upright_in_every_orientation() {
        // lewy górny róg czerwony, prawy górny zielony, dół ciemny
        let up = RgbImage::from_fn(80, 60, |x, y| {
            image::Rgb(if y >= 30 {
                [20; 3]
            } else if x < 40 {
                [250, 0, 0]
            } else {
                [0, 250, 0]
            })
        });
        let (mid, straight) = ((40.0, 30.0), (1.0, 0.0));
        let want = patch(&up, 1, mid, straight, 40.0, (4, 4));
        assert!(want[0][0] > 0.9 && want[3][1] > 0.9 && want[12][0] < 0.1);
        for o in 1..=8 {
            // plik, który po obrocie według `o` daje `up`
            let back = [0, 1, 2, 3, 4, 5, 8, 7, 6][usize::from(o)];
            let file = turn(DynamicImage::from(up.clone()), back).into_rgb8();
            let got = patch(&file, o, mid, straight, 40.0, (4, 4));
            assert!(want.iter().flatten().zip(got.iter().flatten()).all(|(a, b)| (a - b).abs() < 0.02), "orientacja {o}");
        }
        // przechylona głowa: „w prawo” idzie wtedy w dół zdjęcia
        let tilted = patch(&up, 1, mid, (0.0, 1.0), 40.0, (4, 4));
        assert!(tilted[0][1] > 0.9 && tilted[12][0] > 0.9 && tilted[3][0] < 0.1);
    }

    #[test]
    fn models_load_and_empty_image_has_no_faces() {
        for (w, h) in [(960, 640), (300, 900), (40, 30)] {
            assert_eq!(detect(&RgbImage::from_pixel(w, h, image::Rgb([90, 90, 90]))).unwrap(), vec![]);
        }
        let f = Face { x: 0.25, y: 0.25, w: 0.5, h: 0.5, eyes: [(0.4, 0.45), (0.6, 0.45)], score: 1.0 };
        let grey = RgbImage::from_pixel(400, 400, image::Rgb([128; 3]));
        let gaze = Gaze::new(&grey, &f, 1).unwrap();
        assert!([gaze.lids().unwrap(), gaze.blink().unwrap()].iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(Gaze::new(&grey, &Face { eyes: [(0.4, 0.45), (0.45, 0.45)], ..f.clone() }, 1).is_none(), "za małe");
        assert!(Gaze::new(&grey, &Face { eyes: [(0.01, 0.45), (0.3, 0.45)], ..f }, 1).is_none(), "poza kadrem");
        assert_eq!(main_faces(&[]).len(), 0);
    }
}
