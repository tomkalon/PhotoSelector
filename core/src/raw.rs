//! Wywołanie RAW-a, który ma parę w JPG. Światło liczy się tu z pełnym zapasem matrycy, a dopiero gotowy obraz trafia do
//! kadru, LUT-ów i zapisu, takich samych jak dla JPG.
//!
//! Wzoru kolorów aparatu nikt nie publikuje, więc „recipe” to gładka tablica barw dopasowana do JPG zaszytego w tym
//! samym RAW-ie. Bez niej zostaje czysty RAW, tylko z jasnością jak w JPG.
use crate::light::{Around, Light, encoded, linear, step};
use crate::scan::{self, Shot};
use crate::{analyze, kept, lock, meta};
use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, imageops};
use rawler::imgop::{
    Rect,
    sensor::{Demosaic, bayer::ppg::PPGDemosaic, xtrans::markesteijn::XTransMarkesteijnDemosaic},
    xyz::Illuminant,
};
use rawler::{CFA, pixarray::PixF32, rawimage::RawPhotometricInterpretation, rawsource::RawSource};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Od czego zaczyna się wywołanie. Suwaki od 0 do 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Raw {
    /// Kolory jak w JPG z aparatu. Bez nich czysty RAW.
    pub recipe: bool,
    pub denoise: f32,
    pub sharp: f32,
}
impl Default for Raw {
    fn default() -> Self {
        Self { recipe: true, denoise: 0.5, sharp: 0.5 }
    }
}
impl Raw {
    pub fn valid(&self) -> bool {
        [self.denoise, self.sharp].iter().all(|v| (0.0..=1.0).contains(v))
    }
}

type V = [f32; 3];
type M = [V; 3];
/// Światło sceny w barwach sRGB, zapisane jako pierwiastek: szum ma wtedy wszędzie podobną wielkość, a cienie dość stopni.
type Plate = ImageBuffer<Rgb<u16>, Vec<u16>>;
/// Najwięcej światła, jakie mieści się w zapisie. Jeden to biel matrycy.
const CAP: f32 = 2.0;
const TOP: f32 = 65_535.0;
/// Czerń leży trochę nad zerem. Szum schodzi w cieniach także poniżej czerni, a ucięty zostawiałby ciemne kropki.
const PIT: f32 = 0.002;
fn pack(x: f32) -> u16 {
    (((x + PIT).max(0.0) / (CAP + PIT)).sqrt() * TOP + 0.5) as u16
}

/// Dłuższy bok podglądu, małego podglądu w ruchu suwaka, mapy okolicy i pary do dopasowania kolorów.
const SCREEN: u32 = 2560;
const QUICK: u32 = 1360;
const TINY: u32 = 640;
const PAIR: u32 = 360;

fn mul(a: M, b: M) -> M {
    a.map(|r| std::array::from_fn(|j| (0..3).map(|k| r[k] * b[k][j]).sum()))
}
fn inverse(m: M) -> Option<M> {
    let c = |a: usize, b: usize, d: usize, e: usize| m[a][d] * m[b][e] - m[a][e] * m[b][d];
    let det = m[0][0] * c(1, 2, 1, 2) - m[0][1] * c(1, 2, 0, 2) + m[0][2] * c(1, 2, 0, 1);
    let o = [[c(1, 2, 1, 2), -c(0, 2, 1, 2), c(0, 1, 1, 2)], [-c(1, 2, 0, 2), c(0, 2, 0, 2), -c(0, 1, 0, 2)], [c(1, 2, 0, 1), -c(0, 2, 0, 1), c(0, 1, 0, 1)]];
    (det.abs() > 1e-9).then(|| o.map(|r| r.map(|v| v / det)))
}

/// Dane matrycy i to, co trzeba, żeby zamienić je na barwy.
struct Sensor {
    px: PixF32,
    kind: Kind,
    cfa: CFA,
    colors: rawler::cfa::PlaneColor,
    area: Rect,
    balance: V,
    to: M,
}
enum Kind {
    Bayer,
    Xtrans,
}

impl Sensor {
    fn read(path: &Path) -> Result<Self, String> {
        // biblioteka czyta wiele formatów i na uszkodzonym pliku potrafi przerwać pracę
        std::panic::catch_unwind(|| Self::load(path)).unwrap_or_else(|_| Err("uszkodzony plik RAW".into()))
    }
    fn load(path: &Path) -> Result<Self, String> {
        let no = |e: rawler::RawlerError| format!("nie udało się odczytać pliku RAW: {e}");
        let src = RawSource::new(path).map_err(|e| e.to_string())?;
        let mut raw = rawler::get_decoder(&src).map_err(no)?.raw_image(&src, &Default::default(), false).map_err(no)?;
        raw.apply_scaling().map_err(no)?;
        let RawPhotometricInterpretation::Cfa(cfa) = raw.photometric.clone() else { return Err("tego rodzaju RAW program jeszcze nie obsługuje".into()) };
        let kind = match (cfa.cfa.width, cfa.cfa.height) {
            (2, 2) if cfa.cfa.is_rgb() => Kind::Bayer,
            (6, 6) if cfa.cfa.is_rgb() => Kind::Xtrans,
            _ => return Err("tego rodzaju matrycy program jeszcze nie obsługuje".into()),
        };
        let m = raw
            .color_matrix
            .get(&Illuminant::D65)
            .or_else(|| raw.color_matrix.values().next())
            .filter(|m| m.len() >= 9)
            .ok_or("brakuje opisu kolorów tego aparatu")?;
        let cam: M = std::array::from_fn(|i| std::array::from_fn(|j| m[i * 3 + j]));
        const XYZ: M = [[0.412_456_4, 0.357_576_1, 0.180_437_5], [0.212_672_9, 0.715_152_2, 0.072_175], [0.019_333_9, 0.119_192, 0.950_304_1]];
        // szarość ma zostać szarością, więc każdy wiersz sumuje się do jedynki
        let to = inverse(mul(cam, XYZ).map(|r| r.map(|v| v / r.iter().sum::<f32>()))).ok_or("brakuje opisu kolorów tego aparatu")?;
        let wb = raw.wb_coeffs;
        let balance: V = std::array::from_fn(|i| wb[i] / wb[1]);
        if !balance.iter().all(|v| v.is_finite() && *v > 0.0) {
            return Err("brakuje balansu bieli".into());
        }
        let px = PixF32::new_with(raw.data.as_f32().into_owned(), raw.width, raw.height);
        let area = raw.crop_area.or(raw.active_area).unwrap_or(px.rect());
        if area.d.w < 16 || area.d.h < 16 || area.p.x + area.d.w > px.width || area.p.y + area.d.h > px.height {
            return Err("uszkodzony plik RAW".into());
        }
        Ok(Self { px, kind, cfa: cfa.cfa, colors: cfa.colors, area, balance, to })
    }
    /// Aparat ustawiony na inne proporcje zapisuje w RAW-ie całą matrycę, a kadr JPG leży w jej środku.
    fn trim(&mut self, (w, h): (u32, u32)) {
        let (aw, ah) = (self.area.d.w as f64, self.area.d.h as f64);
        let want = f64::from(w) / f64::from(h.max(1));
        if !(0.2..5.0).contains(&want) || (aw / ah / want - 1.0).abs() < 0.01 {
            return;
        }
        let (nw, nh) = if aw / ah > want { (ah * want, ah) } else { (aw, aw / want) };
        let (nw, nh) = ((nw as usize).max(16), (nh as usize).max(16));
        self.area.p.x += (self.area.d.w - nw) / 2;
        self.area.p.y += (self.area.d.h - nh) / 2;
        (self.area.d.w, self.area.d.h) = (nw, nh);
    }
    fn color(&self, p: V) -> [u16; 3] {
        // kanały kończą się na tej samej bieli, inaczej przepalone niebo robi się różowe
        let c: V = std::array::from_fn(|i| (p[i] * self.balance[i]).min(1.0));
        self.to.map(|r| pack(r[0] * c[0] + r[1] * c[1] + r[2] * c[2]))
    }
    /// Pełna rozdzielczość.
    fn full(&self) -> Result<Plate, String> {
        let px = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match self.kind {
            Kind::Bayer => PPGDemosaic::new().demosaic(&self.px, &self.cfa, &self.colors, self.area),
            Kind::Xtrans => XTransMarkesteijnDemosaic::new_pass_1().demosaic(&self.px, &self.cfa, &self.colors, self.area),
        }))
        .map_err(|_| "uszkodzony plik RAW")?;
        let out = px.data.par_iter().flat_map_iter(|p| self.color([p[0], p[1], p[2]])).collect();
        Plate::from_raw(px.width as u32, px.height as u32, out).ok_or_else(|| "uszkodzony plik RAW".into())
    }
    /// Od razu mały obraz: każdy kanał to średnia ważona najbliższych punktów matrycy w tym kolorze.
    fn small(&self, side: u32) -> Result<Plate, String> {
        let Rect { p, d } = self.area;
        let k = (d.w.max(d.h) as f32 / side as f32).max(1.0);
        let (w, h) = ((d.w as f32 / k) as usize, (d.h as f32 / k) as usize);
        // w X-Trans do najbliższej czerwieni albo błękitu bywa dwa punkty
        let r = k.max(2.2);
        let near = |i: usize, from: usize, long: usize| -> Vec<(usize, f32)> {
            let c = (i as f32 + 0.5) * k - 0.5;
            let (a, b) = ((c - r).ceil().max(0.0) as usize, ((c + r).floor() as usize).min(long - 1));
            (a..=b).map(|x| (x + from, 1.0 - (x as f32 - c).abs() / (r + 1e-3))).collect()
        };
        let cols: Vec<_> = (0..w).map(|x| near(x, p.x, d.w)).collect();
        let (cw, ch) = (self.cfa.width, self.cfa.height);
        let kinds: Vec<usize> = (0..ch).flat_map(|y| (0..cw).map(move |x| (y, x))).map(|(y, x)| self.cfa.color_at(y, x).min(2)).collect();
        let out: Vec<u16> = (0..h)
            .into_par_iter()
            .flat_map_iter(|y| {
                let rows = near(y, p.y, d.h);
                let (kinds, cols) = (&kinds, &cols);
                cols.iter().flat_map(move |cols| {
                    let (mut sum, mut all) = ([0.0f32; 3], [1e-9f32; 3]);
                    for (y, wy) in &rows {
                        let (line, kind) = (&self.px.data[y * self.px.width..][..self.px.width], &kinds[y % ch * cw..][..cw]);
                        for (x, wx) in cols {
                            let (c, w) = (kind[x % cw], wx * wy);
                            sum[c] += line[*x] * w;
                            all[c] += w;
                        }
                    }
                    self.color(std::array::from_fn(|i| sum[i] / all[i]))
                })
            })
            .collect();
        Plate::from_raw(w as u32, h as u32, out).ok_or_else(|| "uszkodzony plik RAW".into())
    }
}

/// Zmniejszenie do dłuższego boku `side`, średnią z pól.
fn shrink(p: &Plate, side: u32) -> Plate {
    let k = p.width().max(p.height()) as f32 / side as f32;
    if k <= 1.0 {
        return p.clone();
    }
    let (w, h) = (((p.width() as f32 / k).round() as u32).max(1), ((p.height() as f32 / k).round() as u32).max(1));
    imageops::thumbnail(p, w, h)
}
fn turned(p: Plate, o: u16) -> Plate {
    if o <= 1 { p } else { analyze::turn(DynamicImage::ImageRgb16(p), o).into_rgb16() }
}

/// Tablica barw N³ dopasowana do pary obrazów: gładka tam, gdzie zdjęcie nic nie mówi.
struct Fit(Vec<V>);
const N: usize = 13;
/// Osiem najbliższych węzłów i ich wagi.
fn spots(p: V) -> [(usize, f32); 8] {
    let q = p.map(|v| v.clamp(0.0, 1.0) * (N - 1) as f32);
    let b = q.map(|v| (v as usize).min(N - 2));
    std::array::from_fn(|c| {
        let (mut n, mut w) = (0, 1.0);
        for (i, s) in [1, N, N * N].into_iter().enumerate() {
            let (on, f) = (c >> i & 1, q[i] - b[i] as f32);
            n += (b[i] + on) * s;
            w *= if on == 1 { f } else { 1.0 - f };
        }
        (n, w)
    })
}
impl Fit {
    fn at(&self, p: V) -> V {
        let mut o = [0.0; 3];
        for (n, w) in spots(p) {
            let v = self.0[n];
            o = std::array::from_fn(|i| o[i] + v[i] * w);
        }
        o
    }
    /// Najmniejsze kwadraty metodą sprzężonych gradientów. Szukamy różnicy od zdjęcia, a ta ma się zmieniać łagodnie.
    fn new(from: &[V], to: &[V]) -> Self {
        const ALL: usize = N * N * N;
        let node = |n: usize| [n % N, n / N % N, n / N / N].map(|v| v as f32 / (N - 1) as f32);
        let all: Vec<_> = from.iter().map(|p| spots(*p)).collect();
        let even = from.len() as f32 / 2.0e4;
        let add = |a: &mut V, b: V, k: f32| (0..3).for_each(|i| a[i] += b[i] * k);
        let less = |a: V, b: V| -> V { std::array::from_fn(|i| a[i] - b[i]) };
        let apply = |x: &[V]| -> Vec<V> {
            let mut o = vec![[0.0f32; 3]; ALL];
            for s in &all {
                let mut v = [0.0; 3];
                s.iter().for_each(|(n, w)| add(&mut v, x[*n], *w));
                s.iter().for_each(|(n, w)| add(&mut o[*n], v, *w));
            }
            for n in 0..ALL {
                for (c, s) in [n % N, n / N % N, n / N / N].into_iter().zip([1, N, N * N]) {
                    if c > 0 && c < N - 1 {
                        let d = less(less(x[n - s], x[n]), less(x[n], x[n + s]));
                        add(&mut o[n - s], d, even);
                        add(&mut o[n], d, -2.0 * even);
                        add(&mut o[n + s], d, even);
                    }
                    if c < N - 1 {
                        let d = less(x[n + s], x[n]);
                        add(&mut o[n + s], d, 0.02 * even);
                        add(&mut o[n], d, -0.02 * even);
                    }
                }
                add(&mut o[n], x[n], 1e-4 * even);
            }
            o
        };
        let dot = |a: &[V], b: &[V]| a.iter().zip(b).map(|(a, b)| f64::from(a[0] * b[0] + a[1] * b[1] + a[2] * b[2])).sum::<f64>();
        let mut r = vec![[0.0f32; 3]; ALL];
        for (s, (p, t)) in all.iter().zip(from.iter().zip(to)) {
            s.iter().for_each(|(n, w)| add(&mut r[*n], less(*t, *p), *w));
        }
        let (mut x, mut p) = (vec![[0.0f32; 3]; ALL], r.clone());
        let mut left = dot(&r, &r);
        let end = left * 1e-7;
        for _ in 0..120 {
            if left <= end || left == 0.0 {
                break;
            }
            let ap = apply(&p);
            let a = (left / dot(&p, &ap)) as f32;
            for n in 0..ALL {
                add(&mut x[n], p[n], a);
                add(&mut r[n], ap[n], -a);
            }
            let now = dot(&r, &r);
            let k = (now / left) as f32;
            left = now;
            (0..ALL).for_each(|n| p[n] = std::array::from_fn(|i| r[n][i] + k * p[n][i]));
        }
        Self((0..ALL).map(|n| std::array::from_fn(|i| x[n][i] + node(n)[i])).collect())
    }
}

/// Światło powyżej progu ugina się łagodnie i dochodzi do bieli dopiero tam, gdzie kończy się matryca.
fn shoulder(x: f32, most: f32) -> f32 {
    const K: f32 = 0.55;
    if x < K {
        return x;
    }
    let (top, t) = ((most.max(1.05) - K) / (1.0 - K), (x - K) / (1.0 - K));
    K + (1.0 - K) * (t * (1.0 + t / (top * top)) / (1.0 + t)).min(1.0)
}

/// Odszumianie i wyostrzanie falkami „à trous”: szum jest w drobnych różnicach, a krawędzie są od niego dużo większe.
mod clean {
    use super::{Plate, Raw};
    use rayon::prelude::*;
    const SCALES: usize = 4;
    /// Tyle punktów wokół potrzebuje największa skala: 2 · (1 + 2 + 4 + 8).
    const EDGE: usize = 30;
    const TILE: usize = 256;
    const BLOCK: usize = 32;
    /// Szum w każdej skali: jasność i dwie barwy.
    type Noise = [[f32; 3]; SCALES];

    struct Tile {
        w: usize,
        h: usize,
        /// Jasność i dwie różnice barw.
        c: [Vec<f32>; 3],
    }
    fn tile(p: &Plate, x: usize, y: usize) -> Tile {
        let (pw, ph) = (p.width() as usize, p.height() as usize);
        let (w, h) = (TILE.min(pw - x) + 2 * EDGE, TILE.min(ph - y) + 2 * EDGE);
        let mut c: [Vec<f32>; 3] = std::array::from_fn(|_| Vec::with_capacity(w * h));
        // za brzegiem obraz odbija się jak w lustrze
        let at = |i: usize, from: usize, n: usize| {
            let v = (i + from) as isize - EDGE as isize;
            let v = if v < 0 { -v } else { v } as usize;
            if v < n { v } else { (2 * n).saturating_sub(v + 2).min(n - 1) }
        };
        let raw = p.as_raw();
        for i in 0..h {
            let line = at(i, y, ph) * pw;
            for j in 0..w {
                let o = (line + at(j, x, pw)) * 3;
                let [r, g, b] = [f32::from(raw[o]), f32::from(raw[o + 1]), f32::from(raw[o + 2])];
                let l = (r + 2.0 * g + b) / 4.0;
                c[0].push(l);
                c[1].push(r - l);
                c[2].push(b - l);
            }
        }
        Tile { w, h, c }
    }
    /// Rozmycie jądrem 1 4 6 4 1 z przerwami `s`. Przy samym brzegu kafelka wynik nie ma znaczenia, bo go odcinamy.
    fn blur(v: &[f32], w: usize, h: usize, s: usize) -> Vec<f32> {
        let mut t = v.to_vec();
        for (line, out) in v.chunks_exact(w).zip(t.chunks_exact_mut(w)) {
            let n = w - 4 * s;
            let (a, b, c, d, e) = (&line[..n], &line[s..][..n], &line[2 * s..][..n], &line[3 * s..][..n], &line[4 * s..][..n]);
            for (i, o) in out[2 * s..][..n].iter_mut().enumerate() {
                *o = (a[i] + e[i]) * 0.0625 + (b[i] + d[i]) * 0.25 + c[i] * 0.375;
            }
        }
        let mut o = t.clone();
        for y in 2 * s..h - 2 * s {
            let row = |k: usize| &t[(y + k * s - 2 * s) * w..][..w];
            let (a, b, c, d, e) = (row(0), row(1), row(2), row(3), row(4));
            for (i, o) in o[y * w..][..w].iter_mut().enumerate() {
                *o = (a[i] + e[i]) * 0.0625 + (b[i] + d[i]) * 0.25 + c[i] * 0.375;
            }
        }
        o
    }
    /// Średni kwadrat z pola 3 × 3.
    fn energy(d: &[f32], w: usize, h: usize) -> Vec<f32> {
        let mut t = vec![0.0f32; d.len()];
        for (line, out) in d.chunks_exact(w).zip(t.chunks_exact_mut(w)) {
            for (i, o) in out[1..w - 1].iter_mut().enumerate() {
                *o = line[i] * line[i] + line[i + 1] * line[i + 1] + line[i + 2] * line[i + 2];
            }
        }
        let mut o = t.clone();
        for y in 1..h - 1 {
            let (a, b, c) = (&t[(y - 1) * w..][..w], &t[y * w..][..w], &t[(y + 1) * w..][..w]);
            for (i, o) in o[y * w..][..w].iter_mut().enumerate() {
                *o = (a[i] + b[i] + c[i]) / 9.0;
            }
        }
        o
    }
    /// Szum mierzymy tam, gdzie zdjęcie jest gładkie: w najspokojniejszych polach, ale nie w czystej czerni ani bieli.
    fn measure(p: &Plate) -> Noise {
        let (pw, ph) = (p.width() as usize, p.height() as usize);
        let spots: Vec<_> = (0..ph).step_by(TILE).flat_map(|y| (0..pw).step_by(TILE).map(move |x| (x, y))).collect();
        let every = (spots.len() / 48).max(1);
        let all: Vec<Vec<Noise>> = spots
            .into_par_iter()
            .step_by(every)
            .map(|(x, y)| {
                let Tile { w, h, c } = tile(p, x, y);
                let fields: Vec<_> = (EDGE..(h - EDGE).saturating_sub(BLOCK - 1))
                    .step_by(BLOCK)
                    .flat_map(|y| (EDGE..(w - EDGE).saturating_sub(BLOCK - 1)).step_by(BLOCK).map(move |x| (x, y)))
                    .collect();
                let mut out = vec![[[0.0; 3]; SCALES]; fields.len()];
                let mut bright = vec![0.0f32; fields.len()];
                for (k, mut v) in c.into_iter().enumerate() {
                    for s in 0..SCALES {
                        let soft = blur(&v, w, h, 1 << s);
                        for ((x, y), (o, bright)) in fields.iter().zip(out.iter_mut().zip(&mut bright)) {
                            let rows = || (*y..y + BLOCK).flat_map(|y| y * w + x..y * w + x + BLOCK);
                            let mut d: Vec<f32> = rows().map(|i| (v[i] - soft[i]).abs()).collect();
                            o[s][k] = *d.select_nth_unstable_by(BLOCK * BLOCK / 2, f32::total_cmp).1 / 0.6745;
                            if k == 0 && s == 0 {
                                *bright = rows().map(|i| v[i]).sum::<f32>() / (BLOCK * BLOCK) as f32;
                            }
                        }
                        v = soft;
                    }
                }
                out.into_iter().zip(bright).filter(|(_, b)| (2500.0..42_000.0).contains(b)).map(|(o, _)| o).collect()
            })
            .collect();
        let all = all.concat();
        std::array::from_fn(|s| {
            std::array::from_fn(|k| {
                let mut v: Vec<f32> = all.iter().map(|n| n[s][k]).collect();
                let i = v.len() / 6;
                if v.is_empty() { 0.0 } else { *v.select_nth_unstable_by(i, f32::total_cmp).1 }
            })
        })
    }

    pub fn run(p: &Plate, r: &Raw) -> Plate {
        if r.denoise == 0.0 && r.sharp == 0.0 {
            return p.clone();
        }
        let noise = if r.denoise > 0.0 { measure(p) } else { Noise::default() };
        // barwne plamy przeszkadzają najbardziej, a w jasności zostaje trochę ziarna, żeby skóra nie była z plastiku
        let cut = |s: usize, k: usize| r.denoise * noise[s][k] * if k == 0 { [3.4, 2.8, 2.0, 1.0][s] } else { 6.0 };
        let keen = |s: usize, k: usize| if k == 0 { 1.0 + r.sharp * [1.3, 0.7, 0.0, 0.0][s] } else { 1.0 };
        let (pw, ph) = (p.width() as usize, p.height() as usize);
        let mut out = vec![0u16; pw * ph * 3];
        out.par_chunks_mut(pw * 3 * TILE).enumerate().for_each(|(row, out)| {
            let y = row * TILE;
            for x in (0..pw).step_by(TILE) {
                let Tile { w, h, c } = tile(p, x, y);
                let mut k = 0;
                let c = c.map(|mut v| {
                    let mut sum = vec![0.0f32; v.len()];
                    for s in 0..SCALES {
                        let (cut, keen) = (cut(s, k), keen(s, k));
                        if cut == 0.0 && r.sharp == 0.0 {
                            break;
                        }
                        let soft = blur(&v, w, h, 1 << s);
                        let c2 = cut * cut;
                        for (v, soft) in v.iter_mut().zip(&soft) {
                            *v -= soft;
                        }
                        if cut == 0.0 {
                            sum.iter_mut().zip(&v).for_each(|(sum, d)| *sum += d * keen);
                        } else {
                            // mała różnica to szum i znika, a duża zostaje prawie bez zmian. Decyduje najbliższa okolica,
                            // bo pojedynczy mocniejszy punkt szumu zostawałby jako kropka
                            for ((sum, d), e) in sum.iter_mut().zip(&v).zip(energy(&v, w, h)) {
                                // samotny punkt, wokół którego nic nie ma, to też szum
                                let alone = s == 0 && d * d > 5.5 * e;
                                *sum += if alone { 0.0 } else { d * keen * (1.0 - c2 / (e + 1e-6)).max(0.0) };
                            }
                        }
                        v = soft;
                    }
                    k += 1;
                    sum.iter_mut().zip(&v).for_each(|(s, v)| *s += v);
                    sum
                });
                let (tw, th) = (w - 2 * EDGE, h - 2 * EDGE);
                for i in 0..th {
                    let from = (i + EDGE) * w + EDGE;
                    let to = &mut out[(i * pw + x) * 3..][..tw * 3];
                    for (j, px) in to.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                        let [l, r, b] = [c[0][from + j], c[1][from + j], c[2][from + j]];
                        *px = [l + r, l - (r + b) / 2.0, l + b].map(|v| v.clamp(0.0, 65_535.0) as u16);
                    }
                }
            }
        });
        Plate::from_raw(p.width(), p.height(), out).unwrap_or_else(|| p.clone())
    }
}

/// Ostatnio otwarty RAW. Wczytanie trwa około sekundy, a suwaki, zapis i miniatury pytają o ten sam.
pub type Slot = Arc<Mutex<Option<Arc<Negative>>>>;

/// Szuka RAW-a z pary: najpierw wśród ujęć otwartej sesji, bo RAW-y bywają w osobnym folderze, a potem obok JPG.
#[derive(Clone, Default)]
pub struct Find {
    pub slot: Slot,
    pub root: PathBuf,
    pub shots: Arc<Vec<Shot>>,
}
impl Find {
    pub fn path(&self, jpg: &Path) -> Option<PathBuf> {
        let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().to_lowercase());
        let (m, name) = (meta::read(jpg).ok()?, stem(jpg)?);
        // bez daty i aparatu nie ma pewności, że to to samo ujęcie
        let time = m.time?;
        let known = self.shots.iter().filter(|s| s.time == Some(time) && s.subsec == m.subsec && s.camera == m.camera).filter_map(|s| s.raw.as_ref());
        if let Some(p) = known.map(|f| self.root.join(&f.rel)).find(|p| stem(p).as_ref() == Some(&name) && p.is_file()) {
            return Some(p);
        }
        // oryginał nadpisanego zdjęcia leży w ukrytym folderze, a RAW został tam, gdzie był
        let home = jpg.ancestors().find(|p| p.file_name().is_some_and(|n| n == kept::DIR)).unwrap_or(jpg).parent()?;
        let mut near = std::fs::read_dir(home).ok()?.flatten().map(|e| e.path()).filter(|p| meta::is_raw(p) && stem(p).as_ref() == Some(&name));
        near.find(|p| meta::read(p).is_ok_and(|r| (r.time, r.subsec, r.camera) == (Some(time), m.subsec, m.camera.clone())))
    }
    pub fn of(&self, jpg: &Path) -> Result<Arc<Negative>, String> {
        let name = jpg.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.open(&self.path(jpg).ok_or_else(|| format!("Nie ma już pliku RAW zdjęcia {name}"))?)
    }
    pub fn open(&self, raw: &Path) -> Result<Arc<Negative>, String> {
        let mut last = lock(&self.slot);
        if let Some(n) = last.as_ref().filter(|n| n.is(raw)) {
            return Ok(n.clone());
        }
        // najpierw zwalniamy pamięć po poprzednim
        *last = None;
        // w osobnym wątku: wątek roboczy, który czeka na resztę obliczeń, mógłby w tym czasie wziąć zadanie stojące na tej samej blokadzie
        let n = std::thread::scope(|s| s.spawn(|| Negative::open(raw)).join()).unwrap_or_else(|_| Err("uszkodzony plik RAW".into()))?;
        let n = Arc::new(n);
        *last = Some(n.clone());
        Ok(n)
    }
}

/// Wynik odszumiania dla ostatnich ustawień, żeby ruch suwaka światła nie liczył go od nowa.
type Last = Mutex<Option<([f32; 2], Arc<Plate>, Arc<Plate>)>>;

/// RAW gotowy do wywoływania. Podgląd powstaje od razu, a pełny obraz dopiero przy powiększeniu albo zapisie.
pub struct Negative {
    path: PathBuf,
    size: u64,
    mtime: u64,
    orientation: u16,
    frame: (u32, u32),
    screen: Plate,
    tiny: Plate,
    /// Ile razy trzeba rozjaśnić RAW, żeby był tak jasny jak JPG.
    gain: f32,
    fit: Fit,
    soft: Last,
    full: Mutex<Option<Arc<Plate>>>,
    whole: Last,
}

fn unpacked() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| (0..=65_535).map(|i| ((i as f32 / TOP).powi(2) * (CAP + PIT) - PIT).max(0.0)).collect())
}
fn middle(mut v: Vec<f32>) -> f32 {
    let i = v.len() / 2;
    if v.is_empty() { 0.0 } else { *v.select_nth_unstable_by(i, f32::total_cmp).1 }
}

impl Negative {
    pub fn open(path: &Path) -> Result<Self, String> {
        let (size, mtime) = scan::stat(path).map_err(|e| format!("Nie udało się otworzyć pliku RAW: {e}"))?;
        let say = |e: String| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy());
        let (sensor, jpg) = rayon::join(
            || Sensor::read(path),
            || {
                let b = meta::jpg_bytes(path).map_err(|e| e.to_string())?;
                let (rgb, _) = analyze::decode(&b)?;
                Ok::<_, String>((rgb.dimensions(), analyze::shrink_to(&rgb, PAIR)?.unwrap_or(rgb)))
            },
        );
        let (mut sensor, (frame, jpg)) = (sensor.map_err(say)?, jpg.map_err(say)?);
        sensor.trim(frame);
        let screen = sensor.small(SCREEN).map_err(say)?;
        // ta sama wielkość co w JPG, żeby punkt odpowiadał punktowi
        let near = imageops::thumbnail(&screen, jpg.width(), jpg.height());
        let light = |p: &Rgb<u16>| p.0.map(|v| unpacked()[usize::from(v)]);
        let grey = |c: V| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let raw = middle(near.pixels().map(|p| grey(light(p))).collect());
        let own = middle(jpg.pixels().map(|p| grey(p.0.map(|v| linear(f32::from(v) / 255.0)))).collect());
        let gain = (own / raw.max(1e-5)).clamp(0.25, 32.0);
        let from: Vec<V> = near.pixels().map(|p| light(p).map(|v| encoded(shoulder(v * gain, gain)))).collect();
        let to: Vec<V> = jpg.pixels().map(|p| p.0.map(|v| f32::from(v) / 255.0)).collect();
        let fit = Fit::new(&from, &to);
        let orientation = meta::read(path).map_or(1, |m| m.orientation);
        let screen = turned(screen, orientation);
        Ok(Self {
            path: path.into(),
            size,
            mtime,
            orientation,
            frame,
            tiny: shrink(&screen, TINY),
            screen,
            gain,
            fit,
            soft: Mutex::default(),
            full: Mutex::default(),
            whole: Mutex::default(),
        })
    }
    /// Czy to nadal ten sam plik.
    pub fn is(&self, path: &Path) -> bool {
        self.path == path && scan::stat(path).is_ok_and(|s| s == (self.size, self.mtime))
    }
    /// Zwalnia pamięć po pełnym obrazie.
    pub fn rest(&self) {
        *lock(&self.full) = None;
        *lock(&self.whole) = None;
    }

    fn cleaned(last: &Last, p: &Plate, r: &Raw, quick: bool) -> (Arc<Plate>, Arc<Plate>) {
        let key = [r.denoise, r.sharp];
        // blokady nie trzymamy w czasie liczenia, bo wynik może być potrzebny także innemu zadaniu tego samego wątku
        if let Some((_, a, b)) = lock(last).as_ref().filter(|l| l.0 == key) {
            return (a.clone(), b.clone());
        }
        *lock(last) = None;
        let a = Arc::new(clean::run(p, r));
        let b = if quick { Arc::new(shrink(&a, QUICK)) } else { a.clone() };
        *lock(last) = Some((key, a.clone(), b.clone()));
        (a, b)
    }
    /// Podgląd całego zdjęcia, `quick`: mniejszy, na czas ruchu suwaka.
    pub fn view(&self, r: &Raw, l: &Light, quick: bool) -> RgbImage {
        // w pomniejszeniu ostrość widać słabiej, ale samo zmniejszanie trochę rozmywa
        let (all, small) = Self::cleaned(&self.soft, &self.screen, &Raw { sharp: 0.3 + 0.4 * r.sharp, ..*r }, true);
        self.develop(if quick { &small } else { &all }, r, l)
    }
    /// Gotowe zdjęcie w pełnej rozdzielczości.
    pub fn full(&self, r: &Raw, l: &Light) -> Result<RgbImage, String> {
        let ready = lock(&self.full).clone();
        let p = match ready {
            Some(p) => p,
            None => {
                let mut s = Sensor::read(&self.path)?;
                s.trim(self.frame);
                let p = Arc::new(turned(s.full()?, self.orientation));
                *lock(&self.full) = Some(p.clone());
                p
            }
        };
        Ok(self.develop(&Self::cleaned(&self.whole, &p, r, false).0, r, l))
    }

    fn develop(&self, p: &Plate, r: &Raw, l: &Light) -> RgbImage {
        let most = self.gain * l.exposure.exp2();
        // z zapisanego światła od razu na jasność obrazu
        let curve: Vec<f32> = unpacked().iter().map(|x| encoded(shoulder(x * most, most))).collect();
        let local = (l.highlights != 0.0 || l.shadows != 0.0).then(|| {
            let plain = RgbImage::from_fn(self.tiny.width(), self.tiny.height(), |x, y| {
                Rgb(self.tiny.get_pixel(x, y).0.map(|v| (curve[usize::from(v)] * 255.0 + 0.5) as u8))
            });
            let gain: Vec<f32> = (0..=1024).map(|i| change(l, i as f32 / 1024.0).exp2()).collect();
            (Around::new(&plain), gain)
        });
        let (fit, unpacked) = (r.recipe.then_some(&self.fit), unpacked());
        let (w, h) = (p.width() as usize, p.height() as usize);
        let mut out = RgbImage::new(p.width(), p.height());
        out.as_flat_samples_mut().samples.par_chunks_exact_mut(w * 3).zip(p.as_raw().par_chunks_exact(w * 3)).enumerate().for_each(|(y, (out, line))| {
            let around = local.as_ref().map(|(a, gain)| (a.row(y, (w, h)), gain));
            for (x, (out, px)) in out.as_chunks_mut::<3>().0.iter_mut().zip(line.as_chunks::<3>().0).enumerate() {
                let mut c = px.map(|v| curve[usize::from(v)]);
                if let Some((row, gain)) = &around {
                    let [a, b] = row[x];
                    let v = (a * (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) + b).clamp(0.0, 1.0) * 1024.0;
                    let i = (v as usize).min(1023);
                    let g = gain[i] + (gain[i + 1] - gain[i]) * (v - i as f32);
                    c = px.map(|v| curve[usize::from(pack(unpacked[usize::from(v)] * g))]);
                }
                if let Some(f) = fit {
                    c = f.at(c);
                }
                // ślad ziarna poniżej jednego stopnia, dzięki któremu gładkie niebo nie ma pasów
                let n = (52.982_918 * (0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()).fract();
                *out = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + n) as u8);
            }
        });
        out
    }
}

/// Zmiana w EV dla okolicy o jasności `v`. W RAW-ie jasne miejsca mają jeszcze szczegóły, więc schodzą aż do bieli.
fn change(l: &Light, v: f32) -> f32 {
    let dark = (1.0 - step(0.0, 0.6, v)) * (0.5 + 0.5 * step(0.0, 0.1, v));
    1.9 * l.shadows * dark + 0.9 * l.highlights * step(0.4, 1.0, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Powtarzalny szum od −1 do 1.
    fn noise(i: usize) -> f32 {
        let x = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 40) as f32 / (1u32 << 23) as f32 - 1.0
    }
    /// Lewa połowa ciemna, prawa jasna, w całości z lekkim szumem.
    fn scene(w: u32, h: u32) -> Plate {
        let mut i = 0;
        Plate::from_fn(w, h, |x, _| {
            let base = if x < w / 2 { 12_000.0 } else { 34_000.0 };
            Rgb(std::array::from_fn(|_| {
                i += 1;
                (base + 900.0 * noise(i)) as u16
            }))
        })
    }
    fn negative(screen: Plate) -> Negative {
        let from: Vec<V> = (0..4096).map(|i| [i % 16, i / 16 % 16, i / 256].map(|v| v as f32 / 15.0)).collect();
        // „aparat” ociepla obraz
        let to: Vec<V> = from.iter().map(|p| [p[0] * 0.9 + 0.1, p[1], p[2] * 0.8]).collect();
        Negative {
            path: PathBuf::new(),
            size: 0,
            mtime: 0,
            orientation: 1,
            frame: screen.dimensions(),
            tiny: shrink(&screen, TINY),
            screen,
            gain: 1.0,
            fit: Fit::new(&from, &to),
            soft: Mutex::default(),
            full: Mutex::default(),
            whole: Mutex::default(),
        }
    }
    fn mean(i: &RgbImage, x: std::ops::Range<u32>) -> V {
        let all: Vec<_> = x.flat_map(|x| (10..i.height() - 10).map(move |y| i.get_pixel(x, y).0)).collect();
        std::array::from_fn(|c| all.iter().map(|p| f32::from(p[c])).sum::<f32>() / all.len() as f32)
    }

    #[test]
    fn matching_finds_the_change_and_keeps_the_rest() {
        // zdjęcie bez zieleni: tam, gdzie nic nie wiemy, kolor nie może wyjść z zakresu
        let from: Vec<V> = (0..20_000).map(|i| [noise(i), noise(i + 40_000), noise(i + 80_000)].map(|v| v / 2.0 + 0.5)).filter(|p| p[1] < p[0] + 0.1).collect();
        let camera = |p: V| [p[0] * 0.8 + 0.1, p[1] * p[1] * 0.3 + p[1] * 0.7, p[2] * 0.6 + p[0] * 0.2];
        let to: Vec<V> = from.iter().map(|p| camera(*p)).collect();
        let fit = Fit::new(&from, &to);
        for p in [[0.5, 0.4, 0.3], [0.9, 0.2, 0.6], [0.3, 0.3, 0.3]] {
            for (a, b) in fit.at(p).into_iter().zip(camera(p)) {
                assert!((a - b).abs() < 0.02, "{p:?}: {a} {b}");
            }
        }
        assert!(fit.at([0.1, 0.9, 0.1]).iter().all(|v| (-0.2..1.2).contains(v)));
    }

    #[test]
    fn cleaning_removes_noise_but_not_edges() {
        let p = scene(400, 300);
        let spread = |p: &Plate| {
            let v: Vec<f32> = (40..150).flat_map(|x| (40..260).map(move |y| (x, y))).map(|(x, y)| f32::from(p.get_pixel(x, y).0[1])).collect();
            let m = v.iter().sum::<f32>() / v.len() as f32;
            (v.iter().map(|v| (v - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
        };
        let edge = |p: &Plate| i32::from(p.get_pixel(202, 150).0[1]) - i32::from(p.get_pixel(197, 150).0[1]);
        let soft = clean::run(&p, &Raw { denoise: 0.5, sharp: 0.0, recipe: false });
        assert!(spread(&soft) < spread(&p) * 0.5, "{} {}", spread(&soft), spread(&p));
        assert!((edge(&soft) - 22_000).abs() < 2500, "{}", edge(&soft));
        assert_eq!(clean::run(&p, &Raw { denoise: 0.0, sharp: 0.0, recipe: false }), p);
        // mniejsze niż jeden kafelek i jego margines
        assert_eq!(clean::run(&scene(20, 9), &Raw::default()).dimensions(), (20, 9));
    }

    #[test]
    fn light_uses_the_spare_range() {
        for most in [0.5, 1.0, 4.0, 30.0] {
            let v: Vec<f32> = (0..=200).map(|i| shoulder(i as f32 / 200.0 * most, most)).collect();
            assert!(v.windows(2).all(|w| w[0] <= w[1]) && v[200] <= 1.0 && (most < 1.05 || v[200] > 0.99), "{most}");
        }
        let n = negative(scene(400, 300));
        let plain = Raw { recipe: false, denoise: 0.5, sharp: 0.0 };
        let see = |r: &Raw, l: Light| n.view(r, &l, false);
        let base = see(&plain, Light::default());
        let more = see(&plain, Light { exposure: 1.0, ..Light::default() });
        assert!(mean(&more, 20..150)[1] > mean(&base, 20..150)[1] + 20.0);
        // cienie rozjaśniają ciemną połowę, a jasną zostawiają
        let open = see(&plain, Light { shadows: 1.0, ..Light::default() });
        assert!(mean(&open, 20..150)[1] > mean(&base, 20..150)[1] + 15.0);
        assert!((mean(&open, 250..380)[1] - mean(&base, 250..380)[1]).abs() < 8.0);
        let calm = see(&plain, Light { highlights: -1.0, ..Light::default() });
        assert!(mean(&calm, 250..380)[1] < mean(&base, 250..380)[1] - 8.0);
        // czysty RAW jest szary, a recipe z aparatu ma jego kolor
        let [r, _, b] = mean(&base, 20..150);
        assert!((r - b).abs() < 2.0);
        let [r, _, b] = mean(&see(&Raw::default(), Light::default()), 20..150);
        assert!(r > b + 20.0, "{r} {b}");
    }

    #[test]
    fn small_image_keeps_the_colours_of_the_sensor() {
        for pattern in ["RGGB", "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG"] {
            let side = if pattern.len() == 4 { 2 } else { 6 };
            let cfa = CFA::new(pattern);
            let of = [0.4, 0.5, 0.2];
            let data = (0..120 * 90).map(|i| of[cfa.color_at(i / 120, i % 120)]).collect();
            let s = Sensor {
                px: PixF32::new_with(data, 120, 90),
                kind: if side == 2 { Kind::Bayer } else { Kind::Xtrans },
                cfa,
                colors: Default::default(),
                area: Rect::new_with_points(rawler::imgop::Point::new(6, 6), rawler::imgop::Point::new(114, 84)),
                balance: [1.0; 3],
                to: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            };
            for side in [30, 100, 500] {
                let p = s.small(side).unwrap();
                assert!(p.pixels().all(|p| p.0.iter().zip(of).all(|(v, o)| (unpacked()[usize::from(*v)] - o).abs() < 0.002)), "{pattern} {side}");
            }
        }
    }

    #[test]
    fn settings_come_back_from_a_file() {
        assert_eq!(serde_json::from_str::<Raw>("{}").unwrap(), Raw::default());
        assert!(Raw::default().valid() && !Raw { denoise: 1.1, ..Raw::default() }.valid() && !Raw { sharp: f32::NAN, ..Raw::default() }.valid());
        assert!(Negative::open(Path::new("nie-ma.RAF")).is_err());
    }
}
