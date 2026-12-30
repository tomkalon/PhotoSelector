//! Kolor zdjęcia: gotowe style, wczytane pliki LUT i kilka suwaków.
//!
//! Wszystko, co zależy tylko od koloru punktu, składamy raz w jedną tablicę 3D. Potem każdy punkt zdjęcia to
//! jedno odczytanie z tablicy, więc liczba włączonych poprawek nie wpływa na szybkość.
use crate::analyze::shrink_rgb;
use crate::light::{encoded, linear, luma, step};
use crate::shelf::Shelf;
use crate::store;
use image::RgbImage;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Style wbudowane, w kolejności na pasku. Pusty napis to zdjęcie bez stylu.
pub const STYLES: [&str; 16] =
    ["warm", "retro", "film", "negative", "portrait", "bold", "forest", "meadow", "golden", "rust", "noon", "cool", "faded", "mono", "plain", "silver"];
/// Style do RAW-ów, na osobnej liście: RAW jest bardziej szary niż JPG, więc potrzebuje innych liczb.
pub const RAWS: [&str; 7] = ["raw:asphalt", "raw:plaster", "raw:dew", "raw:trail", "raw:honey", "raw:keepsake", "raw:graphite"];
/// Czy to styl wbudowany.
pub fn built_in(style: &str) -> bool {
    STYLES.contains(&style) || RAWS.contains(&style)
}
/// Początek nazwy stylu z pliku wczytanego przez użytkownika.
pub const OWN: &str = "lut:";
/// Tyle kroków w każdą stronę mają przesunięcia czerwieni i błękitu.
pub const SHIFT: f32 = 9.0;
/// O tyle EV zmienia swój kanał jeden krok.
const STEP: f32 = 0.045;

/// Siła stylu od 0 do 1, czerwień i błękit w krokach od −9 do 9, reszta od −1 do 1. Same zera bez stylu nie zmieniają ani jednego piksela.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Color {
    pub style: String,
    pub power: f32,
    /// Drugi styl. Pusty napis to jeden styl, a wtedy dwa następne pola nic nie znaczą.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub second: String,
    /// Oba style zmieszane ze sobą. Bez tego drugi nakłada się na zdjęcie zmienione już przez pierwszy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mix: bool,
    /// Siła drugiego stylu, a w mieszance jego udział. Siłą całej mieszanki jest `power`.
    #[serde(skip_serializing_if = "whole")]
    pub share: f32,
    /// Trzeci i następne style, każdy na zdjęcie zmienione już przez poprzednie.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Layer>,
    /// Chłodniej albo cieplej.
    pub warm: f32,
    /// Bardziej zielono albo bardziej różowo.
    pub tint: f32,
    /// Przesunięcie balansu bieli jak w aparatach Fuji: czerwień albo cyjan.
    pub red: f32,
    /// To samo dla drugiej osi: błękit albo żółty.
    pub blue: f32,
    pub contrast: f32,
    pub saturation: f32,
    /// Wyrazistość szczegółów średniej wielkości. Na minusie zdjęcie robi się miękkie.
    pub clarity: f32,
    /// Ciemniejsze rogi, a na minusie jaśniejsze.
    pub vignette: f32,
}

/// Następny styl i jego siła.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub style: String,
    pub power: f32,
}
/// Najwięcej stylów naraz. Przy większej liczbie kolory i tak się już tylko rozjeżdżają.
pub const STACK: usize = 5;

#[allow(clippy::trivially_copy_pass_by_ref)] // tak woła to serde
fn whole(v: &f32) -> bool {
    *v == 1.0
}

impl Default for Color {
    fn default() -> Self {
        Self {
            style: String::new(),
            power: 1.0,
            second: String::new(),
            mix: false,
            share: 1.0,
            more: Vec::new(),
            warm: 0.0,
            tint: 0.0,
            red: 0.0,
            blue: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            clarity: 0.0,
            vignette: 0.0,
        }
    }
}

impl Color {
    pub fn valid(&self) -> bool {
        [self.power, self.share].iter().all(|v| (0.0..=1.0).contains(v))
            && self.more.len() <= STACK - 2
            && (self.more.is_empty() || !self.second.is_empty())
            && self.more.iter().all(|l| !l.style.is_empty() && (0.0..=1.0).contains(&l.power))
            && [self.red, self.blue].iter().all(|v| v.abs() <= SHIFT)
            && [self.warm, self.tint, self.contrast, self.saturation, self.clarity, self.vignette].iter().all(|v| v.abs() <= 1.0)
    }

    /// Wszystkie style po kolei, zawsze najpierw pierwszy i drugi, choćby puste.
    pub fn styles(&self) -> impl Iterator<Item = &String> {
        [&self.style, &self.second].into_iter().chain(self.more.iter().map(|l| &l.style))
    }
    pub fn styles_mut(&mut self) -> impl Iterator<Item = &mut String> {
        [&mut self.style, &mut self.second].into_iter().chain(self.more.iter_mut().map(|l| &mut l.style))
    }

    /// Kolor punktu po wszystkich stylach.
    fn styled(&self, c: [f32; 3], luts: Option<&Cubes>) -> [f32; 3] {
        let one = |id: &str, lut: Option<&Arc<Cube>>, c| lut.map_or_else(|| style(id, c), |l| l.at(c));
        let own = |n: usize| luts.and_then(|l| l.0.get(n)).and_then(Option::as_ref);
        let (first, second) = (own(0), own(1));
        let between = |a: [f32; 3], b: [f32; 3], k: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        let s = one(&self.style, first, c);
        let two = if self.second.is_empty() {
            between(c, s, self.power)
        } else if self.mix {
            between(c, between(s, one(&self.second, second, c), self.share), self.power)
        } else {
            // tak samo jak drugi styl na zdjęciu zapisanym z pierwszym
            let c = between(c, s, self.power).map(|v| v.clamp(0.0, 1.0));
            between(c, one(&self.second, second, c), self.share)
        };
        self.more.iter().enumerate().fold(two, |c, (n, l)| {
            let c = c.map(|v| v.clamp(0.0, 1.0));
            between(c, one(&l.style, own(n + 2), c), l.power)
        })
    }

    /// Składa ustawienia w coś, co da się szybko nałożyć na zdjęcie. `luts` to pliki wskazane w stylach.
    pub fn grade(&self, luts: Option<&Cubes>) -> Grade {
        let (first, second) = (!self.style.is_empty(), !self.second.is_empty());
        let styled = (first || second && self.mix) && self.power > 0.0 || second && !self.mix && self.share > 0.0 || self.more.iter().any(|l| l.power > 0.0);
        let toned = [self.warm, self.tint, self.red, self.blue].iter().any(|v| *v != 0.0);
        let plain = !toned && [self.contrast, self.saturation].iter().all(|v| *v == 0.0);
        let cube = (styled || !plain).then(|| {
            Baked::new(|c| {
                let mut c = c;
                if toned {
                    c = balance(c, self);
                }
                if self.contrast != 0.0 {
                    c = c.map(|v| curve(v, self.contrast));
                }
                if styled {
                    c = self.styled(c, luts);
                }
                saturated(c, self.saturation)
            })
        });
        Grade { cube, clarity: self.clarity, vignette: self.vignette }
    }
}

/// Kolor gotowy do nałożenia.
#[derive(Default)]
pub struct Grade {
    pub(crate) cube: Option<Baked>,
    pub(crate) clarity: f32,
    pub(crate) vignette: f32,
}

impl Grade {
    pub(crate) fn is_none(&self) -> bool {
        self.cube.is_none() && self.clarity == 0.0 && self.vignette == 0.0
    }
}

/// Wzmocnienie światła, przy którym czerń zostaje czernią, a biel bielą.
fn soft(x: f32, g: f32) -> f32 {
    x * g / (1.0 + (g.powi(4) - 1.0) * x.powi(4)).sqrt().sqrt()
}
/// Mnoży światło kanałów o podane EV.
fn gains(c: [f32; 3], ev: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| encoded(soft(linear(c[i]), ev[i].exp2())))
}
/// Barwa światła. Szary punkt o średniej jasności zachowuje jasność.
fn balance(c: [f32; 3], &Color { warm, tint, red, blue, .. }: &Color) -> [f32; 3] {
    let ev = [0.35 * warm + 0.22 * tint + STEP * red, -0.42 * tint, -0.45 * warm + 0.22 * tint + STEP * blue];
    let y = (0.2126 * ev[0].exp2() + 0.7152 * ev[1].exp2() + 0.0722 * ev[2].exp2()).log2();
    gains(c, ev.map(|v| v - y))
}
/// Kontrast wokół tonów trochę ciemniejszych od połowy. Końce skali się nie ruszają i nic się nie obcina.
pub(crate) fn curve(v: f32, c: f32) -> f32 {
    v + 1.5 * c * v * (1.0 - v) * (v - 0.45)
}
fn saturated(c: [f32; 3], s: f32) -> [f32; 3] {
    if s == 0.0 {
        return c;
    }
    let mut x = c.map(linear);
    saturate(&mut x, s);
    x.map(encoded)
}

/// Nasycenie bez zmiany jasności. Kolory już mocne zmienia słabiej i żaden kanał nie wychodzi poza zakres.
fn saturate(c: &mut [f32; 3], s: f32) {
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let (top, low) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    if top - low < 1e-5 {
        return;
    }
    let k = if s < 0.0 {
        1.0 + s
    } else {
        // największe wzmocnienie, przy którym kolor jeszcze się mieści
        let most = ((1.0 - y) / (top - y)).min(y / (y - low)).max(1.0);
        let room = 1.0 - 1.0 / most;
        1.0 + s * room * (0.6 + 0.4 * room)
    };
    *c = c.map(|v| y + (v - y) * k);
}

/// Styl wbudowany. Nieznana nazwa niczego nie zmienia.
fn style(id: &str, c: [f32; 3]) -> [f32; 3] {
    // `black` i `white`: na co zamienia się czerń i biel, każdy kanał osobno
    let print = |c: [f32; 3], black: [f32; 3], white: [f32; 3]| std::array::from_fn(|i| black[i] + c[i] * (white[i] - black[i]));
    match id {
        "warm" => print(saturated(gains(c, [0.2, 0.02, -0.4]), 0.12), [0.012, 0.004, 0.0], [1.0, 0.985, 0.93]),
        "film" => {
            // chłodniejsze cienie i cieplejsze światła, jak na odbitce
            let k = step(0.15, 0.75, luma3(c)) * 2.0 - 1.0;
            let c = gains(c.map(|v| curve(v, 0.3)), [0.09 * k, 0.01 * k, -0.13 * k]);
            print(saturated(c, -0.22), [0.035, 0.036, 0.05], [0.99, 0.972, 0.935])
        }
        "negative" => {
            // amatorski negatyw z lat 90.: twardy, z przygaszonym kolorem, a barwa zależy od jasności
            let leaf = (c[1] - c[2]).max(0.0) * step(0.82, 1.06, (c[1] + 0.02) / (c[0] + 0.02));
            let (sky, brick) = ((c[2] - c[0]).max(0.0), (c[0] - c[1]).max(0.0) * step(0.0, 0.12, c[0] - c[2]));
            // zieleń jest ciemna i szmaragdowa, bo znika z niej czerwień, a cegła i skóra idą lekko w róż
            let c = [c[0] - 0.62 * leaf - 0.05 * sky + 0.04 * brick, c[1] - 0.06 * leaf - 0.06 * brick, c[2] + 0.36 * leaf - 0.05 * sky + 0.1 * brick];
            let c = c.map(|v| curve(v.clamp(0.0, 1.0), 0.55));
            let y = luma3(c);
            let (dark, light) = (1.0 - step(0.0, 0.5, y), step(0.35, 0.85, y));
            let c = gains(c, [0.05 * light - 0.14 * dark, 0.04 * dark - 0.02 * light, 0.03 * dark + 0.01 * light]);
            print(saturated(c, -0.1), [0.026, 0.034, 0.034], [0.988, 0.98, 0.972])
        }
        "faded" => print(saturated(c.map(|v| curve(v, -0.35)), -0.45), [0.125, 0.115, 0.135], [0.965, 0.95, 0.93]),
        "cool" => print(saturated(gains(c, [-0.34, 0.0, 0.34]), -0.12), [0.0, 0.006, 0.016], [0.965, 0.985, 1.0]),
        "bold" => saturated(c.map(|v| curve(v, 0.65)), 0.55),
        "mono" => {
            // więcej czerwieni niż widzi oko: skóra jest jaśniejsza i gładsza
            let x = c.map(linear);
            [curve(encoded(0.34 * x[0] + 0.56 * x[1] + 0.1 * x[2]), 0.4); 3]
        }
        // jasność taka, jaką widzi oko, bez żadnych dodatków
        "plain" => [encoded(luma3(c.map(linear))); 3],
        "silver" => {
            // klisza słabiej widzi czerwień: usta i cegła są ciemniejsze, czerń głęboka, a światła miękko gasną
            let x = c.map(linear);
            let v = curve(encoded(0.12 * x[0] + 0.72 * x[1] + 0.16 * x[2]), 0.95);
            [v * (1.0 - 0.045 * step(0.6, 1.0, v)); 3]
        }
        "retro" => {
            // bursztynowe światła, brązowe cienie, a zieleń w stronę oliwki
            let g = (c[1] - c[0].max(c[2])).max(0.0) * 0.7;
            let c = [c[0] + g, c[1] - 0.35 * g, c[2] - 0.3 * g].map(|v| curve(v, 0.14));
            print(saturated(gains(c, [0.17, 0.0, -0.34]), -0.13), [0.082, 0.056, 0.05], [1.0, 0.962, 0.868])
        }
        "portrait" => {
            // skóra jaśniejsza, równiejsza i mniej czerwona, a reszta spokojniejsza, żeby nie odciągała wzroku
            let (low, y) = (c[0].min(c[1]).min(c[2]), luma3(c));
            let top = c[0].max(c[1]).max(c[2]);
            let ch = (top - low) / top.max(0.02);
            let hue = (c[1] - c[2]) / (c[0] - c[1].min(c[2])).max(0.02);
            let band = |a: f32, b: f32, v: f32| step(a, b, v);
            let skin = band(0.0, 0.06, c[0] - c[1])
                * band(-0.05, 0.12, hue)
                * (1.0 - band(0.75, 1.0, hue))
                * band(0.08, 0.2, ch)
                * (1.0 - band(0.62, 0.85, ch))
                * band(0.12, 0.32, y);
            let rest = saturated(c.map(|v| curve(v, 0.12)), -0.2);
            let mut s = gains(c.map(|v| curve(v, -0.06)), [0.1, 0.17, 0.12]);
            let y = luma3(s);
            s = s.map(|v| y + (v - y) * 0.9);
            s[1] += 0.175 * (0.36 - hue).max(0.0) * (s[0] - s[1]);
            print(std::array::from_fn(|i| rest[i] + (s[i] - rest[i]) * skin), [0.022, 0.021, 0.027], [1.0, 0.988, 0.968])
        }
        _ => crate::looks::at(id, c).unwrap_or(c),
    }
}
fn luma3(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Zabarwienie światła w EV: czerwieni nad niebieskim i purpury nad zielenią. `None`, gdy nie ma czego zmierzyć.
pub(crate) fn cast(small: &RgbImage) -> Option<[f32; 2]> {
    let (mut sum, mut warm, mut pink) = (0.0f32, 0.0f32, 0.0f32);
    for p in small.pixels() {
        let (top, low) = (p.0.iter().max().copied().unwrap_or(0), p.0.iter().min().copied().unwrap_or(0));
        // o barwie światła mówią miejsca prawie szare, a nie trawa ani ubrania
        let w = 1.0 - f32::from(top - low) / f32::from(top.max(1)) / 0.35;
        if w > 0.0 && (0.15..0.92).contains(&luma(&p.0)) {
            let [r, g, b] = p.0.map(|v| linear(f32::from(v.max(1)) / 255.0).log2());
            sum += w;
            warm += w * (r - b);
            pink += w * ((r + b) / 2.0 - g);
        }
    }
    (sum > 0.03 * small.pixels().len() as f32).then(|| [warm / sum.max(1.0), pink / sum.max(1.0)])
}

/// Barwa i kontrast, których brakuje zdjęciu. Lekkie zabarwienie bywa zamierzone, więc cofa tylko wyraźne, i to nie do końca.
pub fn auto(img: &RgbImage) -> Color {
    if img.width() == 0 || img.height() == 0 {
        return Color::default();
    }
    let k = (256.0 / img.width().max(img.height()) as f32).min(1.0);
    let small = shrink_rgb(img, ((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1));
    let [warm, pink] = cast(&small).unwrap_or_default();
    let mut tones: Vec<f32> = small.pixels().map(|p| luma(&p.0)).collect();
    let undo = |cast: f32, ok: f32, unit: f32, most: f32| (-cast.signum() * (cast.abs() - ok).max(0.0) * 0.6 / unit).clamp(-most, most);
    let mut at = |q: f32| {
        let i = ((tones.len() - 1) as f32 * q) as usize;
        *tones.select_nth_unstable_by(i, f32::total_cmp).1
    };
    let range = at(0.98) - at(0.02);
    let round = |v: f32| if v.abs() < 0.03 { 0.0 } else { (v * 100.0).round() / 100.0 };
    Color {
        warm: round(undo(warm, 0.25, 0.8, 0.4)),
        tint: round(undo(pink, 0.12, 0.64, 0.4)),
        contrast: round((0.72 - range).clamp(0.0, 0.4)),
        ..Color::default()
    }
}

/// Punkty krzywej oraz początek i koniec jej zakresu.
type Line = (Vec<[f32; 3]>, [f32; 3], [f32; 3]);

/// Tablica kolorów z pliku `.cube` albo złożona z ustawień. Wartości są takie jak w JPG, od 0 do 1.
pub struct Cube {
    n: usize,
    /// Najszybciej zmienia się czerwony, potem zielony.
    table: Vec<[f32; 3]>,
    from: [f32; 3],
    /// Odwrotność długości zakresu.
    unit: [f32; 3],
    /// Krzywa każdego kanału, nakładana przed tablicą, i jej zakres.
    first: Option<Line>,
}

/// Kolor między punktami tablicy o boku `n`, dla położenia `p` od 0 do `n - 1`.
#[inline(always)]
fn mix<const C: usize>(table: &[[f32; C]], n: usize, p: [f32; 3]) -> [f32; C] {
    let k = p.map(|p| (p as usize).min(n - 2));
    let [r, g, b]: [f32; 3] = std::array::from_fn(|i| p[i] - k[i] as f32);
    let base = k[0] + n * (k[1] + n * k[2]);
    // kolejność osi od największej reszty do najmniejszej, bez rozgałęzień, których procesor nie umie przewidzieć
    let (rg, gb, rb) = (r >= g, g >= b, r >= b);
    let one = |x: bool, size: usize| usize::from(x) * size;
    let first = one(rg & rb, 1) + one(!rg & gb, n) + one(!(rg & rb) & !(!rg & gb), n * n);
    let last = one(!rg & !rb, 1) + one(rg & !gb, n) + one(!(!rg & !rb) & !(rg & !gb), n * n);
    let (top, low) = (r.max(g).max(b), r.min(g).min(b));
    let mid = r + g + b - top - low;
    let all = 1 + n + n * n;
    // to się dzieje miliony razy na zdjęcie, więc cztery punkty bierzemy jednym zakresem
    let cell = &table[base..=base + all];
    let (p0, p1, p2, p3) = (&cell[0], &cell[first], &cell[all - last], &cell[all]);
    std::array::from_fn(|i| p0[i] * (1.0 - top) + p1[i] * (top - mid) + p2[i] * (mid - low) + p3[i] * low)
}

/// Wszystkie ustawienia koloru w jednej tablicy. Wartości są od razu w poziomach JPG, a czwarta liczba
/// tylko wyrównuje do rozmiaru, który procesor liczy naraz.
pub(crate) struct Baked(Vec<[f32; 4]>);

impl Baked {
    /// Tyle wynosi położenie w tablicy dla pełnej jasności kanału.
    pub(crate) const TOP: f32 = (SIDE - 1) as f32;

    fn new(f: impl Fn([f32; 3]) -> [f32; 3] + Sync) -> Self {
        let at = |i: usize| i as f32 / Self::TOP;
        Self(
            (0..SIDE * SIDE)
                .into_par_iter()
                .flat_map_iter(|i| {
                    let f = &f;
                    (0..SIDE).map(move |r| {
                        let [r, g, b] = f([at(r), at(i % SIDE), at(i / SIDE)]).map(|v| v.clamp(0.0, 1.0) * 255.0);
                        [r, g, b, 0.0]
                    })
                })
                .collect(),
        )
    }

    /// Poziomy JPG dla jasności kanałów od 0 do `TOP`.
    #[inline(always)]
    pub(crate) fn at(&self, p: [f32; 3]) -> [u8; 3] {
        let [r, g, b, _] = mix(&self.0, SIDE, p);
        [r, g, b].map(|v| (v + 0.5) as u8)
    }
}

/// Najwięcej punktów na bok w pliku. Programy zapisują 17, 33 albo 65.
const MOST: usize = 65;
/// Bok własnej tablicy: tyle, żeby błąd był mniejszy niż jeden poziom JPG.
const SIDE: usize = 49;

impl Cube {
    /// Kolor z tablicy. Między punktami liczy po czworościanach, więc szarość zostaje szarością.
    pub(crate) fn at(&self, mut c: [f32; 3]) -> [f32; 3] {
        if let Some((line, from, to)) = &self.first {
            let last = line.len() - 1;
            c = std::array::from_fn(|i| {
                let p = ((c[i] - from[i]) / (to[i] - from[i])).clamp(0.0, 1.0) * last as f32;
                let k = (p as usize).min(last - 1);
                line[k][i] + (line[k + 1][i] - line[k][i]) * (p - k as f32)
            });
            if self.table.is_empty() {
                return c;
            }
        }
        let n = self.n;
        let side = (n - 1) as f32;
        let p: [f32; 3] = std::array::from_fn(|i| ((c[i] - self.from[i]) * self.unit[i]).clamp(0.0, 1.0) * side);
        mix(&self.table, n, p)
    }

    /// Czyta tekst pliku `.cube` (Adobe i DaVinci Resolve).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut size: [Option<usize>; 2] = [None, None];
        let (mut from, mut to) = ([0.0f32; 3], [1.0f32; 3]);
        // DaVinci podaje osobny zakres dla krzywej i dla tablicy
        let mut range: [Option<([f32; 3], [f32; 3])>; 2] = [None, None];
        let mut rows: Vec<[f32; 3]> = Vec::new();
        let numbers = |s: &str| -> Option<Vec<f32>> { s.split_whitespace().map(|v| v.parse::<f32>().ok().filter(|v| v.is_finite())).collect() };
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            let bad = || format!("Błąd w pliku LUT, wiersz {}.", i + 1);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if !line.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let v = numbers(line).ok_or_else(bad)?;
                rows.push(v.try_into().map_err(|_| bad())?);
                if rows.len() > MOST.pow(3) + 65_536 {
                    return Err("Ten plik LUT jest za duży.".into());
                }
                continue;
            }
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let three = || numbers(rest).and_then(|v| <[f32; 3]>::try_from(v).ok()).ok_or_else(bad);
            let two = || numbers(rest).and_then(|v| <[f32; 2]>::try_from(v).ok()).map(|[a, b]| ([a; 3], [b; 3])).ok_or_else(bad);
            match word {
                "LUT_1D_SIZE" => size[0] = Some(rest.trim().parse().ok().filter(|n| (2..=65_536).contains(n)).ok_or_else(bad)?),
                "LUT_3D_SIZE" => {
                    let n = rest.trim().parse().ok().filter(|n| *n >= 2).ok_or_else(bad)?;
                    if n > MOST {
                        return Err(format!("Ten plik LUT jest za duży: ma bok {n}, a program obsługuje najwyżej {MOST}."));
                    }
                    size[1] = Some(n);
                }
                "DOMAIN_MIN" => from = three()?,
                "DOMAIN_MAX" => to = three()?,
                "LUT_1D_INPUT_RANGE" => range[0] = Some(two()?),
                "LUT_3D_INPUT_RANGE" => range[1] = Some(two()?),
                // tytuł i dopiski innych programów
                _ => {}
            }
        }
        if size == [None, None] {
            return Err("To nie jest plik LUT w formacie .cube.".into());
        }
        let first = size[0].unwrap_or(0);
        if rows.len() != first + size[1].map_or(0, |n| n.pow(3)) {
            return Err("Plik LUT jest niepełny albo uszkodzony.".into());
        }
        let [a, b] = range.map(|r| r.unwrap_or((from, to)));
        if [a, b].iter().any(|(from, to)| from.iter().zip(to).any(|(a, b)| b - a < 1e-6)) {
            return Err("Plik LUT ma nieprawidłowy zakres.".into());
        }
        let table = rows.split_off(first);
        Ok(Self {
            n: size[1].unwrap_or(0),
            table,
            from: b.0,
            unit: std::array::from_fn(|i| 1.0 / (b.1[i] - b.0[i])),
            first: (first > 0).then_some((rows, a.0, a.1)),
        })
    }
}

/// Wczytane pliki kolejnych stylów, tak jak w `Color::styles`. Przy stylach wbudowanych puste.
#[derive(Clone, Default)]
pub struct Cubes(pub Vec<Option<Arc<Cube>>>);

/// Największy plik, który warto w ogóle czytać.
const FILE: u64 = 24_000_000;

/// Pliki LUT wczytane przez użytkownika.
pub struct Luts {
    shelf: Shelf,
    read: Mutex<HashMap<String, Arc<Cube>>>,
}

pub(crate) const EXT: &str = "cube";

fn text(path: &Path) -> Result<String, String> {
    let e = |e: std::io::Error| format!("Nie udało się odczytać pliku LUT: {e}");
    if std::fs::metadata(path).map_err(e)?.len() > FILE {
        return Err("Ten plik LUT jest za duży.".into());
    }
    Ok(String::from_utf8_lossy(&std::fs::read(path).map_err(e)?).into_owned())
}

impl Luts {
    pub fn new(store: &store::Store) -> Self {
        Self { shelf: Shelf::new(store.luts_dir(), EXT, "stylu"), read: Mutex::default() }
    }

    /// Nazwy wczytanych plików, alfabetycznie.
    pub fn list(&self) -> Vec<String> {
        self.shelf.list()
    }

    pub fn get(&self, name: &str) -> Result<Arc<Cube>, String> {
        let path = self.shelf.path(name)?;
        if let Some(c) = crate::lock(&self.read).get(name) {
            return Ok(c.clone());
        }
        let c = Arc::new(Cube::parse(&text(&path)?)?);
        crate::lock(&self.read).insert(name.into(), c.clone());
        Ok(c)
    }

    /// Jeden styl: plik użytkownika albo `None` dla wbudowanego.
    pub fn one(&self, style: &str) -> Result<Option<Arc<Cube>>, String> {
        match style.strip_prefix(OWN) {
            Some(name) => self.get(name).map(Some),
            None if style.is_empty() || built_in(style) => Ok(None),
            None => Err("Nieznany styl".into()),
        }
    }
    /// Wszystkie style z ustawień.
    pub fn of(&self, color: &Color) -> Result<Cubes, String> {
        color.styles().map(|s| self.one(s)).collect::<Result<_, _>>().map(Cubes)
    }

    /// Sprawdza plik i kopiuje go do danych programu. Ten sam plik wczytany drugi raz nie tworzy drugiego stylu.
    pub fn add(&self, path: &Path) -> Result<String, String> {
        self.put(&path.file_stem().unwrap_or_default().to_string_lossy(), &text(path)?)
    }
    /// To samo z treści, na przykład z presetu.
    pub fn put(&self, name: &str, text: &str) -> Result<String, String> {
        Cube::parse(text)?;
        self.shelf.add(name, "LUT", text.as_bytes())
    }
    /// Treść wczytanego pliku.
    pub fn text(&self, name: &str) -> Result<String, String> {
        text(&self.shelf.path(name)?)
    }

    /// Przenosi plik stylu do Kosza Windows. Do zamknięcia programu ostatnie usunięcie da się cofnąć.
    pub fn remove(&self, name: &str) -> Result<(), String> {
        self.shelf.remove(name)?;
        crate::lock(&self.read).remove(name);
        Ok(())
    }

    /// Przywraca ostatnio usunięty styl i zwraca jego nazwę.
    pub fn undo(&self, name: &str) -> Result<String, String> {
        self.shelf.undo(name)
    }

    /// Po wczytaniu kopii danych pod starą nazwą może być inny plik.
    pub fn forget(&self) {
        crate::lock(&self.read).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{Light, develop};

    fn wheel() -> RgbImage {
        RgbImage::from_fn(256, 96, |x, y| {
            let v = x as u8;
            image::Rgb(match y / 16 {
                0 => [v; 3],
                1 => [v, v / 2, v / 3],
                2 => [v / 3, v, v / 2],
                3 => [v / 2, v / 3, v],
                4 => [255, v, v / 2],
                _ => [v, 90, 200],
            })
        })
    }
    fn done(c: &Color, lut: Option<&Cubes>) -> RgbImage {
        over(wheel(), c, lut)
    }
    fn over(mut img: RgbImage, c: &Color, lut: Option<&Cubes>) -> RgbImage {
        develop(&mut img, &Light::default(), &c.grade(lut));
        img
    }
    fn file(text: &str) -> Cubes {
        Cubes(vec![Some(Arc::new(Cube::parse(text).unwrap()))])
    }
    fn far(a: &RgbImage, b: &RgbImage) -> u8 {
        a.as_raw().iter().zip(b.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
    }
    fn gray(img: &RgbImage) -> Vec<[u8; 3]> {
        img.rows().next().unwrap().map(|p| p.0).collect()
    }
    /// Plik, który niczego nie zmienia, o podanym boku.
    fn same(n: usize) -> String {
        let at = |i: usize| i as f32 / (n - 1) as f32;
        let rows: String = (0..n.pow(3)).map(|i| format!("{} {} {}\n", at(i % n), at(i / n % n), at(i / n / n))).collect();
        format!("\u{feff}TITLE \"próba\"\r\n# opis\nLUT_3D_SIZE {n}\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n\n{rows}")
    }

    #[test]
    fn zero_changes_nothing() {
        assert_eq!(done(&Color::default(), None), wheel());
        // styl z siłą zero to też brak zmian
        assert_eq!(done(&Color { style: "mono".into(), power: 0.0, ..Color::default() }, None), wheel());
        // tablica, która nic nie zmienia, nie psuje kolorów nawet o jeden poziom
        let c = Color { style: "lut:x".into(), ..Color::default() };
        for n in [2, 17, 33] {
            assert_eq!(done(&c, Some(&file(&same(n)))), wheel(), "{n}");
        }
    }

    #[test]
    fn two_styles_go_one_on_top_of_the_other_or_mix() {
        let one = |id: &str, power: f32| Color { style: id.into(), power, ..Color::default() };
        let (film, retro) = (done(&one("film", 0.7), None), done(&one("retro", 1.0), None));
        // nałożenie to to samo co drugi styl na zapisanej kopii z pierwszym, a kolejność ma znaczenie
        let stack = Color { second: "retro".into(), share: 0.8, ..one("film", 0.7) };
        assert!(far(&done(&stack, None), &over(film.clone(), &one("retro", 0.8), None)) <= 3);
        let back = Color { second: "film".into(), power: 0.8, share: 0.7, ..one("retro", 0.8) };
        assert!(far(&done(&stack, None), &done(&back, None)) > 3);
        // mieszanka leży między stylami, a jej końce to same style
        let mix = |share: f32, power: f32| done(&Color { second: "retro".into(), mix: true, share, ..one("film", power) }, None);
        let full = done(&one("film", 1.0), None);
        assert_eq!((far(&mix(0.0, 1.0), &full), far(&mix(1.0, 1.0), &retro), mix(0.5, 0.0)), (0, 0, wheel()));
        for ((m, a), b) in mix(0.25, 1.0).as_raw().iter().zip(full.as_raw()).zip(retro.as_raw()) {
            assert!((f32::from(*m) - 0.75 * f32::from(*a) - 0.25 * f32::from(*b)).abs() <= 1.01);
        }
        // drugi styl z siłą zero niczego nie zmienia, a sam działa nawet bez pierwszego
        assert_eq!(done(&Color { second: "retro".into(), share: 0.0, ..one("film", 0.7) }, None), film);
        assert_eq!(done(&Color { second: "retro".into(), ..Color::default() }, None), retro);
        assert!(!Color { share: 1.1, ..stack.clone() }.valid());
        // plik LUT działa też jako drugi
        let own = Color { second: "lut:x".into(), ..one("film", 1.0) };
        let dark = Cubes([None].into_iter().chain(file("LUT_1D_SIZE 2\n0 0 0\n0.5 0.5 0.5\n").0).collect());
        assert!(done(&own, Some(&dark)).pixels().all(|p| p.0.iter().all(|v| *v <= 128)));
        // trzeci i następny liczą się ze zdjęcia po poprzednich, a plik LUT może być na każdym miejscu
        let layer = |style: &str, power| Layer { style: style.into(), power };
        let three = Color { more: vec![layer("faded", 0.5)], ..stack.clone() };
        assert!(three.valid() && far(&done(&three, None), &over(done(&stack, None), &one("faded", 0.5), None)) <= 3);
        assert_eq!(done(&Color { more: vec![layer("faded", 0.0)], ..stack.clone() }, None), done(&stack, None));
        let last = Color { more: vec![layer("faded", 0.5), layer("lut:x", 1.0)], ..stack.clone() };
        let dark = Cubes(vec![None, None, None, file("LUT_1D_SIZE 2\n0 0 0\n0.5 0.5 0.5\n").0[0].clone()]);
        assert!(done(&last, Some(&dark)).pixels().all(|p| p.0.iter().all(|v| *v <= 128)));
        assert_eq!(serde_json::from_str::<Color>(&serde_json::to_string(&last).unwrap()).unwrap(), last);
        let many = |n: usize| Color { more: vec![layer("faded", 0.5); n], ..stack.clone() };
        assert!(many(STACK - 2).valid() && !many(STACK - 1).valid() && !Color { more: vec![layer("", 0.5)], ..stack.clone() }.valid());
        // jeden styl zapisuje się tak jak dawniej
        let text = serde_json::to_string(&one("film", 0.7)).unwrap();
        assert!(!text.contains("second") && !text.contains("mix") && !text.contains("share") && !text.contains("more"), "{text}");
        assert_eq!(serde_json::from_str::<Color>(&serde_json::to_string(&stack).unwrap()).unwrap(), stack);
    }

    #[test]
    fn every_slider_goes_its_own_way() {
        let at = |c: Color| gray(&done(&c, None))[128].map(i32::from);
        let base = Color::default();
        let ([r, g, b], [r2, _, b2]) = (at(Color { warm: 0.5, ..base.clone() }), at(Color { warm: -0.5, ..base.clone() }));
        assert!(r > 131 && b < 124 && (g - 128).abs() < 6 && r2 < 125 && b2 > 131, "{r} {g} {b} {r2} {b2}");
        let ([r, g, b], [_, g2, _]) = (at(Color { tint: 0.5, ..base.clone() }), at(Color { tint: -0.5, ..base.clone() }));
        assert!(g < 125 && r > 129 && b > 129 && g2 > 129, "{r} {g} {b} {g2}");
        // R i B jak w Fuji: plus to czerwony i niebieski, minus to cyjan i żółty, a jeden krok ledwo widać
        let shift = |red: f32, blue: f32| at(Color { red, blue, ..base.clone() });
        let ([r, g, b], [r2, g2, b2]) = (shift(5.0, 0.0), shift(-5.0, 0.0));
        assert!(r > 134 && g < 128 && g == b && r2 < 122 && g2 > 128 && g2 == b2, "{r} {g} {b} {r2} {g2} {b2}");
        let ([r, g, b], [r2, g2, b2]) = (shift(0.0, 5.0), shift(0.0, -5.0));
        assert!(b > 134 && r == g && (g - 128).abs() < 3 && b2 < 122 && r2 == g2, "{r} {g} {b} {r2} {g2} {b2}");
        let [r, g, _] = shift(1.0, 0.0);
        assert!((1..5).contains(&(r - g)), "{r} {g}");
        assert!(Color { red: SHIFT, blue: -SHIFT, ..base.clone() }.valid() && !Color { red: 9.5, ..base.clone() }.valid());
        for warm in [-1.0, 1.0] {
            // czerń i biel nie dostają koloru
            let line = gray(&done(&Color { warm, tint: warm, ..base.clone() }, None));
            assert_eq!((line[0], line[255]), ([0; 3], [255; 3]));
        }
        let line = |contrast: f32| gray(&done(&Color { contrast, ..base.clone() }, None));
        let (more, less) = (line(1.0), line(-1.0));
        assert!(more[60][0] < 50 && more[200][0] > 208 && less[60][0] > 70 && less[200][0] < 192, "{:?} {:?}", more[200], less[200]);
        assert!([more, less].iter().all(|l| l[0] == [0; 3] && l[255] == [255; 3] && l.windows(2).all(|w| w[0][0] <= w[1][0])));
        let pale = done(&Color { saturation: -1.0, ..base.clone() }, None);
        assert!(pale.pixels().all(|p| p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1));
        // mocniejsze kolory nie zmieniają jasności
        let vivid = done(&Color { saturation: 0.6, ..base }, None);
        assert!(gray(&vivid) == gray(&wheel()) && vivid != wheel());
    }

    #[test]
    fn styles_look_different_and_never_break_a_gradient() {
        let mut seen: Vec<RgbImage> = vec![wheel()];
        for id in STYLES.into_iter().chain(RAWS) {
            let out = done(&Color { style: id.into(), ..Color::default() }, None);
            assert!(seen.iter().all(|o| *o != out), "{id}");
            assert!(gray(&out).windows(2).all(|w| (0..3).all(|i| w[0][i] <= w[1][i] && w[1][i] - w[0][i] < 6)), "{id}");
            // połowa siły leży między oryginałem a całym stylem
            let half = gray(&done(&Color { style: id.into(), power: 0.5, ..Color::default() }, None));
            for (i, h) in half.iter().enumerate() {
                for (h, f) in h.iter().zip(gray(&out)[i]) {
                    let mid = (i as i32 + i32::from(f)) / 2;
                    assert!((i32::from(*h) - mid).abs() <= 1, "{id} {i}");
                }
            }
            seen.push(out);
        }
        for (id, out) in STYLES.iter().zip(&seen[1..]) {
            assert_eq!(out.pixels().all(|p| p[0] == p[1] && p[1] == p[2]), ["mono", "plain", "silver"].contains(id), "{id}");
        }
    }

    /// Tablica zamiast dokładnego wzoru może się pomylić najwyżej o tyle, ile nie widać.
    #[test]
    fn the_table_is_precise() {
        for c in [
            Color { style: "film".into(), second: "retro".into(), ..Color::default() },
            Color { warm: 0.7, contrast: 0.8, saturation: 0.5, ..Color::default() },
            Color { tint: -0.8, contrast: -0.7, saturation: -0.4, ..Color::default() },
            Color { red: SHIFT, blue: -SHIFT, ..Color::default() },
        ] {
            let exact = |p: [f32; 3]| saturated(c.styled(balance(p, &c).map(|v| curve(v, c.contrast)), None), c.saturation);
            let cube = c.grade(None).cube.unwrap();
            let (mut worst, mut sum, mut n) = (0.0f32, 0.0f32, 0.0f32);
            for i in 0..20_000u64 {
                let p = [i * 7919 % 256, i * 104_729 % 256, i * 1_299_709 % 256].map(|v| v as f32 / 255.0);
                let (a, b) = (exact(p), mix(&cube.0, SIDE, p.map(|v| v * Baked::TOP)));
                let far = (0..3).map(|i| (a[i] * 255.0 - b[i]).abs()).fold(0.0, f32::max);
                worst = worst.max(far);
                sum += far;
                n += 1.0;
            }
            assert!(sum / n < 0.3 && worst < 5.0, "{c:?}: {} {worst}", sum / n);
        }
    }

    #[test]
    fn cube_files_are_read_and_broken_ones_refused() {
        // zamienione kanały i zakres z DaVinci
        let swap: String = (0..8).map(|i| format!("{} {} {}\n", i / 4, i / 2 % 2, i % 2)).collect();
        let c = Cube::parse(&format!("LUT_3D_SIZE 2\nLUT_3D_INPUT_RANGE 0.0 1.0\n{swap}")).unwrap();
        let v = c.at([0.2, 0.5, 0.9]);
        assert!([0.9, 0.5, 0.2].iter().zip(v).all(|(a, b)| (a - b).abs() < 1e-5), "{v:?}");
        // sama krzywa i krzywa przed tablicą
        let v = Cube::parse("LUT_1D_SIZE 3\n0 0 0\n0.7 0.5 0.3\n1 1 1").unwrap().at([0.5, 0.25, 0.75]);
        assert!([0.7, 0.25, 0.65].iter().zip(v).all(|(a, b)| (a - b).abs() < 1e-5), "{v:?}");
        let v = Cube::parse(&format!("LUT_1D_SIZE 2\nLUT_3D_SIZE 2\n1 1 1\n0 0 0\n{swap}")).unwrap().at([0.1, 0.5, 1.0]);
        assert!([0.0, 0.5, 0.9].iter().zip(v).all(|(a, b)| (a - b).abs() < 1e-5), "{v:?}");
        // wartości poza zakresem nie wychodzą poza tablicę
        assert_eq!(c.at([-1.0, 2.0, 0.0]), [0.0, 1.0, 0.0]);
        for (bad, why) in [
            ("", "nie jest"),
            ("tekst\nbez liczb", "nie jest"),
            ("LUT_3D_SIZE 2\n0 0 0", "niepełny"),
            ("LUT_3D_SIZE 200", "za duży"),
            ("LUT_3D_SIZE 1", "wiersz 1"),
            ("LUT_3D_SIZE 2\n0 0", "wiersz 2"),
            ("LUT_3D_SIZE 2\n0 0 nan", "wiersz 2"),
            ("LUT_1D_SIZE 2\nDOMAIN_MAX 0 0 0\n0 0 0\n1 1 1", "zakres"),
        ] {
            assert!(Cube::parse(bad).err().unwrap().contains(why), "{bad}: {:?}", Cube::parse(bad).err());
        }
    }

    #[test]
    fn loaded_luts_stay_in_program_data() {
        let dir = std::env::temp_dir().join(format!("photoselector-luts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = store::Store::new(dir.join("dane")).unwrap();
        let luts = Luts::new(&store);
        let (a, b) = (dir.join("Klisza.cube"), dir.join("Inne"));
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(&a, same(2)).unwrap();
        std::fs::write(b.join("klisza.cube"), same(3)).unwrap();
        std::fs::write(dir.join("zly.cube"), "LUT_3D_SIZE 2\n").unwrap();
        assert_eq!(luts.add(&a).unwrap(), "Klisza");
        // to samo drugi raz i inny plik o tej samej nazwie
        assert_eq!(luts.add(&a).unwrap(), "Klisza");
        assert_eq!(luts.add(&b.join("klisza.cube")).unwrap(), "klisza (2)");
        assert!(luts.add(&dir.join("zly.cube")).is_err() && luts.add(&dir.join("brak.cube")).is_err());
        assert_eq!(luts.list(), ["Klisza", "klisza (2)"]);
        std::fs::remove_file(&a).unwrap();
        let again = Luts::new(&store);
        assert_eq!(again.get("klisza (2)").unwrap().n, 3);
        let of = |s: &str| again.one(s);
        assert!(again.of(&Color { style: "mono".into(), second: "lut:Klisza".into(), ..Color::default() }).unwrap().0[1].is_some());
        assert!(again.of(&Color { second: "lut:brak".into(), ..Color::default() }).is_err());
        assert!(of("lut:Klisza").unwrap().is_some() && of("mono").unwrap().is_none() && of("").unwrap().is_none());
        assert!(of("lut:..\\Klisza").is_err() && of("lut:brak").is_err() && of("obcy").is_err());
        // usunięcie da się cofnąć raz; po próbie sprzątamy z Kosza tylko plik tego testu
        let path = store.luts_dir().join("Klisza.cube");
        let before = std::fs::read(&path).unwrap();
        assert!(luts.undo("Klisza").is_err());
        luts.remove("Klisza").unwrap();
        assert!(luts.list() == ["klisza (2)"] && luts.get("Klisza").is_err());
        assert!(luts.undo("klisza (2)").is_err());
        assert_eq!(luts.undo("Klisza").unwrap(), "Klisza");
        assert!(luts.undo("Klisza").is_err() && std::fs::read(&path).unwrap() == before && luts.get("Klisza").unwrap().n == 2);
        let mine: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| i.original_path() == crate::trashing::long(&path)).collect();
        assert_eq!(mine.len(), 1);
        trash::os_limited::purge_all(mine).unwrap();
        assert!(crate::shelf::is_name("Kodak 2383 (D65)") && ["", "..", "a/b", "a\\b", "C:x", "x ", "a\n"].iter().all(|n| !crate::shelf::is_name(n)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn automatic_colour_fixes_only_clear_problems() {
        let photo = |cast: [f32; 3], low: f32, high: f32| {
            RgbImage::from_fn(300, 200, |x, y| {
                let v = low + (high - low) * x as f32 / 299.0;
                // szare ściany i trochę trawy
                let c = if y < 140 { [v; 3] } else { [v * 0.5, v, v * 0.3] };
                image::Rgb(std::array::from_fn(|i| (c[i] * cast[i] * 255.0).clamp(0.0, 255.0) as u8))
            })
        };
        assert_eq!(auto(&photo([1.0; 3], 0.02, 0.98)), Color::default());
        // lekko ciepłe zdjęcie zostaje ciepłe
        assert_eq!(auto(&photo([1.0, 0.98, 0.95], 0.02, 0.98)), Color::default());
        let warm = auto(&photo([1.0, 0.85, 0.7], 0.02, 0.98));
        assert!(warm.warm < -0.2 && warm.valid(), "{warm:?}");
        assert!(auto(&photo([0.75, 0.88, 1.0], 0.02, 0.98)).warm > 0.2);
        assert!(auto(&photo([0.85, 1.0, 0.85], 0.02, 0.98)).tint > 0.1);
        let flat = auto(&photo([1.0; 3], 0.3, 0.7));
        assert!(flat.contrast > 0.2 && flat.warm == 0.0, "{flat:?}");
        assert!(auto(&RgbImage::from_pixel(5, 5, image::Rgb([255, 0, 0]))).valid());
    }

    #[test]
    fn values_out_of_range_are_refused() {
        let c = Color::default();
        assert!(c.valid());
        for bad in
            [Color { power: 1.1, ..c.clone() }, Color { power: -0.1, ..c.clone() }, Color { warm: f32::NAN, ..c.clone() }, Color { vignette: 2.0, ..c.clone() }]
        {
            assert!(!bad.valid(), "{bad:?}");
        }
        assert_eq!(serde_json::from_str::<Color>("{}").unwrap(), c);
    }
}
