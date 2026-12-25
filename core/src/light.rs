//! Korekta światła: ekspozycja, światła i cienie, połączone tak, żeby nie robić nowych przepaleń. Nakłada też kolor.
//!
//! Wzmocnienie punktu zależy od jasności jego okolicy, a nie samego punktu, więc szczegóły zachowują kontrast.
//! Okolicę liczy szybki filtr prowadzony (He i Sun, „Fast Guided Filter”), który nie przechodzi przez krawędzie.
use crate::analyze::{self, shrink_rgb, shrink_rgb_fast};
use crate::color::{Baked, Grade};
use crate::crop;
use crate::faces::{self, Face, main_faces};
use crate::meta;
use crate::scan::FileRef;
use crate::trashing;
use image::RgbImage;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Ekspozycja w EV (−2..2), pozostałe od −1 do 1. Same zera nie zmieniają ani jednego piksela.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Light {
    pub exposure: f32,
    pub highlights: f32,
    pub shadows: f32,
}

impl Light {
    pub fn valid(&self) -> bool {
        self.exposure.abs() <= 2.0 && [self.highlights, self.shadows].iter().all(|v| v.abs() <= 1.0)
    }
}

/// Co zrobić ze światłami albo cieniami, gdy zmienia się ekspozycja.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    /// Zmieniają się razem z resztą.
    #[default]
    Plain,
    /// Zostają tak jasne, jak były.
    Keep,
    /// Program sam chroni światła i wydobywa cienie.
    Auto,
    Own(f32),
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Tones {
    pub highlights: Tone,
    pub shadows: Tone,
}

pub(crate) fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
pub(crate) fn encoded(x: f32) -> f32 {
    if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}
pub(crate) fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Jasność punktu 0..1 w skali zbliżonej do tego, jak widzi oko.
pub(crate) fn luma(p: &[u8]) -> f32 {
    (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0
}

/// Zmiana w EV dla okolicy o jasności `v`. Jaśniejsze zawsze zostaje jaśniejsze.
fn change(l: &Light, v: f32) -> f32 {
    let x = linear(v.clamp(0.002, 1.0));
    let g = l.exposure.exp2();
    // ciemne i średnie tony zmieniają się o pełną ekspozycję, a biel zostaje bielą
    let y = g * x / (1.0 + (g * g - 1.0) * x * x).sqrt();
    // przy przyciemnianiu liczy się jasność sprzed zmiany, inaczej średnie tony stałyby się cieniami
    let v = encoded(y).max(v);
    let dark = (1.0 - step(0.0, 0.55, v)) * (0.5 + 0.5 * step(0.0, 0.12, v));
    // sama biel schodzi słabiej, bo nie ma w niej szczegółów, a szare niebo wygląda źle
    let light = step(0.45, 0.95, v) * if l.highlights < 0.0 { 1.0 - 0.6 * step(0.9, 1.0, v) } else { 1.0 };
    (y / x).log2() + 1.6 * l.shadows * dark + l.highlights * light
}
/// Jasność po korekcie, dla okolicy bez szczegółów.
fn after(l: &Light, v: f32) -> f32 {
    encoded((linear(v.max(0.002)) * change(l, v).exp2()).min(1.0))
}

/// To, co program wie o świetle na zdjęciu.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// Ciemne, średnie i jasne partie. Gdy są twarze, średnie to ich jasność.
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub faces: usize,
    /// Szum w poziomach JPG, jak w ocenie.
    pub noise: f32,
}

impl Scene {
    pub fn new(img: &RgbImage, noise: Option<f32>) -> Self {
        let (w, h) = faces::input_size(img.width(), img.height());
        let small = shrink_rgb(img, w, h);
        Self::with(&small, &faces::detect(&small).unwrap_or_default(), noise)
    }

    pub(crate) fn with(small: &RgbImage, found: &[Face], noise: Option<f32>) -> Self {
        let (w, h) = (small.width() as f32, small.height() as f32);
        let pick = |v: &mut Vec<f32>, q: f32| {
            let i = ((v.len() - 1) as f32 * q) as usize;
            *v.select_nth_unstable_by(i, f32::total_cmp).1
        };
        let mut all: Vec<f32> = small.pixels().map(|p| luma(&p.0)).collect();
        if all.is_empty() {
            all.push(0.5);
        }
        let main = main_faces(found);
        // środek twarzy, bez włosów i tła; większe twarze ważą więcej
        let mut skin: Vec<f32> = main.iter().flat_map(|f| {
            let (cx, cy) = ((f.x + f.w / 2.0) * w, (f.y + f.h * 0.55) * h);
            let (rx, ry) = ((f.w * 0.32 * w).max(1.0), (f.h * 0.32 * h).max(1.0));
            let area = move |c: f32, r: f32, max: f32| (c - r).max(0.0) as u32..((c + r).min(max).max(0.0) as u32);
            area(cy, ry, h).flat_map(move |y| area(cx, rx, w).map(move |x| (x, y)))
                .filter(move |(x, y)| ((*x as f32 - cx) / rx).powi(2) + ((*y as f32 - cy) / ry).powi(2) <= 1.0)
                .map(|(x, y)| luma(&small.get_pixel(x, y).0))
        }).collect();
        let faces = if skin.len() < 30 { 0 } else { main.len() };
        let mid = if faces > 0 { pick(&mut skin, 0.5) } else { pick(&mut all, 0.5) };
        Self { low: pick(&mut all, 0.08), mid, high: pick(&mut all, 0.95), faces, noise: noise.unwrap_or(2.0) }
    }

    /// Ile EV brakuje (albo jest za dużo) głównemu tematowi. Zero, gdy zdjęcie jest dobrze naświetlone.
    pub fn need(&self) -> f32 {
        let (dark, bright) = if self.faces > 0 { (0.46, 0.70) } else { (0.38, 0.64) };
        let far = |to: f32, from: f32| (linear(to) / linear(from.max(0.02))).log2();
        let mut ev = far(self.mid.clamp(dark, bright), self.mid);
        // nic na zdjęciu nie jest jasne, więc zostało nieużyte miejsce do bieli
        if self.high < 0.75 && self.mid < 0.5 {
            ev = ev.max(0.5 * far(0.75, self.high));
        }
        if ev.abs() < 0.12 { 0.0 } else { ev }
    }

    /// O ile EV program zmieniłby ekspozycję sam. Bez twarzy ostrożniej, bo ciemne zdjęcie bywa zamierzone.
    pub fn wanted(&self) -> f32 {
        self.need().clamp(-1.0, if self.faces > 0 { 1.3 } else { 0.8 })
    }

    /// Zamienia jedną decyzję, ekspozycję `t` w EV, na komplet ustawień.
    pub fn link(&self, t: f32, tones: Tones) -> Light {
        let own = |tone: Tone| if let Tone::Own(v) = tone { v } else { 0.0 };
        let mut l = Light { exposure: t, highlights: own(tones.highlights), shadows: own(tones.shadows) };
        let ev = |l: &Light, v: f32| (linear(after(l, v)) / linear(v.max(0.002))).log2();
        // wartość z przedziału, przy której rosnąca funkcja osiąga zero, albo najbliższy koniec
        let solve = |mut a: f32, mut b: f32, f: &dyn Fn(f32) -> f32| {
            for _ in 0..16 {
                let m = (a + b) / 2.0;
                if f(m) < 0.0 { a = m } else { b = m }
            }
            (a + b) / 2.0
        };
        // „Zostaw”: na zdjęciu bez prawdziwych świateł albo cieni nie blokujemy średnich tonów
        let (low, high) = (self.low.clamp(0.04, 0.2), self.high.clamp(0.8, 0.98));
        // „Auto”: w zaszumionym zdjęciu mocno podniesione cienie pokazują głównie szum
        let clean = (1.0 - (self.noise - 3.0) / 8.0).clamp(0.3, 1.0);
        // bardzo ciemne cienie i światła bliskie bieli poprawia też bez zmiany ekspozycji
        let (lift, calm) = (0.35 * clean * step(0.12, 0.03, self.low), 0.3 * step(0.82, 0.97, self.high));
        // mała poprawka nie może wypłaszczyć całej czerni; resztę bierze ekspozycja
        let most = clean.min(0.1 + 0.5 * t.abs()).max(lift);
        let open = t > 0.0 && matches!(tones.shadows, Tone::Auto);
        if open {
            // im więcej jasnych partii, tym większą część rozjaśnienia przejmują cienie
            l.exposure = t * (1.0 - 0.6 * step(0.7, 0.97, self.high));
        }
        for _ in 0..6 {
            match tones.highlights {
                Tone::Keep if t != 0.0 => l.highlights = solve(-1.0, 1.0, &|v| ev(&Light { highlights: v, ..l }, high)),
                Tone::Auto => {
                    // hamujemy dopiero blisko bieli, a zdjęcie jasne w całości rozjaśniamy równo
                    let hold = (0.85 * step(0.65, 0.95, self.high)).min((self.high - self.mid) / 0.3).max(0.0);
                    let want = if t > 0.0 { t * (1.0 - hold) } else { t };
                    l.highlights = solve(-0.8, 0.0, &|v| ev(&Light { highlights: v, ..l }, self.high) - want + calm);
                }
                _ => {}
            }
            match tones.shadows {
                Tone::Keep if t != 0.0 => l.shadows = solve(-1.0, 1.0, &|v| ev(&Light { shadows: v, ..l }, low)),
                Tone::Auto if t == 0.0 => l.shadows = lift,
                Tone::Auto => {
                    // rozjaśnianie: cienie pomagają tematowi dojść do celu; przyciemnianie: trzymają czerń
                    let (at, want) = if t > 0.0 { (self.mid, t) } else { (self.low, 0.4 * t) };
                    l.shadows = solve(0.0, most, &|v| ev(&Light { shadows: v, ..l }, at) - want).max(lift);
                }
                _ => {}
            }
            if open && ev(&l, self.mid) < t - 0.02 {
                l.exposure = solve(0.0, 1.3 * t, &|v| ev(&Light { exposure: v, ..l }, self.mid) - t);
            }
        }
        let round = |v: f32| (v * 100.0).round() / 100.0 + 0.0;
        Light { exposure: round(l.exposure), highlights: round(l.highlights), shadows: round(l.shadows) }
    }
}

/// Mała mapa współczynników: jasność okolicy = a · jasność punktu + b. Zależy tylko od zdjęcia, a nie od ustawień.
pub struct Around {
    w: usize,
    h: usize,
    ab: Vec<[f32; 2]>,
}

impl Around {
    pub fn new(img: &RgbImage) -> Self {
        // stały rozmiar mapy, żeby podgląd i pełne zdjęcie dały to samo
        let k = (640.0 / img.width().max(img.height()) as f32).min(1.0);
        let (w, h) = (((img.width() as f32 * k).round() as u32).max(1), ((img.height() as f32 * k).round() as u32).max(1));
        let v: Vec<f32> = shrink_rgb_fast(img, w, h).pixels().map(|p| luma(&p.0)).collect();
        let (w, h) = (w as usize, h as usize);
        let r = (w.max(h) / 24).max(1);
        let sq: Vec<f32> = v.iter().map(|v| v * v).collect();
        let (mean, sq) = rayon::join(|| blur(&v, w, h, r), || blur(&sq, w, h, r));
        let a: Vec<f32> = mean.iter().zip(&sq).map(|(m, s)| { let var = (s - m * m).max(0.0); var / (var + 0.012) }).collect();
        let b: Vec<f32> = mean.iter().zip(&a).map(|(m, a)| m * (1.0 - a)).collect();
        let (a, b) = rayon::join(|| blur(&a, w, h, r), || blur(&b, w, h, r));
        Self { w, h, ab: a.into_iter().zip(b).map(|(a, b)| [a, b]).collect() }
    }
}

/// Średnia z kwadratu o boku 2r+1, przy brzegu z tego, co jest.
fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let (mut t, mut o) = (vec![0.0; v.len()], vec![0.0; v.len()]);
    for (src, out) in v.chunks_exact(w).zip(t.chunks_exact_mut(w)) {
        let mut sum: f64 = src[..r.min(w)].iter().map(|v| f64::from(*v)).sum();
        for (i, o) in out.iter_mut().enumerate() {
            if i + r < w { sum += f64::from(src[i + r]); }
            if i > r { sum -= f64::from(src[i - r - 1]); }
            *o = (sum / ((i + r).min(w - 1) + 1 - i.saturating_sub(r)) as f64) as f32;
        }
    }
    // w pionie też idziemy wierszami, z osobną sumą dla każdej kolumny: tak leżą dane w pamięci
    let mut sum = vec![0.0f64; w];
    let row = |y: usize| &t[y * w..][..w];
    let add = |sum: &mut [f64], y: usize, k: f64| sum.iter_mut().zip(row(y)).for_each(|(s, v)| *s += k * f64::from(*v));
    (0..r.min(h)).for_each(|y| add(&mut sum, y, 1.0));
    for (y, out) in o.chunks_exact_mut(w).enumerate() {
        if y + r < h { add(&mut sum, y + r, 1.0); }
        if y > r { add(&mut sum, y - r - 1, -1.0); }
        let n = 1.0 / ((y + r).min(h - 1) + 1 - y.saturating_sub(r)) as f64;
        out.iter_mut().zip(&sum).for_each(|(o, s)| *o = (s * n) as f32);
    }
    o
}

struct Tables {
    linear: [f32; 256],
    /// Z jasności fizycznej 0..1 na poziom JPG.
    level: Vec<u8>,
    /// Z jasności fizycznej i z poziomu JPG na położenie w tablicy kolorów.
    place: Vec<f32>,
    byte: [f32; 256],
}
fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        linear: std::array::from_fn(|i| linear(i as f32 / 255.0)),
        level: (0..=65_535).map(|i| (encoded(i as f32 / 65_535.0) * 255.0 + 0.5) as u8).collect(),
        place: (0..=65_535).map(|i| encoded(i as f32 / 65_535.0).min(1.0) * Baked::TOP).collect(),
        byte: std::array::from_fn(|i| i as f32 / 255.0 * Baked::TOP),
    })
}

/// Ile razy zmienia się jasność punktu `p`, gdy różnica od okolicy rośnie (`c` > 0) albo maleje. Czerń i biel zostają na miejscu,
/// a duże różnice zmieniają się coraz słabiej, więc cienka gałąź na niebie nie robi się czarna i jaśniejsze zostaje jaśniejsze.
fn detail(p: f32, around: f32, c: f32) -> f32 {
    let far = p - around;
    let x = 4.0 * c * (1.0 - p) * far / (1.0 + 3.0 * far.abs());
    if x < 0.0 { 1.0 / (1.0 - x) } else { 1.0 + x }
}

/// Poprawia samo światło, w miejscu.
pub fn apply(img: &mut RgbImage, l: &Light) {
    develop(img, l, &Grade::default());
}

/// Nakłada światło i kolor w jednym przejściu, więc wynik zaokrągla się tylko raz.
pub fn develop(img: &mut RgbImage, l: &Light, color: &Grade) {
    develop_with(img, l, color, None);
}

/// To samo z gotową mapą okolicy tego zdjęcia, także zrobioną z innego rozmiaru.
pub fn develop_with(img: &mut RgbImage, l: &Light, color: &Grade, map: Option<&Around>) {
    let relit = *l != Light::default() || color.clarity != 0.0;
    if !relit && color.is_none() || img.width() == 0 || img.height() == 0 {
        return;
    }
    let t = tables();
    let gain: Vec<f32> = (0..=1024).map(|i| change(l, i as f32 / 1024.0).exp2()).collect();
    let own = (relit && map.is_none()).then(|| Around::new(img));
    let m = own.as_ref().or(map).filter(|_| relit);
    let plain = !relit && color.vignette == 0.0;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (mw, mh) = m.map_or((1, 1), |m| (m.w, m.h));
    // położenie na mapie: dwa sąsiednie pola i waga drugiego
    let at = |i: usize, n: usize, max: usize| {
        let p = ((i as f32 + 0.5) * max as f32 / n as f32 - 0.5).clamp(0.0, (max - 1) as f32);
        (p as usize, (p as usize + 1).min(max - 1), p.fract())
    };
    let cols: Vec<_> = (0..w).map(|x| at(x, w, mw)).collect();
    // winieta: 0 w środku zdjęcia, 1 w samym rogu
    let far = |i: usize, n: usize| ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0).powi(2) / 2.0;
    let wide: Vec<f32> = (0..w).map(|x| far(x, w)).collect();
    let edge: Vec<f32> = (0..=1024).map(|i| (-color.vignette * if color.vignette > 0.0 { 1.7 } else { 1.1 } * step(0.08, 1.1, i as f32 / 1024.0)).exp2()).collect();
    // zmiękczanie słabiej, bo przy całej sile zdjęcie wygląda jak zamglone
    let local = color.clarity * if color.clarity > 0.0 { 0.9 } else { 0.7 };
    img.as_flat_samples_mut().samples.par_chunks_exact_mut(w * 3).enumerate().for_each(|(y, row)| {
        let mix = |a: [f32; 2], b: [f32; 2], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
        let line: Vec<[f32; 2]> = m.map_or_else(Vec::new, |m| {
            let (y0, y1, ky) = at(y, h, mh);
            (0..m.w).map(|x| mix(m.ab[y0 * m.w + x], m.ab[y1 * m.w + x], ky)).collect()
        });
        let tall = far(y, h);
        if let (true, Some(cube)) = (plain, &color.cube) {
            for px in row.as_chunks_mut::<3>().0 {
                *px = cube.at(px.map(|p| t.byte[usize::from(p)]));
            }
            return;
        }
        for ((px, (x0, x1, kx)), wide) in row.as_chunks_mut::<3>().0.iter_mut().zip(&cols).zip(&wide) {
            let mut g = 1.0;
            if relit {
                let [a, b] = mix(line[*x0], line[*x1], *kx);
                let p = luma(px);
                let around = (a * p + b).clamp(0.0, 1.0);
                let v = around * 1024.0;
                let i = (v as usize).min(1023);
                g = gain[i] + (gain[i + 1] - gain[i]) * (v - i as f32);
                if local != 0.0 {
                    let k = detail(p, around, local);
                    g *= k * k;
                }
            }
            if color.vignette != 0.0 {
                g *= edge[((wide + tall) * 1024.0) as usize];
            }
            let mut c = px.map(|p| t.linear[usize::from(p)]);
            if g > 1.0 {
                // najjaśniejszy kanał dochodzi do bieli łagodnie i nigdy jej nie przekracza
                let top = c[0].max(c[1]).max(c[2]);
                let (g4, top4) = (g * g * g * g, top * top * top * top);
                g /= (1.0 + (g4 - 1.0) * top4).sqrt().sqrt();
            }
            c = c.map(|v| v * g);
            let place = |v: f32| (v.clamp(0.0, 1.0) * 65_535.0 + 0.5) as usize;
            *px = match &color.cube {
                Some(cube) => cube.at(c.map(|v| t.place[place(v)])),
                None => c.map(|v| t.level[place(v)]),
            };
        }
    });
}

/// Poprawione zdjęcie w pełnej rozdzielczości jako gotowy plik JPG.
fn render(path: &Path, l: &Light, color: &Grade) -> Result<Vec<u8>, String> {
    if !meta::is_jpg(path) {
        return Err("Poprawiać można tylko JPG".into());
    }
    if !l.valid() {
        return Err("Nieprawidłowe ustawienia światła".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (mut img, icc) = analyze::upright(&bytes)?;
    develop(&mut img, l, color);
    let exif = meta::exif_for_copy(&bytes, img.width(), img.height());
    analyze::encode_copy(&img, icc.as_deref(), exif.as_deref())
}

/// Zapisuje poprawioną kopię obok oryginału i zwraca jej ścieżkę. Oryginału nie zmienia.
pub fn save(path: &Path, l: &Light, color: &Grade) -> Result<PathBuf, String> {
    crop::beside(path, &render(path, l, color)?, crop::LIGHT_SUFFIX)
}

/// Zastępuje JPG poprawionym. Poprzednia wersja trafia do Kosza Windows, a gdy to niemożliwe, nic się nie zmienia.
pub fn overwrite(root: &Path, file: &FileRef, l: &Light, color: &Grade) -> Result<(), String> {
    let path = root.join(&file.rel);
    let data = render(&path, l, color)?;
    // nowy plik jest w całości na dysku, zanim ruszymy stary
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".nowy");
    let ready = path.with_file_name(name);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&ready).map_err(|e| format!("Nie udało się zapisać zdjęcia: {e}"))?;
    let done = f.write_all(&data).and_then(|()| f.sync_all()).map_err(|e| format!("Nie udało się zapisać zdjęcia: {e}"));
    drop(f);
    let done = done.and_then(|()| {
        // bez tej samej daty i aparatu JPG straciłby parę z RAW-em
        let id = |p: &Path| meta::read(p).map(|m| (m.time, m.subsec, m.camera)).unwrap_or_default();
        if id(&path) != id(&ready) {
            return Err("Nie da się zachować danych EXIF tego pliku. Użyj „Zapisz kopię”.".into());
        }
        let r = trashing::to_bin(root, &[vec![file.clone()]])?;
        r.failed.first().map_or(Ok(()), |e| Err(e.clone()))
    });
    if let Err(e) = done {
        let _ = std::fs::remove_file(&ready);
        return Err(e.replace("Niczego nie usunięto.", "Użyj „Zapisz kopię”."));
    }
    // miejsce jest wolne; gdyby ktoś zdążył je zająć, poprawiony plik zostaje pod nazwą tymczasową
    if path.exists() {
        return Err(format!("Plik {} pojawił się ponownie. Poprawiona wersja: {}", path.display(), ready.display()));
    }
    std::fs::rename(&ready, &path).map_err(|e| format!("Poprzednia wersja jest w Koszu, a poprawiona w pliku {}: {e}", ready.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;

    fn ramp() -> RgbImage {
        RgbImage::from_fn(512, 64, |x, y| {
            let v = (x / 2) as u8;
            image::Rgb(if y < 32 { [v; 3] } else { [v, v / 2, v / 3] })
        })
    }
    fn all() -> impl Iterator<Item = Light> {
        let v = [-1.0f32, -0.4, 0.0, 0.6, 1.0];
        v.into_iter().flat_map(move |e| v.into_iter().flat_map(move |h| v.into_iter().map(move |s| Light { exposure: 2.0 * e, highlights: h, shadows: s })))
    }

    #[test]
    fn brighter_stays_brighter() {
        for l in all() {
            let mut last = -1.0;
            for i in 1..=500 {
                let v = linear(i as f32 / 500.0) * change(&l, i as f32 / 500.0).exp2();
                assert!(v > last, "{l:?} {i}");
                last = v;
            }
        }
    }

    #[test]
    fn nothing_new_is_blown() {
        let src = ramp();
        // podniesione światła to już świadoma prośba o jaśniejszą biel
        for (l, saturation) in all().filter(|l| l.highlights <= 0.0).flat_map(|l| [(l, 0.0), (l, 1.0)]) {
            let mut out = src.clone();
            develop(&mut out, &l, &Color { saturation, ..Color::default() }.grade(None));
            for (a, b) in src.pixels().zip(out.pixels()) {
                let (a, b) = (a.0.iter().max().unwrap(), b.0.iter().max().unwrap());
                // 253 i 254 to dla oka już biel, więc przy skrajnych suwakach liczy się tylko, skąd przyszła
                assert!(*b < 255 || *a >= if saturation > 0.0 { 215 } else { 235 }, "{l:?}: {a} -> {b}");
            }
        }
    }

    #[test]
    fn zero_changes_nothing_and_gray_stays_gray() {
        let mut same = ramp();
        apply(&mut same, &Light::default());
        assert_eq!(same, ramp());
        let mut out = ramp();
        let every = Color { contrast: 0.4, saturation: 1.0, clarity: 0.6, vignette: 0.5, ..Color::default() };
        develop(&mut out, &Light { exposure: 0.7, highlights: -0.5, shadows: 0.5 }, &every.grade(None));
        assert!(out.rows().take(32).flatten().all(|p| p[0] == p[1] && p[1] == p[2]));
    }

    /// Szara ściana z deseniem i ostrą krawędzią pośrodku.
    fn wall() -> RgbImage {
        RgbImage::from_fn(600, 400, |x, y| image::Rgb([if x < 300 { 90 } else { 170 } + if (x / 4 + y / 4) % 2 == 0 { 8 } else { 0 }; 3]))
    }
    fn coloured(c: Color) -> RgbImage {
        let mut out = wall();
        develop(&mut out, &Light::default(), &c.grade(None));
        out
    }

    #[test]
    fn clarity_changes_detail_and_not_the_whole_photo() {
        let level = |i: &RgbImage, x: u32, y: u32| f32::from(i.get_pixel(x, y)[0]);
        let detail = |i: &RgbImage| level(i, 100, 200) - level(i, 104, 200);
        let mean = |i: &RgbImage| i.pixels().map(|p| f32::from(p[0])).sum::<f32>() / 240_000.0;
        let (src, more, less) = (wall(), coloured(Color { clarity: 1.0, ..Color::default() }), coloured(Color { clarity: -1.0, ..Color::default() }));
        assert!(detail(&more).abs() > detail(&src).abs() * 1.4 && detail(&less).abs() < detail(&src).abs() * 0.7, "{} {} {}", detail(&src), detail(&more), detail(&less));
        assert!((mean(&more) - mean(&src)).abs() < 3.0 && (mean(&less) - mean(&src)).abs() < 3.0);
        // przy ostrej krawędzi nie powstaje jasna ani ciemna obwódka
        for x in 280..320 {
            assert!((level(&more, x, 200) - level(&src, x, 200)).abs() < 16.0, "{x}");
        }
    }

    #[test]
    fn clarity_never_swaps_dark_and_bright() {
        for c in [-0.7, -0.3, 0.3, 0.9] {
            for around in [0.05, 0.3, 0.5, 0.8, 0.98] {
                let mut last = -1.0;
                for i in 1..=500 {
                    let p = i as f32 / 500.0;
                    let k = detail(p, around, c);
                    // tak samo jak w `develop`: rozjaśnianie dochodzi do bieli łagodnie
                    let (x, g) = (linear(p), k * k);
                    let v = if g > 1.0 { x * g / (1.0 + (g.powi(4) - 1.0) * x.powi(4)).powf(0.25) } else { x * g };
                    assert!(k > 0.2 && v > last - 1e-4, "{c} {around} {p}: {last} -> {v}");
                    last = v;
                }
            }
        }
        // cienka ciemna gałąź na jasnym niebie zostaje szczegółem, a nie czarną kreską
        let mut img = RgbImage::from_fn(600, 400, |x, _| image::Rgb([if x % 60 == 30 { 90 } else { 205 }; 3]));
        develop(&mut img, &Light::default(), &Color { clarity: 1.0, ..Color::default() }.grade(None));
        assert!((45..90).contains(&img.get_pixel(330, 200)[0]), "{}", img.get_pixel(330, 200)[0]);
    }

    #[test]
    fn vignette_touches_corners_and_spares_the_middle() {
        let (src, dark, bright) = (wall(), coloured(Color { vignette: 1.0, ..Color::default() }), coloured(Color { vignette: -1.0, ..Color::default() }));
        assert_eq!((dark.get_pixel(300, 200), bright.get_pixel(300, 200)), (src.get_pixel(300, 200), src.get_pixel(300, 200)));
        for (x, y) in [(0, 0), (599, 0), (0, 399), (599, 399)] {
            let v = |i: &RgbImage| i32::from(i.get_pixel(x, y)[0]);
            assert!(v(&dark) < v(&src) * 2 / 3 && v(&bright) > v(&src) + 10 && v(&bright) < 255, "{x} {y}: {} {} {}", v(&dark), v(&src), v(&bright));
        }
        // im dalej od środka, tym ciemniej
        let line: Vec<i32> = (0..300).step_by(8).map(|x| i32::from(dark.get_pixel(x, 0)[0])).collect();
        assert!(line.windows(2).all(|w| w[0] <= w[1] + 1), "{line:?}");
    }

    const fn both(tone: Tone) -> Tones {
        Tones { highlights: tone, shadows: tone }
    }
    fn ev(l: &Light, v: f32) -> f32 {
        (linear(after(l, v)) / linear(v)).log2()
    }

    #[test]
    fn plain_and_own_tones_do_exactly_what_was_asked() {
        let s = Scene { low: 0.05, mid: 0.3, high: 0.97, faces: 1, noise: 1.5 };
        assert_eq!(s.link(0.8, Tones::default()), Light { exposure: 0.8, ..Light::default() });
        let l = s.link(0.8, Tones { highlights: Tone::Own(0.1), shadows: Tone::Own(-0.3) });
        assert_eq!(l, Light { exposure: 0.8, highlights: 0.1, shadows: -0.3 });
        let t: Tones = serde_json::from_str(r#"{"highlights":"keep","shadows":{"own":0.5}}"#).unwrap();
        assert!(matches!((t.highlights, t.shadows), (Tone::Keep, Tone::Own(0.5))));
    }

    #[test]
    fn kept_tones_stay_as_they_were() {
        for (low, mid, high) in [(0.05, 0.4, 0.85), (0.1, 0.35, 0.97), (0.15, 0.5, 0.9), (0.08, 0.45, 1.0)] {
            let s = Scene { low, mid, high, faces: 1, noise: 1.5 };
            for t in [-1.0f32, -0.4, 0.3, 0.6, 1.0] {
                let l = s.link(t, both(Tone::Keep));
                // przy całym EV suwaki dochodzą do końca skali
                let near = 0.05 + 0.2 * t.abs();
                assert!(l.valid() && ev(&l, low).abs() < near && ev(&l, high.min(0.98)).abs() < near, "{s:?} {t}: {l:?} {} {}", ev(&l, low), ev(&l, high));
                // temat nadal wyraźnie się zmienia
                assert!(ev(&l, mid) / t > 0.45, "{s:?} {t}: {l:?} {}", ev(&l, mid));
                // każdy wybór działa osobno
                let l = s.link(t, Tones { shadows: Tone::Keep, ..Tones::default() });
                assert!(l.highlights == 0.0 && l.shadows * t < 0.0 && ev(&l, low).abs() < near, "{l:?}");
                let l = s.link(t, Tones { highlights: Tone::Keep, ..Tones::default() });
                assert!(l.shadows == 0.0 && l.highlights * t < 0.0, "{l:?}");
            }
            assert_eq!(s.link(0.0, both(Tone::Keep)), Light::default());
        }
    }

    #[test]
    fn automatic_tones_follow_exposure() {
        for (low, mid, high) in [(0.05, 0.25, 0.6), (0.1, 0.3, 0.97), (0.2, 0.5, 0.9), (0.02, 0.15, 1.0), (0.14, 0.63, 0.72)] {
            let s = Scene { low, mid, high, faces: 1, noise: 1.5 };
            for t in [-1.0f32, -0.4, 0.3, 0.8, 1.3] {
                let (l, plain) = (s.link(t, both(Tone::Auto)), s.link(t, Tones::default()));
                assert!(l.valid() && l.shadows >= 0.0 && l.highlights <= 0.0);
                // temat idzie tam, dokąd miał, a skrajne tony zmieniają się łagodniej
                assert!(t < 0.0 || (-0.35..0.35).contains(&(ev(&l, mid) - t)), "{s:?} {t}: {l:?} {}", ev(&l, mid));
                assert!(high < 0.9 || ev(&l, high) < ev(&plain, high) + 0.02, "{s:?} {t}: {l:?}");
                assert!(t > 0.0 || ev(&l, low) > ev(&plain, low), "{s:?} {t}: {l:?}");
                assert!(t < 0.0 || l.exposure < t * 1.3 + 0.01, "{s:?} {t}: {l:?}");
            }
        }
        // bez zmiany ekspozycji poprawia tylko kontrastowe zdjęcie
        let s = |low, high| Scene { low, mid: 0.5, high, faces: 0, noise: 1.0 }.link(0.0, both(Tone::Auto));
        assert!(s(0.03, 0.98).shadows > 0.3 && s(0.03, 0.98).highlights < -0.2);
        assert_eq!(s(0.15, 0.8), Light::default());
    }

    #[test]
    fn good_light_is_left_alone() {
        let s = |mid, high, faces| Scene { low: 0.1, mid, high, faces, noise: 1.0 };
        assert_eq!((s(0.55, 0.9, 1).need(), s(0.45, 0.9, 0).need(), s(0.6, 0.7, 1).need()), (0.0, 0.0, 0.0));
        assert!(s(0.25, 0.9, 1).wanted() > 0.8 && s(0.2, 0.9, 0).wanted() > 0.4 && s(0.9, 1.0, 1).wanted() < -0.3);
        // nawet zwyczajne średnie tony są za ciemne, gdy nic nie zbliża się do bieli
        assert!(s(0.42, 0.55, 0).need() > 0.2);
    }

    #[test]
    fn preview_matches_the_full_photo() {
        // jasne okno na ciemnej ścianie
        let scene = |k: u32| RgbImage::from_fn(700 * k, 480 * k, |x, y| {
            let (x, y) = (x / k, y / k);
            let v = if (200..420).contains(&x) && (90..300).contains(&y) { 215 } else { 35 + (x / 20) as u8 };
            image::Rgb([v, v, v - 10])
        });
        let l = Light { exposure: 0.8, highlights: -0.4, shadows: 0.4 };
        let c = Color { style: "film".into(), warm: 0.3, saturation: 0.2, clarity: 0.5, vignette: 0.6, ..Color::default() }.grade(None);
        let (mut a, mut b) = (scene(1), scene(3));
        develop(&mut a, &l, &c);
        develop(&mut b, &l, &c);
        let far = a.enumerate_pixels().filter(|(x, y, p)| p.0.iter().zip(b.get_pixel(x * 3 + 1, y * 3 + 1).0).any(|(a, b)| a.abs_diff(b) > 3)).count();
        assert!(far * 200 < 700 * 480, "{far}");
    }
}
