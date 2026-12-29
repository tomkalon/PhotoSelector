//! Kolaż: kilka zdjęć jako odbitki na jednej kartce, na kolorze albo na przezroczystym tle.
//!
//! Miejsca i rozmiary są względne, więc podgląd i pełny plik wyglądają tak samo. Układ jest zapisany w samym JPG, bez
//! żadnych ścieżek, dzięki czemu kolaż można potem otworzyć i poprawić.
use crate::analyze::{encode_fast, resized};
use crate::edit::{Edit, Kit};
use crate::effect::{Back, BackKind, Effects, Frame, Paper, paper::Card, solid};
use crate::export::{Format, Ready};
use crate::light::blur;
use crate::recipe::{Recipe, print};
use crate::{effect, meta};
use image::{RgbImage, RgbaImage, imageops};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Najwięcej zdjęć na jednej kartce.
pub const MOST: usize = 60;
pub(crate) const NOTE: &[u8] = b"PhotoSelector: kolaz ";
/// Komentarz w JPG mieści najwyżej 65 533 bajty.
const ROOM: usize = 60_000;

/// Na czym leżą zdjęcia.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Ground {
    /// Przezroczyste. `trim`: plik kończy się tam, gdzie zdjęcia i ich cienie.
    Clear {
        trim: bool,
    },
    Color {
        rgb: [u8; 3],
    },
    /// Kartka, ta sama co w Tle zdjęcia. `own` to numer własnego obrazka.
    Card {
        card: BackKind,
        #[serde(default)]
        own: u32,
        #[serde(default)]
        old: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Scatter,
    Grid,
    Row,
    Hero,
    Pile,
}
/// Ustawienia, z których interfejs rozkłada zdjęcia. Do narysowania kolażu nie są potrzebne.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub layout: Layout,
    pub size: f32,
    pub over: f32,
    pub gap: f32,
    pub turn: f32,
}

/// Jedno zdjęcie na kartce.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Print {
    /// Nazwa pliku i odcisk jego obrazu. Program znajduje po nich zdjęcie, gdy kolaż jest otwierany ponownie.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub from: String,
    /// Bez ramki zdjęcie leży na kartce takie, jakie jest.
    pub frame: Option<Frame>,
    /// Numer, od którego zależą wyszarpane brzegi.
    #[serde(default)]
    pub seed: u32,
    /// Które to zdjęcie w układzie. Nie zmienia się, gdy zdjęcie idzie na wierzch albo pod spód.
    #[serde(default)]
    pub slot: u32,
    /// Środek jako część szerokości i wysokości kartki.
    pub x: f32,
    pub y: f32,
    /// Dłuższy bok odbitki jako część krótszego boku kartki.
    pub size: f32,
    /// Obrót w stopniach, w prawo na plusie.
    pub turn: f32,
    /// Proporcje kadru w ramce. Bez nich widać całe zdjęcie.
    pub ratio: Option<f32>,
    /// Ile razy kadr jest mniejszy od największego możliwego i gdzie ma środek.
    pub zoom: f32,
    pub at: [f32; 2],
}

/// Kolejność w `prints` to kolejność układania: ostatnie leży na wierzchu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Collage {
    /// Szerokość kartki podzielona przez wysokość.
    pub ratio: f32,
    pub ground: Ground,
    /// Siła cieni.
    pub shade: f32,
    pub seed: u32,
    #[serde(default)]
    pub plan: Plan,
    pub prints: Vec<Print>,
}

impl Print {
    fn valid(&self) -> bool {
        let part = |v: f32| (0.0..=1.0).contains(&v);
        let near = |v: f32| (-1.0..=2.0).contains(&v);
        near(self.x)
            && near(self.y)
            && (0.02..=3.0).contains(&self.size)
            && self.turn.abs() <= 180.0
            && self.ratio.is_none_or(|r| (0.2..=5.0).contains(&r))
            && (1.0..=8.0).contains(&self.zoom)
            && self.at.into_iter().all(part)
            && self.frame.is_none_or(|f| part(f.width))
    }
    /// Jak duże zdjęcie wystarczy, żeby odbitka miała `long` punktów.
    pub fn need(&self, long: u32) -> u32 {
        // przycięte zdjęcie jest w całości większe niż to, co z niego widać
        let more = self.zoom * if self.ratio.is_some() { 1.8 } else { 1.0 };
        ((long as f32 * more).ceil() as u32).max(64)
    }
    /// Odbitka o dłuższym boku najwyżej `long`: kadr ze zdjęcia razem z ramką.
    pub fn sheet(&self, photo: &RgbaImage, long: u32) -> Result<RgbaImage, String> {
        let (w, h) = (photo.width() as f32, photo.height() as f32);
        if w < 1.0 || h < 1.0 || !self.valid() {
            return Err("Nieprawidłowe ustawienia kolażu".into());
        }
        let ratio = self.ratio.unwrap_or(w / h);
        let (cw, ch) = if w / h > ratio { (h * ratio, h) } else { (w, w / ratio) };
        let (cw, ch) = ((cw / self.zoom).max(1.0), (ch / self.zoom).max(1.0));
        let from = |at: f32, all: f32, part: f32| ((at * all - part / 2.0).clamp(0.0, all - part).round() as u32).min(all as u32 - 1);
        let (x, y) = (from(self.at[0], w, cw), from(self.at[1], h, ch));
        let (cw, ch) = ((cw.round() as u32).clamp(1, photo.width() - x), (ch.round() as u32).clamp(1, photo.height() - y));
        let effects = Effects { seed: self.seed, frame: self.frame, ..Effects::default() };
        let size = |k: f32| (((cw as f32 * k).round() as u32).max(1), ((ch as f32 * k).round() as u32).max(1));
        let whole = effects.size(cw, ch);
        let mut k = (long as f32 / whole.0.max(whole.1) as f32).min(1.0);
        let fits = |k: f32| {
            let (w, h) = effects.size(size(k).0, size(k).1);
            w.max(h) <= long.max(8)
        };
        while !fits(k) && k > 0.001 {
            k *= 0.999;
        }
        let part = if (x, y, cw, ch) == (0, 0, photo.width(), photo.height()) { None } else { Some(imageops::crop_imm(photo, x, y, cw, ch).to_image()) };
        let part = part.as_ref().unwrap_or(photo);
        let small = if size(k) == (cw, ch) { part.clone() } else { shrunk(part, size(k))? };
        Ok(if self.frame.is_some() { effects.sheet(&on_white(&small), 1.0) } else { small })
    }
}

/// Zmniejsza razem z przezroczystością. Kolor spod przezroczystych punktów nie może wyjść na brzeg.
fn shrunk(img: &RgbaImage, (w, h): (u32, u32)) -> Result<RgbaImage, String> {
    if img.pixels().all(|p| p.0[3] == 255) {
        let rgb = RgbImage::from_fn(img.width(), img.height(), |x, y| image::Pixel::to_rgb(img.get_pixel(x, y)));
        return Ok(solid(&resized(&rgb, w, h)?));
    }
    let pre = RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|v| (u16::from(v) * u16::from(a) / 255) as u8))
    });
    let mask = RgbImage::from_fn(img.width(), img.height(), |x, y| image::Rgb([img.get_pixel(x, y).0[3]; 3]));
    let (pre, mask) = (resized(&pre, w, h)?, resized(&mask, w, h)?);
    Ok(RgbaImage::from_fn(w, h, |x, y| {
        let (a, [r, g, b]) = (mask.get_pixel(x, y).0[0], pre.get_pixel(x, y).0);
        let up = |v: u8| if a == 0 { 0 } else { (u16::from(v) * 255 / u16::from(a)).min(255) as u8 };
        image::Rgba([up(r), up(g), up(b), a])
    }))
}
fn on_white(img: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let a = u32::from(a);
        image::Rgb([(r, 250), (g, 249), (b, 246)].map(|(v, white): (u8, u32)| ((u32::from(v) * a + white * (255 - a) + 127) / 255) as u8))
    })
}

/// Zdjęcie tak, jak je widać w programie, najwyżej tak duże jak `most`, w kolorach sRGB: na jednej kartce mogą leżeć
/// zdjęcia z różnymi profilami. `recipe` to przepis kopii, której ustawienia nie zaczynają od oryginału.
pub fn photo((path, jpg): (&Path, &[u8]), edit: &Edit, recipe: Option<&Recipe>, kit: &Kit, most: u32) -> Result<RgbaImage, String> {
    let cut = recipe.filter(|r| !edit.origin && r.cuts()).map(|r| r.clear(edit, jpg, kit, most)).transpose()?.flatten();
    let (img, icc) = match cut {
        Some(v) => v,
        None => edit.clear(edit.start(jpg, path, kit)?, kit, most)?,
    };
    Ok(match icc.and_then(|p| to_srgb(&img, &p)) {
        Some(img) => img,
        None => img,
    })
}
/// Bez czytelnego profilu kolory zostają bez zmian.
fn to_srgb(img: &RgbaImage, icc: &[u8]) -> Option<RgbaImage> {
    use moxcms::{ColorProfile, Layout, TransformOptions};
    let from = ColorProfile::new_from_slice(icc).ok()?;
    let to = ColorProfile::new_srgb();
    let t = from.create_transform_8bit(Layout::Rgba, &to, Layout::Rgba, TransformOptions::default()).ok()?;
    let mut out = vec![0; img.as_raw().len()];
    t.transform(img.as_raw(), &mut out).ok()?;
    RgbaImage::from_raw(img.width(), img.height(), out)
}

/// Odbitka leży płasko, więc cień jest krótki: ledwie widoczny szerszy i ciemny, tuż przy krawędzi. Kolejno
/// przesunięcie, rozmycie i siła. Długości to części krótszego boku odbitki, a rozmycie to odchylenie standardowe,
/// tak samo jak w `drop-shadow` w podglądzie.
pub const SHADES: [([f32; 2], f32, f32); 2] = [([0.0035, 0.0080], 0.0085, 0.34), ([0.0010, 0.0024], 0.0026, 0.62)];

/// Rozmyty kształt odbitki, z zapasem dookoła.
struct Shadow {
    v: Vec<f32>,
    w: usize,
    h: usize,
    /// Ile pól przypada na punkt odbitki i ile pól jest zapasu.
    per: f32,
    room: f32,
}
impl Shadow {
    /// `soft` to rozmycie w punktach odbitki.
    fn new(sheet: &RgbaImage, soft: f32) -> Self {
        let (sw, sh) = (sheet.width() as usize, sheet.height() as usize);
        // trzy rozmycia po kwadracie o boku 2r + 1 dają odchylenie około r + 0,5
        let per = (3.5 / soft.max(0.01)).min(1.0);
        let r = (soft * per - 0.5).round().max(1.0) as usize;
        let room = r * 3 + 1;
        let (w, h) = ((sw as f32 * per).ceil() as usize + 2 * room, (sh as f32 * per).ceil() as usize + 2 * room);
        let (mut v, mut n) = (vec![0.0f32; w * h], vec![0.0f32; w * h]);
        for (y, row) in sheet.as_raw().chunks_exact(sw * 4).enumerate() {
            let line = ((y as f32 + 0.5) * per) as usize + room;
            for (x, px) in row.as_chunks::<4>().0.iter().enumerate() {
                let at = line * w + ((x as f32 + 0.5) * per) as usize + room;
                v[at] += f32::from(px[3]) / 255.0;
                n[at] += 1.0;
            }
        }
        v.iter_mut().zip(&n).for_each(|(v, n)| *v /= n.max(1.0));
        let v = (0..3).fold(v, |v, _| blur(&v, w, h, r));
        Self { v, w, h, per, room: room as f32 }
    }
    fn at(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (u * self.per + self.room - 0.5, v * self.per + self.room - 0.5);
        if x < 0.0 || y < 0.0 || x >= (self.w - 1) as f32 || y >= (self.h - 1) as f32 {
            return 0.0;
        }
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (a, b) = (&self.v[j * self.w + i..][..2], &self.v[(j + 1) * self.w + i..][..2]);
        let (top, low) = (a[0] + (a[1] - a[0]) * fx, b[0] + (b[1] - b[0]) * fx);
        top + (low - top) * fy
    }
}

/// Odbitka położona na kartce, w punktach gotowego obrazu.
struct Laid<'a> {
    sheet: &'a RgbaImage,
    /// Środek i liczba punktów odbitki na punkt obrazu.
    mid: [f32; 2],
    per: f32,
    sin: f32,
    cos: f32,
    /// Miejsce razem z cieniem i sama odbitka: od i do.
    all: [f32; 4],
    own: [f32; 4],
    shades: Vec<(Shadow, [f32; 2], f32)>,
    steps: Vec<(f32, f32)>,
}
impl<'a> Laid<'a> {
    fn new(p: &Print, sheet: &'a RgbaImage, mid: [f32; 2], long: f32, shade: f32) -> Self {
        let (sw, sh) = (sheet.width() as f32, sheet.height() as f32);
        let (sin, cos) = p.turn.to_radians().sin_cos();
        let (mut per, mut mid) = (sw.max(sh) / long, mid);
        if p.turn == 0.0 && (per - 1.0).abs() * sw.max(sh) < 2.0 {
            // prosta odbitka trafia dokładnie w punkty obrazu, więc nic się nie rozmywa
            per = 1.0;
            mid = [(mid[0] - sw / 2.0).round() + sw / 2.0, (mid[1] - sh / 2.0).round() + sh / 2.0];
        }
        let (w, h) = (sw / per / 2.0, sh / per / 2.0);
        let half = [w * cos.abs() + h * sin.abs() + 1.0, w * sin.abs() + h * cos.abs() + 1.0];
        let own = [mid[0] - half[0], mid[1] - half[1], mid[0] + half[0], mid[1] + half[1]];
        let short = 2.0 * w.min(h);
        let mut all = own;
        let mut shades = Vec::new();
        for (off, soft, power) in SHADES.iter().filter(|_| shade > 0.0) {
            let (off, room) = (off.map(|v| v * short), soft * short * 3.2);
            all = [
                all[0].min(own[0] + off[0] - room),
                all[1].min(own[1] + off[1] - room),
                all[2].max(own[2] + off[0] + room),
                all[3].max(own[3] + off[1] + room),
            ];
            shades.push((Shadow::new(sheet, soft * short * per), off, power * shade));
        }
        let n = if per <= 1.0 { 1 } else { (per.ceil() as u32).clamp(1, 4) };
        let steps = (0..n * n).map(|i| (((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32)).collect();
        Self { sheet, mid, per, sin, cos, all, own, shades, steps }
    }
    fn to_sheet(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = ((x - self.mid[0]) * self.per, (y - self.mid[1]) * self.per);
        (dx * self.cos + dy * self.sin + self.sheet.width() as f32 / 2.0, dy * self.cos - dx * self.sin + self.sheet.height() as f32 / 2.0)
    }
    /// Kolor pomnożony przez to, ile odbitki jest w tym miejscu.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (u, v) = (u - 0.5, v - 0.5);
        let (i, j) = (u.floor(), v.floor());
        let (fx, fy) = (u - i, v - j);
        let (i, j, w, h) = (i as i64, j as i64, i64::from(self.sheet.width()), i64::from(self.sheet.height()));
        let raw = self.sheet.as_raw();
        let mut out = [0.0; 4];
        for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (x, y) = (i + dx, j + dy);
            if k > 0.0 && (0..w).contains(&x) && (0..h).contains(&y) {
                let n = (y * w + x) as usize * 4;
                let a = f32::from(raw[n + 3]) / 255.0 * k;
                for c in 0..3 {
                    out[c] += f32::from(raw[n + c]) / 255.0 * a;
                }
                out[3] += a;
            }
        }
        out
    }
    /// Dokłada cień i odbitkę do punktu `c`, w którym kolor jest już pomnożony przez krycie.
    fn put(&self, c: &mut [f32; 4], x: f32, y: f32) {
        if x < self.all[0] - 1.0 || x > self.all[2] {
            return;
        }
        let mut top = [0.0; 4];
        if x >= self.own[0] - 1.0 && x <= self.own[2] && y >= self.own[1] - 1.0 && y <= self.own[3] {
            for (dx, dy) in &self.steps {
                let (u, v) = self.to_sheet(x + dx, y + dy);
                let s = self.sample(u, v);
                top = std::array::from_fn(|i| top[i] + s[i]);
            }
            top = top.map(|v| v / self.steps.len() as f32);
        }
        if top[3] < 0.999 {
            for (shadow, off, power) in &self.shades {
                let (u, v) = self.to_sheet(x + 0.5 - off[0], y + 0.5 - off[1]);
                let k = 1.0 - power * shadow.at(u, v);
                *c = [c[0] * k, c[1] * k, c[2] * k, 1.0 - (1.0 - c[3]) * k];
            }
        }
        *c = std::array::from_fn(|i| top[i] + c[i] * (1.0 - top[3]));
    }
}

impl Collage {
    pub fn valid(&self) -> bool {
        let part = |v: f32| (0.0..=1.0).contains(&v);
        let ground = match self.ground {
            Ground::Card { card, own, .. } => (own > 0) == (card == BackKind::Own),
            _ => true,
        };
        (0.2..=5.0).contains(&self.ratio)
            && part(self.shade)
            && ground
            && [self.plan.size, self.plan.over, self.plan.gap, self.plan.turn].into_iter().all(part)
            && self.prints.len() <= MOST
            && self.prints.iter().all(Print::valid)
    }
    /// Numer obrazka użytkownika, jeśli jest tłem.
    pub fn card(&self) -> Option<u32> {
        match self.ground {
            Ground::Card { card: BackKind::Own, own, .. } => Some(own),
            _ => None,
        }
    }
    pub fn is_clear(&self) -> bool {
        matches!(self.ground, Ground::Clear { .. })
    }
    /// JPG nie ma przezroczystości, więc w nim przezroczyste tło jest białe.
    #[must_use]
    pub fn flat(mut self) -> Self {
        if self.is_clear() {
            self.ground = Ground::Color { rgb: [255; 3] };
        }
        self
    }
    /// Kartka w jednostkach swojego krótszego boku.
    fn paper(&self) -> [f32; 2] {
        if self.ratio >= 1.0 { [self.ratio, 1.0] } else { [1.0, 1.0 / self.ratio] }
    }
    /// Część kartki, która trafi do pliku. `shapes` to proporcje gotowych odbitek.
    fn area(&self, shapes: &[f32]) -> [f32; 4] {
        let [w, h] = self.paper();
        let whole = [0.0, 0.0, w, h];
        if !matches!(self.ground, Ground::Clear { trim: true }) || self.prints.is_empty() {
            return whole;
        }
        let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (p, shape) in self.prints.iter().zip(shapes) {
            let (pw, ph) = if *shape >= 1.0 { (p.size, p.size / shape) } else { (p.size * shape, p.size) };
            let (sin, cos) = p.turn.to_radians().sin_cos();
            let half = [(pw * cos.abs() + ph * sin.abs()) / 2.0, (pw * sin.abs() + ph * cos.abs()) / 2.0];
            let ([ox, oy], soft, _) = SHADES[0];
            let k = if self.shade > 0.0 { pw.min(ph) } else { 0.0 };
            let (room, ox, oy) = (soft * k * 2.6, ox * k, oy * k);
            let mid = [p.x * w, p.y * h];
            out[0] = out[0].min(mid[0] - half[0] - (room - ox).max(0.0));
            out[1] = out[1].min(mid[1] - half[1] - (room - oy).max(0.0));
            out[2] = out[2].max(mid[0] + half[0] + room + ox);
            out[3] = out[3].max(mid[1] + half[1] + room + oy);
        }
        let (x, y) = (out[0].clamp(0.0, w), out[1].clamp(0.0, h));
        let (right, low) = (out[2].clamp(0.0, w), out[3].clamp(0.0, h));
        // zdjęcia całkiem poza kartką nie mogą dać pustego pliku
        if right - x < 0.02 || low - y < 0.02 { whole } else { [x, y, right - x, low - y] }
    }
    /// Jak duże mają być odbitki, gdy dłuższy bok pliku ma `side` punktów. Obrócone są z zapasem, bo obrót lekko rozmywa.
    pub fn sides(&self, shapes: &[f32], side: u32) -> Vec<u32> {
        let [_, _, w, h] = self.area(shapes);
        let unit = side as f32 / w.max(h);
        self.prints.iter().map(|p| ((p.size * unit * if p.turn == 0.0 { 1.0 } else { 1.4 }).round() as u32).max(8)).collect()
    }
    /// Składa gotowe odbitki w jeden obraz o dłuższym boku `side`. `card` to własny obrazek użytkownika.
    pub fn compose(&self, sheets: &[RgbaImage], card: Option<&RgbImage>, side: u32) -> Result<RgbaImage, String> {
        if !self.valid() || sheets.len() != self.prints.len() || sheets.iter().any(|s| s.width() == 0 || s.height() == 0) {
            return Err("Nieprawidłowe ustawienia kolażu".into());
        }
        let shapes: Vec<f32> = sheets.iter().map(|s| s.width() as f32 / s.height() as f32).collect();
        let [ax, ay, aw, ah] = self.area(&shapes);
        let unit = side.clamp(16, 20_000) as f32 / aw.max(ah);
        let size = (((aw * unit).round() as u32).max(1), ((ah * unit).round() as u32).max(1));
        let [pw, ph] = self.paper().map(|v| v * unit);
        let (left, top) = ((ax * unit).round(), (ay * unit).round());
        let laid: Vec<Laid> =
            self.prints.par_iter().zip(sheets).map(|(p, s)| Laid::new(p, s, [p.x * pw - left, p.y * ph - top], p.size * unit, self.shade)).collect();
        let paper = match self.ground {
            Ground::Card { card: kind, own, old } => {
                let b = Back { kind, own, old: old.then(Paper::default), ..Back::default() };
                Some(Card::new(&b, ((pw.round() as u32).max(1), (ph.round() as u32).max(1)), self.seed, card))
            }
            _ => None,
        };
        let plain = match self.ground {
            Ground::Color { rgb: [r, g, b] } => [r, g, b, 255].map(|v| f32::from(v) / 255.0),
            _ => [0.0; 4],
        };
        let mut out = vec![0u8; size.0 as usize * size.1 as usize * 4];
        out.par_chunks_exact_mut(size.0 as usize * 4).enumerate().for_each(|(y, row)| {
            let y = y as f32;
            let paper = paper.as_ref().map(|p| (p, p.row(y + top + 0.5)));
            let here: Vec<&Laid> = laid.iter().filter(|l| y >= l.all[1] - 1.0 && y <= l.all[3]).collect();
            for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = x as f32;
                let mut c = paper.as_ref().map_or(plain, |(p, row)| {
                    let [r, g, b] = p.at(row, x + left + 0.5, y + top + 0.5).map(|v| v.clamp(0.0, 1.0));
                    [r, g, b, 1.0]
                });
                here.iter().for_each(|l| l.put(&mut c, x, y));
                let a = c[3].clamp(0.0, 1.0);
                let up = |v: f32| if a > 0.0 { ((v / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } else { 0 };
                *px = [up(c[0]), up(c[1]), up(c[2]), (a * 255.0 + 0.5) as u8];
            }
        });
        RgbaImage::from_raw(size.0, size.1, out).ok_or_else(|| "pusty obraz".into())
    }
    /// Gotowy JPG z układem w środku. `time` to data, pod którą kolaż stanie w bibliotece, a `signed` mówi, że na którymś
    /// ze zdjęć jest znak wodny.
    pub fn jpg(&self, img: &RgbaImage, time: Option<i64>, signed: bool) -> Result<Ready, String> {
        let rgb = RgbImage::from_fn(img.width(), img.height(), |x, y| image::Pixel::to_rgb(img.get_pixel(x, y)));
        let exif = time.and_then(|t| meta::exif_with_time(t, rgb.width(), rgb.height()));
        let mut data = encode_fast(&rgb, None, exif.as_deref(), 95, false)?;
        if signed {
            meta::note_sign(&mut data);
        }
        if let Some(copy) = print(&data) {
            let text = [NOTE, &serde_json::to_vec(&Kept { look: effect::LOOK, copy, collage: self.clone() }).unwrap_or_default()].concat();
            if text.len() < ROOM {
                meta::comment(&mut data, &text);
            }
        }
        Ok(Ready { data, size: img.dimensions() })
    }
    pub fn pack(&self, img: &RgbaImage, format: Format) -> Result<Ready, String> {
        format.pack(img, None)
    }
    /// Układ zapisany w JPG, o ile jego obrazu nikt potem nie zmienił.
    pub fn read(jpg: &[u8]) -> Option<Self> {
        let kept = serde_json::from_slice::<Kept>(meta::find_comment(jpg, NOTE)?).ok()?;
        // sama nazwa pliku, bo z cudzego kolażu mogłaby przyjść ścieżka
        let plain = |p: &Print| Path::new(&p.name).file_name().is_some_and(|n| n == p.name.as_str());
        let c = kept.collage;
        (c.valid() && !c.prints.is_empty() && c.prints.iter().all(plain) && print(jpg)? == kept.copy).then_some(c)
    }
}

#[derive(Serialize, Deserialize)]
struct Kept {
    look: u32,
    copy: String,
    collage: Collage,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{Chips, FrameKind};
    use image::Rgba;

    fn one(x: f32, y: f32, size: f32, turn: f32) -> Print {
        Print { name: "a.jpg".into(), from: "1-2".into(), frame: None, seed: 3, slot: 0, x, y, size, turn, ratio: None, zoom: 1.0, at: [0.5; 2] }
    }
    fn page(ground: Ground, prints: Vec<Print>) -> Collage {
        Collage { ratio: 1.5, ground, shade: 0.6, seed: 5, plan: Plan::default(), prints }
    }
    const GREY: Ground = Ground::Color { rgb: [200; 3] };
    fn red(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([220, 30, 30, 255]))
    }

    #[test]
    fn prints_lie_where_they_should_and_the_last_one_is_on_top() {
        let c = page(GREY, vec![one(0.25, 0.5, 0.5, 0.0), one(0.4, 0.5, 0.4, 0.0)]);
        let sheets = [red(300, 200), RgbaImage::from_pixel(200, 200, Rgba([20, 60, 220, 255]))];
        assert_eq!(c.sides(&[1.5, 1.0], 900), [300, 240]);
        let img = c.compose(&sheets, None, 900).unwrap();
        assert_eq!(img.dimensions(), (900, 600));
        // pierwsza od 75 do 375, druga od 240 do 480
        assert_eq!((img.get_pixel(80, 300).0, img.get_pixel(300, 300).0), ([220, 30, 30, 255], [20, 60, 220, 255]));
        assert_eq!(img.get_pixel(880, 20).0, [200, 200, 200, 255]);
        // cień jest tuż przy odbitce, mocniejszy na dole niż u góry, i nie zmienia samej odbitki
        let (above, below) = (img.get_pixel(150, 199).0[0], img.get_pixel(150, 400).0[0]);
        assert!(below < above && below < 170 && above > 170, "{above} {below}");
        // a dalej już go nie ma, bo odbitka leży, a nie unosi się nad tłem
        assert_eq!(img.get_pixel(150, 410).0[0], 200);
        let calm = Collage { shade: 0.0, ..c.clone() }.compose(&sheets, None, 900).unwrap();
        assert_eq!(calm.get_pixel(150, 400).0[0], 200);
        // cień drugiej odbitki pada na pierwszą
        assert!(img.get_pixel(239, 330).0[0] < 215);
    }

    #[test]
    fn a_straight_print_stays_sharp_and_a_turned_one_goes_clockwise() {
        let photo = RgbaImage::from_fn(300, 200, |x, y| Rgba([(x * 37 % 251) as u8, (y * 53 % 241) as u8, 90, 255]));
        let c = page(GREY, vec![one(0.5, 0.5, 0.5, 0.0)]);
        let img = c.compose(std::slice::from_ref(&photo), None, 900).unwrap();
        assert!(imageops::crop_imm(&img, 300, 200, 300, 200).to_image() == photo);
        // lewa połowa zielona: po obrocie w prawo o 90° jest u góry
        let half = RgbaImage::from_fn(300, 200, |x, _| if x < 150 { Rgba([0, 200, 0, 255]) } else { Rgba([0, 0, 200, 255]) });
        let img = page(GREY, vec![one(0.5, 0.5, 0.5, 90.0)]).compose(&[half], None, 900).unwrap();
        assert_eq!((img.get_pixel(450, 200).0, img.get_pixel(450, 400).0), ([0, 200, 0, 255], [0, 0, 200, 255]));
        assert_eq!(img.get_pixel(320, 300).0[1], img.get_pixel(320, 300).0[0]);
    }

    #[test]
    fn small_and_big_files_look_the_same() {
        let photo = RgbaImage::from_fn(900, 600, |x, y| Rgba([(x / 5) as u8, (y / 4) as u8, 120, 255]));
        let frame = Some(Frame { kind: FrameKind::Instant, ..Frame::default() });
        for ground in [Ground::Card { card: BackKind::Notebook, own: 0, old: true }, GREY] {
            let c = page(ground, vec![Print { frame, ratio: Some(1.0), ..one(0.3, 0.45, 0.7, -9.0) }, one(0.7, 0.55, 0.6, 6.0)]);
            let make = |side: u32| {
                let shapes: Vec<f32> = c.prints.iter().map(|p| p.sheet(&photo, 500).unwrap()).map(|s| s.width() as f32 / s.height() as f32).collect();
                let sheets: Vec<_> = c.prints.iter().zip(c.sides(&shapes, side)).map(|(p, l)| p.sheet(&photo, l).unwrap()).collect();
                c.compose(&sheets, None, side).unwrap()
            };
            let rgb = |i: &RgbaImage| RgbImage::from_fn(i.width(), i.height(), |x, y| image::Pixel::to_rgb(i.get_pixel(x, y)));
            let (small, big) = (rgb(&make(300)), resized(&rgb(&make(1200)), 300, 200).unwrap());
            let off: u64 = small.as_raw().iter().zip(big.as_raw()).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
            assert!(off / (small.as_raw().len() as u64) < 4, "{ground:?} {}", off as f32 / small.as_raw().len() as f32);
        }
    }

    #[test]
    fn a_clear_ground_can_be_trimmed_to_the_photos() {
        let prints = vec![one(0.3, 0.4, 0.3, 0.0), one(0.45, 0.5, 0.3, 12.0)];
        let sheets = [red(300, 200), red(300, 200)];
        let whole = page(Ground::Clear { trim: false }, prints.clone()).compose(&sheets, None, 900).unwrap();
        assert_eq!((whole.dimensions(), whole.get_pixel(2, 2).0[3]), ((900, 600), 0));
        assert_eq!(whole.get_pixel(270, 240).0, [220, 30, 30, 255]);
        // cień jest czarny i półprzezroczysty
        let shadow = whole.get_pixel(270, 301).0;
        assert!(shadow[..3] == [0; 3] && (20..200).contains(&shadow[3]), "{shadow:?}");
        let trim = page(Ground::Clear { trim: true }, prints).compose(&sheets, None, 900).unwrap();
        assert!(trim.width() == 900 && trim.height() != 600);
        // ani obcięty, ani z pustym pasem dookoła
        let (w, h) = trim.dimensions();
        let used = |f: &dyn Fn(u32, u32) -> bool, least: u8| trim.enumerate_pixels().any(|(x, y, p)| f(x, y) && p.0[3] > least);
        for side in [&(|x: u32, _: u32| x < w / 25) as &dyn Fn(u32, u32) -> bool, &|x, _| x > w - w / 12, &|_, y| y < h / 25, &|_, y| y > h - h / 8] {
            assert!(used(side, 5));
        }
        assert!(!used(&|x, y| x == 0 || y == 0 || x == w - 1 || y == h - 1, 40));
        // w JPG przezroczyste tło jest białe
        let flat = page(Ground::Clear { trim: true }, vec![one(0.3, 0.4, 0.3, 0.0)]).flat();
        assert_eq!(flat.compose(&sheets[..1], None, 900).unwrap().get_pixel(880, 590).0, [255; 4]);
    }

    #[test]
    fn the_crop_and_the_frame_fit_in_the_size() {
        let photo = RgbaImage::from_fn(900, 600, |x, _| if x < 300 { Rgba([0, 200, 0, 255]) } else { Rgba([0, 0, 200, 255]) });
        let instant = Print { frame: Some(Frame { kind: FrameKind::Instant, ..Frame::default() }), ratio: Some(1.0), ..one(0.5, 0.5, 0.5, 0.0) };
        for long in [40, 333, 700] {
            let s = instant.sheet(&photo, long).unwrap();
            assert!(s.height() > s.width() && (long - 2..=long).contains(&s.height().max(s.width())), "{long} {:?}", s.dimensions());
        }
        // powiększone zdjęcie ma mniej punktów, ale nie jest sztucznie rozciągane
        assert!(instant.sheet(&photo, 5000).unwrap().width() < 720);
        let left = Print { zoom: 2.0, at: [0.0, 0.5], ratio: Some(1.0), ..one(0.5, 0.5, 0.5, 0.0) }.sheet(&photo, 300).unwrap();
        assert!(left.dimensions() == (300, 300) && left.pixels().all(|p| p.0[1] > 150));
        // wyszarpane zdjęcie bez ramki zostaje wyszarpane, a w ramce leży na białym papierze
        let mut torn = red(300, 200);
        (0..200).for_each(|y| torn.put_pixel(0, y, Rgba([9, 9, 9, 0])));
        assert_eq!(one(0.5, 0.5, 0.5, 0.0).sheet(&torn, 300).unwrap().get_pixel(0, 50).0[3], 0);
        let small = one(0.5, 0.5, 0.5, 0.0).sheet(&torn, 150).unwrap();
        assert!((90..160).contains(&small.get_pixel(0, 50).0[3]) && small.get_pixel(0, 50).0[0] > 205);
        let print = Print { frame: Some(Frame::default()), ..one(0.5, 0.5, 0.5, 0.0) }.sheet(&torn, 400).unwrap();
        assert!(print.pixels().all(|p| p.0[3] == 255) && print.pixels().all(|p| p.0[0] > 200));
    }

    #[test]
    fn the_file_remembers_the_layout_and_the_date() {
        let c = page(Ground::Card { card: BackKind::Cream, own: 0, old: false }, vec![one(0.5, 0.5, 0.5, 4.0)]);
        let img = c.compose(&[red(300, 200)], None, 300).unwrap();
        let time = meta::parse_time("2026:12:24 18:30:05");
        let dir = std::env::temp_dir().join(format!("photoselector-kolaz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Kolaż.jpg");
        for signed in [false, true] {
            let r = c.jpg(&img, time, signed).unwrap();
            std::fs::write(&path, &r.data).unwrap();
            let m = meta::read(&path).unwrap();
            assert_eq!((m.time, m.camera.as_str(), m.collage, m.signed, m.recipe, m.dims), (time, "", true, signed, false, Some((300, 200))));
            assert_eq!(Collage::read(&r.data).as_ref(), Some(&c));
            assert_eq!(crate::analyze::upright(&r.data).unwrap().0.dimensions(), (300, 200));
        }
        // inny program zmienił obraz, więc układ do niego nie pasuje
        let mut other = c.jpg(&img, None, false).unwrap().data;
        let at = other.len() - 9;
        other[at] ^= 1;
        assert!(Collage::read(&other).is_none());
        // cudza ścieżka nie przejdzie
        let bad = Collage { prints: vec![Print { name: "..\\a.jpg".into(), ..one(0.5, 0.5, 0.5, 0.0) }], ..c };
        assert!(Collage::read(&bad.jpg(&img, None, false).unwrap().data).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn odd_settings_are_refused_and_edge_cases_are_safe() {
        let ok = page(GREY, vec![one(0.5, 0.5, 0.5, 0.0)]);
        assert!(ok.valid());
        for p in [one(f32::NAN, 0.5, 0.5, 0.0), one(0.5, 0.5, 0.0, 0.0), one(0.5, 0.5, 0.5, 999.0), Print { zoom: 0.5, ..one(0.5, 0.5, 0.5, 0.0) }] {
            let c = Collage { prints: vec![p], ..ok.clone() };
            assert!(!c.valid() && c.compose(&[red(30, 20)], None, 300).is_err());
        }
        assert!(!Collage { prints: vec![one(0.5, 0.5, 0.5, 0.0); MOST + 1], ..ok.clone() }.valid());
        assert!(!Collage { ground: Ground::Card { card: BackKind::Own, own: 0, old: false }, ..ok.clone() }.valid());
        assert!(ok.compose(&[], None, 300).is_err());
        // odbitka w połowie poza kartką, malutka i sama kartka
        for prints in [vec![one(0.0, 1.0, 0.5, 30.0)], vec![one(0.5, 0.5, 0.02, 5.0)], vec![one(-0.9, 0.5, 0.05, 0.0)], vec![]] {
            for ground in [GREY, Ground::Clear { trim: true }] {
                let c = page(ground, prints.clone());
                assert!(c.compose(&vec![red(9, 6); prints.len()], None, 200).unwrap().width() > 0);
            }
        }
        // największy kolaż mieści się w komentarzu JPG
        let name = "ż".repeat(100) + ".jpg";
        let many = Collage {
            prints: vec![
                Print {
                    name,
                    frame: Some(Frame::default()),
                    from: "0123456789abcdef-12345678".into(),
                    ..one(0.123_456, 0.654_321, 0.234_567, -12.345_678)
                };
                MOST
            ],
            ..ok
        };
        let img = red(30, 20);
        assert_eq!(Collage::read(&many.jpg(&img, None, false).unwrap().data).as_ref(), Some(&many));
    }

    #[test]
    fn photos_with_other_profiles_and_torn_edges_come_ready() {
        let img = RgbImage::from_pixel(400, 300, image::Rgb([180, 90, 60]));
        let adobe = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
        let jpg = crate::analyze::encode_copy(&img, Some(&adobe), None).unwrap();
        let p = photo((Path::new(""), &jpg), &Edit::default(), None, &Kit::default(), 200).unwrap();
        // w Adobe RGB ta sama liczba oznacza mocniejszą czerwień
        assert!(p.dimensions() == (200, 150) && p.get_pixel(100, 75).0[0] > 190, "{:?}", p.get_pixel(100, 75));
        let plain = crate::analyze::encode_copy(&img, Some(b"to nie profil"), None).unwrap();
        assert!(photo((Path::new(""), &plain), &Edit::default(), None, &Kit::default(), 200).unwrap().get_pixel(100, 75).0[0].abs_diff(180) < 3);
        let torn = Edit { effects: Effects { seed: 4, chips: Some(Chips::default()), ..Effects::default() }, ..Edit::default() };
        assert!(photo((Path::new(""), &plain), &torn, None, &Kit::default(), 400).unwrap().pixels().any(|p| p.0[3] == 0));
    }
}
