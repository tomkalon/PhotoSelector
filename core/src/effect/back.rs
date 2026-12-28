//! Papier, na którym odbitka jest wydrukowana, i tło, na którym leży. Mają własne wady i nie zależą od efektów zdjęcia.
//!
//! Dłuższy bok pliku zostaje taki jak bez tła, więc duże zdjęcie nie robi się od tego jeszcze większe.
use super::caption::{Caption, Form, Printed};
use super::leaf::Leaf;
use super::paper::Card;
use super::{Back, BackKind, BackShape, Field, Page, bright, mixed, rounded};
use crate::light::step;
use image::{RgbImage, RgbaImage};
use rayon::prelude::*;
use std::sync::Arc;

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
    /// Środek odbitki. Z podpisem stoi trochę wyżej niż środek kartki.
    mid: (f32, f32),
    /// Ile punktów kartki przypada na punkt odbitki.
    k: f32,
    sin: f32,
    cos: f32,
}

impl Page {
    /// Drukuje się tylko na zwykłym papierze, a nie na zeszycie, kartonie ani na własnym obrazku.
    pub fn valid(&self) -> bool {
        matches!(self.kind, BackKind::White | BackKind::Plain | BackKind::Cream | BackKind::Pulp) && self.sheet().valid()
    }
    /// Ta sama kartka co w tle, tylko bez obrotu i cienia.
    pub(super) fn sheet(&self) -> Back {
        let Self { kind, shape, size, old } = *self;
        Back { kind, shape, size, old, turn: 0.0, shade: 0.0, own: 0 }
    }
}

/// W jaki sposób odbitka trafia na kartkę.
#[derive(Clone, Copy)]
pub(super) enum Way<'a> {
    /// Leży na niej i rzuca cień.
    Lay,
    /// Jest na niej wydrukowana, razem z podpisem.
    Print(Option<&'a Caption>),
}

impl Back {
    pub fn valid(&self) -> bool {
        let part = |v: f32| (0.0..=1.0).contains(&v);
        (SIZE[0]..=SIZE[1]).contains(&self.size)
            && self.turn.abs() <= TURN
            && part(self.shade)
            && (self.own > 0) == (self.kind == BackKind::Own)
            && self.old.is_none_or(|p| [p.yellow, p.texture, p.wear, p.rim].into_iter().all(part))
    }
    /// Układ strony leksykonu z odbitką rozmiaru `sheet`, jeśli to o nią chodzi w podpisie.
    pub(super) fn leaf(&self, note: &Caption, (w, h): (f32, f32)) -> Option<Arc<Leaf>> {
        let tall = match self.shape {
            BackShape::Photo => None,
            BackShape::Square => Some(1.0),
            BackShape::Portrait => Some(1.25),
        };
        let wide = 0.72 + 0.2 * (self.size - SIZE[0]) / (SIZE[1] - SIZE[0]);
        (note.form == Form::Lexicon).then(|| Leaf::new(note, h / w, tall, wide))
    }
    /// `note` to podpis pod odbitką. Odbitka robi mu miejsce, a kartka zostaje taka sama.
    pub(super) fn table(&self, (w, h): (u32, u32), note: Option<&Caption>) -> Table {
        let (sw, sh) = (w.max(1) as f32, h.max(1) as f32);
        if let Some(l) = note.and_then(|n| self.leaf(n, (sw, sh))) {
            let long = sw.max(sh);
            let (cw, ch) = if l.high <= 1.0 { (long, long * l.high) } else { (long / l.high, long) };
            let ([x, y, pw, ph], wide) = (l.photo, cw.round().max(1.0));
            let mid = ((x + pw / 2.0) * wide, (y + ph / 2.0) * wide);
            return Table { size: (wide as u32, (ch.round() as u32).max(1)), sheet: (sw, sh), mid, k: pw * wide / sw, sin: 0.0, cos: 1.0 };
        }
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
        let short = cw.min(ch);
        let ([side, below], pad) = (note.map_or([0.0; 2], |n| n.room(short)), if note.is_some() { 0.035 * short } else { 0.0 });
        let fit = |all: f32, need: f32, long: f32| ((all - need - 2.0 * pad) / long).max(0.05 * all / long);
        let mut k = self.size * (cw / bw).min(ch / bh);
        if note.is_some() {
            k = k.min(fit(cw, 2.0 * side, bw)).min(fit(ch, below, bh));
        }
        Table { size, sheet: (sw, sh), mid: (size.0 as f32 / 2.0, (size.1 as f32 - below) / 2.0), k, sin, cos }
    }
}

impl Table {
    /// Punkt kartki w punktach odbitki.
    fn to_sheet(self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = ((x - self.mid.0) / self.k, (y - self.mid.1) / self.k);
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
    /// Prostokąt, w którym mieści się cała obrócona odbitka: lewy, górny, prawy i dolny brzeg.
    fn around(self) -> [f32; 4] {
        let (w, h) = (self.sheet.0 * self.k / 2.0, self.sheet.1 * self.k / 2.0);
        let (bw, bh) = (w * self.cos + h * self.sin.abs(), w * self.sin.abs() + h * self.cos);
        [self.mid.0 - bw, self.mid.1 - bh, self.mid.0 + bw, self.mid.1 + bh]
    }
    /// Prostokąt, który na pewno mieści się w obróconej części odbitki.
    pub(super) fn inside(self, [x, y, w, h]: [u32; 4]) -> [u32; 4] {
        let (hw, hh) = (w as f32 / 2.0 * self.k, h as f32 / 2.0 * self.k);
        let (sin, two) = (self.sin.abs(), self.cos * self.cos - self.sin * self.sin);
        let fit = |a: f32, b: f32| ((a * self.cos - b * sin) / two).max(a * 0.2);
        let (iw, ih) = (fit(hw, hh), fit(hh, hw));
        let (dx, dy) = ((x as f32 + w as f32 / 2.0 - self.sheet.0 / 2.0) * self.k, (y as f32 + h as f32 / 2.0 - self.sheet.1 / 2.0) * self.k);
        let (cx, cy) = (dx * self.cos - dy * self.sin + self.mid.0, dx * self.sin + dy * self.cos + self.mid.1);
        let span = |c: f32, half: f32, all: u32| {
            let from = ((c - half).ceil().max(0.0) as u32).min(all - 1);
            (from, ((c + half).floor().max(0.0) as u32).clamp(from + 1, all) - from)
        };
        let ((x, w), (y, h)) = (span(cx, iw, self.size.0), span(cy, ih, self.size.1));
        [x, y, w, h]
    }
}

/// Kładzie odbitkę na kartce albo ją na niej drukuje. `sheet` to jej część zaczynająca się w `from`, a `area` to potrzebny wycinek kartki.
/// `own` to obrazek użytkownika.
#[allow(clippy::too_many_arguments)]
pub(super) fn lay(b: &Back, seed: u32, t: Table, sheet: &RgbaImage, from: [u32; 2], area: [u32; 4], own: Option<&RgbImage>, way: Way) -> RgbImage {
    let card = Card::new(b, t.size, mixed(seed, b.old.map_or(0, |p| p.layout), 12), own);
    let short = t.size.0.min(t.size.1) as f32;
    let (print, note) = match way {
        Way::Lay => (false, None),
        Way::Print(note) => (true, note),
    };
    // farba nigdy nie jest tak czarna jak na ekranie, a w szorstki papier wsiąka bardziej niż w kredowy
    let faded = if b.kind == BackKind::White { 0.015 } else { 0.045 };
    let note = note.map(|n| {
        if let Some(l) = b.leaf(n, t.sheet) {
            return Printed::leaf(&l, t.size.0 as f32, area, mixed(seed, 0, 13));
        }
        let place @ [left, _, right, low] = t.around();
        // na ciemnym kartonie i na ciemnym obrazku użytkownika farba musi być jasna
        let y = (low + 0.05 * short).min(t.size.1 as f32 - 1.0);
        let row = card.row(y.floor() + 0.5);
        let mean = (0..24).map(|i| bright(card.at(&row, (left + (right - left) * (i as f32 + 0.5) / 24.0).floor() + 0.5, y.floor() + 0.5))).sum::<f32>() / 24.0;
        Printed::new(n, place, None, short, mixed(seed, 0, 13), mean < 0.4)
    });
    let (hw, hh) = (t.sheet.0 * t.k / 2.0, t.sheet.1 * t.k / 2.0);
    // Papier leży płasko, więc cień jest ciemny i cienki, tuż przy krawędzi. Trzeci, szerszy, widać tylko tam, gdzie
    // odbitka trochę odstaje. Równy i szeroki cień dookoła wyglądałby, jakby zdjęcie wisiało w powietrzu.
    let shades = [([0.0002, 0.0005], 0.0018, 0.75), ([0.0014, 0.0028], 0.0045, 0.55), ([0.0032, 0.0075], 0.014, 0.42)]
        .map(|(o, blur, power): ([f32; 2], f32, f32)| (o.map(|v| v * short), blur * short, power * b.shade));
    let lift = (!print && b.shade > 0.0).then(|| Field::cloud(t.size.0 as f32, t.size.1 as f32, 2.6 / short, mixed(seed, 1, 14)));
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
        let paper = card.row(y + 0.5);
        let note = note.as_ref().map(|n| n.row(y + 0.5));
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
            if print {
                // farba jest przezroczysta, więc faktura, plamy i zagięcia papieru przechodzą przez zdjęcie
                let mut under = card.at(&paper, x + 0.5, y + 0.5);
                if let Some(n) = &note {
                    n.put(&mut under, x + 0.5, y + 0.5);
                }
                c = std::array::from_fn(|i| under[i] * (1.0 - top[3] + top[3] * faded + c[i] * (1.0 - faded)));
            } else if top[3] < 0.999 {
                let mut under = card.at(&paper, x + 0.5, y + 0.5);
                let up = lift.as_ref().map_or(0.0, |f| step(-0.45, 0.8, f.at(x, y)));
                for (i, ([ox, oy], blur, power)) in shades.iter().enumerate() {
                    let power = if i == 2 { power * (0.12 + 0.88 * up) } else { *power };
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
