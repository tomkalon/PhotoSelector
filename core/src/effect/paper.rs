//! Sama kartka: rodzaj papieru i jego niedoskonałości.
//!
//! Każdy papier ma własną strukturę: zadruk kredowy jest gładki, zwykły ma włókna, drzewny drobinki, a karton i album
//! grubą fakturę. Starość, pożółkłe brzegi, brud i zagięcia nakładają się na to z osobnych suwaków.
use super::stain::{self, Stains};
use super::{Back, BackKind, Effects, Field, Paper, Sheet, Stain, StainKind, Wave, blend, mix, random, rounded};
use crate::light::step;
use image::RgbImage;

/// Drobna rzecz w papierze: włókno, drzazga albo pyłek. Mnoży kolor kartki przez `tone`.
struct Bit {
    at: [f32; 2],
    /// Od środka do końca.
    half: [f32; 2],
    /// Wygięcie w bok: w łuk i w literę S.
    bend: [f32; 2],
    wide: f32,
    tone: [f32; 3],
    power: f32,
}
/// Drobinki ułożone w pasach, żeby wiersz sprawdzał tylko te obok siebie.
struct Bits {
    bands: Vec<Vec<Bit>>,
    band: f32,
}
/// Przepis na jeden rodzaj drobinek. Długość i szerokość w tysięcznych krótszego boku.
struct Sort {
    /// Ile na kwadracie o boku równym krótszemu bokowi.
    many: f32,
    long: [f32; 2],
    wide: [f32; 2],
    power: [f32; 2],
    tones: &'static [[f32; 3]],
    /// Skupiska zamiast równego rozkładu, od 0 do 1.
    heaps: f32,
    /// Jak bardzo się wygina. Włókno jest wiotkie, a drzazga prawie prosta.
    limp: f32,
}

const WOOD: &[[f32; 3]] = &[[0.50, 0.38, 0.25], [0.40, 0.30, 0.21], [0.60, 0.46, 0.28], [0.30, 0.25, 0.20]];
const PALE: &[[f32; 3]] = &[[1.06, 1.06, 1.06], [0.90, 0.89, 0.87], [0.93, 0.91, 0.87]];
const BOARD: &[[f32; 3]] = &[[1.22, 1.24, 1.26], [0.70, 0.64, 0.56], [0.58, 0.50, 0.42], [1.14, 1.12, 1.06]];
const LINT: &[[f32; 3]] = &[[2.3, 2.3, 2.25], [1.7, 1.68, 1.6], [2.9, 2.85, 2.7]];
const SOOT: &[[f32; 3]] = &[[0.34, 0.30, 0.27], [0.46, 0.40, 0.33], [0.26, 0.24, 0.23]];

impl Bit {
    /// Najdalej, jak wygięcie może ją odsunąć od prostej.
    fn sway(&self) -> f32 {
        self.bend[0].abs() + self.bend[1].abs()
    }
}
impl Bits {
    fn new(sorts: &[Sort], w: f32, h: f32, seed: u32) -> Option<Self> {
        let short = w.min(h);
        let band = (short * 0.01).max(4.0);
        let mut bands: Vec<Vec<Bit>> = Vec::new();
        let unit = short / 1000.0;
        for (s, salt) in sorts.iter().zip((0u32..).step_by(20)) {
            if s.many <= 0.0 {
                continue;
            }
            bands.resize_with((h / band) as usize + 1, Vec::new);
            let area = (w / short * h / short).min(60.0);
            for i in 0..(s.many * area) as i32 {
                let r = |n: u32| random(i, n as i32, seed.wrapping_add(salt));
                let mut at = [r(1) * w, r(2) * h];
                if r(3) < s.heaps {
                    // kilka obok siebie, wokół wspólnego środka
                    let c = |n: u32| random(i / 7, n as i32, seed.wrapping_add(salt + 7));
                    at = [c(1) * w + (r(4) - 0.5) * 0.12 * short, c(2) * h + (r(5) - 0.5) * 0.12 * short];
                }
                let (turn, long) = (r(6) * std::f32::consts::TAU, mix(s.long[0], s.long[1], r(7) * r(7)) * unit);
                let wide = mix(s.wide[0], s.wide[1], r(8)) * unit;
                let bit = Bit {
                    at,
                    half: [turn.cos() * long / 2.0, turn.sin() * long / 2.0],
                    bend: [(r(9) - 0.5) * s.limp * long, (r(12) - 0.5) * s.limp * long],
                    // cieńsza od punktu jest bledsza, a nie węższa, więc podgląd wygląda jak plik
                    wide: wide.max(1.0),
                    tone: s.tones[(r(10) * s.tones.len() as f32) as usize % s.tones.len()],
                    power: mix(s.power[0], s.power[1], r(11)) * wide.min(1.0) * long.max(wide).min(1.0),
                };
                let tall = bit.half[1].abs() + bit.sway() + bit.wide + 1.0;
                let (from, to) = (((at[1] - tall) / band).max(0.0) as usize, ((at[1] + tall) / band).max(0.0) as usize);
                if at[1] + tall < 0.0 || from >= bands.len() {
                    continue;
                }
                let last = to.min(bands.len() - 1);
                for b in &mut bands[from..=last] {
                    b.push(Bit { ..bit });
                }
            }
        }
        (!bands.is_empty()).then_some(Self { bands, band })
    }
    /// Przez ile pomnożyć kolor w każdym punkcie wiersza o szerokości `w`.
    fn row(&self, y: f32, w: usize) -> Vec<[f32; 3]> {
        let mut out = vec![[1.0; 3]; w];
        let band = ((y / self.band).max(0.0) as usize).min(self.bands.len() - 1);
        for b in &self.bands[band] {
            let [hx, hy] = b.half;
            let reach = b.wide / 2.0 + 1.0;
            let dy = y - b.at[1];
            if dy.abs() > hy.abs() + b.sway() + reach {
                continue;
            }
            let far = hx.abs() + b.sway() + reach;
            let (from, to) = ((b.at[0] - far).max(0.0) as usize, (b.at[0] + far).max(0.0) as usize);
            let long2 = (hx * hx + hy * hy).max(1e-6);
            let long = long2.sqrt();
            for (x, v) in out.iter_mut().enumerate().take(to + 1).skip(from) {
                let dx = x as f32 + 0.5 - b.at[0];
                let t = ((dx * hx + dy * hy) / long2).clamp(-1.0, 1.0);
                // środek wygina się w bok, a końce cienieją
                let bow = b.bend[0] * (t * t - 0.4) + b.bend[1] * 1.6 * t * (t * t - 0.8);
                let (cx, cy) = (hx * t - hy / long * bow, hy * t + hx / long * bow);
                let d = (dx - cx).hypot(dy - cy);
                let k = (b.wide * (1.0 - 0.45 * t * t) / 2.0 + 0.5 - d).clamp(0.0, 1.0) * b.power;
                if k > 0.0 {
                    *v = std::array::from_fn(|i| v[i] * (1.0 + k * (b.tone[i] - 1.0)));
                }
            }
        }
        out
    }
}

/// Struktura papieru: kolor, siła włókien, ziarna i chmur oraz drobinki.
struct Stock {
    board: [f32; 3],
    fibre: f32,
    grit: f32,
    /// Jak mocno światło z boku pokazuje drobną fakturę.
    nap: f32,
    /// Nierówna gęstość, którą widać pod światło.
    cloud: f32,
    /// Światło, które łagodnie słabnie w stronę jednego rogu.
    light: f32,
    sorts: Vec<Sort>,
}
fn stock(kind: BackKind) -> Stock {
    let threads = |many: f32, power: f32| Sort { many, long: [6.0, 26.0], wide: [0.5, 1.1], power: [power * 0.4, power], tones: PALE, heaps: 0.0, limp: 0.55 };
    let wood = |many: f32| Sort { many, long: [0.8, 4.2], wide: [0.5, 1.3], power: [0.16, 0.62], tones: WOOD, heaps: 0.12, limp: 0.16 };
    match kind {
        // powlekany: gładki, z delikatnym połyskiem i ledwie widoczną skórką
        BackKind::White | BackKind::Own => {
            Stock { board: [0.976, 0.974, 0.967], fibre: 0.001, grit: 0.002, nap: 0.006, cloud: 0.006, light: 0.022, sorts: vec![] }
        }
        BackKind::Plain => Stock {
            board: [0.955, 0.947, 0.924],
            fibre: 0.005,
            grit: 0.009,
            nap: 0.03,
            cloud: 0.016,
            light: 0.01,
            sorts: vec![threads(900.0, 0.6), wood(130.0)],
        },
        BackKind::Cream => Stock {
            board: [0.95, 0.915, 0.836],
            fibre: 0.006,
            grit: 0.010,
            nap: 0.036,
            cloud: 0.020,
            light: 0.012,
            sorts: vec![threads(1100.0, 0.7), wood(420.0)],
        },
        BackKind::Pulp => Stock {
            board: [0.925, 0.89, 0.808],
            fibre: 0.008,
            grit: 0.016,
            nap: 0.052,
            cloud: 0.026,
            light: 0.010,
            sorts: vec![
                threads(1500.0, 0.9),
                wood(5200.0),
                Sort { many: 150.0, long: [4.0, 9.0], wide: [0.6, 1.2], power: [0.22, 0.55], tones: WOOD, heaps: 0.0, limp: 0.2 },
            ],
        },
        BackKind::Notebook => Stock {
            board: [0.972, 0.963, 0.935],
            fibre: 0.005,
            grit: 0.007,
            nap: 0.026,
            cloud: 0.014,
            light: 0.012,
            sorts: vec![threads(800.0, 0.6), wood(160.0)],
        },
        BackKind::Cardboard => Stock {
            board: [0.755, 0.605, 0.435],
            fibre: 0.026,
            grit: 0.026,
            nap: 0.08,
            cloud: 0.040,
            light: 0.03,
            sorts: vec![
                Sort { many: 2600.0, long: [3.0, 15.0], wide: [0.6, 1.6], power: [0.12, 0.5], tones: BOARD, heaps: 0.0, limp: 0.25 },
                Sort { many: 700.0, long: [0.8, 2.6], wide: [0.9, 2.2], power: [0.25, 0.7], tones: BOARD, heaps: 0.2, limp: 0.25 },
            ],
        },
        BackKind::Album => Stock {
            board: [0.150, 0.144, 0.140],
            fibre: 0.055,
            grit: 0.08,
            nap: 0.18,
            cloud: 0.10,
            light: 0.08,
            sorts: vec![
                Sort { many: 1300.0, long: [4.0, 18.0], wide: [0.5, 1.0], power: [0.06, 0.3], tones: LINT, heaps: 0.0, limp: 0.45 },
                Sort { many: 260.0, long: [0.6, 1.6], wide: [0.6, 1.3], power: [0.2, 0.8], tones: LINT, heaps: 0.3, limp: 0.45 },
            ],
        },
    }
}

/// Ślady używania, każdy z własnego suwaka.
struct Age {
    old: f32,
    dirt: f32,
    rim: f32,
    /// Jak mocno pożółkł każdy bok: lewy, prawy, górny i dolny. Strona w książce od grzbietu jest jaśniejsza.
    sides: [f32; 4],
    size: (f32, f32),
    edge: Field,
    haze: Field,
    /// Smugi od przesuwania i miejsca, w których są.
    rub: Wave,
    rubbed: Field,
    stains: Vec<Stains>,
    /// Zagięcia i przetarte rogi.
    folds: Option<Sheet>,
}

/// Drobna faktura papieru: splątane włókna i ziarno między nimi. Z niej bierze się światło na kartce, ubytki farby
/// i to, jak nadruk kończy się na brzegu, więc wszystko to pasuje do siebie.
struct Nap {
    hairs: [Wave; 3],
    grain: [Wave; 2],
    /// Ile faktury widać w tym powiększeniu. Na małym podglądzie uśrednia się i znika.
    seen: f32,
    /// Odstęp, z którego liczy się nachylenie.
    step: f32,
}
impl Nap {
    fn new(short: f32, seed: u32) -> Self {
        let n = |n: u32| seed.wrapping_add(n);
        let hair = |turn: f32, k: f32, salt: u32| Wave::wide([95.0 * k / short, 430.0 * k / short], turn, n(salt), 1.0);
        let mut hairs = [hair(0.25, 1.0, 0), hair(1.35, 1.25, 1), hair(2.45, 0.8, 2)];
        let seen = hairs[0].gain;
        hairs.iter_mut().for_each(|w| w.gain = 1.0);
        Self { hairs, grain: [Wave::new(1500.0 / short, 0.5, n(3), 0.6), Wave::new(760.0 / short, 1.2, n(4), 0.55)], seen, step: (short * 0.0004).max(1.0) }
    }
    /// Włókna od 0 do około 1 i ziarno około zera.
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        // włókno biegnie tam, gdzie fala przechodzi przez zero, więc jest cienkie i kręte
        let hair = self.hairs.iter().map(|w| (1.0 - w.at(x, y).abs() * 4.5).max(0.0)).fold(0.0, f32::max);
        [hair * self.seen, self.grain[0].at(x, y) + self.grain[1].at(x, y)]
    }
    fn high(&self, x: f32, y: f32) -> f32 {
        let [hair, grain] = self.at(x, y);
        0.55 * hair + 0.6 * grain
    }
    /// Światło pada z lewej od góry: zbocza od tej strony są jaśniejsze.
    fn lit(&self, x: f32, y: f32) -> f32 {
        self.high(x, y) - self.high(x - self.step, y - self.step)
    }
}

pub(crate) struct Card {
    kind: BackKind,
    stock: Stock,
    fibre: Wave,
    grit: Wave,
    nap: Nap,
    cloud: Field,
    blot: Field,
    short: f32,
    size: (f32, f32),
    /// Kierunek, w którym słabnie światło.
    sun: [f32; 2],
    bits: Option<Bits>,
    /// Nacisk pióra i drżenie linii w zeszycie.
    press: [Wave; 2],
    age: Option<Age>,
    own: Option<Picture>,
}
/// To, co wspólne dla całego wiersza kartki.
#[derive(Default)]
pub(crate) struct Row<'a> {
    bits: Vec<[f32; 3]>,
    stains: Vec<stain::Row<'a>>,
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

impl Age {
    /// `p` to suwaki kartki: `yellow` jest starością, `rim` pożółkłymi brzegami, `texture` brudem, a `wear` zagięciami.
    fn new(p: &Paper, kind: BackKind, w: f32, h: f32, seed: u32) -> Self {
        let short = w.min(h);
        let n = |n: u32| seed.wrapping_add(n);
        let (old, dirt) = (p.yellow, p.texture);
        let mut stains = Vec::new();
        let mut add = |kind: StainKind, amount: f32, size: f32, power: f32, salt: u32| {
            if amount > 0.02 {
                stains.push(Stains::new(&Stain { kind, amount, size, power, layout: 0 }, w, h, n(salt)));
            }
        };
        // rdzawe plamki pojawiają się dopiero na starym papierze, a na czarnym kartonie ich nie widać
        if kind != BackKind::Album {
            add(StainKind::Rust, (old - 0.25).max(0.0) * 0.55, 0.32, 0.25 + 0.35 * old, 200);
        }
        add(StainKind::Water, (dirt - 0.15).max(0.0) * 0.75, 0.4, 0.2 + 0.45 * dirt, 240);
        let folds = Effects { seed, paper: Some(Paper { kind: super::FoldKind::Both, yellow: 0.0, texture: 0.0, ..*p }), ..Effects::default() };
        // jeden z pionowych boków był przy grzbiecie, a pozostałe różnią się trochę od siebie
        let spine = usize::from(random(5, 1, seed) < 0.5);
        let sides = std::array::from_fn(|i| if i == spine { 0.45 } else { 0.82 + 0.18 * random(5, 2 + i as i32, seed) });
        Self {
            old,
            dirt,
            rim: p.rim,
            sides,
            size: (w, h),
            edge: Field::cloud(w, h, 4.0 / short, n(60)),
            haze: Field::cloud(w, h, 2.6 / short, n(64)),
            rub: Wave::wide([9.0 / short, 210.0 / short], 0.5 + random(3, 5, seed), n(68), 1.0),
            rubbed: Field::cloud(w, h, 3.1 / short, n(72)),
            stains,
            folds: (p.wear > 0.0).then(|| {
                let mut s = Sheet::new(&folds, w, h, false);
                s.paper.iter_mut().for_each(|a| a.card = true);
                s
            }),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn put(&self, c: &mut [f32; 3], row: &Row, x: f32, y: f32, blot: f32, edge: f32, black: bool) {
        let (old, dirt) = (self.old, self.dirt);
        let uneven = self.edge.at(x, y);
        if old > 0.0 {
            // światło i powietrze wchodzą od brzegów, więc środek zostaje jaśniejszy
            let rim = step(0.24, 0.0, edge + 0.07 * uneven);
            if black {
                // czarny karton nie żółknie, tylko płowieje w brąz
                let k = old * (0.55 + 0.6 * rim + 0.5 * blot);
                *c = [c[0] + 0.085 * k, c[1] + 0.066 * k, c[2] + 0.046 * k];
            } else {
                let k = (old * (0.58 + 0.42 * rim + 0.3 * blot)).max(0.0);
                *c = std::array::from_fn(|i| c[i] * mix(1.0, [0.955, 0.872, 0.705][i], k));
                let burn = old * old * (-(edge + 0.014 * uneven).max(0.0) / 0.017).exp();
                *c = std::array::from_fn(|i| c[i] * (1.0 - burn * [0.17, 0.29, 0.44][i]));
            }
        }
        if self.rim > 0.0 {
            // powietrze wchodzi między strony od brzegów: przy samej krawędzi papier jest brązowy, dalej tylko cieplejszy
            let (w, h) = self.size;
            let short = w.min(h);
            let rim = self.rim;
            let clean = [x, w - x, y, h - y].iter().zip(self.sides).fold(1.0, |k, (d, side)| {
                let d = (d / short + 0.016 * uneven + 0.008 * blot).max(0.0);
                k * (1.0 - side * rim * (0.42 * (-d / 0.022).exp() + 0.5 * (-(d / (0.09 + 0.09 * rim)).powf(1.25)).exp()))
            });
            let k = 1.0 - clean;
            *c = if black { [c[0] + 0.10 * k, c[1] + 0.075 * k, c[2] + 0.05 * k] } else { std::array::from_fn(|i| c[i] * mix(1.0, [0.79, 0.655, 0.46][i], k)) };
        }
        if dirt > 0.0 {
            // szary nalot, mocniejszy tam, gdzie kartkę trzymały palce
            let held = (-edge / 0.05).exp() * step(-0.25, 0.6, uneven);
            let haze = step(-0.15, 0.75, self.haze.at(x, y));
            let smear = step(0.35, 1.5, self.rub.at(x, y)) * step(0.05, 0.6, self.rubbed.at(x, y));
            let k = dirt * (0.075 * haze + 0.17 * held + 0.1 * smear);
            *c = if black { c.map(|v| v + k * 0.42) } else { std::array::from_fn(|i| c[i] * (1.0 - k * [0.85, 1.0, 1.2][i])) };
        }
        for (s, r) in self.stains.iter().zip(&row.stains) {
            s.put(c, r, x, y);
        }
        if let Some(f) = &self.folds {
            f.put(c, &stain::Row::default(), x, y, false);
        }
    }
}

impl Card {
    pub(crate) fn new(b: &Back, size: (u32, u32), seed: u32, own: Option<&RgbImage>) -> Self {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let short = w.min(h);
        let own = own.filter(|i| b.kind == BackKind::Own && i.width() > 0 && i.height() > 0).and_then(|i| Picture::new(i, (w, h)));
        let old = b.old.filter(|p| p.yellow + p.texture + p.wear + p.rim > 0.0);
        let mut stock = stock(b.kind);
        if let Some(p) = &old {
            let tones = if b.kind == BackKind::Album { LINT } else { SOOT };
            stock.sorts.push(Sort {
                many: 900.0 * p.texture * p.texture,
                long: [0.5, 2.4],
                wide: [0.5, 1.7],
                power: [0.2, 0.75],
                tones,
                heaps: 0.45,
                limp: 0.3,
            });
        }
        let turn = random(9, 9, seed) * std::f32::consts::TAU;
        Self {
            kind: b.kind,
            fibre: Wave::wide([330.0 / short, 110.0 / short], 0.35, seed.wrapping_add(1), 1.0),
            grit: Wave::new(420.0 / short, 0.9, seed.wrapping_add(2), 1.0),
            nap: Nap::new(short, seed.wrapping_add(20)),
            cloud: Field::cloud(w, h, 24.0 / short, seed.wrapping_add(3)),
            blot: Field::cloud(w, h, 2.4 / short, seed.wrapping_add(8)),
            short,
            size: (w, h),
            sun: [turn.cos() / w, turn.sin() / h],
            bits: Bits::new(&stock.sorts, w, h, seed.wrapping_add(300)),
            press: [Wave::new(26.0 / short, 0.2, seed.wrapping_add(12), 1.0), Wave::new(5.0 / short, 1.1, seed.wrapping_add(13), 1.0)],
            age: old.map(|p| Age::new(&p, b.kind, w, h, seed.wrapping_add(500))),
            own,
            stock,
        }
    }
    /// Wiersz kartki. `y` to środek punktu.
    pub(crate) fn row(&self, y: f32) -> Row<'_> {
        Row {
            bits: self.bits.as_ref().map(|b| b.row(y, self.size.0 as usize)).unwrap_or_default(),
            stains: self.age.as_ref().map(|a| a.stains.iter().map(|s| s.row(y)).collect()).unwrap_or_default(),
        }
    }
    /// Faktura w tym miejscu: włókna, ziarno i to, o ile drobinka jest ciemniejsza od papieru.
    pub(super) fn relief(&self, row: &Row, x: f32, y: f32) -> [f32; 3] {
        let bit = row.bits.get(x as usize).map_or(0.0, |b| 1.0 - super::bright(*b));
        let [hair, grain] = self.nap.at(x, y);
        [hair, grain, bit]
    }
    pub(crate) fn at(&self, row: &Row, x: f32, y: f32) -> [f32; 3] {
        let (w, h) = self.size;
        let s = &self.stock;
        let blot = self.blot.at(x, y);
        let mut c = if let Some(p) = &self.own {
            p.at(x, y)
        } else {
            let sun = (x - w / 2.0) * self.sun[0] + (y - h / 2.0) * self.sun[1];
            let tone = 1.0
                + s.fibre * self.fibre.at(x, y)
                + s.grit * self.grit.at(x, y)
                + s.cloud * self.cloud.at(x, y)
                + 0.35 * s.cloud * blot
                + s.nap * self.nap.lit(x, y)
                - s.light * sun;
            // gęstsze miejsca są odrobinę cieplejsze, więc papier nie jest jednym kolorem
            let warm = s.cloud * 0.35 * blot;
            [s.board[0] * (tone + warm * 0.3), s.board[1] * tone, s.board[2] * (tone - warm)]
        };
        if self.kind == BackKind::Notebook {
            self.ruled(&mut c, x, y);
        }
        if let Some(b) = row.bits.get(x as usize) {
            c = std::array::from_fn(|i| c[i] * b[i]);
        }
        let edge = x.min(w - x).min(y.min(h - y)) / self.short;
        if let Some(a) = &self.age {
            a.put(&mut c, row, x, y, blot, edge, self.kind == BackKind::Album);
        }
        if self.kind == BackKind::Notebook {
            self.punched(&mut c, x, y);
        }
        c
    }
    /// Liniatura z drukarni: farba kryje nierówno, a linia miejscami prawie znika.
    fn ruled(&self, c: &mut [f32; 3], x: f32, y: f32) {
        // przynajmniej punkt szerokości, żeby na małym podglądzie linie nie znikały
        let (gap, half) = (self.short * 0.054, (self.short * 0.0011).max(0.5));
        let line = |d: f32| 1.0 - step(half - 0.5, half + 0.5, d.abs());
        let press = |x: f32, y: f32| (0.82 + 0.16 * self.press[0].at(x, y) + 0.12 * self.press[1].at(x, y)).clamp(0.3, 1.0);
        let shake = self.short * 0.0005;
        let first = self.size.1 * 0.12;
        if y > first - gap / 2.0 {
            let d = (y - first + gap / 2.0).rem_euclid(gap) - gap / 2.0 + shake * self.press[1].at(x, y);
            *c = blend(*c, [0.56, 0.69, 0.76], line(d) * 0.78 * press(x, y));
        }
        *c = blend(*c, [0.84, 0.42, 0.38], line(x - self.size.0 * 0.115 + shake * self.press[1].at(y, x)) * 0.74 * press(y, x));
    }
    /// Dwie dziurki do segregatora, z cieniem na brzegu.
    fn punched(&self, c: &mut [f32; 3], x: f32, y: f32) {
        let r = self.short * 0.0135;
        for at in [0.27, 0.73] {
            let d = rounded(x - self.size.0 * 0.05, y - self.size.1 * at, r, r, r);
            if d < r {
                let lit = 1.0 - 0.16 * (-d.max(0.0) / (r * 0.18)).exp();
                *c = blend([0.30, 0.28, 0.26], c.map(|v| v * lit), step(-0.7, 0.7, d));
            }
        }
    }
}
