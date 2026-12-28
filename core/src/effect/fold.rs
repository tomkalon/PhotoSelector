//! Załamania starej odbitki z popękaną emulsją: na rogu, w poprzek i wzdłuż brzegów.
//!
//! Tak jak reszta efektów liczy się z numeru układu, a wymiary są względne.
use super::{BARE, Field, FoldKind, Wave, blend, mix, random};
use crate::light::step;

/// Odgięty kawałek brzegu: załamanie wychodzi z krawędzi, biegnie obok niej i do niej wraca. Odbitka 10 × 15 cm
/// odgina się tak na jakieś 7 mm i na kilka centymetrów. Papier łamie się prostymi odcinkami, a nie łukiem.
struct Flap {
    /// Załomy po kolei. Pierwszy i ostatni leżą tuż za krawędzią.
    at: Vec<[f32; 2]>,
    /// Po której stronie jest odgięta część.
    side: f32,
    long: f32,
    /// Czy na końcu zanika, zanim wróci do krawędzi.
    fades: bool,
    power: f32,
    hair: Wave,
}
impl Flap {
    /// Odległość od załamania, dodatnia po stronie odgiętej, i jaka to część jego długości.
    fn near(&self, x: f32, y: f32) -> (f32, f32) {
        let (mut best, mut at, mut gone) = (f32::INFINITY, 0.0, 0.0);
        for p in self.at.windows(2) {
            let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let long = dx.hypot(dy).max(f32::EPSILON);
            let t = (((x - p[0][0]) * dx + (y - p[0][1]) * dy) / (long * long)).clamp(0.0, 1.0);
            let (ox, oy) = (x - p[0][0] - dx * t, y - p[0][1] - dy * t);
            let far = ox.hypot(oy);
            if far < best.abs() {
                best = far * (dx * oy - dy * ox).signum() * self.side;
                at = (gone + long * t) / self.long;
            }
            gone += long;
        }
        (best, at)
    }
}
/// Jedno załamanie papieru: prosta albo lekki łuk o podanej długości.
struct Crease {
    at: [f32; 2],
    /// Kierunek wzdłuż i w poprzek. W poprzek dodatnia jest strona, która się odgięła.
    along: [f32; 2],
    across: [f32; 2],
    half: f32,
    /// O tyle na końcach skręca w stronę odgiętej części.
    bow: f32,
    power: f32,
    /// Pęknięcia emulsji w poprzek załamania.
    hair: Wave,
}
/// Wszystkie załamania odbitki i to, co mają wspólne.
pub(super) struct Creases {
    all: Vec<Crease>,
    flaps: Vec<Flap>,
    /// Tu zbiegają się zgięcia, więc papier przetarł się najmocniej.
    cross: Option<[f32; 2]>,
    short: f32,
    shake: [Field; 2],
    fine: Wave,
    rag: Wave,
    gaps: Wave,
    flake: [Wave; 2],
}

impl Creases {
    fn empty(w: f32, h: f32, seed: u32) -> Self {
        let short = w.min(h);
        let wave = |f: f32, i: u32, gain: f32| Wave::new(f / short, 0.4 + i as f32, seed.wrapping_add(i), gain);
        Self {
            all: Vec::new(),
            flaps: Vec::new(),
            cross: None,
            short,
            shake: [84, 85].map(|i| Field::wave(w, h, 16.0 / short, wave(16.0, i, 0.0032 * short))),
            fine: wave(90.0, 86, 0.0011 * short),
            rag: wave(58.0, 91, 1.0),
            gaps: wave(19.0, 87, 1.0),
            flake: [wave(150.0, 92, 0.9), wave(330.0, 93, 0.6)],
        }
    }
    /// Załamania starej kartki. Zawsze te same dla tego samego numeru.
    pub(super) fn new(kind: FoldKind, wear: f32, w: f32, h: f32, seed: u32) -> Self {
        let mut all = Self::empty(w, h, seed);
        let short = all.short;
        let r = |a: i32, b: i32| random(a, b, seed);
        if matches!(kind, FoldKind::Half | FoldKind::Quarter) {
            all.folded(kind == FoldKind::Quarter, w, h, seed);
            return all;
        }
        if kind != FoldKind::Edges {
            // zagięty róg, a przy większym zużyciu także zgięcie w poprzek
            let (right, low) = (r(1, 80) >= 0.5, r(1, 81) >= 0.5);
            let at = |x: f32, y: f32| [if right { w - x } else { x }, if low { h - y } else { y }];
            let far = (0.2 + 0.2 * r(1, 82)) * short;
            all.line(at(far, -0.02 * short), at(-0.02 * short, far * (0.7 + 0.6 * r(1, 83))), at(0.0, 0.0), 1.0, seed);
            if wear >= 0.45 {
                let (t, slip) = (0.36 + 0.28 * r(2, 83), (r(2, 84) - 0.5) * 0.06 * short);
                if h > w {
                    all.line([-9.0, h * t], [w + 9.0, h * t + slip], [0.0, h], 1.0, seed.wrapping_add(1));
                } else {
                    all.line([w * t, -9.0], [w * t + slip, h + 9.0], [w, 0.0], 1.0, seed.wrapping_add(1));
                }
            }
        }
        if kind != FoldKind::Middle {
            all.flaps(if wear < 0.5 { 1 } else { 2 }, w, h, seed);
            all.rim(1 + (wear * 3.0) as i32, w, h, seed.wrapping_add(7));
        }
        all
    }
    /// Odbitka złożona na pół albo na cztery, na przykład do listu albo portfela. Dłuższy bok składa się pierwszy.
    /// Drugie zgięcie w jednej połowie wygina się w górę, a w drugiej w dół, bo papier był już złożony.
    fn folded(&mut self, four: bool, w: f32, h: f32, seed: u32) {
        let short = self.short;
        let r = |n: i32| (random(5, 120 + n, seed) - 0.5) * 0.022 * short;
        let (mid, out, tall) = ([w / 2.0 + r(0), h / 2.0 + r(1)], 0.02 * short, h > w);
        let across = [[-out, mid[1] + r(2)], mid, [w + out, mid[1] + r(3)]];
        let down = [[mid[0] + r(4), -out], mid, [mid[0] + r(5), h + out]];
        let mut add = |at: &[[f32; 2]], flat: bool, side: f32, power: f32, n: u32| {
            let turn = if flat { 0.0 } else { std::f32::consts::FRAC_PI_2 };
            let hair = Wave::wide([165.0 / short, 20.0 / short], turn, seed.wrapping_add(n), 1.0);
            self.flaps.push(Flap { at: at.to_vec(), side, long: w.max(h), fades: false, power, hair });
        };
        let (first, second) = if tall { (across, down) } else { (down, across) };
        add(&first, tall, 1.0, 1.0, 140);
        if four {
            add(&second[..2], !tall, 1.0, 0.85, 141);
            add(&second[1..], !tall, -1.0, 0.85, 142);
            self.cross = Some(mid);
        }
    }
    /// Załamanie od `a` do `b`. `to` leży po stronie, która się odgięła.
    fn line(&mut self, a: [f32; 2], b: [f32; 2], to: [f32; 2], power: f32, seed: u32) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dy).max(1.0);
        let along = [dx / long, dy / long];
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let side = ((to[0] - mid[0]) * -along[1] + (to[1] - mid[1]) * along[0]).signum();
        self.all.push(self.crease(mid, along, [-along[1] * side, along[0] * side], long * 0.75, 0.0, power, seed));
    }
    #[allow(clippy::too_many_arguments)]
    fn crease(&self, at: [f32; 2], along: [f32; 2], across: [f32; 2], half: f32, bow: f32, power: f32, seed: u32) -> Crease {
        let hair = Wave::wide([165.0 / self.short, 20.0 / self.short], (-along[1]).atan2(along[0]), seed.wrapping_add(94), 1.0);
        Crease { at, along, across, half, bow, power, hair }
    }
    /// Załamania, które wychodzą z brzegu i do niego wracają. Drugie jest mniejsze i na innym boku, żeby nie powstał wzór.
    fn flaps(&mut self, many: i32, w: f32, h: f32, seed: u32) {
        let short = self.short;
        let first = (random(3, 80, seed) * 4.0) as i32;
        for i in 0..many {
            let r = |n: i32| random(10 + i, n, seed);
            let side = (first + i * (1 + (r(0) * 3.0) as i32)) % 4;
            let all = if side % 2 == 0 { w } else { h };
            let size = if i == 0 { 1.0 } else { 0.4 + 0.25 * r(12) };
            let long = ((0.32 + 0.22 * r(1)) * short * size).min(all * 0.8);
            let deep = (0.045 + 0.032 * r(3)) * short * size;
            let from = mix(0.06 * all, all * 0.94 - long, r(2)).max(0.0);
            // miejsce wzdłuż krawędzi i w głąb zdjęcia
            let place = |t: f32, d: f32| match side {
                0 => [t, d],
                1 => [w - d, t],
                2 => [t, h - d],
                _ => [d, t],
            };
            let turn = if side % 2 == 0 { 0.0 } else { std::f32::consts::FRAC_PI_2 };
            // jeden koniec schodzi stromo, a drugi łagodnie
            let (a, b) = if r(4) < 0.5 { (0.1 + 0.08 * r(5), 0.24 + 0.16 * r(6)) } else { (0.24 + 0.16 * r(6), 0.1 + 0.08 * r(5)) };
            let out = -0.012 * short;
            let marks = [
                (0.0, out),
                (a, deep * (0.8 + 0.25 * r(7))),
                (mix(a, 1.0 - b, 0.35 + 0.3 * r(8)), deep * (0.95 + 0.25 * r(9))),
                (1.0 - b, deep * (0.62 + 0.3 * r(10))),
                (1.0, out),
            ];
            let mut path = |marks: &[(f32, f32)], power: f32, fades: bool, n: u32| {
                let at: Vec<_> = marks.iter().map(|(t, d)| place(from + long * t, *d)).collect();
                let way: f32 = at.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
                let hair = Wave::wide([165.0 / short, 20.0 / short], turn, seed.wrapping_add(n + i as u32), 1.0);
                self.flaps.push(Flap { at, side: if side >= 2 { 1.0 } else { -1.0 }, long: way.max(1.0), fades, power, hair });
            };
            let power = 0.75 + 0.25 * r(11);
            path(&marks, power, r(13) < 0.35, 120);
            if r(14) < 0.55 {
                // odnoga: papier pękł jeszcze raz, od załomu z powrotem do krawędzi
                let (t, d) = marks[1];
                path(&[(t, d), (mix(t, marks[2].0, 0.7), d * (0.5 + 0.2 * r(15))), (mix(t, 1.0, 0.5 + 0.2 * r(16)), out)], power * 0.6, r(17) < 0.6, 130);
            }
        }
    }
    /// Krótkie załamania wzdłuż brzegów: tam, gdzie odbitkę trzymano, wciskano do albumu i gdzie wystawała z pliku.
    fn rim(&mut self, many: i32, w: f32, h: f32, seed: u32) {
        let short = self.short;
        for i in 0..many {
            let r = |n: i32| random(i, n, seed);
            // boki po kolei, żeby wszystkie załamania nie trafiły na jeden
            let side = (i + (random(0, 99, seed) * 4.0) as i32) % 4;
            let (long, flat) = if side % 2 == 0 { (w, true) } else { (h, false) };
            let half = (0.09 + 0.3 * r(1) * r(2)) * long;
            let deep = (0.01 + 0.06 * r(3) * r(3)) * short;
            let t = mix(half * 0.4, long - half * 0.4, r(4));
            let far = side == 1 || side == 2;
            let at = if flat { [t, if far { h - deep } else { deep }] } else { [if far { w - deep } else { deep }, t] };
            let out = if far { 1.0 } else { -1.0 };
            let tilt = (r(5) - 0.5) * 0.09;
            let along = if flat { [tilt.cos(), tilt.sin()] } else { [tilt.sin(), tilt.cos()] };
            let side_of = if flat { along[0] } else { along[1] } * out;
            let across = if flat { [-along[1] * side_of, along[0] * side_of] } else { [along[1] * side_of, -along[0] * side_of] };
            // końce zwykle dochodzą do brzegu, bo papier odgina się płatem
            let bow = deep * (0.6 * r(6) - 0.1);
            let power = 0.45 + 0.55 * r(7);
            self.all.push(self.crease(at, along, across, half, bow, power, seed.wrapping_add(i as u32 * 11)));
            if r(8) < 0.45 {
                // drugie, słabsze załamanie obok, bo papier rzadko pęka tylko raz
                let off = (0.007 + 0.012 * r(9)) * short;
                let by = [at[0] - across[0] * off + along[0] * half * (r(10) - 0.5), at[1] - across[1] * off + along[1] * half * (r(10) - 0.5)];
                self.all.push(self.crease(by, along, across, half * 0.55, bow * 0.4, power * 0.55, seed.wrapping_add(i as u32 * 11 + 5)));
            }
        }
    }
    /// Cieniuje papier przy załamaniach i zwraca, jak bardzo są przetarte. `photo`: na papierze jest emulsja, która pęka.
    pub(super) fn put(&self, c: &mut [f32; 3], x: f32, y: f32, wear: f32, photo: bool) -> f32 {
        let mut bare = 0.0f32;
        let near = 0.075 * self.short;
        for f in &self.all {
            let (dx, dy) = (x - f.at[0], y - f.at[1]);
            let u = (dx * f.along[0] + dy * f.along[1]) / f.half;
            let off = dx * f.across[0] + dy * f.across[1];
            if u.abs() >= 1.0 || off.abs() > near + f.bow.abs() {
                continue;
            }
            let d = (off - f.bow * u * u + self.shake[0].at(x, y) * f.across[0] + self.shake[1].at(x, y) * f.across[1]) / self.short;
            bare = bare.max(self.draw(c, x, y, d, u.abs(), f.power, &f.hair, wear, photo));
        }
        for f in &self.flaps {
            let (d, u) = f.near(x + self.shake[0].at(x, y), y + self.shake[1].at(x, y));
            if d.abs() < near {
                bare = bare.max(self.draw(c, x, y, d / self.short, if f.fades { u } else { 0.0 }, f.power, &f.hair, wear, photo));
            }
        }
        if let Some(p) = self.cross {
            // przetarcie rozchodzi się wzdłuż obu zgięć, więc jest gwiazdką, a nie kropką
            let [dx, dy] = [(x - p[0] + 1.5 * self.shake[0].at(x, y)) / self.short, (y - p[1] + 1.5 * self.shake[1].at(x, y)) / self.short];
            if dx.hypot(dy) < 0.04 {
                let far = (dx.abs().sqrt() + dy.abs().sqrt()).powi(2);
                let torn = 0.0085 + 0.0035 * self.rag.at(x, y) + 0.0045 * (self.flake[0].at(x, y) + self.flake[1].at(x, y));
                bare = bare.max(step(torn + 0.0012, torn - 0.0012, far));
            }
        }
        bare
    }
    /// Jedno załamanie w odległości `d`. `end` rośnie do 1 na jego końcach, gdzie zanika.
    #[allow(clippy::too_many_arguments)]
    fn draw(&self, c: &mut [f32; 3], x: f32, y: f32, d: f32, end: f32, power: f32, hair: &Wave, wear: f32, photo: bool) -> f32 {
        let rag = self.rag.at(x, y);
        let k = power * step(1.0, 0.62, end + 0.08 * rag);
        if k <= 0.0 {
            return 0.0;
        }
        // odgięta część łapie światło inaczej niż reszta, a tuż przy linii papier jest wybrzuszony
        let side = d / (d.abs() + 0.0007);
        let tone = 0.15 * (-d.abs() * 120.0).exp() + 0.055 * (-d.abs() * 21.0).exp() * step(0.07, 0.035, d.abs());
        *c = c.map(|v| v * (1.0 + wear * k * tone * side));
        if d.abs() > 0.024 {
            return 0.0;
        }
        let gaps = self.gaps.at(x, y);
        let line = (d + self.fine.at(x, y) / self.short).abs();
        // cienka rysa, która tylko miejscami otwiera się szerzej
        let wide = (0.00022 + 0.00062 * k) * (1.15 * rag + 1.0 * gaps).clamp(-1.6, 1.7).exp();
        let soft = (0.45 / self.short).max(0.00035);
        let crack = (1.0 - step(wide - soft, wide + soft, line)) * step(-0.7, 0.05, gaps + 0.5 * rag + 0.55 * k);
        if !photo {
            return crack * (0.35 + 0.5 * k);
        }
        // przy samej linii emulsja odpada płatkami, a dalej pęka drobno w poprzek
        let flakes = self.flake[0].at(x, y) + self.flake[1].at(x, y) + 0.35 * gaps;
        let hold = 1.0 + d.abs() / (0.0036 * k + 0.0004) * 0.6;
        let flake = step(hold, hold + 0.22, flakes + 0.45 * k);
        let hair = (1.0 - step(0.03, 0.13, hair.at(x, y).abs())) * (-d.abs() / (0.0052 * k + 0.0004)).exp() * 0.62;
        crack.max(flake).max(hair) * (0.35 + 0.65 * k)
    }
}

/// Kolor odsłoniętego papieru. Na białym brzegu pęknięcie widać tylko jako lekko zabrudzoną rysę.
pub(super) fn laid_bare(c: [f32; 3], fibre: f32) -> [f32; 3] {
    let light = step(0.62, 0.86, c[0].min(c[1]).min(c[2]));
    blend(BARE.map(|v| v * (1.0 + 0.03 * fibre)), [c[0] * 0.86, c[1] * 0.845, c[2] * 0.82], light)
}
