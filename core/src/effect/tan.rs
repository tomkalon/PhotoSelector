//! Stara ramka: papier żółknie, a od zewnętrznych krawędzi ciemnieje. Zdjęcie w środku się nie zmienia.
use super::stain::{Row, Stains};
use super::{Field, Frame, FrameColor, FrameKind, Stain, StainKind, Wave, mix, random};

pub(super) struct Tan {
    old: f32,
    rim: f32,
    size: (f32, f32),
    /// Szerokość najwęższego boku. Brązowy pas mieści się w niej, więc przy zdjęciu papier zostaje jaśniejszy.
    band: f32,
    /// O ile od krawędzi pliku zaczyna się papier: między ząbkami go nie ma.
    from: f32,
    /// Każdy bok leżał trochę inaczej: lewy, prawy, górny i dolny.
    sides: [f32; 4],
    uneven: Field,
    blot: Field,
    /// Włókna i ziarno. Brąz wchodzi wzdłuż nich, więc nie kończy się gładko.
    nap: [Wave; 3],
    stains: Option<Stains>,
}
impl Tan {
    /// Czarnej ramki i kliszy nie da się tak postarzyć, bo nie ma czego żółcić.
    pub(super) fn new(f: &Frame, size: (f32, f32), short: f32, band: f32, from: f32, seed: u32) -> Option<Self> {
        if f.kind == FrameKind::Film || f.color == FrameColor::Black || f.yellow <= 0.0 && f.rim <= 0.0 {
            return None;
        }
        let (w, h) = size;
        let n = |n: u32| seed.wrapping_add(n);
        // rdzawe plamki ma dopiero naprawdę stary papier
        let spots = (f.yellow - 0.3).max(0.0);
        let rust = Stain { kind: StainKind::Rust, amount: spots * 0.8, size: 0.25, power: 0.2 + 0.4 * f.yellow, layout: 0 };
        Some(Self {
            old: f.yellow,
            rim: f.rim,
            size,
            band: (band - from).max(1.0),
            from,
            sides: std::array::from_fn(|i| 0.72 + 0.28 * random(5, i as i32, n(1))),
            uneven: Field::cloud(w, h, 7.0 / short, n(2)),
            blot: Field::cloud(w, h, 2.4 / short, n(3)),
            nap: [
                Wave::wide([330.0 / short, 90.0 / short], 0.35, n(5), 1.0),
                Wave::new(480.0 / short, 0.9, n(6), 1.0),
                Wave::new(62.0 / short, 0.4, n(7), 1.0),
            ],
            stains: (spots > 0.0).then(|| Stains::new(&rust, w, h, n(4))),
        })
    }
    pub(super) fn row(&self, y: f32) -> Row<'_> {
        self.stains.as_ref().map(|s| s.row(y)).unwrap_or_default()
    }
    pub(super) fn put(&self, c: &mut [f32; 3], row: &Row, x: f32, y: f32) {
        let (w, h) = self.size;
        let (uneven, blot) = (self.uneven.at(x, y), self.blot.at(x, y));
        let [fibre, grit, rough] = [0, 1, 2].map(|i| self.nap[i].at(x, y));
        let sides = [x, w - x, y, h - y].map(|d| ((d - self.from) / self.band).max(0.0));
        if self.old > 0.0 {
            let near = sides.into_iter().fold(f32::MAX, f32::min);
            let k = (self.old * (0.72 + 0.2 * (-near / 0.6).exp() + 0.26 * blot + 0.1 * uneven)).max(0.0);
            *c = std::array::from_fn(|i| c[i] * mix(1.0, [0.955, 0.872, 0.705][i], k));
        }
        if self.rim > 0.0 {
            // przy samej krawędzi brąz, dalej tylko cieplej; w rogach zbierają się oba boki
            let clean = sides.iter().zip(self.sides).fold(1.0, |k, (d, side)| {
                let d = (d + 0.13 * uneven + 0.09 * blot + 0.045 * rough + 0.03 * fibre + 0.025 * grit).max(0.0);
                k * (1.0 - side * self.rim * (0.42 * (-d / 0.13).exp() + 0.46 * (-(d / (0.34 + 0.3 * self.rim)).powf(1.3)).exp()))
            });
            *c = std::array::from_fn(|i| c[i] * mix(1.0, [0.79, 0.655, 0.46][i], 1.0 - clean));
        }
        // stary papier jest szorstki, a nowa ramka zostaje gładka
        let tone = 1.0 + self.old.max(self.rim) * (0.013 * fibre + 0.013 * grit + 0.006 * rough);
        *c = c.map(|v| (v * tone).min(1.0));
        if let Some(s) = &self.stains {
            s.put(c, row, x, y);
        }
    }
}
