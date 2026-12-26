//! Brud i plamy na odbitce: zacieki po wodzie i drobne rdzawe plamki, jak piasek. Leżą także na ramce.
use super::{Field, Stain, StainKind, Wave, blend, mix, random, step};

/// Jeden ślad i prostokąt, w którym się mieści.
struct Mark {
    from: [f32; 2],
    to: [f32; 2],
    at: [f32; 2],
    r: f32,
    /// Od 0 do 1, inne dla każdego śladu.
    own: f32,
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Water,
    Rust,
}

pub(super) struct Stains {
    marks: Vec<Mark>,
    power: f32,
    /// Kształt brzegu zacieku, od dużych zatok po drobne ząbki.
    shore: [Field; 2],
    /// Nierówne wsiąkanie.
    patch: Field,
}

impl Stains {
    pub(super) fn new(s: &Stain, w: f32, h: f32, seed: u32) -> Self {
        let short = w.min(h);
        let big = 2.6f32.powf((s.size - 0.5) * 1.6);
        let mut marks = Vec::new();
        let mut add = |kind: Kind, at: [f32; 2], r: f32, own: f32, room: f32| {
            marks.push(Mark { from: at.map(|v| v - room), to: at.map(|v| v + room), at, r, own, kind });
        };
        let on = |k: StainKind| s.kind == k || s.kind == StainKind::Mixed;
        // w mieszance są oba naraz, więc każdego trochę mniej
        let some = s.amount * if s.kind == StainKind::Mixed { 0.75 } else { 1.0 };
        let r = |i: i32, n: u32| random(i, n as i32, seed);
        if on(StainKind::Water) {
            // kilka dużych, które często wchodzą od brzegu, i drobne krople obok nich
            for i in (0..6).filter(|i| r(*i, 100) < some * 1.25 - 0.06 * *i as f32) {
                let along = r(i, 101);
                let out = r(i, 102) * 0.16 - 0.05;
                let at = match (r(i, 103) * 4.0) as i32 {
                    0 => [along * w, out * short],
                    1 => [along * w, h - out * short],
                    2 => [out * short, along * h],
                    _ => [w - out * short, along * h],
                };
                let size = (0.1 + 0.17 * r(i, 104)) * big * short;
                add(Kind::Water, at, size, r(i, 105), size * 1.6);
                for j in (0..5).map(|j| i * 10 + j + 40).filter(|j| r(*j, 106) < 0.35 + 0.4 * some) {
                    let (a, far) = (r(j, 107) * std::f32::consts::TAU, size * (1.25 + 0.9 * r(j, 108)));
                    let drop = (0.006 + 0.022 * r(j, 109) * r(j, 110)) * big * short;
                    add(Kind::Water, [at[0] + a.cos() * far, at[1] + a.sin() * far], drop, r(j, 111), drop * 1.6);
                }
            }
        }
        if on(StainKind::Rust) {
            let cell = short / 13.0;
            for (i, j) in (0..=(h / cell) as i32).flat_map(|j| (0..=(w / cell) as i32).map(move |i| (i, j))) {
                let r = |n: u32| random(i, j, seed.wrapping_add(n));
                // plamki rosną skupiskami
                let heap = random(i / 3, j / 3, seed.wrapping_add(139));
                if r(130) > some * (0.12 + 1.0 * heap * heap) {
                    continue;
                }
                let at = [(i as f32 + r(131)) * cell, (j as f32 + r(132)) * cell];
                let size = (0.0016 + 0.0105 * r(133) * r(134) * r(134)) * big * short;
                add(Kind::Rust, at, size, r(135), size * 3.2 + 1.0);
            }
        }
        let n = |n: u32| seed.wrapping_add(n);
        let wave = |f: f32, i: u32, gain: f32| Field::wave(w, h, f / short, Wave::new(f / short, 0.3 + i as f32, n(i), gain));
        Self {
            marks,
            power: s.power,
            shore: [Field::cloud(w, h, 5.0 / short, n(160)), wave(60.0, 164, 0.012)],
            patch: Field::cloud(w, h, 13.0 / short, n(165)),
        }
    }
    /// Ślady z tego wiersza, żeby nie sprawdzać wszystkich w każdym punkcie.
    pub(super) fn row(&self, y: f32) -> Row<'_> {
        Row(self.marks.iter().filter(|m| (m.from[1]..m.to[1]).contains(&y)).collect())
    }
    pub(super) fn put(&self, c: &mut [f32; 3], row: &Row, x: f32, y: f32) {
        for m in &row.0 {
            if (m.from[0]..m.to[0]).contains(&x) {
                match m.kind {
                    Kind::Water => self.water(c, m, x, y),
                    Kind::Rust => self.rust(c, m, x, y),
                }
            }
        }
    }
    /// Zaciek: w środku lekko zżółknięty, a brud zebrał się na brzegu, gdzie woda wyschła na końcu.
    fn water(&self, c: &mut [f32; 3], m: &Mark, x: f32, y: f32) {
        let far = (x - m.at[0]).hypot(y - m.at[1]);
        let d = far / m.r * (1.0 + 0.55 * self.shore[0].at(x, y) + self.shore[1].at(x, y)) - 1.0;
        if d > 0.12 {
            return;
        }
        // na zewnątrz ostro, do środka łagodnie; duża plama schła na raty
        let thin = 0.0035 * (m.to[0] - m.from[0]) / m.r / 3.2;
        let line = |d: f32, k: f32| if d > 0.0 { (-d / (thin * 2.5)).exp() } else { (d / (0.035 * k)).exp() * 0.75 + 0.25 * (d / 0.16).exp() };
        let mut rim = line(d, 1.0);
        if m.own > 0.35 {
            rim = rim.max(line(d + 0.17 + 0.1 * m.own, 0.8) * 0.5);
        }
        let wet = step(0.02, -0.03, d);
        let soak = 0.75 + 0.6 * self.patch.at(x, y);
        *c = std::array::from_fn(|i| c[i] * (1.0 - self.power * wet * soak * [0.05, 0.085, 0.16][i]));
        // na ciemnym zdjęciu osad jest jaśniejszy od tła, na jasnym ciemniejszy
        *c = blend(*c, [0.5, 0.385, 0.235], (rim * soak * self.power * 0.62).clamp(0.0, 0.85));
    }
    /// Rdzawa plamka starego papieru: ciemny środek i miękka obwódka.
    fn rust(&self, c: &mut [f32; 3], m: &Mark, x: f32, y: f32) {
        let far = (x - m.at[0]).hypot(y - m.at[1]) / m.r * (1.0 + 0.9 * self.shore[1].at(x, y) * 12.0 + 0.5 * self.patch.at(x, y));
        let k = (step(1.25, 0.55, far) * 0.72 + 0.34 * (-far * far * 0.42).exp()) * mix(0.55, 1.0, m.own) * self.power * 1.15;
        *c = blend(*c, [0.43, 0.245, 0.115], k.clamp(0.0, 0.88));
    }
}
#[derive(Default)]
pub(super) struct Row<'a>(Vec<&'a Mark>);
