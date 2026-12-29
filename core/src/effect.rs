//! Efekty na zdjęciu: ziarno, stara kartka, brud i plamy, wykruszone brzegi, ramka, zacieki światła, poświata, kurz i rysy.
//!
//! Wszystko liczy się z ustawień i z numeru układu, bez żadnych obrazków. Wymiary są względne, więc podgląd i pełny
//! plik wyglądają tak samo, a ten sam numer zawsze daje ten sam układ.
use crate::analyze::shrink_rgb_fast;
use crate::light::{Around, blur, luma, step};
use crate::sign::Sign;
use image::{RgbImage, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub mod back;
pub mod caption;
mod fold;
pub mod leaf;
pub(crate) mod paper;
mod stain;
mod tan;
use back::Table;
use caption::{Caption, Printed};
use fold::{Creases, laid_bare};
use stain::Stains;
use tan::Tan;

/// Rodzaj z krótką nazwą w pliku.
macro_rules! kinds {
    ($($name:ident { $first:ident $(, $other:ident)* })*) => {$(
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { #[default] $first $(, $other)* }
    )*};
}
kinds! {
    GrainKind { Classic, Fine, Coarse, Colour, Emulsion }
    FrameKind { Print, Instant, Deckle, Film }
    FrameColor { White, Cream, Black }
    LeakKind { Orange, Red, Gold }
    GlowKind { Film, Soft }
    DustKind { Both, Dust, Scratch }
    FoldKind { Middle, Edges, Both, Half, Quarter }
    BackKind { Cream, White, Plain, Pulp, Notebook, Cardboard, Album, Own }
    BackShape { Photo, Square, Portrait }
}
/// Odciski i smugi były tylko w próbnej wersji. Zapisane z nimi ustawienia nadal się wczytują.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StainKind {
    #[default]
    #[serde(alias = "print", alias = "smudge")]
    Mixed,
    Water,
    Rust,
}

/// Ustawienia efektu. Wszystkie suwaki od 0 do 1, a `layout` to kolejny losowy układ.
macro_rules! effects {
    ($($name:ident { $($field:ident : $kind:ty = $start:expr),* $(,)? })*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name { $(pub $field: $kind),* }
        impl Default for $name { fn default() -> Self { Self { $($field: $start),* } } }
    )*};
}
effects! {
    Grain { kind: GrainKind = GrainKind::Classic, amount: f32 = 0.5, size: f32 = 0.4 }
    Paper { kind: FoldKind = FoldKind::Middle, yellow: f32 = 0.6, texture: f32 = 0.5, wear: f32 = 0.45, rim: f32 = 0.0, layout: u32 = 0 }
    Chips { amount: f32 = 0.55, size: f32 = 0.4, dark: f32 = 0.5, layout: u32 = 0 }
    Frame { kind: FrameKind = FrameKind::Print, color: FrameColor = FrameColor::White, width: f32 = 0.45, yellow: f32 = 0.0, rim: f32 = 0.0 }
    Leak { kind: LeakKind = LeakKind::Orange, amount: f32 = 0.6, size: f32 = 0.5, layout: u32 = 0 }
    Glow { kind: GlowKind = GlowKind::Film, amount: f32 = 0.55, size: f32 = 0.4 }
    Dust { kind: DustKind = DustKind::Both, amount: f32 = 0.45, size: f32 = 0.5, layout: u32 = 0 }
    Stain { kind: StainKind = StainKind::Mixed, amount: f32 = 0.5, size: f32 = 0.5, power: f32 = 0.6, layout: u32 = 0 }
    Page { kind: BackKind = BackKind::Plain, shape: BackShape = BackShape::Photo, size: f32 = 0.75, turn: f32 = 0.0, old: Option<Paper> = None }
    Back { kind: BackKind = BackKind::Cream, shape: BackShape = BackShape::Photo, size: f32 = 0.75, turn: f32 = 0.0, shade: f32 = 0.55, old: Option<Paper> = None, own: u32 = 0 }
}

/// Rośnie, gdy zmienia się kształt wykruszonych brzegów albo ramki. Kopie zapisane wcześniej mają w sobie stary kształt.
pub const LOOK: u32 = 2;

/// Poziom efektów: każdy najwyżej raz.
macro_rules! levels {
    ($($(#[$about:meta])* $name:ident { $($(#[$note:meta])* $more:ident : $kind:ty),* })*) => {$(
        $(#[$about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name {
            $($(#[$note])* pub $more: $kind,)*
            #[serde(skip_serializing_if = "Option::is_none")]
            pub grain: Option<Grain>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub paper: Option<Paper>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub chips: Option<Chips>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub frame: Option<Frame>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub leak: Option<Leak>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub glow: Option<Glow>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub dust: Option<Dust>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub stain: Option<Stain>,
        }
    )*};
}
levels! {
    /// Włączone efekty. Kolejność nakładania jest stała: poświata, kolor, zacieki, kurz, ziarno, ramka, kartka, plamy, brzegi.
    /// Drugi poziom nakłada się na gotowy pierwszy. Wszystko razem może być wydrukowane na papierze i leżeć na tle.
    Effects {
        /// Numer zdjęcia. Dzięki niemu każde dostaje własny układ zagięć, zacieków i kurzu.
        seed: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        over: Option<Over>,
        /// Papier, na którym zdjęcie jest wydrukowane. Nie ma cienia, bo farba jest częścią strony.
        #[serde(skip_serializing_if = "Option::is_none")]
        page: Option<Page>,
        /// To, na czym leży odbitka albo cała strona.
        #[serde(skip_serializing_if = "Option::is_none")]
        back: Option<Back>,
        /// Podpis na papierze, a bez papieru na ramce. Bez jednego i drugiego nie ma go gdzie wydrukować.
        #[serde(skip_serializing_if = "Option::is_none")]
        caption: Option<Caption>
    }
    /// Drugi poziom efektów.
    Over {}
}
impl From<Effects> for Over {
    fn from(e: Effects) -> Self {
        let Effects { grain, paper, chips, frame, leak, glow, dust, stain, .. } = e;
        Self { grain, paper, chips, frame, leak, glow, dust, stain }
    }
}

/// Nazwy efektów w plikach.
pub const NAMES: [&str; 8] = ["grain", "paper", "chips", "frame", "leak", "glow", "dust", "stain"];
/// To, co w plikach stoi obok efektów: drugi poziom, papier, tło i podpis.
pub const EXTRA: [&str; 4] = ["over", "page", "back", "caption"];

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    h ^ h >> 15
}
/// Liczba losowa od 0 do 1.
fn random(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xff_ffff) as f32 / 16_777_215.0
}
/// Liczba losowa o rozkładzie zbliżonym do normalnego, od −1,7 do 1,7.
#[inline(always)]
fn normal(x: i32, y: i32, seed: u32) -> f32 {
    let h = hash(x, y, seed);
    ((h & 0x3ff) + (h >> 10 & 0x3ff) + (h >> 20 & 0x3ff)) as f32 * (1.15 / 1023.0) - 1.725
}

/// Gotowe liczby losowe. Odczyt jest kilka razy szybszy niż liczenie, a to się dzieje miliony razy na zdjęcie.
const SIDE: usize = 512;
static TABLE: LazyLock<Vec<f32>> = LazyLock::new(|| (0..SIDE * SIDE).map(|n| normal((n % SIDE) as i32, (n / SIDE) as i32, 0x5EED)).collect());

/// Losowe wartości na obróconej siatce, z gładkim przejściem między nimi. Bez obrotu widać by było kratkę.
#[derive(Clone, Copy)]
struct Wave {
    c: [f32; 2],
    s: [f32; 2],
    at: [f32; 2],
    gain: f32,
    table: &'static [f32],
}

impl Wave {
    /// `freq` to liczba pól na punkt obrazu, osobno w każdą stronę.
    fn wide(freq: [f32; 2], angle: f32, seed: u32, gain: f32) -> Self {
        let (s, c) = angle.sin_cos();
        // miejsce w tablicy, inne dla każdego układu
        let at = [random(1, 7, seed) * SIDE as f32, random(2, 7, seed) * SIDE as f32];
        // pola mniejsze od punktu uśredniają się, tak jak w pełnym zdjęciu oglądanym z daleka
        let gain = gain / (1.0 + (freq[0].max(freq[1]) * 1.25).powi(2)).sqrt();
        Self { c: [c * freq[0], c * freq[1]], s: [s * freq[0], s * freq[1]], at, gain, table: &TABLE }
    }
    fn new(freq: f32, angle: f32, seed: u32, gain: f32) -> Self {
        Self::wide([freq; 2], angle, seed, gain)
    }
    #[inline(always)]
    fn at(&self, x: f32, y: f32) -> f32 {
        let (px, py) = (x * self.c[0] - y * self.s[0] + self.at[0], x * self.s[1] + y * self.c[1] + self.at[1]);
        // zaokrąglenie w dół bez wywołania funkcji, bo to się dzieje miliony razy na zdjęcie
        let down = |v: f32| v as i32 - i32::from(v < 0.0);
        let (i, j) = (down(px), down(py));
        let (fx, fy) = (px - i as f32, py - j as f32);
        let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let n = |i: i32, j: i32| self.table[(j as usize % SIDE) * SIDE + i as usize % SIDE];
        let (a, b, c, d) = (n(i, j), n(i + 1, j), n(i, j + 1), n(i + 1, j + 1));
        let (top, low) = (a + (b - a) * fx, c + (d - c) * fx);
        (top + (low - top) * fy) * self.gain
    }
}

/// Kilka fal o coraz drobniejszych polach, jak chmury.
#[derive(Clone, Copy)]
struct Cloud([Wave; 4]);
impl Cloud {
    fn new(freq: f32, seed: u32) -> Self {
        Self(std::array::from_fn(|i| {
            Wave::new(freq * [1.0, 2.1, 4.3, 8.9][i], [0.0, 0.6, 1.3, 0.3][i], seed.wrapping_add(i as u32), [0.5, 0.27, 0.15, 0.08][i])
        }))
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        self.0.iter().map(|w| w.at(x, y)).sum()
    }
}

/// Łagodne plamy policzone raz na kilka punktów. Między nimi wystarczy przejście, bo i tak nie mają drobnych szczegółów.
struct Field {
    per: f32,
    w: usize,
    v: Vec<f32>,
}
impl Field {
    /// `freq` to największa liczba pól na punkt obrazu w `f`.
    fn new(w: f32, h: f32, freq: f32, f: impl Fn(f32, f32) -> f32 + Sync) -> Self {
        let step = (0.125 / freq).max(1.0);
        let (cols, rows) = ((w / step) as usize + 2, (h / step) as usize + 2);
        let mut v = vec![0.0; cols * rows];
        v.par_chunks_exact_mut(cols).enumerate().for_each(|(j, row)| {
            for (i, v) in row.iter_mut().enumerate() {
                *v = f(i as f32 * step, j as f32 * step);
            }
        });
        Self { per: 1.0 / step, w: cols, v }
    }
    fn wave(w: f32, h: f32, freq: f32, wave: Wave) -> Self {
        Self::new(w, h, freq, |x, y| wave.at(x, y))
    }
    fn cloud(w: f32, h: f32, freq: f32, seed: u32) -> Self {
        let c = Cloud::new(freq, seed);
        Self::new(w, h, freq * 8.9, |x, y| c.at(x, y))
    }
    #[inline(always)]
    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = ((x * self.per).max(0.0), (y * self.per).max(0.0));
        let i = (x as usize).min(self.w - 2);
        let j = (y as usize).min(self.v.len() / self.w - 2);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (top, low) = (&self.v[j * self.w + i..][..2], &self.v[(j + 1) * self.w + i..][..2]);
        mix(mix(top[0], top[1], fx), mix(low[0], low[1], fx), fy)
    }
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn blend(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| mix(a[i], b[i], k))
}
/// Rozjaśnia o `v`, ale nigdy ponad biel.
fn screen(c: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| 1.0 - (1.0 - c[i].clamp(0.0, 1.0)) * (1.0 - v[i].clamp(0.0, 1.0)))
}
fn bright(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Rozmiar zdjęcia bez ramki.
#[derive(Clone, Copy)]
struct Size {
    w: f32,
    h: f32,
    short: f32,
    long: f32,
}

/// Ziarno gotowe do nałożenia.
struct Grains {
    kind: GrainKind,
    amount: f32,
    fine: Vec<Wave>,
    colour: [Wave; 3],
}
impl Grains {
    fn new(g: &Grain, long: f32, seed: u32) -> Self {
        let rough = match g.kind {
            GrainKind::Fine => 0.72,
            GrainKind::Coarse => 1.45,
            _ => 1.0,
        };
        let u = 1050.0 / mix(0.75, 2.3, g.size) / rough / long;
        let wave = |freq: f32, angle: f32, n: u32, gain: f32| Wave::new(u * freq, angle, seed.wrapping_add(n), gain);
        let mut fine = vec![wave(1.0, 0.41, 0, 0.68), wave(1.13, 1.13, 1, 0.68), wave(0.87, 0.79, 2, 0.68)];
        match g.kind {
            GrainKind::Fine => {}
            // emulsja pęka w kręte nitki, więc liczy się bliskość zera, a nie sama wartość
            GrainKind::Emulsion => fine = vec![wave(0.42, 0.41, 3, 1.0), wave(0.55, 1.13, 4, 0.8), wave(1.1, 0.79, 5, 0.45)],
            k => {
                let gain = if k == GrainKind::Coarse { 0.5 } else { 0.27 };
                fine.extend([wave(0.47, 0.23, 3, gain), wave(0.41, 1.01, 4, gain), wave(0.53, 0.62, 5, gain)]);
            }
        }
        Self { kind: g.kind, amount: g.amount, fine, colour: std::array::from_fn(|i| wave(0.74, [0.57, 0.97, 1.37][i], 20 + i as u32, 1.0)) }
    }
    fn put(&self, c: &mut [f32; 3], x: f32, y: f32) {
        let v = bright(*c).clamp(0.0, 1.0);
        let mid = (4.0 * v * (1.0 - v)).sqrt();
        let coarse = self.kind == GrainKind::Coarse;
        // najmocniejsze w średnich tonach, a przy grubym także w cieniach
        let k = if coarse { 0.3 + 0.7 * (1.0 - v).powf(0.6) * (mid * 1.6).min(1.0) } else { 0.22 + 0.78 * mid };
        let k = k * self.amount * if coarse { 0.105 } else { 0.082 };
        let n = if self.kind == GrainKind::Emulsion {
            let v = self.fine[0].at(x, y) + self.fine[1].at(x, y);
            // jasne nitki z ciemnym brzegiem na lekko ziarnistym tle
            let gain = self.fine[0].gain;
            ((-(v * v) * 14.0).exp() * 2.6 - (-(v * v) * 3.0).exp() * 1.35) * gain + self.fine[2].at(x, y)
        } else {
            self.fine.iter().map(|w| w.at(x, y)).sum()
        };
        // czarno-białe zdjęcie zostaje bez koloru
        let gray = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let tint = step(0.0, 0.03, gray) * if self.kind == GrainKind::Colour { 1.25 } else { 0.22 };
        let n = if self.kind == GrainKind::Colour { n * mix(1.0, 0.45, step(0.0, 0.03, gray)) } else { n };
        for (v, w) in c.iter_mut().zip(&self.colour) {
            *v += k * (n + if tint > 0.0 { tint * w.at(x, y) } else { 0.0 });
        }
    }
}

/// Jedna smuga światła.
struct Spot {
    at: [f32; 2],
    /// Sinus i cosinus obrotu.
    turn: [f32; 2],
    /// Odwrotności długości i szerokości.
    per: [f32; 2],
    power: f32,
}
struct Leaks {
    amount: f32,
    clouds: [Field; 3],
    rough: Field,
    spots: [Spot; 3],
    tint: [f32; 3],
}
impl Leaks {
    fn new(l: &Leak, s: Size, seed: u32) -> Self {
        let wave = |f: f32, n: u32, gain: f32| Field::wave(s.w, s.h, f / s.long, Wave::new(f / s.long, 0.3, seed.wrapping_add(n), gain));
        let spots = std::array::from_fn(|i| {
            let r = |n: i32| random(i as i32, n, seed);
            let (at, angle) = match i {
                0 => ([if r(1) < 0.5 { -0.03 } else { 1.03 }, 0.12 + 0.76 * r(2)], (r(3) - 0.5) * 0.7),
                1 => ([0.1 + 0.8 * r(2), if r(1) < 0.6 { -0.04 } else { 1.04 }], std::f32::consts::FRAC_PI_2 + (r(3) - 0.5) * 0.9),
                _ => ([if r(1) < 0.5 { 1.02 } else { -0.02 }, r(2)], (r(3) - 0.5) * 0.7),
            };
            let far = if i == 0 { 0.6 } else { 0.36 } * (0.8 + 0.6 * r(4));
            let wide = (0.09 + 0.11 * r(5)) * (0.7 + l.size * 0.9);
            Spot { at, turn: angle.sin_cos().into(), per: [1.0 / far, 1.0 / wide], power: if i == 0 { 1.0 } else { 0.5 } }
        });
        let tint = match l.kind {
            LeakKind::Orange => [1.0, 0.42, 0.08],
            LeakKind::Red => [1.0, 0.16, 0.12],
            LeakKind::Gold => [1.0, 0.72, 0.28],
        };
        Self { amount: l.amount, clouds: [wave(2.3, 9, 0.03), wave(1.7, 10, 0.012), wave(2.0, 11, -0.03)], rough: wave(3.0, 20, 0.15), spots, tint }
    }
    fn put(&self, c: &mut [f32; 3], x: f32, y: f32, q: [f32; 2]) {
        // cały kadr lekko zmienia barwę, nierówno
        for (v, w) in c.iter_mut().zip(&self.clouds) {
            *v += w.at(x, y) * self.amount;
        }
        let rough = 0.85 + self.rough.at(x, y);
        for Spot { at, turn: [sin, cos], per: [far, wide], power } in &self.spots {
            let (dx, dy) = (q[0] - at[0], q[1] - at[1]);
            let (a, b) = ((dx * cos + dy * sin) * far, (dy * cos - dx * sin) * wide);
            let d = a * a + b * b;
            if d < 5.0 {
                let g = (-1.6 * d).exp() * power * rough * self.amount;
                let hot = [self.tint[0], mix(self.tint[1], 0.86, (g * 0.7).min(1.0)), self.tint[2] + 0.35 * g * g];
                *c = screen(*c, hot.map(|v| v * g * 0.92));
            }
        }
    }
}

/// Jeden pyłek albo włosek: pole, w którym się mieści, i to, z czego powstaje.
struct Speck {
    from: [f32; 2],
    to: [f32; 2],
    at: [f32; 2],
    r: f32,
    /// Dla włoska: obrót, wygięcie i połowa długości.
    hair: Option<([f32; 2], f32, f32)>,
    /// Jasny z podaną siłą albo ciemny.
    light: Option<f32>,
}
/// Rysa wzdłuż dłuższego boku.
struct Scratch {
    at: f32,
    from: f32,
    to: f32,
    w: f32,
    drift: Wave,
    gaps: Wave,
}
struct Dirt {
    specks: Vec<Speck>,
    scratches: Vec<Scratch>,
    rough: [Wave; 2],
    tall: bool,
}
impl Dirt {
    fn new(d: &Dust, s: Size, seed: u32) -> Self {
        let mut specks = Vec::new();
        // w połowie suwaka jest rozmiar sprzed jego dodania
        let big = 6.0f32.powf(d.size - 0.5);
        if d.kind != DustKind::Scratch {
            for (l, n) in [26.0f32, 11.0].into_iter().enumerate() {
                let (cell, chance) = (s.long / n, d.amount * if l == 0 { 0.5 } else { 0.42 });
                for j in -1..=(s.h / cell) as i32 + 1 {
                    for i in -1..=(s.w / cell) as i32 + 1 {
                        let r = |n: u32| random(i, j, seed.wrapping_add(30 + 40 * l as u32 + n));
                        if r(0) > chance {
                            continue;
                        }
                        let at = [(i as f32 + r(2)) * cell, (j as f32 + r(3)) * cell];
                        let size = if l == 0 { 0.028 } else { 0.012 } * (0.4 + 1.4 * r(4) * r(5)) * cell * big;
                        let hair = (l == 1).then(|| {
                            ((r(8) * std::f32::consts::TAU).sin_cos().into(), (r(9) - 0.5) * 3.5 / cell / big.sqrt(), (0.12 + 0.24 * r(10)) * cell * big.sqrt())
                        });
                        let room = hair.map_or(size + 0.05 * cell, |(_, _, half)| half * 1.4) + 2.0;
                        specks.push(Speck {
                            from: at.map(|v| v - room),
                            to: at.map(|v| v + room),
                            at,
                            r: size,
                            hair,
                            light: (r(11) >= 0.18).then(|| 0.55 + 0.45 * r(12)),
                        });
                    }
                }
            }
        }
        let tall = s.h >= s.w;
        let scratches = (0..7)
            .filter(|i| d.kind != DustKind::Dust && random(*i, 50, seed) <= d.amount * 1.15)
            .map(|i| {
                let r = |n: i32| random(i, n, seed);
                let from = r(53) * 0.7;
                let n = seed.wrapping_add(200 + i as u32);
                Scratch {
                    at: r(51) * s.short,
                    from: from * s.long,
                    to: (from + 0.25 + 0.75 * r(54)) * s.long,
                    w: (0.000_35 + 0.0007 * r(55)) * s.short * big,
                    drift: Wave::new(3.0 / s.long, 0.0, n, 0.004 * s.short),
                    gaps: Wave::new(60.0 / s.long, 0.0, n + 20, 1.0),
                }
            })
            .collect();
        let rough = [36, 37].map(|n| Wave::new(26.0 * 24.0 / s.long, 0.5, seed.wrapping_add(n), 0.02 * s.long / 26.0));
        Self { specks, scratches, rough, tall }
    }
    /// Pyłki z tego wiersza, żeby nie sprawdzać wszystkich w każdym punkcie.
    fn row(&self, y: f32) -> Vec<&Speck> {
        self.specks.iter().filter(|s| (s.from[1]..s.to[1]).contains(&y)).collect()
    }
    fn put(&self, c: &mut [f32; 3], row: &[&Speck], x: f32, y: f32) {
        let (mut hit, mut dark) = (0.0f32, 0.0f32);
        for s in row {
            if !(s.from[0]..s.to[0]).contains(&x) {
                continue;
            }
            let (dx, dy) = (x - s.at[0], y - s.at[1]);
            let v = if let Some(([sin, cos], bend, half)) = s.hair {
                let (a, b) = (dx * cos - dy * sin, dx * sin + dy * cos);
                (b - bend * a * a - 0.03 * half * (a * 2.2 / half).sin()).abs().max(a.abs() - half + s.r) - s.r * 0.45
            } else {
                (dx + self.rough[0].at(x, y)).hypot(dy + self.rough[1].at(x, y)) - s.r
            };
            let m = 1.0 - step(0.0, 1.3, v);
            match s.light {
                Some(k) => hit = hit.max(m * k),
                None => dark = dark.max(m),
            }
        }
        let (u, t) = if self.tall { (x, y) } else { (y, x) };
        for s in &self.scratches {
            // rysa odchyla się od prostej najwyżej o kilka punktów
            if t < s.from || t > s.to || (u - s.at).abs() > s.w + 1.2 + 2.0 * s.drift.gain.abs() {
                continue;
            }
            let d = (u - s.at - s.drift.at(t, 0.0)).abs();
            let ends = (s.to - s.from) * 0.1;
            let m = (1.0 - step(s.w, s.w + 1.2, d)) * step(s.from, s.from + ends, t) * (1.0 - step(s.to - ends, s.to, t)) * step(-0.9, 0.5, s.gaps.at(t, 0.0));
            hit = hit.max(m * 0.62);
        }
        if hit > 0.0 {
            *c = blend(*c, [0.98, 0.96, 0.92], hit * 0.85);
        }
        if dark > 0.0 {
            *c = blend(*c, [0.05, 0.04, 0.035], dark * 0.7);
        }
    }
}

/// Odległość od brzegu prostokąta o zaokrąglonych rogach, w środku na minusie.
fn rounded(dx: f32, dy: f32, w: f32, h: f32, r: f32) -> f32 {
    let (x, y) = (dx.abs() - w + r, dy.abs() - h + r);
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - r
}

/// Odbitka razem z ramką: papier, zagięcia i wykruszone brzegi.
struct Sheet {
    w: f32,
    h: f32,
    short: f32,
    paper: Option<Aged>,
    stains: Option<Stains>,
    chips: Option<Crumbs>,
}
struct Aged {
    p: Paper,
    edge: Field,
    blot: Field,
    fibre: [Wave; 2],
    cloud: Field,
    /// Ślady po kubku: środek i promień.
    rings: Vec<[f32; 3]>,
    ring: Field,
    folds: Option<Creases>,
    worn: [Wave; 3],
    rub: [Wave; 2],
    full: [f32; 2],
    /// Sam papier, bez zdjęcia: przeciera się na jaśniejszy, a nie pęka.
    card: bool,
}
/// Kruszenie emulsji od brzegu do środka.
struct Crumbs {
    p: Chips,
    /// Na jaką głębokość sięga, w punktach obrazu.
    deep: f32,
    /// Gdzie sięga dalej, a gdzie bliżej.
    reach: Field,
    bits: [Wave; 3],
    /// Drobne okruchy, które sypią się dalej niż same ubytki.
    grit: Wave,
    heaps: Field,
    burn: Field,
    corner: f32,
    short: f32,
    /// Odbitka ma ramkę, więc kruszy się jej papier, a nie emulsja zdjęcia.
    card: bool,
    /// O tyle głębiej zaczyna się papier, gdy brzeg jest ząbkowany.
    inset: f32,
}

impl Sheet {
    /// `framed`: pod spodem leży już coś z ramką.
    fn new(e: &Effects, w: f32, h: f32, framed: bool) -> Self {
        let card = framed || e.frame.is_some();
        let short = w.min(h);
        let paper = e.paper.filter(|p| p.yellow + p.texture + p.wear > 0.0).map(|p| {
            let seed = mixed(e.seed, p.layout, 3);
            let n = |n: u32| seed.wrapping_add(n);
            let r = |a: i32, b: i32| random(a, b, seed);
            let wave = |f: f32, i: u32, gain: f32| Wave::new(f / short, 0.4 + i as f32, n(i), gain);
            let rings = (0..3).filter(|i| r(*i, 74) < p.texture).map(|i| [r(i, 70) * w, r(i, 71) * h, (0.05 + 0.09 * r(i, 72)) * short]).collect();
            Aged {
                p,
                edge: Field::cloud(w, h, 4.0 / short, n(60)),
                blot: Field::cloud(w, h, 2.2 / short, n(64)),
                fibre: [Wave::wide([380.0 / short, 130.0 / short], 0.5, n(68), 0.5), Wave::wide([150.0 / short, 330.0 / short], -0.7, n(69), 0.5)],
                cloud: Field::cloud(w, h, 7.0 / short, n(70)),
                rings,
                ring: Field::wave(w, h, 9.0 / short, wave(9.0, 74, 0.08)),
                folds: (p.wear > 0.0).then(|| Creases::new(p.kind, p.wear, w, h, seed)),
                worn: [wave(14.0, 88, 1.0), wave(46.0, 89, 0.7), wave(30.0, 90, 0.012)],
                rub: [wave(170.0, 95, 1.0), wave(430.0, 96, 1.0)],
                full: [w, h],
                card: false,
            }
        });
        let chips = e.chips.filter(|p| p.amount + p.dark > 0.0).map(|p| {
            let seed = mixed(e.seed, p.layout, 5);
            let n = |n: u32| seed.wrapping_add(n);
            Crumbs {
                p,
                deep: (0.018 + 0.1 * p.size) * short,
                reach: Field::cloud(w, h, 3.4 / short, n(0)),
                bits: [Wave::new(38.0 / short, 0.4, n(10), 0.6), Wave::new(105.0 / short, 1.1, n(11), 0.8), Wave::new(260.0 / short, 0.8, n(12), 0.85)],
                grit: Wave::new(210.0 / short, 0.5, n(13), 1.0),
                heaps: Field::wave(w, h, 17.0 / short, Wave::new(17.0 / short, 1.2, n(14), 0.8)),
                burn: Field::cloud(w, h, 5.0 / short, n(20)),
                // ramka ma sięgać do końca pliku, bo szeroki brzeg wokół niej wyglądałby jak druga ramka
                corner: if card { 0.006 * short } else { (0.02 + 0.05 * p.amount) * short },
                short,
                card,
                inset: if e.frame.is_some_and(|f| f.kind == FrameKind::Deckle) { 0.014 * short } else { 0.0 },
            }
        });
        let stains = e.stain.filter(|s| s.amount > 0.0 && s.power > 0.0).map(|s| Stains::new(&s, w, h, mixed(e.seed, s.layout, 7)));
        Self { w, h, short, paper, stains, chips }
    }

    /// Zwraca, ile papieru zostało: 1 to całość, a 0 dziura po wykruszeniu. Z `clear` dziura nie dostaje koloru papieru.
    fn put(&self, c: &mut [f32; 3], stains: &stain::Row, x: f32, y: f32, clear: bool) -> f32 {
        let (ex, ey) = (x.min(self.w - x), y.min(self.h - y));
        if let Some(a) = &self.paper {
            a.put(c, x, y, ex, ey, self.short);
        }
        if let Some(s) = &self.stains {
            s.put(c, stains, x, y);
        }
        self.chips.as_ref().map_or(1.0, |k| k.put(c, x, y, ex, ey, clear))
    }
}

const BARE: [f32; 3] = [0.93, 0.885, 0.79];
/// Przetarta krawędź: widać szary środek papieru.
const CORE: [f32; 3] = [0.66, 0.655, 0.645];

impl Aged {
    fn put(&self, c: &mut [f32; 3], x: f32, y: f32, ex: f32, ey: f32, short: f32) {
        let Paper { yellow, texture, wear, .. } = self.p;
        let edge = ex.min(ey) / short;
        let blot = if yellow + texture > 0.0 { step(0.1, 0.75, self.blot.at(x, y)) } else { 0.0 };
        if yellow > 0.0 {
            // brzegi żółkną mocniej niż środek
            let old = if edge < 0.4 { step(0.0, 0.28, 0.28 - edge - 0.05 * self.edge.at(x, y)) } else { 0.0 };
            let k = (yellow * (0.62 + 0.5 * old + 0.3 * blot * texture)).clamp(0.0, 1.2);
            let lift = [0.055, 0.035, 0.012];
            *c = std::array::from_fn(|i| {
                let v = c[i] * mix(1.0, [0.975, 0.9, 0.755][i], k);
                v + yellow * lift[i] * (1.0 - v)
            });
        }
        let fibre = if texture + wear > 0.0 { self.fibre[0].at(x, y) + self.fibre[1].at(x, y) } else { 0.0 };
        if texture > 0.0 {
            let k = 1.0 + texture * (0.045 * fibre + 0.05 * self.cloud.at(x, y));
            *c = std::array::from_fn(|i| c[i] * k * (1.0 - texture * 0.2 * blot * [0.35, 0.6, 1.0][i]));
            for [rx, ry, r] in &self.rings {
                let far = ((x - rx).powi(2) + (y - ry).powi(2)).sqrt();
                if far < r * 1.6 + 0.03 * short {
                    let d = (far * (1.0 + self.ring.at(x, y)) - r) / short;
                    let k = (-d.abs() * 170.0).exp() * 0.8 + 0.35 * step(-0.004, 0.02, -d);
                    *c = std::array::from_fn(|i| c[i] * (1.0 - texture * [0.1, 0.17, 0.26][i] * k));
                }
            }
        }
        if wear > 0.0 {
            let mut worn = self.folds.as_ref().map_or(0.0, |f| f.put(c, x, y, wear, !self.card));
            if edge < 0.07 {
                // o tym, jak głęboko starty jest brzeg, decyduje miejsce na nim, więc granica przetarcia jest ostra
                let [w, h] = self.full;
                let (at, to) = if ex < ey { (if x < w / 2.0 { 0.0 } else { w }, y) } else { (x, if y < h / 2.0 { 0.0 } else { h }) };
                let patch = step(-0.05, 0.8, self.edge.at(at, to) + 0.14 * self.worn[0].at(at, to));
                let rough = 0.45 * self.worn[1].at(x, y) + 0.5 * self.rub[0].at(x, y) + 0.4 * self.rub[1].at(x, y);
                let deep = wear * (0.0014 + 0.0075 * patch) * (1.0 + 0.8 * rough);
                worn = worn.max(step(-0.0004, 0.0005, deep - edge));
                // rogi obijają się najmocniej
                let corner = (0.05 - ex / short).max(0.0).hypot((0.05 - ey / short).max(0.0)) - 0.0555
                    + 0.014 * self.edge.at(if x < w / 2.0 { 0.0 } else { w }, if y < h / 2.0 { 0.0 } else { h })
                    + wear * 0.004
                    + 0.0032 * rough
                    + 0.3 * self.worn[2].at(x, y);
                worn = worn.max(step(-0.0006, 0.0008, corner));
                // dalej emulsja jest tylko porysowana
                let scuff = step(0.9, 1.35, rough + 0.8 * patch + 0.55 - edge * 75.0) * 0.5;
                worn = worn.max(scuff);
            }
            let bare = if self.card { c.map(|v| v + (1.0 - v) * (0.2 + 0.03 * fibre)) } else { laid_bare(*c, fibre) };
            *c = blend(*c, bare, (worn * (0.5 + 0.6 * wear)).clamp(0.0, 0.95));
        }
    }
}

impl Crumbs {
    fn put(&self, c: &mut [f32; 3], x: f32, y: f32, ex: f32, ey: f32, clear: bool) -> f32 {
        // rogi kruszą się pierwsze, więc odległość liczymy od zaokrąglonego kształtu
        let r = self.corner;
        let near = if ex < r && ey < r { r - (r - ex).hypot(r - ey) } else { ex.min(ey) } - self.inset;
        let mut left = 1.0;
        if near > self.deep * 5.0 {
            return left;
        }
        let d = near / self.deep;
        if self.p.dark > 0.0 {
            // pod koniec wygasa do zera, bo ucięte nagle zostawiało na gładkim niebie ślad prostokąta
            let k = self.p.dark * 0.78 * (-(d * 0.62).max(0.0) * (1.0 + 0.5 * self.burn.at(x, y))).exp() * (1.0 - step(2.5, 5.0, d));
            if self.card {
                // papier ramki żółknie i brudzi się od brzegu, a nie szarzeje
                let k = k * k * 0.9;
                *c = [c[0] * (1.0 - 0.3 * k), c[1] * (1.0 - 0.5 * k), c[2] * (1.0 - 0.82 * k)];
            } else {
                // brzeg ciemnieje w stronę brązu
                let k = k.clamp(0.0, 0.9);
                *c = [c[0] * (1.0 - 0.91 * k), c[1] * (1.0 - k), c[2] * (1.0 - 1.07 * k)];
            }
        }
        if self.p.amount == 0.0 {
            return left;
        }
        // okruchy leżą skupiskami i rzedną w stronę środka
        let rare = 1.05 + 0.42 * d.max(0.0) + 0.55 * (1.0 - self.p.amount);
        let crumb = self.grit.at(x, y);
        if crumb + 0.75 > rare {
            let m = step(rare, rare + 0.3, crumb + 0.55 * self.heaps.at(x, y));
            left -= m * 0.8;
            if !clear {
                *c = blend(*c, BARE, m * 0.8);
            }
        }
        if d > 3.4 {
            return left;
        }
        let bits: f32 = self.bits.iter().map(|w| w.at(x, y)).sum();
        // przy samym brzegu odpada prawie wszystko, dalej tylko pojedyncze odpryski
        let far = d - 0.75 * self.reach.at(x, y);
        let hold = mix(3.6, 0.35, self.p.amount.sqrt()) + 1.25 * far.max(-0.6) + 0.25;
        let v = bits + 2.3 * (-near.max(0.0) / (self.deep * 0.16)).exp() * self.p.amount.sqrt();
        let m = step(hold, hold + 0.35, v);
        // tuż przy ubytku emulsja jest przypalona
        let rim = step(hold - 0.55, hold, v) * 0.45;
        *c = c.map(|v| v * (1.0 - rim * (1.0 - m)));
        // tam, gdzie nic nie odpadło, brzeg też jest postrzępiony, a nie ucięty od linijki
        let [a, b, e] = self.bits.each_ref().map(|w| w.at(x, y));
        // w przezroczystym pliku nic nie leży za odbitką, więc tam cały brzeg może być nierówny także na ramce
        let line = if self.card && !clear {
            2.0 * self.p.amount - 0.6 + 2.6 * a + 1.5 * b + 0.8 * e
        } else {
            (3.4 + 1.6 * self.p.amount + 2.2 * a + 1.3 * b + 0.8 * e).max(1.6)
        };
        let over = near / self.short * 1000.0 - line;
        let gone = m.max(1.0 - step(-0.7, 0.7, over));
        // miejscami krawędź jest przetarta do szarego środka papieru
        let worn = step(-0.45, 0.5, self.heaps.at(x, y) + 0.4 * b);
        let core = (1.0 - step(0.4, 3.6 + 1.5 * a, over)).max(step(hold - 0.3, hold + 0.05, v) * 0.8);
        *c = blend(*c, CORE.map(|v| v * (1.0 + 0.08 * e)), core * worn * if self.card { 0.4 } else { 0.62 });
        if gone > 0.0 && !clear {
            *c = blend(*c, BARE.map(|v| v * (0.97 + 0.03 * bits)), gone * 0.95);
        }
        left * (1.0 - gone)
    }
}

/// Całe zdjęcie w rozmiarze, z którego liczy się poświata. Rozmiar jest stały, żeby podgląd i pełne zdjęcie dały to samo.
pub fn faint(img: &RgbImage) -> RgbImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let k = (360.0 / w.max(h)).min(1.0);
    shrink_rgb_fast(img, ((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1))
}

/// Pełne zdjęcie, z którego powiększenie pokazuje tylko wycinek.
pub struct Whole<'a> {
    pub img: &'a RgbImage,
    /// To samo zdjęcie z `faint`.
    pub small: &'a RgbImage,
    pub around: &'a Around,
}
impl Effects {
    /// Punkty `area` gotowego obrazu, dokładnie takie jak w całym pliku. `develop` nakłada światło i kolor na wycinek
    /// zdjęcia zaczynający się w podanym miejscu.
    /// `tone` robi to samo z całym małym zdjęciem, bo z niego liczy się poświata drugiego poziomu.
    pub(crate) fn part(
        &self,
        all: &Whole,
        area: [u32; 4],
        develop: impl FnOnce(&mut RgbImage, [u32; 2]),
        tone: impl FnOnce(RgbImage) -> RgbImage,
        card: Option<&RgbImage>,
        sign: Option<(&Sign, &RgbaImage)>,
    ) -> RgbImage {
        let Whole { img, small, .. } = *all;
        let size = img.dimensions();
        let [left, top, ..] = self.margins(size.0, size.1);
        let photo = [left, top, size.0, size.1];
        let (all, mid, over) = (self.sheet_size(size), self.first_size(size), self.top());
        let [page, back] = self.tables(all);
        // od wierzchu: wycinek tła, pod nim wycinek strony, a pod nim odbitki
        let on = back.map_or(area, |(_, t)| t.under(area));
        let want = page.map_or(on, |(_, t)| t.under(on));
        let inner = over.map_or(want, |o| below(want, o.own_margins(mid.0, mid.1), mid));
        let [x, y, w, h] = below(inner, self.own_margins(size.0, size.1), size);
        let mut cut = image::imageops::crop_imm(img, x, y, w, h).to_image();
        self.glow_part(&mut cut, small, [x, y], size);
        develop(&mut cut, [x, y]);
        let haze = over.filter(|o| o.glow.is_some()).map(|o| {
            let (first, small) = (self.first(), tone(small.clone()));
            // tak samo jak w całym pliku: dziury są zamalowane tylko wtedy, gdy nic nie leży pod odbitką
            let clear = o.frame.is_some() && first.torn();
            faint(&if clear { first.lay(&first.sheet(&small, 1.0), None) } else { first.finish(small, 1.0, None) })
        });
        match page.or(back) {
            None => {
                let flat = over.is_none() && self.is_flat();
                let mut px = if flat { cut.into_raw() } else { self.levels::<3>(&cut, [x, y], size, want, 1.0, haze.as_ref()) };
                if let Some((s, mark)) = sign {
                    // to tylko podgląd, a o znaku, którego nie da się nałożyć, powie zapis
                    let _ = s.draw_part::<3>(&mut px, want, photo, mark);
                }
                RgbImage::from_raw(want[2], want[3], px).unwrap_or_default()
            }
            Some(_) => {
                let mut px = self.levels::<4>(&cut, [x, y], size, want, 1.0, haze.as_ref());
                if let Some((s, mark)) = sign {
                    let _ = s.draw_part::<4>(&mut px, want, photo, mark);
                }
                let sheet = RgbaImage::from_raw(want[2], want[3], px).unwrap_or_default();
                self.lay_part(&sheet, [page, back], [want, on, area], card)
            }
        }
    }
}

/// Część obrazu `size` leżąca pod wycinkiem `area` tego samego obrazu z ramką. W samej ramce wystarczy jeden punkt.
fn below(area: [u32; 4], [left, top, ..]: [u32; 4], size: (u32, u32)) -> [u32; 4] {
    let span = |at: u32, long: u32, edge: u32, max: u32| {
        let from = at.saturating_sub(edge).min(max - 1);
        (from, (at + long).saturating_sub(edge).clamp(from + 1, max) - from)
    };
    let ((x, w), (y, h)) = (span(area[0], area[2], left, size.0), span(area[1], area[3], top, size.1));
    [x, y, w, h]
}

/// Cień odbitki z ramką, która leży na papierze.
const ON_PAGE: f32 = 0.6;

/// Numer układu jednego efektu.
fn mixed(seed: u32, layout: u32, salt: u32) -> u32 {
    hash(seed as i32, layout as i32, salt)
}

impl Effects {
    /// Czy nie ma żadnego efektu ani tła. Sam numer zdjęcia nic nie znaczy.
    pub fn is_none(&self) -> bool {
        Self { seed: 0, over: None, caption: self.note(), ..*self } == Self::default() && self.over.is_none_or(|o| o == Over::default())
    }
    /// Sam pierwszy poziom.
    fn first(&self) -> Self {
        Self { over: None, page: None, back: None, caption: self.printed(), ..*self }
    }
    /// Podpis, o ile coś w nim jest.
    fn note(&self) -> Option<Caption> {
        self.caption.filter(|c| !c.is_blank())
    }
    /// Podpis na ramce tego poziomu. Papier i ramka z wierzchu mają pierwszeństwo, a na kliszy jest perforacja.
    fn printed(&self) -> Option<Caption> {
        let own = self.frame.is_some_and(|f| f.kind != FrameKind::Film);
        self.note().filter(|_| own && self.page.is_none() && self.over.is_none_or(|o| o.frame.is_none()))
    }
    /// Drugi poziom z własnym układem, o ile coś w nim jest.
    fn top(&self) -> Option<Self> {
        let Over { grain, paper, chips, frame, leak, glow, dust, stain } = self.over.filter(|o| *o != Over::default())?;
        let caption = self.caption.filter(|_| self.page.is_none() && frame.is_some());
        Some(Self { seed: mixed(self.seed, 1, 9), over: None, page: None, back: None, caption, grain, paper, chips, frame, leak, glow, dust, stain })
    }
    pub fn valid(&self) -> bool {
        self.fair()
            && self.top().is_none_or(|t| t.fair())
            && self.page.is_none_or(|p| p.valid())
            && self.back.is_none_or(|b| b.valid())
            && self.caption.is_none_or(|c| c.valid())
    }
    fn fair(&self) -> bool {
        let g = self.grain.map(|e| [e.amount, e.size, 0.0]);
        let p = self.paper.map(|e| [e.yellow, e.texture, e.wear]);
        let c = self.chips.map(|e| [e.amount, e.size, e.dark]);
        let f = self.frame.map(|e| [e.width, e.yellow, e.rim]);
        let l = self.leak.map(|e| [e.amount, e.size, 0.0]);
        let w = self.glow.map(|e| [e.amount, e.size, 0.0]);
        let d = self.dust.map(|e| [e.amount, e.size, 0.0]);
        let s = self.stain.map(|e| [e.amount, e.size, e.power]);
        [g, p, c, f, l, w, d, s].into_iter().flatten().flatten().all(|v| (0.0..=1.0).contains(&v))
    }
    /// Te same efekty słabiej. Ramka i tło zostają, a przy sile zero nie zostaje nic.
    #[must_use]
    pub fn scaled(&self, k: f32) -> Self {
        if k <= 0.0 {
            return Self::default();
        }
        let mut e = *self;
        e.over = self.top().map(|t| t.scaled(k).into());
        e.grain.iter_mut().for_each(|e| e.amount *= k);
        e.leak.iter_mut().for_each(|e| e.amount *= k);
        e.glow.iter_mut().for_each(|e| e.amount *= k);
        e.dust.iter_mut().for_each(|e| e.amount *= k);
        // słabsze plamy, a nie mniej plam, bo inaczej znikałyby skokami
        e.stain.iter_mut().for_each(|e| e.power *= k);
        if let Some(p) = &mut e.paper {
            (p.yellow, p.texture, p.wear) = (p.yellow * k, p.texture * k, p.wear * k);
        }
        if let Some(c) = &mut e.chips {
            (c.amount, c.dark) = (c.amount * k, c.dark * k);
        }
        e
    }

    /// Szerokość ramki z lewej, u góry, z prawej i na dole, jako część krótszego boku. Tak samo liczy ją interfejs.
    fn edges(&self, w: u32, h: u32) -> [f32; 4] {
        let Some(f) = self.frame else { return [0.0; 4] };
        let [left, top, right, low] = match f.kind {
            FrameKind::Print => [0.015 + 0.085 * f.width; 4],
            FrameKind::Deckle => [0.035 + 0.075 * f.width; 4],
            FrameKind::Instant => {
                let m = 0.035 + 0.05 * f.width;
                [m, m, m, m * 3.6]
            }
            FrameKind::Film => {
                let m = 0.075 + 0.07 * f.width;
                if h > w { [m, 0.0, m, 0.0] } else { [0.0, m, 0.0, m] }
            }
        };
        // podpis potrzebuje szerszego dołu, a pionowy także boków, wtedy po równo ze wszystkich stron
        let [side, below] = self.printed().map_or([0.0; 2], |c| c.margin());
        [left.max(side), top.max(side), right.max(side), low.max(side).max(below)]
    }
    /// To samo w punktach obrazu.
    fn own_margins(&self, w: u32, h: u32) -> [u32; 4] {
        self.edges(w, h).map(|m| (m * w.min(h) as f32).round() as u32)
    }
    /// Rozmiar po pierwszym poziomie.
    fn first_size(&self, (w, h): (u32, u32)) -> (u32, u32) {
        let [l, t, r, b] = self.own_margins(w, h);
        (w + l + r, h + t + b)
    }
    /// Ramki obu poziomów razem, w punktach, bez tła.
    pub fn margins(&self, w: u32, h: u32) -> [u32; 4] {
        let (own, mid) = (self.own_margins(w, h), self.first_size((w, h)));
        let more = self.top().map_or([0; 4], |t| t.own_margins(mid.0, mid.1));
        std::array::from_fn(|i| own[i] + more[i])
    }
    /// Rozmiar odbitki po obu poziomach, bez tła.
    fn sheet_size(&self, (w, h): (u32, u32)) -> (u32, u32) {
        let [l, t, r, b] = self.margins(w, h);
        (w + l + r, h + t + b)
    }
    /// Rozmiar gotowego obrazu ze zdjęcia `w` × `h`.
    pub fn size(&self, w: u32, h: u32) -> (u32, u32) {
        let all = self.sheet_size((w, h));
        self.tables(all).into_iter().flatten().last().map_or(all, |(_, t)| t.size)
    }
    /// Proporcje gotowego obrazu ze zdjęcia o proporcjach `ratio`.
    pub fn shape(&self, ratio: f32) -> f32 {
        let (w, h) = self.size((ratio * 10_000.0) as u32, 10_000);
        w as f32 / h as f32
    }
    /// Gdzie w gotowym obrazie leży część `area` zdjęcia `w` × `h`. Przy obrocie to prostokąt w jej środku.
    pub fn place(&self, w: u32, h: u32, area: [u32; 4]) -> [u32; 4] {
        let [left, top, ..] = self.margins(w, h);
        let on = [area[0] + left, area[1] + top, area[2], area[3]];
        self.tables(self.sheet_size((w, h))).into_iter().flatten().fold(on, |on, (_, t)| t.inside(on))
    }
    /// Od czego zaczynają się hasła, które nie zmieściły się na stronie ze zdjęciem o proporcjach `ratio`.
    pub fn cut(&self, ratio: f32) -> Option<String> {
        let all = self.sheet_size(((ratio * 10_000.0) as u32, 10_000));
        self.page.zip(self.note()).and_then(|(p, n)| p.sheet().leaf(&n, (all.0 as f32, all.1 as f32))?.cut.clone())
    }
    /// Czy odbitka jest wydrukowana na papierze albo leży na tle.
    pub fn laid(&self) -> bool {
        self.page.is_some() || self.back.is_some()
    }
    /// Papier i tło z miejscem na odbitkę rozmiaru `all`. Na tle leży cała strona, jeśli jest.
    fn tables(&self, all: (u32, u32)) -> [Option<(Back, Table)>; 2] {
        let page = self.page.map(|p| (p.sheet(), p.sheet().table(all, self.note().as_ref())));
        [page, self.back.map(|b| (b, b.table(page.map_or(all, |(_, t)| t.size), None)))]
    }

    /// Poświata wokół jasnych miejsc. Nakłada się przed kolorem, tak jak powstaje w aparacie.
    pub fn glow(&self, img: &mut RgbImage) {
        let size = img.dimensions();
        if self.glow.is_some_and(|g| g.amount > 0.0) && size.0 > 0 && size.1 > 0 {
            self.glow_part(img, &faint(img), [0, 0], size);
        }
    }
    /// To samo na wycinku, który zaczyna się w `from`. `small` to całe zdjęcie z `faint`, a `size` jego prawdziwy rozmiar.
    fn glow_part(&self, img: &mut RgbImage, small: &RgbImage, from: [u32; 2], size: (u32, u32)) {
        let Some(g) = self.glow.filter(|g| g.amount > 0.0) else { return };
        let (w, h) = (size.0 as usize, size.1 as usize);
        let (sw, sh) = (small.width() as usize, small.height() as usize);
        let (x0, y0, wide_part) = (from[0] as usize, from[1] as usize, img.width() as usize);
        let soft = |r: usize| -> [Vec<f32>; 3] {
            std::array::from_fn(|i| {
                let v: Vec<f32> = small.pixels().map(|p| f32::from(p.0[i]) / 255.0 * step(0.62, 0.96, luma(&p.0))).collect();
                (0..3).fold(v, |v, _| blur(&v, sw, sh, ((r * sw.max(sh)) / 360).max(1)))
            })
        };
        let (near, wide) = rayon::join(|| soft(4), || soft(19));
        let film = g.kind == GlowKind::Film;
        let gain = if film { [1.0, 0.36, 0.14].map(|v| v * 1.15) } else { [1.0, 0.97, 0.92].map(|v| v * 0.8) }.map(|v| v * g.amount);
        let haze: Vec<[f32; 3]> = (0..sw * sh).map(|n| std::array::from_fn(|i| mix(near[i][n], wide[i][n], g.size) * gain[i])).collect();
        let at = |i: usize, n: usize, max: usize| {
            let p = ((i as f32 + 0.5) * max as f32 / n as f32 - 0.5).clamp(0.0, (max - 1) as f32);
            (p as usize, (p as usize + 1).min(max - 1), p.fract())
        };
        let cols: Vec<_> = (x0..x0 + wide_part).map(|x| at(x, w, sw)).collect();
        // mgiełka trochę rozjaśnia cienie w całym kadrze
        let (keep, lift) = if film { (1.0, 0.0) } else { (1.0 - 0.07 * 0.6 * g.amount, 0.05 * 0.6 * g.amount) };
        img.as_flat_samples_mut().samples.par_chunks_exact_mut(wide_part * 3).enumerate().for_each(|(y, row)| {
            let (y0, y1, ky) = at(y0 + y, h, sh);
            let line: Vec<[f32; 3]> = (0..sw).map(|x| blend(haze[y0 * sw + x], haze[y1 * sw + x], ky)).collect();
            for (px, (x0, x1, kx)) in row.as_chunks_mut::<3>().0.iter_mut().zip(&cols) {
                let b = blend(line[*x0], line[*x1], *kx);
                *px = std::array::from_fn(|i| {
                    let v = 1.0 - (1.0 - f32::from(px[i]) / 255.0) * (1.0 - b[i].min(1.0));
                    ((v * keep + lift) * 255.0 + 0.5) as u8
                });
            }
        });
    }

    /// Cała reszta, po kolorze. Z ramką obraz jest większy. `zoom` większy niż 1 rysuje ziarno i kurz jak na wycinku zdjęcia.
    /// `card` to obrazek użytkownika, jeśli jest tłem.
    pub fn finish(&self, img: RgbImage, zoom: f32, card: Option<&RgbImage>) -> RgbImage {
        let size = img.dimensions();
        if size.0 == 0 || size.1 == 0 || !self.laid() && self.is_flat() && self.top().is_none() {
            return img;
        }
        if self.laid() {
            return self.lay(&self.sheet(&img, zoom), card);
        }
        let (w, h) = self.sheet_size(size);
        RgbImage::from_raw(w, h, self.levels::<3>(&img, [0, 0], size, [0, 0, w, h], zoom, None)).unwrap_or_default()
    }
    /// Odbitka po obu poziomach, bez tła, przezroczysta tam, gdzie jej nie ma.
    pub(crate) fn sheet(&self, img: &RgbImage, zoom: f32) -> RgbaImage {
        let (w, h) = self.sheet_size(img.dimensions());
        RgbaImage::from_raw(w, h, self.levels::<4>(img, [0, 0], img.dimensions(), [0, 0, w, h], zoom, None)).unwrap_or_default()
    }
    /// Drukuje gotową odbitkę na papierze i kładzie na tle, jeśli są włączone.
    pub(crate) fn lay(&self, sheet: &RgbaImage, card: Option<&RgbImage>) -> RgbImage {
        let (w, h) = sheet.dimensions();
        if w == 0 || h == 0 || !self.laid() {
            return RgbImage::from_fn(w, h, |x, y| image::Pixel::to_rgb(sheet.get_pixel(x, y)));
        }
        let tables @ [page, back] = self.tables((w, h));
        let on = page.map_or((w, h), |(_, t)| t.size);
        let all = back.map_or(on, |(_, t)| t.size);
        self.lay_part(sheet, tables, [(w, h), on, all].map(|(w, h)| [0, 0, w, h]), card)
    }
    /// To samo z wycinkami: `want` odbitki, `on` strony i `area` całości.
    fn lay_part(&self, sheet: &RgbaImage, [page, back]: [Option<(Back, Table)>; 2], [want, on, area]: [[u32; 4]; 3], card: Option<&RgbImage>) -> RgbImage {
        let note = self.note();
        // zdjęcie z ramką to gotowa odbitka, więc leży na papierze, a bez ramki jest na nim wydrukowane
        let framed = self.frame.is_some() || self.over.is_some_and(|o| o.frame.is_some());
        let print = page.map(|(b, t)| {
            let (b, way) = if framed { (Back { shade: ON_PAGE, ..b }, back::Way::Lay(note.as_ref())) } else { (b, back::Way::Print(note.as_ref())) };
            back::lay(&b, mixed(self.seed, 2, 9), t, sheet, [want[0], want[1]], on, None, way)
        });
        let Some((b, t)) = back else { return print.unwrap_or_default() };
        let whole = print.as_ref().map(solid);
        back::lay(&b, self.seed, t, whole.as_ref().unwrap_or(sheet), [on[0], on[1]], area, card, back::Way::Lay(None))
    }
    /// Numer obrazka użytkownika, jeśli jest tłem.
    pub fn card(&self) -> Option<u32> {
        self.back.filter(|b| b.kind == BackKind::Own).map(|b| b.own)
    }
    /// Oba poziomy na części zdjęcia `size`, która zaczyna się w `from`. `area` to wycinek gotowej odbitki, a `haze` to
    /// pierwszy poziom całego zdjęcia z `faint`, potrzebny, gdy `img` nie jest całością.
    fn levels<const N: usize>(&self, img: &RgbImage, from: [u32; 2], size: (u32, u32), area: [u32; 4], zoom: f32, haze: Option<&RgbImage>) -> Vec<u8> {
        let Some(top) = self.top() else { return self.paint::<N>(img, from, size, area, zoom, Under::Photo) };
        let mid = self.first_size(size);
        let inner @ [x, y, w, h] = below(area, top.own_margins(mid.0, mid.1), mid);
        // ramka na wierzchu to kartka, na której leży wyszarpana odbitka, a bez ramki dziury zostają dziurami
        let on_card = top.frame.is_some() && self.torn();
        let (mut low, left) = if on_card || N == 4 && top.frame.is_none() {
            let all = self.paint::<4>(img, from, size, inner, zoom, Under::Photo);
            let px = all.as_chunks::<4>().0;
            (px.iter().flat_map(|p| [p[0], p[1], p[2]]).collect(), px.iter().map(|p| p[3]).collect::<Vec<u8>>())
        } else {
            (self.paint::<3>(img, from, size, inner, zoom, Under::Photo), Vec::new())
        };
        low.truncate(w as usize * h as usize * 3);
        let mut low = RgbImage::from_raw(w, h, low).unwrap_or_default();
        if top.glow.is_some() {
            let own = haze.is_none().then(|| faint(&low));
            if let Some(small) = haze.or(own.as_ref()) {
                top.glow_part(&mut low, small, [x, y], mid);
            }
        }
        let under = if on_card {
            Under::Torn(&left)
        } else if self.frame.is_some() {
            Under::Framed
        } else {
            Under::Photo
        };
        let mut out = top.paint::<N>(&low, [x, y], mid, area, zoom, under);
        if !on_card {
            for (px, a) in out.as_chunks_mut::<N>().0.iter_mut().zip(&left) {
                px[3] = (u16::from(px[3]) * u16::from(*a) / 255) as u8;
            }
        }
        out
    }
    /// Ile szumu dodaje ziarno na zdjęciu `w` × `h`, w skali 0–255. Mierzone na szarym polu, bo ziarno jest
    /// grubsze od punktu i zwykły pomiar szumu prawie go nie widzi.
    pub fn grain_noise(&self, w: u32, h: u32) -> f32 {
        const GREY: u8 = 118;
        if let Some(t) = self.top() {
            return self.first().grain_noise(w, h).hypot(t.grain_noise(w, h));
        }
        let only = Self { seed: self.seed, grain: self.grain, ..Self::default() };
        let (pw, ph) = (w.min(384), h.min(384));
        if only.is_flat() || pw == 0 || ph == 0 {
            return 0.0;
        }
        let from = [(w - pw) / 2, (h - ph) / 2];
        let img = only.paint::<3>(&RgbImage::from_pixel(pw, ph, image::Rgb([GREY; 3])), from, (w, h), [from[0], from[1], pw, ph], 1.0, Under::Photo);
        let v: Vec<f32> = img.as_chunks::<3>().0.iter().map(|p| luma(p) * 255.0).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    }
    /// Czy na pierwszym poziomie po kolorze nie ma już nic do nałożenia.
    fn is_flat(&self) -> bool {
        Self { seed: 0, glow: None, over: None, page: None, back: None, caption: None, ..*self } == Self::default()
    }
    /// Jak `finish`, ale tam, gdzie odbitki już nie ma, obraz jest przezroczysty. Tło nie ma dziur.
    pub fn finish_clear(&self, img: &RgbImage) -> RgbaImage {
        let sheet = self.sheet(img, 1.0);
        if !self.laid() { sheet } else { solid(&self.lay(&sheet, None)) }
    }
    /// Czy po tych efektach część obrazu będzie przezroczysta.
    pub fn has_holes(&self) -> bool {
        !self.laid() && self.top().map_or_else(|| self.torn(), |t| t.torn() || t.frame.is_none() && self.torn())
    }
    /// Czy odbitka po tym jednym poziomie nie jest pełnym prostokątem.
    fn torn(&self) -> bool {
        self.chips.is_some_and(|c| c.amount > 0.0) || self.frame.is_some_and(|f| matches!(f.kind, FrameKind::Deckle | FrameKind::Instant))
    }
    /// Jeden poziom na części `img` zdjęcia `size`, zaczynającej się w `from`. `area` to wycinek wyniku, już z ramką, a
    /// `under` mówi, co zostawił poprzedni poziom. `N` to 3 dla zwykłego obrazu albo 4 z przezroczystością.
    fn paint<const N: usize>(&self, img: &RgbImage, from: [u32; 2], size: (u32, u32), area: [u32; 4], zoom: f32, under: Under) -> Vec<u8> {
        let clear = N == 4;
        let (w, h) = size;
        let [left, top, right, low] = self.own_margins(w, h);
        let (fw, fh) = (w + left + right, h + top + low);
        let s = Size { w: w as f32, h: h as f32, short: w.min(h) as f32, long: w.max(h) as f32 };
        let near = Size { long: s.long * zoom, short: s.short * zoom, ..s };
        let grain = self.grain.filter(|g| g.amount > 0.0).map(|g| Grains::new(&g, near.long, mixed(self.seed, 0, 1)));
        let leak = self.leak.filter(|l| l.amount > 0.0).map(|l| Leaks::new(&l, s, mixed(self.seed, l.layout, 2)));
        let dirt = self.dust.filter(|d| d.amount > 0.0).map(|d| Dirt::new(&d, near, mixed(self.seed, d.layout, 4)));
        let (framed, torn) = (!matches!(under, Under::Photo), if let Under::Torn(left) = under { Some(left) } else { None });
        let sheet = Sheet::new(self, fw as f32, fh as f32, framed);
        let frame = self.frame.map(|f| Border::new(&f, [left, top, right, low], s, (fw as f32, fh as f32), mixed(self.seed, 0, 6), framed, torn.is_some()));
        let note = self.printed().zip(frame.as_ref()).map(|(c, f)| {
            let place = [left, top, left + w, top + h].map(|v| v as f32);
            Printed::new(&c, place, Some(low as f32), s.short, mixed(self.seed, 0, 13), bright(f.board) < 0.4)
        });
        let mut out = vec![0u8; area[2] as usize * area[3] as usize * N];
        out.par_chunks_exact_mut((area[2] as usize * N).max(1)).enumerate().for_each(|(row, line)| {
            let row = row as u32 + area[1];
            let y = row as f32 + 0.5;
            let py = y - top as f32;
            let specks = dirt.as_ref().map(|d| d.row(py)).unwrap_or_default();
            let stains = sheet.stains.as_ref().map(|s| s.row(y)).unwrap_or_default();
            let note = note.as_ref().map(|n| n.row(y));
            let spots = frame.as_ref().map(|f| f.row(y)).unwrap_or_default();
            // pod zaokrąglonym rogiem ramki zdjęcie też musi być
            let inside = (top..top + h).contains(&row);
            for (col, px) in line.as_chunks_mut::<N>().0.iter_mut().enumerate() {
                let col = col as u32 + area[0];
                let x = col as f32 + 0.5;
                let at = x - left as f32;
                let mut c = [0.0; 3];
                if inside && (left..left + w).contains(&col) {
                    c = img.get_pixel(col - left - from[0], row - top - from[1]).0.map(|v| f32::from(v) / 255.0);
                    if let Some(l) = &leak {
                        l.put(&mut c, at, py, [at / s.w, py / s.h]);
                    }
                    if let Some(d) = &dirt {
                        d.put(&mut c, &specks, at, py);
                    }
                    if let Some(g) = &grain {
                        g.put(&mut c, at, py);
                    }
                    if let (Some(left_of), Some(f)) = (torn, &frame) {
                        let n = (row - top - from[1]) as usize * img.width() as usize + (col - left - from[0]) as usize;
                        c = blend(f.paper(&spots, x, y).map(|v| v * (1.0 - f.shade)), c, f32::from(left_of[n]) / 255.0);
                    }
                }
                if let Some(f) = &frame {
                    f.put(&mut c, &spots, x, y, at, py);
                }
                if let Some(n) = &note {
                    n.put(&mut c, x, y);
                }
                let mut left = sheet.put(&mut c, &stains, x, y, clear);
                if let Some(f) = &frame {
                    left *= f.cut(&mut c, x, y, clear);
                }
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                px[..3].copy_from_slice(&c.map(byte));
                if clear {
                    px[3] = byte(left);
                }
            }
        });
        out
    }
}

/// Zwykły obraz jako całkiem nieprzezroczysty.
pub(crate) fn solid(img: &RgbImage) -> RgbaImage {
    RgbaImage::from_fn(img.width(), img.height(), |x, y| image::Pixel::to_rgba(img.get_pixel(x, y)))
}

/// Co leży pod drugim poziomem.
#[derive(Clone, Copy)]
enum Under<'a> {
    Photo,
    /// Zdjęcie z ramką, pełny prostokąt.
    Framed,
    /// Wyszarpana odbitka: ile jej zostało w każdym punkcie, od 0 do 255.
    Torn(&'a [u8]),
}

struct Border {
    kind: FrameKind,
    /// Odbitka pod spodem ma własny kształt, więc maska z prostą linią jest niepotrzebna.
    torn: bool,
    board: [f32; 3],
    /// Cień przy krawędzi zdjęcia, żeby odbitka nie wyglądała na wyciętą.
    shade: f32,
    /// Jak daleko sięga cień.
    reach: f32,
    round: f32,
    /// Szerokość paska z perforacją i odstęp otworów.
    band: f32,
    gap: f32,
    tooth: f32,
    size: Size,
    full: (f32, f32),
    seed: u32,
    /// Drobne nierówności ząbków i miejsca, w których są przetarte.
    rough: Wave,
    worn: Wave,
    line: Line,
    tan: Option<Tan>,
}
/// Granica zdjęcia i białego brzegu. Na prawdziwej odbitce robiła ją maska nad papierem, więc jest prosta, ale trochę
/// miękka, lekko faluje, ma niepełne rogi, a papier leżał odrobinę krzywo.
struct Line {
    soft: f32,
    /// Najdalej tyle punktów maska zachodzi na zdjęcie. Dalej nic się nie zmienia.
    most: f32,
    /// Przesunięcie na początku i na końcu każdego boku: lewy, prawy, górny, dolny.
    skew: [[f32; 2]; 4],
    waves: [Wave; 2],
}
impl Line {
    fn new(short: f32, seed: u32) -> Self {
        let one = short * 0.001;
        let skew = std::array::from_fn(|i| [0, 1].map(|end| 2.6 * one * random(i as i32, end, seed)));
        let waves = [Wave::new(9.0 / short, 0.6, seed.wrapping_add(1), 0.5 * one), Wave::new(70.0 / short, 1.0, seed.wrapping_add(2), 0.45 * one)];
        Self { soft: (1.1 * one).max(0.6), most: 6.5 * one + 2.0, skew, waves }
    }
    /// Odległość od krawędzi widocznego zdjęcia, dodatnia w środku. Każdy bok ma swoją linię, a rogi promień `r`.
    fn inside(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
        // za krawędzią pliku nie ma już zdjęcia, więc cała nierówność mieści się po jego stronie
        let wave = self.waves[0].at(x, y) + self.waves[1].at(x, y);
        let over = |side: usize, t: f32| (mix(self.skew[side][0], self.skew[side][1], t.clamp(0.0, 1.0)) + wave).max(0.0) + self.soft;
        let ex = (x - over(0, y / h)).min(w - x - over(1, y / h));
        let ey = (y - over(2, x / w)).min(h - y - over(3, x / w));
        if ex < r && ey < r { r - (r - ex).hypot(r - ey) } else { ex.min(ey) }
    }
}
impl Border {
    fn new(f: &Frame, m: [u32; 4], size: Size, full: (f32, f32), seed: u32, framed: bool, torn: bool) -> Self {
        let film = f.kind == FrameKind::Film;
        let band = m[0].max(m[1]).max(1) as f32;
        let along = full.0.max(full.1);
        Self {
            kind: f.kind,
            torn,
            board: match f.color {
                _ if film => [0.035, 0.032, 0.034],
                FrameColor::White => [0.972, 0.97, 0.962],
                FrameColor::Cream => [0.945, 0.915, 0.84],
                FrameColor::Black => [0.045, 0.043, 0.045],
            },
            // biała odbitka na białej kartce zlałaby się w jedno, więc kładzie mocniejszy cień
            shade: if film || f.color == FrameColor::Black {
                0.0
            } else if framed {
                0.26
            } else {
                0.07
            },
            reach: size.short * if framed { 0.009 } else { 0.004 },
            round: size.short * if f.kind == FrameKind::Instant { 0.012 } else { 0.005 },
            band,
            // otwory mają być całe na obu końcach
            gap: along / (along / (band * 0.92)).round().max(1.0),
            tooth: size.short * 0.0135,
            size,
            full,
            seed,
            rough: Wave::new(190.0 / size.short, 0.7, seed.wrapping_add(30), 1.0),
            worn: Wave::new(26.0 / size.short, 0.3, seed.wrapping_add(31), 1.0),
            line: Line::new(size.short, seed.wrapping_add(40)),
            tan: Tan::new(
                f,
                full,
                size.short,
                m[0].min(m[1]) as f32,
                if f.kind == FrameKind::Deckle { size.short * 0.0135 } else { 0.0 },
                seed.wrapping_add(60),
            ),
        }
    }
    /// Plamki w tym wierszu ramki.
    fn row(&self, y: f32) -> stain::Row<'_> {
        self.tan.as_ref().map(|a| a.row(y)).unwrap_or_default()
    }
    /// Kolor papieru ramki, bez cienia przy zdjęciu.
    fn paper(&self, spots: &stain::Row, x: f32, y: f32) -> [f32; 3] {
        let mut c = self.board;
        if let Some(a) = &self.tan {
            a.put(&mut c, spots, x, y);
        }
        c
    }
    fn put(&self, c: &mut [f32; 3], spots: &stain::Row, x: f32, y: f32, px: f32, py: f32) {
        let s = &self.size;
        if px.min(s.w - px).min(py).min(s.h - py) > self.line.most + self.round {
            return;
        }
        // klisza nie ma brzegu u góry i na dole, więc zdjęcie musi tam dochodzić do końca
        let film = self.kind == FrameKind::Film;
        let straight = film || self.torn;
        let d = if straight {
            // za rogiem odległość liczymy po łuku, bo inaczej cień ma tam skosy
            let (ex, ey) = (px.min(s.w - px), py.min(s.h - py));
            if ex < 0.0 && ey < 0.0 { -ex.hypot(ey) } else { ex.min(ey) }
        } else {
            self.line.inside(px, py, s.w, s.h, self.round)
        };
        let k = if straight { f32::from(d > 0.0) } else { step(-self.line.soft, self.line.soft, d) };
        let mut board = self.paper(spots, x, y);
        if self.kind == FrameKind::Film {
            let (along, across, wide) = if self.full.1 > self.full.0 { (y, x, self.full.0) } else { (x, y, self.full.1) };
            let u = along.rem_euclid(self.gap) - self.gap / 2.0;
            let v = across.min(wide - across) - self.band / 2.0;
            let hole = rounded(u, v, self.band * 0.2, self.band * 0.27, self.band * 0.07);
            board = blend([0.93, 0.92, 0.88], board, step(-1.0, 1.0, hole));
        } else {
            let shade = 1.0 - self.shade * (d.min(0.0) / self.reach).exp();
            board = board.map(|v| v * shade);
        }
        *c = blend(board, *c, k);
    }
    /// Ząbkowany brzeg: poza odbitką jest biel z lekkim cieniem, a z `clear` nic. Zwraca, ile odbitki zostało.
    fn cut(&self, c: &mut [f32; 3], x: f32, y: f32, clear: bool) -> f32 {
        if clear && self.kind == FrameKind::Instant {
            // prawdziwa odbitka ma zaokrąglone rogi, a w zwykłym pliku nie ma czego za nimi pokazać
            let (w, h) = (self.full.0 / 2.0, self.full.1 / 2.0);
            return 1.0 - step(-0.7, 0.7, rounded(x - w, y - h, w, h, self.size.short * 0.028));
        }
        if self.kind != FrameKind::Deckle {
            return 1.0;
        }
        let (ex, ey, w) = (x.min(self.full.0 - x), y.min(self.full.1 - y), self.tooth);
        if ex.min(ey) > w * 2.5 {
            return 1.0;
        }
        let (along, long, side) = if ex < ey { (y, self.full.1, 1) } else { (x, self.full.0, 2) };
        let t = along / (long / (long / (w * 2.0)).round().max(1.0));
        let wave = (std::f32::consts::PI * t).sin().abs();
        // każdy ząbek jest trochę inny, a między nimi nie ma uskoku
        let i = (t - 0.5).floor();
        let one = |i: f32| normal(i as i32, side, self.seed);
        let tall = mix(one(i), one(i + 1.0), step(0.0, 1.0, t - 0.5 - i));
        let rough = self.rough.at(x, y);
        let d = ex.min(ey) - w * (0.75 + 0.55 * (1.0 - wave)) - w * 0.16 * tall - w * 0.07 * rough;
        // miękka krawędź jest tak samo szeroka na małym i na dużym zdjęciu
        let soft = (w * 0.075).max(0.7);
        let left = step(-soft, soft, d);
        let core = (1.0 - step(0.0, w * (0.38 + 0.12 * rough), d)) * mix(0.35, 1.0, step(-0.4, 0.7, self.worn.at(x, y)));
        *c = blend(*c, CORE, core * 0.6);
        if !clear {
            *c = blend([1.0 - 0.32 * (d.min(0.0) / (w * 0.55)).exp(); 3], *c, left);
        }
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 200 / w) as u8 + 20, (y * 200 / h) as u8 + 20, 90]))
    }
    fn every() -> Vec<Effects> {
        let e = Effects { seed: 7, ..Effects::default() };
        vec![
            Effects { grain: Some(Grain::default()), ..e },
            Effects { paper: Some(Paper::default()), ..e },
            Effects { chips: Some(Chips::default()), ..e },
            Effects { paper: Some(Paper { kind: FoldKind::Edges, ..Paper::default() }), ..e },
            Effects { frame: Some(Frame::default()), ..e },
            Effects { leak: Some(Leak::default()), ..e },
            Effects { glow: Some(Glow::default()), ..e },
            Effects { dust: Some(Dust::default()), ..e },
            Effects { stain: Some(Stain::default()), ..e },
            Effects { stain: Some(Stain { kind: StainKind::Water, ..Stain::default() }), ..e },
            Effects { stain: Some(Stain { kind: StainKind::Rust, ..Stain::default() }), ..e },
        ]
    }
    fn done(e: &Effects, mut img: RgbImage) -> RgbImage {
        e.glow(&mut img);
        e.finish(img, 1.0, None)
    }

    #[test]
    fn nothing_on_changes_nothing_and_each_effect_does_something() {
        let sunny = || RgbImage::from_fn(300, 200, |x, _| image::Rgb([if x < 150 { 250 } else { 60 }; 3]));
        assert_eq!(done(&Effects { seed: 9, ..Effects::default() }, sunny()), sunny());
        assert!(Effects { seed: 9, ..Effects::default() }.is_none());
        for e in every() {
            assert!(!e.is_none() && e.valid() && done(&e, sunny()) != sunny(), "{e:?}");
            // ten sam numer daje zawsze to samo
            assert_eq!(done(&e, sunny()), done(&e, sunny()));
            // siła zero to brak zmian
            assert!(e.scaled(0.0).is_none());
        }
    }

    #[test]
    fn an_old_frame_leaves_the_photo_alone() {
        let (w, h) = (900, 600);
        let make = |kind, color, yellow, rim| {
            let e = Effects { seed: 7, frame: Some(Frame { kind, color, yellow, rim, ..Frame::default() }), ..Effects::default() };
            assert!(e.valid());
            (e.finish(photo(w, h), 1.0, None), e.margins(w, h))
        };
        for kind in [FrameKind::Print, FrameKind::Instant, FrameKind::Deckle] {
            for (yellow, rim) in [(1.0, 0.0), (0.0, 1.0), (0.6, 0.6)] {
                let ((new, [l, t, ..]), (old, _)) = (make(kind, FrameColor::White, 0.0, 0.0), make(kind, FrameColor::White, yellow, rim));
                // sama granica zdjęcia i ramki jest miękka, więc patrzymy trochę głębiej
                let inner = |i: &RgbImage| image::imageops::crop_imm(i, l + 12, t + 12, w - 24, h - 24).to_image();
                assert!(new.dimensions() == old.dimensions() && inner(&new) == inner(&old), "{kind:?}");
                // papier jest cieplejszy: niebieski gaśnie bardziej niż czerwony
                let at = |i: &RgbImage| i.get_pixel(l / 2, t + h / 2).0.map(i32::from);
                let (a, b) = (at(&new), at(&old));
                assert!(a[2] - b[2] > 8 && a[2] - b[2] > a[0] - b[0], "{kind:?} {a:?} {b:?}");
            }
            // same brzegi: przy krawędzi pliku ciemniej niż przy zdjęciu
            let (rim, [l, t, ..]) = make(kind, FrameColor::White, 0.0, 1.0);
            let mean = |x: u32| (0..h).map(|y| u32::from(rim.get_pixel(x, t + y).0[2])).sum::<u32>() / h;
            assert!(mean(l * 2 / 5) + 10 < mean(l - 4), "{kind:?} {} {}", mean(l * 2 / 5), mean(l - 4));
        }
        for (kind, color) in [(FrameKind::Film, FrameColor::White), (FrameKind::Print, FrameColor::Black)] {
            assert!(make(kind, color, 1.0, 1.0) == make(kind, color, 0.0, 0.0));
        }
    }

    #[test]
    fn each_photo_and_each_layout_is_different() {
        let gray = || RgbImage::from_pixel(240, 160, image::Rgb([90; 3]));
        let mut seen = std::collections::HashSet::new();
        for seed in 0..12 {
            for layout in 0..12 {
                let e = Effects { seed, chips: Some(Chips { layout, ..Chips::default() }), ..Effects::default() };
                assert!(seen.insert(done(&e, gray()).into_raw()), "{seed} {layout}");
            }
        }
    }

    #[test]
    fn the_photo_meets_the_white_border_softly() {
        let (w, h) = (900, 600);
        let img = RgbImage::from_pixel(w, h, image::Rgb([20; 3]));
        let made = |kind, seed| Effects { seed, frame: Some(Frame { kind, ..Frame::default() }), ..Effects::default() }.finish(img.clone(), 1.0, None);
        for kind in [FrameKind::Print, FrameKind::Instant, FrameKind::Deckle] {
            let [left, top, ..] = Effects { frame: Some(Frame { kind, ..Frame::default() }), ..Effects::default() }.margins(w, h);
            // gdzie w każdym wierszu zaczyna się zdjęcie, z ułamkiem punktu
            let line = |out: &RgbImage| {
                (60..h - 60).map(|y| (0..14).map(|x| f32::from(out.get_pixel(left + x, top + y).0[0] - 20) / 230.0).sum::<f32>()).collect::<Vec<_>>()
            };
            let (a, b) = (line(&made(kind, 7)), line(&made(kind, 8)));
            let spread = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min);
            assert!(spread(&a) > 0.3 && a.iter().all(|v| (0.3..5.0).contains(v)), "{kind:?} {}", spread(&a));
            // bez skoków między sąsiednimi wierszami, a każde zdjęcie ma swoją linię
            assert!(a.windows(2).all(|p| (p[0] - p[1]).abs() < 0.35), "{kind:?}");
            assert!(a.iter().zip(&b).any(|(a, b)| (a - b).abs() > 0.3), "{kind:?}");
            // głębiej zdjęcie jest nietknięte
            let out = made(kind, 7);
            assert!((20..w - 20).all(|x| out.get_pixel(left + x, top + h / 2).0 == [20; 3]), "{kind:?}");
        }
    }
    #[test]
    fn frame_is_added_outside() {
        for (w, h) in [(300, 200), (200, 300), (211, 211)] {
            for kind in [FrameKind::Print, FrameKind::Instant, FrameKind::Film, FrameKind::Deckle] {
                let e = Effects { frame: Some(Frame { kind, ..Frame::default() }), ..Effects::default() };
                let [l, t, r, b] = e.margins(w, h);
                let (src, out) = (photo(w, h), done(&e, photo(w, h)));
                assert_eq!(out.dimensions(), (w + l + r, h + t + b));
                assert!((e.shape(w as f32 / h as f32) - out.width() as f32 / out.height() as f32).abs() < 0.01, "{kind:?}");
                // zdjęcie w środku jest nietknięte, poza zaokrąglonym rogiem
                for (x, y) in [(20, 20), (w / 2, h / 2), (w - 20, h - 20)] {
                    assert_eq!(out.get_pixel(x + l, y + t), src.get_pixel(x, y), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn crumbling_starts_at_the_very_edge_of_the_frame() {
        // bez ramki jasny papier wychodzi spod całego brzegu, a biała ramka ma sięgać do końca pliku i zostać jasna
        let grey = RgbImage::from_pixel(900, 600, image::Rgb([128; 3]));
        for seed in 0..4 {
            let e = Effects { seed, chips: Some(Chips::default()), frame: Some(Frame::default()), ..Effects::default() };
            let out = done(&e, grey.clone());
            let (w, h) = out.dimensions();
            let white = |x: u32, y: u32| {
                let [r, _, b] = out.get_pixel(x, y).0;
                r > 225 && r - b < 26
            };
            let (edge, middle) = ((0..w).filter(|x| white(*x, 1)).count() as u32, (0..w).filter(|x| white(*x, 16)).count() as u32);
            assert!((w / 8..w * 9 / 10).contains(&edge), "{seed}: {edge} z {w}");
            assert!(middle > w * 8 / 10 && white(w / 2, h - 16), "{seed}: {middle} z {w}");
        }
    }

    #[test]
    fn dark_edges_fade_without_a_visible_line() {
        let e = Effects { chips: Some(Chips { amount: 0.0, size: 0.5, dark: 1.0, ..Chips::default() }), ..Effects::default() };
        let out = done(&e, RgbImage::from_pixel(900, 600, image::Rgb([200; 3])));
        let jump = (1..450).map(|x| out.get_pixel(x, 300).0[2].abs_diff(out.get_pixel(x - 1, 300).0[2])).max();
        assert!(out.get_pixel(5, 300).0[2] < 90 && out.get_pixel(449, 300).0[2] >= 199 && jump <= Some(4), "{jump:?}");
    }

    #[test]
    fn preview_looks_like_the_saved_file() {
        let (big, small) = ((3000u32, 2000u32), (750, 500));
        let flat = |(w, h): (u32, u32)| RgbImage::from_pixel(w, h, image::Rgb([128; 3]));
        let stats = |i: &RgbImage| {
            let n = i.as_raw().len() as f32;
            let m = i.as_raw().iter().map(|v| f32::from(*v)).sum::<f32>() / n;
            (m, (i.as_raw().iter().map(|v| (f32::from(*v) - m).powi(2)).sum::<f32>() / n).sqrt())
        };
        for kind in [GrainKind::Fine, GrainKind::Classic, GrainKind::Coarse, GrainKind::Colour, GrainKind::Emulsion] {
            let e = Effects { grain: Some(Grain { kind, amount: 1.0, size: 0.4 }), ..Effects::default() };
            let full = done(&e, flat(big));
            let far = crate::analyze::shrink_rgb(&full, small.0, small.1);
            let ((m1, a), (m2, b)) = (stats(&far), stats(&done(&e, flat(small))));
            assert!((m1 - m2).abs() < 2.0 && a / b < 1.5 && b / a < 1.5, "{kind:?}: {a} {b}, {m1} {m2}");
        }
        // brzegi i kartka mają ten sam kształt, a nie tylko podobną siłę
        for e in every().into_iter().filter(|e| e.grain.is_none()) {
            let (out, small) = (done(&e, flat(big)), done(&e, flat(small)));
            let far = crate::analyze::shrink_rgb(&out, small.width(), small.height());
            let off = far.as_raw().iter().zip(small.as_raw()).map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / far.as_raw().len() as f32;
            assert!(off < 3.5, "{e:?}: {off}");
        }
    }

    #[test]
    fn odd_sizes_and_settings_are_safe() {
        let all = Effects {
            seed: u32::MAX,
            grain: Some(Grain { size: 0.0, ..Grain::default() }),
            paper: Some(Paper { kind: FoldKind::Both, yellow: 1.0, texture: 1.0, wear: 1.0, rim: 1.0, layout: u32::MAX }),
            chips: Some(Chips { amount: 1.0, size: 1.0, dark: 1.0, layout: 3 }),
            frame: Some(Frame { kind: FrameKind::Deckle, width: 0.0, ..Frame::default() }),
            leak: Some(Leak::default()),
            glow: Some(Glow::default()),
            dust: Some(Dust { amount: 1.0, ..Dust::default() }),
            stain: Some(Stain { amount: 1.0, size: 1.0, power: 1.0, ..Stain::default() }),
            ..Effects::default()
        };
        // to samo na wierzchu i do tego mocno obrócone na tle
        let all = Effects { over: Some(all.into()), back: Some(Back { size: 0.4, turn: -15.0, shade: 1.0, old: all.paper, ..Back::default() }), ..all };
        assert!(all.valid());
        for bad in [
            Back { turn: 16.0, ..Back::default() },
            Back { size: 0.1, ..Back::default() },
            Back { old: Some(Paper { wear: 2.0, ..Paper::default() }), ..Back::default() },
        ] {
            assert!(!Effects { back: Some(bad), ..all }.valid());
        }
        assert!(!Effects { over: Some(Over { grain: Some(Grain { size: 7.0, ..Grain::default() }), ..Over::default() }), ..all }.valid());
        for (w, h) in [(1, 1), (1, 400), (400, 1), (3, 2), (640, 7)] {
            for kind in [FrameKind::Deckle, FrameKind::Film, FrameKind::Instant] {
                done(&Effects { frame: Some(Frame { kind, width: 0.0, ..Frame::default() }), ..all }, photo(w, h));
            }
            let note = Caption {
                title: caption::Words::new("Tytuł"),
                author: caption::Words::new("Autor"),
                form: caption::Form::Press,
                size: 1.0,
                gap: 1.0,
                ..Caption::default()
            };
            for e in [
                Effects { caption: Some(note), ..all },
                Effects { back: None, caption: Some(note), ..all },
                Effects { back: None, over: None, caption: Some(note), ..all },
            ] {
                done(&e, photo(w, h));
            }
        }
        for bad in [f32::NAN, -0.1, 1.1, f32::INFINITY] {
            assert!(!Effects { grain: Some(Grain { size: bad, ..Grain::default() }), ..all }.valid());
        }
        // plik z samą nazwą efektu dostaje jego ustawienia początkowe, a zapis nie zawiera wyłączonych
        let e: Effects = serde_json::from_str(r#"{"dust":{}}"#).unwrap();
        assert_eq!(e.dust, Some(Dust::default()));
        assert_eq!(serde_json::from_str::<Effects>(r#"{"stain":{"kind":"smudge"}}"#).unwrap().stain, Some(Stain::default()));
        assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"seed":0,"dust":{"kind":"both","amount":0.45,"size":0.5,"layout":0}}"#);
        assert!(
            serde_json::to_value(all)
                .unwrap()
                .as_object()
                .unwrap()
                .keys()
                .filter(|k| *k != "seed")
                .all(|k| NAMES.contains(&k.as_str()) || EXTRA.contains(&k.as_str()))
        );
        // sam pusty drugi poziom to nadal brak efektów
        assert!(
            serde_json::from_str::<Effects>(r#"{"seed":4,"over":{}}"#).unwrap().is_none()
                && !serde_json::from_str::<Effects>(r#"{"back":{}}"#).unwrap().is_none()
        );
    }

    #[test]
    fn the_second_level_is_the_same_as_effects_on_a_finished_picture() {
        // wykruszone brzegi pod ramką mają osobny test, bo wychodzi spod nich kartka
        let first = Effects { seed: 3, paper: Some(Paper::default()), dust: Some(Dust::default()), ..Effects::default() };
        let last = Over { grain: Some(Grain::default()), frame: Some(Frame::default()), glow: Some(Glow::default()), ..Over::default() };
        let both = Effects { over: Some(last), ..first };
        assert_eq!(done(&both, photo(600, 400)), done(&both.top().unwrap(), done(&first, photo(600, 400))));
        // odwrotna kolejność to inny obraz, a każdy poziom ma własny układ
        let turned =
            Effects { seed: 3, paper: None, dust: None, grain: last.grain, frame: last.frame, glow: last.glow, over: Some(first.into()), ..Effects::default() };
        let (a, b) = (done(&both, photo(600, 400)), done(&turned, photo(600, 400)));
        assert!(a.dimensions() == b.dimensions() && a != b);
        let twice = Effects { over: Some(first.into()), ..first };
        assert_ne!(twice.top().unwrap().seed, twice.seed);
        // słabszy preset osłabia oba poziomy
        assert!(both.scaled(0.5).over.unwrap().grain.unwrap().amount < 0.3 && both.scaled(0.0).is_none());
    }

    #[test]
    fn a_second_frame_shows_where_the_first_one_ends() {
        let e = Effects { frame: Some(Frame::default()), over: Some(Over { frame: Some(Frame::default()), ..Over::default() }), ..Effects::default() };
        let out = done(&e, photo(900, 600));
        let outer = e.top().unwrap().own_margins(964, 664)[0];
        // biała ramka na białej: na granicy leży cień
        let dark = (outer - 8..outer + 2).map(|x| out.get_pixel(x, 300).0[0]).min().unwrap();
        assert!(dark < 225 && out.get_pixel(4, 300).0[0] > 235, "{dark}");
    }

    #[test]
    fn a_torn_print_shows_the_card_under_it() {
        // odbitka i kartka mają różne kolory, więc widać, co wychodzi spod wykruszonego brzegu
        let print = Frame { kind: FrameKind::Instant, ..Frame::default() };
        let card = Frame { color: FrameColor::Black, width: 0.8, ..Frame::default() };
        for seed in 0..4 {
            let first = Effects { seed, chips: Some(Chips::default()), frame: Some(print), ..Effects::default() };
            let e = Effects { over: Some(Over { frame: Some(card), ..Over::default() }), ..first };
            let (out, (w, h)) = (done(&e, photo(900, 600)), first.first_size((900, 600)));
            let [x0, y0, ..] = e.top().unwrap().own_margins(w, h);
            let dark = |x: u32, y: u32| out.get_pixel(x0 + x, y0 + y).0.iter().all(|v| *v < 60);
            // zaokrąglone rogi i większość samego brzegu to już kartka, a kawałek dalej jest papier odbitki
            assert!([(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)].into_iter().all(|(x, y)| dark(x, y)), "{seed}: rogi");
            assert!((0..w).filter(|x| dark(*x, 0)).count() as u32 > w * 9 / 10, "{seed}: brzeg");
            assert!((0..w).filter(|x| !dark(*x, 14)).count() as u32 > w * 8 / 10, "{seed}: papier");
            assert!(!e.has_holes() && first.has_holes());
        }
    }

    #[test]
    fn a_print_lies_on_a_card_with_its_own_flaws() {
        let base = Effects { seed: 5, frame: Some(Frame { kind: FrameKind::Instant, ..Frame::default() }), ..Effects::default() };
        let on = |b: Back| Effects { back: Some(b), ..base };
        let src = || photo(900, 600);
        for kind in [BackKind::Cream, BackKind::White, BackKind::Plain, BackKind::Pulp, BackKind::Notebook, BackKind::Cardboard, BackKind::Album] {
            for (shape, ratio) in [(BackShape::Photo, 0.0), (BackShape::Square, 1.0), (BackShape::Portrait, 0.8)] {
                let e = on(Back { kind, shape, turn: 5.0, ..Back::default() });
                let out = done(&e, src());
                let (w, h) = out.dimensions();
                assert_eq!((w, h), e.size(900, 600));
                // plik nie rośnie, a proporcje są takie, jakie wybrano
                let plain = base.size(900, 600);
                assert_eq!(w.max(h), plain.0.max(plain.1));
                let want = if ratio == 0.0 { plain.0 as f32 / plain.1 as f32 } else { ratio };
                assert!((w as f32 / h as f32 - want).abs() < 0.01 && (e.shape(1.5) - want).abs() < 0.02, "{kind:?} {shape:?}");
                // w środku jest zdjęcie, a w rogu sama kartka
                let [x, y, pw, ph] = e.place(900, 600, [0, 0, 900, 600]);
                let (mid, corner) = (out.get_pixel(x + pw / 2, y + ph / 2).0, out.get_pixel(3, 3).0);
                assert!((i32::from(mid[2]) - 90).abs() < 4 && corner != mid, "{mid:?} {corner:?}");
            }
        }
        // własny obrazek wypełnia kartkę, a gdy go nie ma, zostaje biała
        let own = on(Back { kind: BackKind::Own, own: 7, shape: BackShape::Square, ..Back::default() });
        let wide = RgbImage::from_fn(90, 30, |x, _| image::Rgb([if (30..60).contains(&x) { 200 } else { 0 }, 20, 20]));
        let (with, without) = (own.finish(src(), 1.0, Some(&wide)), own.finish(src(), 1.0, None));
        assert!((190..=205).contains(&with.get_pixel(20, 20).0[0]) && with.get_pixel(20, 20).0[1] < 30 && without.get_pixel(20, 20).0[1] > 200);
        assert_eq!((own.card(), base.card(), with.dimensions()), (Some(7), None, own.size(900, 600)));
        assert!(own.valid() && !on(Back { kind: BackKind::Own, ..Back::default() }).valid() && !on(Back { own: 7, ..Back::default() }).valid());
        // wady kartki nie ruszają zdjęcia, a jego efekty kartki
        let (clean, worn) = (on(Back::default()), on(Back { old: Some(Paper { yellow: 1.0, ..Paper::default() }), ..Back::default() }));
        let (a, b) = (done(&clean, src()), done(&worn, src()));
        let [x, y, w, h] = clean.place(900, 600, [0, 0, 900, 600]);
        let cut = |i: &RgbImage| image::imageops::crop_imm(i, x + 2, y + 2, w - 4, h - 4).to_image();
        assert!(cut(&a) == cut(&b) && a.get_pixel(2, 2) != b.get_pixel(2, 2));
        let grain = done(&Effects { grain: Some(Grain::default()), ..clean }, src());
        assert!(grain.get_pixel(2, 2) == a.get_pixel(2, 2) && cut(&grain) != cut(&a));
        // pożółkłe brzegi: środek strony bez zmian, brzeg ciemniejszy i cieplejszy, a jeden bok, od grzbietu, jaśniejszy
        let page = |rim: f32| {
            let old = Some(Paper { yellow: 0.0, texture: 0.0, wear: 0.0, rim, layout: 0, ..Paper::default() });
            let e = Effects { seed: 3, page: Some(Page { kind: BackKind::White, old, ..Page::default() }), ..Effects::default() };
            assert!(e.valid() == (rim <= 1.0));
            done(&e, RgbImage::from_pixel(600, 900, image::Rgb([255; 3])))
        };
        let (new, aged) = (page(0.0), page(0.8));
        page(1.2);
        let mean = |i: &RgbImage, x: u32| (0..3).map(|c| (400..500).map(|y| f32::from(i.get_pixel(x, y)[c])).sum::<f32>() / 100.0).collect::<Vec<_>>();
        assert!((0..3).all(|c| (mean(&new, 300)[c] - mean(&aged, 300)[c]).abs() < 4.0));
        let lost = [4, 595].map(|x| (0..3).map(|c| mean(&new, x)[c] - mean(&aged, x)[c]).collect::<Vec<_>>());
        assert!(lost.iter().all(|l| l[0] > 5.0 && l[0] < l[1] && l[1] < l[2]), "{lost:?}");
        assert!((lost[0][2] / lost[1][2]).ln().abs() > 0.3, "{lost:?}");
        // cień jest pod odbitką, a z zerem znika
        let flat = done(&on(Back { shade: 0.0, ..Back::default() }), src());
        assert!(a.pixels().map(|p| u64::from(p[0])).sum::<u64>() < flat.pixels().map(|p| u64::from(p[0])).sum::<u64>());
        // plik na stronę ma dziury tylko bez tła
        assert!(base.has_holes() && !clean.has_holes() && clean.finish_clear(&src()).pixels().all(|p| p.0[3] == 255));
        // ramka na wierzchu zasłania dziury, a samo ziarno na wierzchu nie
        let top = |o: Over| Effects { over: Some(o), ..base };
        let (closed, open) = (top(Over { frame: Some(Frame::default()), ..Over::default() }), top(Over { grain: Some(Grain::default()), ..Over::default() }));
        assert!(!closed.has_holes() && open.has_holes());
        assert!(closed.finish_clear(&src()).pixels().all(|p| p.0[3] == 255) && open.finish_clear(&src()).get_pixel(0, 0).0[3] == 0);
    }

    #[test]
    fn grey_photo_stays_grey_with_grain() {
        let e = Effects { grain: Some(Grain { kind: GrainKind::Colour, ..Grain::default() }), ..Effects::default() };
        assert!(done(&e, RgbImage::from_pixel(200, 100, image::Rgb([120; 3]))).pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
    }

    #[test]
    fn folds_can_run_along_the_edges() {
        let img = || RgbImage::from_pixel(900, 600, image::Rgb([70, 110, 140]));
        let see = |seed, kind, layout| {
            let p = Paper { kind, yellow: 0.0, texture: 0.0, wear: 1.0, rim: 0.0, layout };
            done(&Effects { seed, paper: Some(p), ..Effects::default() }, img())
        };
        let calm = |i: &RgbImage| image::imageops::crop_imm(i, 90, 90, 720, 420).to_image().pixels().all(|p| p.0 == [70, 110, 140]);
        for seed in 0..8 {
            let (edges, middle, both) = (see(seed, FoldKind::Edges, 0), see(seed, FoldKind::Middle, 0), see(seed, FoldKind::Both, 0));
            // środek zdjęcia zostaje nietknięty, a zagięcie odchodzi od brzegu dalej niż samo przetarcie
            assert!(calm(&edges) && !calm(&middle) && !calm(&both), "{seed}");
            let deep = |x: u32, y: u32| x.min(899 - x).min(y).min(599 - y);
            let reach = edges.enumerate_pixels().filter(|(.., p)| p.0 != [70, 110, 140]).map(|(x, y, _)| deep(x, y)).max().unwrap();
            assert!((25..90).contains(&reach), "{seed}: {reach}");
            assert_ne!(edges, see(seed, FoldKind::Edges, 1));
        }
    }
    #[test]
    fn a_print_can_be_folded_in_half_and_in_four() {
        for (w, h) in [(900, 600), (600, 900)] {
            let see = |kind| {
                let p = Paper { kind, yellow: 0.0, texture: 0.0, wear: 0.4, rim: 0.0, layout: 0 };
                done(&Effects { seed: 4, paper: Some(p), ..Effects::default() }, RgbImage::from_pixel(w, h, image::Rgb([70, 110, 140])))
            };
            let hit = |i: &RgbImage, x: u32, y: u32| image::imageops::crop_imm(i, x - 9, y - 9, 18, 18).to_image().pixels().any(|p| p.0[0].abs_diff(70) > 6);
            let (half, four) = (see(FoldKind::Half), see(FoldKind::Quarter));
            // na pół składa się dłuższy bok, a na cztery oba
            for at in [0.25, 0.75] {
                let (across, along) = if w > h {
                    ((w / 2, (h as f32 * at) as u32), ((w as f32 * at) as u32, h / 2))
                } else {
                    (((w as f32 * at) as u32, h / 2), (w / 2, (h as f32 * at) as u32))
                };
                assert!(hit(&half, across.0, across.1) && !hit(&half, along.0, along.1), "{w} {at}");
                assert!(hit(&four, across.0, across.1) && hit(&four, along.0, along.1), "{w} {at}");
            }
            assert!(!hit(&four, w / 4, h / 4) && !hit(&four, w * 3 / 4, h / 4));
        }
    }

    #[test]
    fn a_print_is_a_part_of_its_page() {
        let photo = |v| RgbImage::from_pixel(600, 400, image::Rgb([v; 3]));
        let page = Page { kind: BackKind::Pulp, size: 0.6, ..Page::default() };
        let e = Effects { seed: 5, page: Some(page), ..Effects::default() };
        let [x, y, w, h] = e.place(600, 400, [0, 0, 600, 400]);
        // farba rozlewa się najwyżej o kilka punktów, a dalej nic się nie zmienia, więc strona nie ma cienia
        let inside = |i: u32, j: u32| i + 4 > x && i < x + w + 4 && j + 4 > y && j < y + h + 4;
        let (black, white) = (done(&e, photo(0)), done(&e, photo(255)));
        assert_eq!(black.dimensions(), (600, 400));
        assert!(black.enumerate_pixels().zip(white.pixels()).all(|((i, j, a), b)| inside(i, j) || a == b));
        // białe miejsca zdjęcia to goły papier, a czarne nie są zupełnie czarne
        let mid = |i: &RgbImage| i.get_pixel(x + w / 2, y + h / 2).0;
        assert!(mid(&white)[2] < 240 && mid(&black)[0] > 8 && mid(&black)[0] < 60, "{:?} {:?}", mid(&white), mid(&black));
        assert!(
            white.enumerate_pixels().filter(|(i, j, _)| (x + 5..x + w - 5).contains(i) && (y + 5..y + h - 5).contains(j)).any(|(.., p)| p.0 != mid(&white))
        );
        // brzeg nadruku jest nierówny i miękki, a papier widać w zdjęciu, na drzewnym mocniej niż na kredowym
        let print = |kind| done(&Effects { page: Some(Page { kind, ..page }), ..e }, photo(60));
        let spread = |img: &RgbImage| {
            let v: Vec<f32> = (0..200).map(|i| f32::from(img.get_pixel(x + w / 4 + i % 100, y + h / 2 + i / 100 * 9).0[1])).collect();
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            v.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / v.len() as f32
        };
        let (pulp, white) = (print(BackKind::Pulp), print(BackKind::White));
        assert!(spread(&pulp) > 2.0 * spread(&white) && spread(&white) > 0.0, "{} {}", spread(&pulp), spread(&white));
        let edge: std::collections::BTreeSet<u8> = (y + 20..y + h - 20).map(|j| pulp.get_pixel(x, j).0[1]).collect();
        assert!(edge.len() > 12, "{edge:?}");
        // z ramką to odbitka, która leży na papierze: nic przez nią nie prześwituje, a pod nią jest cień
        let framed = Effects { frame: Some(Frame::default()), ..e };
        let (lies, [l, t, fw, fh]) = (done(&framed, photo(255)), framed.place(600, 400, [0, 0, 600, 400]));
        assert!(lies.get_pixel(l + fw / 2, t + fh / 2).0[2] > 250);
        // tuż pod dolnym brzegiem ramki papier jest ciemniejszy niż dalej
        let low = |down: u32| (l + 40..l + fw - 40).map(|i| u32::from(lies.get_pixel(i, down).0[0])).sum::<u32>();
        let foot = (t + fh..398).max_by_key(|j| low(*j).abs_diff(low(*j + 1))).unwrap();
        assert!((foot..foot + 4).map(low).min().unwrap() + 20 * (fw - 80) < low(396), "{foot}");
        // cała strona może leżeć na tle i dopiero ona rzuca cień
        let both = Effects { back: Some(Back { kind: BackKind::Cardboard, shape: BackShape::Square, turn: 3.0, size: 0.7, ..Back::default() }), ..e };
        assert!(both.valid() && both.laid() && !both.has_holes());
        assert_eq!((done(&both, photo(90)).dimensions(), both.size(600, 400)), ((600, 600), (600, 600)));
        let [_, _, pw, ph] = both.place(600, 400, [0, 0, 600, 400]);
        assert!(pw < w && ph < h);
        let flat = Effects { back: both.back.map(|b| Back { shade: 0.0, ..b }), ..both };
        let sum = |i: RgbImage| i.pixels().map(|p| u64::from(p.0[0])).sum::<u64>();
        assert!(sum(done(&both, photo(90))) < sum(done(&flat, photo(90))));
        for kind in [BackKind::Notebook, BackKind::Cardboard, BackKind::Album, BackKind::Own] {
            assert!(!Effects { page: Some(Page { kind, ..page }), ..e }.valid(), "{kind:?}");
        }
        assert_eq!(serde_json::from_str::<Effects>(&serde_json::to_string(&both).unwrap()).unwrap(), both);
    }
}
