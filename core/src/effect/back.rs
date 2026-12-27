//! Tło: kartka, na której leży gotowa odbitka. Ma własne wady i nie zależy od efektów zdjęcia.
//!
//! Dłuższy bok pliku zostaje taki jak bez tła, więc duże zdjęcie nie robi się od tego jeszcze większe.
use super::{Back, BackKind, BackShape, Effects, Field, Sheet, Wave, mixed, rounded};
use crate::light::step;
use image::{RgbImage, RgbaImage};
use rayon::prelude::*;

/// Największy obrót w stopniach. Tyle samo ma suwak.
pub const TURN: f32 = 15.0;
/// Jaką część kartki zajmuje odbitka: od i do.
pub const SIZE: [f32; 2] = [0.4, 0.95];

/// Gdzie na kartce leży odbitka.
#[derive(Clone, Copy)]
pub(super) struct Table {
    /// Rozmiar kartki i odbitki.
    pub(super) size: (u32, u32),
    sheet: (f32, f32),
    /// Ile punktów kartki przypada na punkt odbitki.
    k: f32,
    sin: f32,
    cos: f32,
}

impl Back {
    pub fn valid(&self) -> bool {
        let part = |v: f32| (0.0..=1.0).contains(&v);
        (SIZE[0]..=SIZE[1]).contains(&self.size)
            && self.turn.abs() <= TURN
            && part(self.shade)
            && (self.own > 0) == (self.kind == BackKind::Own)
            && self.old.is_none_or(|p| [p.yellow, p.texture, p.wear].into_iter().all(part))
    }
    pub(super) fn table(&self, (w, h): (u32, u32)) -> Table {
        let (sw, sh) = (w.max(1) as f32, h.max(1) as f32);
        let (sin, cos) = self.turn.to_radians().sin_cos();
        // obrócona odbitka potrzebuje więcej miejsca
        let (bw, bh) = (sw * cos + sh * sin.abs(), sw * sin.abs() + sh * cos);
        let ratio = match self.shape {
            BackShape::Photo => sw / sh,
            BackShape::Square => 1.0,
            BackShape::Portrait => 0.8,
        };
        let long = sw.max(sh);
        let (cw, ch) = if ratio >= 1.0 { (long, long / ratio) } else { (long * ratio, long) };
        let size = ((cw.round() as u32).max(1), (ch.round() as u32).max(1));
        Table { size, sheet: (sw, sh), k: self.size * (cw / bw).min(ch / bh), sin, cos }
    }
}

impl Table {
    /// Punkt kartki w punktach odbitki.
    fn to_sheet(self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = ((x - self.size.0 as f32 / 2.0) / self.k, (y - self.size.1 as f32 / 2.0) / self.k);
        (dx * self.cos + dy * self.sin + self.sheet.0 / 2.0, dy * self.cos - dx * self.sin + self.sheet.1 / 2.0)
    }
    /// Część odbitki potrzebna do wycinka `area` kartki, z zapasem na przejścia między punktami.
    pub(super) fn under(self, area: [u32; 4]) -> [u32; 4] {
        let (x, y) = (area[0] as f32, area[1] as f32);
        let (w, h) = (area[2] as f32, area[3] as f32);
        let at = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|(x, y)| self.to_sheet(x, y));
        let room = 2.0 / self.k + 2.0;
        let span = |v: [f32; 4], all: f32| {
            let from = (v.into_iter().fold(f32::MAX, f32::min) - room).floor().clamp(0.0, all - 1.0);
            let to = (v.into_iter().fold(f32::MIN, f32::max) + room).ceil().clamp(from + 1.0, all);
            (from as u32, (to - from) as u32)
        };
        let ((x, w), (y, h)) = (span(at.map(|p| p.0), self.sheet.0), span(at.map(|p| p.1), self.sheet.1));
        [x, y, w, h]
    }
    /// Prostokąt, który na pewno mieści się w obróconej części odbitki.
    pub(super) fn inside(self, [x, y, w, h]: [u32; 4]) -> [u32; 4] {
        let (hw, hh) = (w as f32 / 2.0 * self.k, h as f32 / 2.0 * self.k);
        let (sin, two) = (self.sin.abs(), self.cos * self.cos - self.sin * self.sin);
        let fit = |a: f32, b: f32| ((a * self.cos - b * sin) / two).max(a * 0.2);
        let (iw, ih) = (fit(hw, hh), fit(hh, hw));
        let (dx, dy) = ((x as f32 + w as f32 / 2.0 - self.sheet.0 / 2.0) * self.k, (y as f32 + h as f32 / 2.0 - self.sheet.1 / 2.0) * self.k);
        let (cx, cy) = (dx * self.cos - dy * self.sin + self.size.0 as f32 / 2.0, dx * self.sin + dy * self.cos + self.size.1 as f32 / 2.0);
        let span = |c: f32, half: f32, all: u32| {
            let from = ((c - half).ceil().max(0.0) as u32).min(all - 1);
            (from, ((c + half).floor().max(0.0) as u32).clamp(from + 1, all) - from)
        };
        let ((x, w), (y, h)) = (span(cx, iw, self.size.0), span(cy, ih, self.size.1));
        [x, y, w, h]
    }
}

/// Sama kartka: papier, linie i wady.
pub(crate) struct Card {
    kind: BackKind,
    board: [f32; 3],
    /// Jak mocno widać włókna, ziarno papieru i łagodne plamy.
    rough: [f32; 3],
    fibre: Wave,
    grit: Wave,
    blot: Field,
    short: f32,
    size: (f32, f32),
    old: Sheet,
    own: Option<Picture>,
}
/// Obrazek użytkownika, który wypełnia całą kartkę. Nadmiar z jednej pary boków jest ucięty po równo.
struct Picture {
    img: RgbImage,
    /// Ile punktów obrazka przypada na punkt kartki i gdzie się zaczyna.
    k: f32,
    from: (f32, f32),
}
impl Picture {
    fn new(img: &RgbImage, (w, h): (f32, f32)) -> Option<Self> {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let k = (iw / w).min(ih / h);
        // duży obrazek najpierw zmniejszamy, żeby drobne wzory nie migotały
        let small = |v: f32| ((v / k).round() as u32).max(1);
        let img = if k > 1.0 { crate::analyze::resized(img, small(iw), small(ih)).ok()? } else { img.clone() };
        let k = k.min(1.0);
        Some(Self { k, from: ((img.width() as f32 - w * k) / 2.0, (img.height() as f32 - h * k) / 2.0), img })
    }
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let (u, v) = (self.from.0 + x * self.k - 0.5, self.from.1 + y * self.k - 0.5);
        let (i, j) = (u.floor(), v.floor());
        let (fx, fy) = (u - i, v - j);
        let get =
            |x: f32, y: f32| self.img.get_pixel((x.max(0.0) as u32).min(self.img.width() - 1), (y.max(0.0) as u32).min(self.img.height() - 1)).0.map(f32::from);
        let (a, b, c, d) = (get(i, j), get(i + 1.0, j), get(i, j + 1.0), get(i + 1.0, j + 1.0));
        std::array::from_fn(|n| ((a[n] * (1.0 - fx) + b[n] * fx) * (1.0 - fy) + (c[n] * (1.0 - fx) + d[n] * fx) * fy) / 255.0)
    }
}
impl Card {
    pub(crate) fn new(b: &Back, size: (u32, u32), seed: u32, own: Option<&RgbImage>) -> Self {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let short = w.min(h);
        let (board, rough) = match b.kind {
            BackKind::White | BackKind::Own => ([0.966, 0.963, 0.955], [0.007, 0.004, 0.008]),
            BackKind::Cream => ([0.95, 0.912, 0.826], [0.010, 0.006, 0.014]),
            BackKind::Notebook => ([0.976, 0.968, 0.943], [0.007, 0.004, 0.010]),
            BackKind::Cardboard => ([0.765, 0.605, 0.425], [0.045, 0.035, 0.030]),
            BackKind::Album => ([0.152, 0.147, 0.145], [0.090, 0.110, 0.060]),
        };
        let old = Effects { seed, paper: b.old, ..Effects::default() };
        Self {
            kind: b.kind,
            board,
            rough,
            fibre: Wave::wide([330.0 / short, 110.0 / short], 0.35, seed.wrapping_add(1), 1.0),
            grit: Wave::new(290.0 / short, 0.9, seed.wrapping_add(2), 1.0),
            blot: Field::cloud(w, h, 3.0 / short, seed.wrapping_add(3)),
            short,
            size: (w, h),
            old: Sheet::new(&old, w, h, false),
            own: own.filter(|i| b.kind == BackKind::Own && i.width() > 0 && i.height() > 0).and_then(|i| Picture::new(i, (w, h))),
        }
    }
    pub(crate) fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let tone = 1.0 + self.rough[0] * self.fibre.at(x, y) + self.rough[1] * self.grit.at(x, y) + self.rough[2] * self.blot.at(x, y);
        let mut c = self.own.as_ref().map_or_else(|| self.board.map(|v| v * tone), |p| p.at(x, y));
        if self.kind == BackKind::Notebook {
            // przynajmniej punkt szerokości, żeby na małym podglądzie linie nie znikały
            let (gap, half) = (self.short * 0.054, (self.short * 0.0011).max(0.5));
            let line = |d: f32| 1.0 - step(half - 0.5, half + 0.5, d.abs());
            let first = self.size.1 * 0.12;
            if y > first - gap / 2.0 {
                let d = (y - first + gap / 2.0).rem_euclid(gap) - gap / 2.0;
                c = super::blend(c, [0.56, 0.69, 0.76], line(d) * 0.75);
            }
            c = super::blend(c, [0.84, 0.42, 0.38], line(x - self.size.0 * 0.115) * 0.7);
        }
        let none = super::stain::Row::default();
        self.old.put(&mut c, &none, x, y, false);
        c
    }
}

/// Kładzie odbitkę na kartce. `sheet` to jej część zaczynająca się w `from`, a `area` to potrzebny wycinek kartki.
/// `own` to obrazek użytkownika.
pub(super) fn lay(b: &Back, seed: u32, t: Table, sheet: &RgbaImage, from: [u32; 2], area: [u32; 4], own: Option<&RgbImage>) -> RgbImage {
    let card = Card::new(b, t.size, mixed(seed, b.old.map_or(0, |p| p.layout), 12), own);
    let short = t.size.0.min(t.size.1) as f32;
    let (hw, hh) = (t.sheet.0 * t.k / 2.0, t.sheet.1 * t.k / 2.0);
    // cień szeroki i miękki oraz wąski, tuż pod krawędzią
    let shades = [([0.006, 0.014], 0.034, 0.52), ([0.0012, 0.0028], 0.006, 0.42)]
        .map(|(o, blur, power): ([f32; 2], f32, f32)| (o.map(|v| v * short), blur * short, power * b.shade));
    let (w, h) = (i64::from(sheet.width()), i64::from(sheet.height()));
    let raw = sheet.as_raw();
    // kolor razem z tym, ile odbitki jest w tym miejscu
    let sample = |u: f32, v: f32| -> [f32; 4] {
        let (u, v) = (u - 0.5 - from[0] as f32, v - 0.5 - from[1] as f32);
        let (i, j) = (u.floor(), v.floor());
        let (fx, fy) = (u - i, v - j);
        let (i, j) = (i as i64, j as i64);
        let mut out = [0.0; 4];
        for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (x, y) = (i + dx, j + dy);
            if (0..w).contains(&x) && (0..h).contains(&y) {
                let n = (y * w + x) as usize * 4;
                let a = f32::from(raw[n + 3]) / 255.0 * k;
                for c in 0..3 {
                    out[c] += f32::from(raw[n + c]) / 255.0 * a;
                }
                out[3] += a;
            }
        }
        out
    };
    // zmniejszona odbitka nie może migotać, więc punkt kartki to średnia z kilku miejsc
    let n = ((1.0 / t.k).ceil() as u32).clamp(1, 3);
    let steps: Vec<(f32, f32)> = (0..n * n).map(|i| (((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32)).collect();
    let mut out = vec![0u8; area[2] as usize * area[3] as usize * 3];
    out.par_chunks_exact_mut((area[2] as usize * 3).max(1)).enumerate().for_each(|(row, line)| {
        let y = (row as u32 + area[1]) as f32;
        for (col, px) in line.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let x = (col as u32 + area[0]) as f32;
            let (u, v) = t.to_sheet(x + 0.5, y + 0.5);
            let off = |u: f32, v: f32| rounded((u - t.sheet.0 / 2.0) * t.k, (v - t.sheet.1 / 2.0) * t.k, hw, hh, 0.0);
            let mut top = [0.0; 4];
            if off(u, v) < 2.0 {
                for (dx, dy) in &steps {
                    let (u, v) = t.to_sheet(x + dx, y + dy);
                    let c = sample(u, v);
                    top = std::array::from_fn(|i| top[i] + c[i]);
                }
                top = top.map(|v| v / steps.len() as f32);
            }
            let mut c = [top[0], top[1], top[2]];
            if top[3] < 0.999 {
                let mut under = card.at(x + 0.5, y + 0.5);
                for ([ox, oy], blur, power) in &shades {
                    let (u, v) = t.to_sheet(x + 0.5 - ox, y + 0.5 - oy);
                    let k = 1.0 - power * (1.0 - step(-*blur, *blur, off(u, v)));
                    under = under.map(|v| v * k);
                }
                c = std::array::from_fn(|i| c[i] + under[i] * (1.0 - top[3]));
            }
            *px = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    });
    RgbImage::from_raw(area[2], area[3], out).unwrap_or_default()
}
