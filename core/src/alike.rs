//! Podobieństwo dwóch zdjęć tej samej sceny, także gdy kadr przesunął się albo zbliżył.
//! Małe kolorowe obrazki nakładamy na siebie z różnym przesunięciem i skalą i bierzemy najlepsze dopasowanie.
use crate::analyze::{self, Analysis};
use image::{RgbImage, imageops::{self, FilterType}};
use std::collections::HashMap;

/// Dłuższy bok zapamiętanego obrazka.
const SIDE: u32 = 30;
/// Dłuższe boki przy porównaniu: zdjęcie w zwykłej skali, mniejsze i większe o jedną czwartą.
const SCALES: [u32; 3] = [19, 24, 30];
/// Najmniejsza wspólna część kadrów, względem mniejszego z nich.
const OVERLAP: f32 = 0.5;
/// Im mniejsza wspólna część, tym łatwiej o przypadkowe dopasowanie, więc tym mniej jest warte. Przy połowie to o 10% mniej.
const DOUBT: f32 = 0.15;

/// Obrazek do porównywania, zrobiony z miniatury ustawionej prosto. Pusty, gdy miniatury nie da się odczytać.
pub fn look(thumb: &[u8]) -> Vec<u8> {
    let Ok((rgb, _)) = analyze::decode(thumb) else { return vec![] };
    let (w, h) = sides(rgb.width(), rgb.height(), SIDE);
    analyze::shrink_rgb(&rgb, w, h).into_raw()
}

fn sides(w: u32, h: u32, long: u32) -> (u32, u32) {
    let k = long as f32 / w.max(h).max(1) as f32;
    let side = |v: u32| ((v as f32 * k).round() as u32).max(4);
    (side(w), side(h))
}

/// Jasność i dwie różnice kolorów. Czwarta liczba tylko wyrównuje do rozmiaru, który procesor liczy naraz.
struct Plane {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

fn planes(a: &Analysis) -> Option<[Plane; 3]> {
    let count = a.look.len() as u32 / 3;
    let w = if a.width >= a.height { SIDE } else { count / SIDE };
    let rgb = RgbImage::from_raw(w, count.checked_div(w)?, a.look.clone())?;
    Some(SCALES.map(|long| {
        let (w, h) = sides(rgb.width(), rgb.height(), long);
        let small = if long == SIDE { rgb.clone() } else { imageops::resize(&rgb, w, h, FilterType::Triangle) };
        let px = small.pixels().map(|p| {
            let [r, g, b] = p.0.map(|v| f32::from(v) / 255.0);
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            [y, r - y, b - y, 0.0]
        }).collect();
        Plane { w: small.width() as usize, h: small.height() as usize, px }
    }))
}

/// Najwyższa zgodność obrazków po przesunięciu jednego względem drugiego, od -1 do 1.
fn best(a: &Plane, b: &Plane) -> f32 {
    let whole = (a.w * a.h).min(b.w * b.h) as f32;
    let span = |d: isize, n: usize, m: usize| (d.max(0) as usize, (n as isize).min(d + m as isize).max(0) as usize);
    let mut top = -1.0f32;
    for dy in 1 - b.h as isize..a.h as isize {
        let (y0, y1) = span(dy, a.h, b.h);
        for dx in 1 - b.w as isize..a.w as isize {
            let (x0, x1) = span(dx, a.w, b.w);
            let n = ((y1 - y0) * (x1 - x0)) as f32;
            if n < OVERLAP * whole {
                continue;
            }
            let mut sum = [[0f32; 4]; 5];
            for y in y0..y1 {
                let p = &a.px[y * a.w + x0..y * a.w + x1];
                let from = (y as isize - dy) as usize * b.w + (x0 as isize - dx) as usize;
                for (p, q) in p.iter().zip(&b.px[from..from + p.len()]) {
                    for c in 0..4 {
                        sum[0][c] += p[c];
                        sum[1][c] += q[c];
                        sum[2][c] += p[c] * p[c];
                        sum[3][c] += q[c] * q[c];
                        sum[4][c] += p[c] * q[c];
                    }
                }
            }
            let [p, q, pp, qq, pq] = sum;
            let total = |f: &dyn Fn(usize) -> f32| (0..3).map(f).sum::<f32>();
            let both = total(&|c| pq[c] - p[c] * q[c] / n);
            let size = total(&|c| pp[c] - p[c] * p[c] / n) * total(&|c| qq[c] - q[c] * q[c] / n);
            // gładka ściana albo czerń pasuje do wszystkiego, więc nic nie znaczy
            if size > 1e-4 {
                top = top.max(both / size.sqrt() * (n / whole).powf(DOUBT));
            }
        }
    }
    top
}

/// Zero, gdy któregoś ze zdjęć nie ma z czym porównać.
pub fn alike(a: &Analysis, b: &Analysis) -> f32 {
    let (Some([a0, a1, a2]), Some([b0, b1, b2])) = (planes(a), planes(b)) else { return 0.0 };
    [(&a1, &b1), (&a1, &b0), (&a1, &b2), (&a0, &b1), (&a2, &b1)].iter().map(|(a, b)| best(a, b)).fold(0.0, f32::max)
}

/// Porównania już policzone, według numerów ujęć. Okno pyta o serie wiele razy, a zdjęcia się nie zmieniają.
#[derive(Default)]
pub struct Pairs(HashMap<(usize, usize), f32>);

impl Pairs {
    pub fn get(&mut self, info: &[Option<Analysis>], a: usize, b: usize) -> f32 {
        *self.0.entry((a.min(b), a.max(b))).or_insert_with(|| match (&info[a], &info[b]) { (Some(a), Some(b)) => alike(a, b), _ => 0.0 })
    }
    /// Zdjęcie ma nową treść.
    pub fn forget(&mut self, id: usize) {
        self.0.retain(|k, _| k.0 != id && k.1 != id);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Wycinek zmyślonej sceny z kolorowymi plamami.
    pub fn view(seed: u32, x: f32, y: f32, zoom: f32, tall: bool) -> Analysis {
        let (w, h) = if tall { (20, 30) } else { (30, 20) };
        let spots: Vec<[f32; 6]> = (0..24u32).map(|i| {
            let r = |k: u32| {
                let mut v = (seed * 1000 + i * 6 + k).wrapping_mul(0x9E37_79B9);
                for _ in 0..3 {
                    v = (v ^ (v >> 15)).wrapping_mul(0x85EB_CA6B);
                }
                (v >> 8) as f32 / (1u32 << 24) as f32
            };
            [r(0) * 60.0 - 15.0, r(1) * 50.0 - 15.0, 2.0 + r(2) * 4.0, r(3), r(4), r(5)]
        }).collect();
        let img = RgbImage::from_fn(w, h, |i, j| {
            let (px, py) = (x + i as f32 / zoom, y + j as f32 / zoom);
            let mut c = [0.3f32; 3];
            for s in &spots {
                if (px - s[0]).hypot(py - s[1]) < s[2] {
                    c = [s[3], s[4], s[5]];
                }
            }
            image::Rgb(c.map(|v| (v * 255.0) as u8))
        });
        Analysis { width: w * 100, height: h * 100, look: img.into_raw(), ..Analysis::default() }
    }

    #[test]
    fn a_moved_or_closer_frame_is_the_same_scene() {
        let a = view(1, 0.0, 0.0, 1.0, false);
        for (name, b) in [("to samo", a.clone()), ("przesunięte", view(1, 7.0, -4.0, 1.0, false)), ("bliżej", view(1, 3.0, 2.0, 1.25, false)), ("pionowe", view(1, 5.0, -4.0, 1.0, true))] {
            assert!(alike(&a, &b) > 0.8, "{name}: {}", alike(&a, &b));
            assert!((alike(&a, &b) - alike(&b, &a)).abs() < 0.02, "{name}");
        }
        for seed in 2..8 {
            assert!(alike(&a, &view(seed, 0.0, 0.0, 1.0, false)) < 0.6, "{seed}: {}", alike(&a, &view(seed, 0.0, 0.0, 1.0, false)));
        }
        // bez obrazka albo w jednolitym obrazku nie ma podobieństwa
        assert_eq!(alike(&a, &Analysis::default()), 0.0);
        let flat = Analysis { look: vec![9; 1800], ..a.clone() };
        assert_eq!(alike(&flat, &flat), 0.0);
        // zapamiętany wynik obowiązuje, dopóki zdjęcie się nie zmieni
        let (mut pairs, mut info) = (Pairs::default(), [Some(a.clone()), Some(a)]);
        assert!(pairs.get(&info, 1, 0) > 0.99);
        info[1] = None;
        assert!(pairs.get(&info, 0, 1) > 0.99);
        pairs.forget(1);
        assert_eq!(pairs.get(&info, 0, 1), 0.0);
    }
}
