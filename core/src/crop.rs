//! Kadrowanie: wykrycie przechyłu, propozycja kadru i zapis przyciętej kopii JPG.
use crate::analyze::{Gray, detail, gray, shrink_rgb};
use crate::faces::{self, Face, main_faces};
use image::RgbImage;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Prostokąt na zdjęciu obróconym wokół środka o `angle` stopni zgodnie z ruchem wskazówek zegara.
/// Pozycja środka i rozmiar są ułamkami szerokości i wysokości zdjęcia; `x` = `y` = 0 to jego środek.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub angle: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Crop {
    pub const FULL: Self = Self { angle: 0.0, x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    /// Czy cały prostokąt leży na zdjęciu o wymiarach `w` × `h`, z małą tolerancją na zaokrąglenia podglądu.
    pub fn fits(&self, w: f32, h: f32) -> bool {
        let all = [self.angle, self.x, self.y, self.w, self.h];
        all.iter().all(|v| v.is_finite()) && self.angle.abs() <= 45.0 && self.w > 0.0 && self.h > 0.0 && {
            let t = Turn::new(self.angle);
            let (px, py) = t.back(self.x * w, self.y * h);
            let (ex, ey) = t.extent(self.w * w / 2.0, self.h * h / 2.0);
            let spare = 1.0 + 0.001 * w.max(h);
            px.abs() + ex <= w / 2.0 + spare && py.abs() + ey <= h / 2.0 + spare
        }
    }
}

/// Obrót wokół środka zdjęcia; oś y w dół, jak w CSS.
#[derive(Clone, Copy)]
struct Turn {
    s: f32,
    c: f32,
}

impl Turn {
    fn new(deg: f32) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        Self { s, c }
    }
    fn go(self, x: f32, y: f32) -> (f32, f32) {
        (self.c * x - self.s * y, self.s * x + self.c * y)
    }
    fn back(self, x: f32, y: f32) -> (f32, f32) {
        (self.c * x + self.s * y, self.c * y - self.s * x)
    }
    /// Połowa szerokości i wysokości, jaką obrócony prostokąt zajmuje na zdjęciu.
    fn extent(self, hw: f32, hh: f32) -> (f32, f32) {
        (hw * self.c.abs() + hh * self.s.abs(), hw * self.s.abs() + hh * self.c.abs())
    }
}

/// Prosty odcinek krawędzi, położenie względem środka zdjęcia.
struct Line {
    /// Odchylenie od poziomu lub pionu w stopniach.
    angle: f32,
    /// Odległość od środka w poprzek linii, w ułamkach dłuższego boku.
    off: f32,
    weight: f32,
}

const MAX_TILT: f32 = 8.0;

/// Proste odcinki bliskie poziomu i pionu: sąsiednie punkty krawędzi o podobnym kierunku.
fn lines(g: &Gray) -> [Vec<Line>; 2] {
    let (w, h) = (g.w, g.h);
    let long = w.max(h) as f32;
    // kierunek krawędzi 0..180° i jej siła; 0 poza krawędziami
    let mut edge = vec![(0f32, 0f32); w * h];
    let mut mags = Vec::new();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let p = |dx: usize, dy: usize| g.px[(y + dy - 1) * w + x + dx - 1];
            let gx = p(2, 0) + 2.0 * p(2, 1) + p(2, 2) - p(0, 0) - 2.0 * p(0, 1) - p(0, 2);
            let gy = p(0, 2) + 2.0 * p(1, 2) + p(2, 2) - p(0, 0) - 2.0 * p(1, 0) - p(2, 0);
            // większość kadru to nie krawędzie, a pierwiastek i kąt są drogie; próg z zapasem na zaokrąglenia
            if gx * gx + gy * gy < 0.0063 {
                continue;
            }
            let m = gx.hypot(gy);
            if m > 0.08 {
                edge[y * w + x] = ((gy.atan2(gx).to_degrees() + 90.0).rem_euclid(180.0), m);
                mags.push(m);
            }
        }
    }
    let mut out = [Vec::new(), Vec::new()];
    if mags.is_empty() {
        return out;
    }
    // na zdjęciu pełnym faktury liczą się tylko mocniejsze krawędzie
    let k = mags.len().saturating_sub(w * h / 8);
    let last = mags.len() - 1;
    let limit = *mags.select_nth_unstable_by(k.min(last), f32::total_cmp).1;
    let limit = if k == 0 { 0.0 } else { limit };
    let apart = |a: f32, b: f32| {
        let d = (a - b).abs();
        d.min(180.0 - d)
    };
    let mut stack = Vec::new();
    for i in 0..edge.len() {
        let (dir, m) = edge[i];
        // odchylenie od najbliższej osi
        let near = apart(dir, 0.0).min(apart(dir, 90.0));
        if m <= limit || near > MAX_TILT + 4.0 {
            continue;
        }
        let vertical = apart(dir, 90.0) < 45.0;
        stack.push((i, m));
        edge[i].1 = 0.0;
        let (mut n, mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
        while let Some((i, m)) = stack.pop() {
            // waga według siły krawędzi daje jej położenie dokładniejsze niż piksel
            let (x, y, m) = ((i % w) as f64, (i / w) as f64, f64::from(m * m));
            n += m;
            sx += m * x;
            sy += m * y;
            sxx += m * x * x;
            syy += m * y * y;
            sxy += m * x * y;
            for j in [i - w - 1, i - w, i - w + 1, i - 1, i + 1, i + w - 1, i + w, i + w + 1] {
                if edge[j].1 > limit && apart(edge[j].0, dir) < 9.0 {
                    stack.push((j, edge[j].1));
                    edge[j].1 = 0.0;
                }
            }
        }
        let (mx, my) = (sx / n, sy / n);
        let (vx, vy, vxy) = (sxx / n - mx * mx, syy / n - my * my, sxy / n - mx * my);
        let (mid, half) = ((vx + vy) / 2.0, (((vx - vy) / 2.0).powi(2) + vxy * vxy).sqrt());
        let len = (12.0 * (mid + half)).sqrt() as f32;
        let thick = (mid - half).max(0.0).sqrt() as f32;
        if len < 0.05 * long || thick > 1.2 + 0.004 * len {
            continue;
        }
        let along = (0.5 * (2.0 * vxy).atan2(vx - vy)).to_degrees() as f32;
        let (angle, off) = if vertical {
            // linia pionowa przechylona zgodnie z zegarem biegnie w dół w lewo
            (if along > 0.0 { along - 90.0 } else { along + 90.0 }, mx as f32 - w as f32 / 2.0)
        } else {
            (along, my as f32 - h as f32 / 2.0)
        };
        if angle.abs() <= MAX_TILT + 2.0 {
            out[usize::from(vertical)].push(Line { angle, off: off / long, weight: (len / long).powf(1.5) });
        }
    }
    out
}

/// Wspólny kąt linii, siła dowodu i czy jest jednoznaczny.
///
/// Linie zbiegające się w perspektywie mają kąt zależny od odległości od środka, a przechył
/// aparatu dodaje do wszystkich tyle samo. Szukamy więc kąta, jaki linie mają w środku kadru.
fn common(family: &[Line], slopes: std::ops::RangeInclusive<i32>) -> (f32, f32, bool) {
    let fit = |a: f32| {
        slopes
            .clone()
            .map(|k| {
                let k = k as f32 * 2.0;
                // bez zbieżności wystarczy słabszy dowód
                (1.0 - 0.02 * k.abs()) * family.iter().map(|l| l.weight * (-((l.angle - a - k * l.off) / 0.45).powi(2)).exp()).sum::<f32>()
            })
            .fold(0.0, f32::max)
    };
    let n = (MAX_TILT * 10.0) as i32;
    let all: Vec<(f32, f32)> = (-n..=n).map(|i| i as f32 / 10.0).map(|a| (a, fit(a))).collect();
    let best = all.iter().copied().max_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or_default();
    let next = all.iter().filter(|x| (x.0 - best.0).abs() > 1.2).map(|x| x.1).fold(0.0, f32::max);
    let total: f32 = family.iter().map(|l| l.weight).sum();
    (best.0, best.1, best.1 > 0.4 * total && next < 0.75 * best.1 && best.0.abs() < MAX_TILT - 0.2)
}

/// Lekko wygładzony obraz, bez ziarna i schodków po zmniejszaniu.
fn soften(g: &Gray) -> Gray {
    let (w, h) = (g.w, g.h);
    let mix = |a: f32, b: f32, c: f32| (a + 2.0 * b + c) / 4.0;
    let mut rows = g.px.clone();
    for (out, row) in rows.chunks_exact_mut(w).zip(g.px.chunks_exact(w)) {
        for (o, v) in out[1..].iter_mut().zip(row.windows(3)) {
            *o = mix(v[0], v[1], v[2]);
        }
    }
    let mut px = rows.clone();
    for y in 1..h - 1 {
        let (up, mid, down) = (&rows[(y - 1) * w..][..w], &rows[y * w..][..w], &rows[(y + 1) * w..][..w]);
        for (x, o) in px[y * w..][..w].iter_mut().enumerate() {
            *o = mix(up[x], mid[x], down[x]);
        }
    }
    Gray { w, h, px }
}

/// Obraz zmniejszony `k` razy z płynnym przejściem między punktami, więc proste linie zostają proste.
fn resample(g: &Gray, k: f32) -> Gray {
    let (w, h) = ((g.w as f32 * k) as usize, (g.h as f32 * k) as usize);
    let place = |i: usize, step: f32, n: usize| {
        let v = ((i as f32 + 0.5) * step - 0.5).clamp(0.0, n as f32 - 1.001);
        (v as usize, v.fract())
    };
    let cols: Vec<_> = (0..w).map(|x| place(x, g.w as f32 / w as f32, g.w)).collect();
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, v) = place(y, g.h as f32 / h as f32, g.h);
        let (top, low) = (&g.px[y0 * g.w..][..g.w], &g.px[(y0 + 1) * g.w..][..g.w]);
        px.extend(cols.iter().map(|&(x, u)| (top[x] * (1.0 - u) + top[x + 1] * u) * (1.0 - v) + (low[x] * (1.0 - u) + low[x + 1] * u) * v));
    }
    Gray { w, h, px }
}

/// Linie z dwóch rozmiarów obrazu. Pojedynczy pomiar potrafił zmienić zdanie po samym ponownym zapisie JPG.
fn steady(g: &Gray) -> [Vec<Line>; 2] {
    const SIZES: [f32; 2] = [0.8, 0.6];
    let g = soften(g);
    let mut out = [Vec::new(), Vec::new()];
    for k in SIZES {
        for (all, found) in out.iter_mut().zip(lines(&resample(&g, k))) {
            all.extend(found.into_iter().map(|l| Line { weight: l.weight / SIZES.len() as f32, ..l }));
        }
    }
    out
}

/// O ile stopni obrócić zdjęcie, żeby je wyprostować. Zero, gdy jest proste albo nie ma pewności.
pub fn straighten(g: &Gray) -> f32 {
    if g.w < 64 || g.h < 64 {
        return 0.0;
    }
    let [level, plumb] = steady(g);
    // Piony są pewniejsze: poziome krawędzie ołtarza, schodów czy ulicy widziane z ukosa biegną
    // skośnie także na prostym zdjęciu. Z poziomych wierzymy tylko długiemu horyzontowi.
    let (v, vs, v_sure) = common(&plumb, -6..=6);
    let (h, hs, h_sure) = common(&level, -1..=1);
    // im większa poprawka, tym mocniejszego dowodu wymaga
    let a = if v_sure && vs > 0.08 + 0.02 * v.abs() {
        v
    } else if h_sure && hs > 0.25 && (vs < 0.08 || (v - h).abs() < 1.5) {
        h
    } else {
        0.0
    };
    if a.abs() < 0.25 { 0.0 } else { -a }
}

/// Środki pól zdjęcia i ich udział w szczegółach całości.
fn interest(g: &Gray) -> Vec<(f32, f32, f32)> {
    let tile = (g.w.max(g.h) / 32).max(4);
    let cols = g.w / tile;
    // pierwiastek z amplitudy, żeby jeden kontrastowy fragment nie przesłonił reszty
    let d: Vec<f32> = detail(g, tile).into_iter().map(|v| v.powf(0.25)).collect();
    let floor = d.iter().copied().fold(0.0, f32::max) * 0.25;
    let sum: f32 = d.iter().map(|v| (v - floor).max(0.0)).sum::<f32>().max(1e-6);
    d.iter().enumerate().map(|(i, v)| (((i % cols) as f32 + 0.5) * tile as f32, ((i / cols) as f32 + 0.5) * tile as f32, (v - floor).max(0.0) / sum)).collect()
}

/// Wynik oględzin kadru do oceny zdjęcia.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Framing {
    /// Poprawność kadru, 0..100. Setka znaczy, że nie znaleziono błędów.
    pub score: f32,
    /// O ile stopni trzeba obrócić zdjęcie, żeby było proste.
    pub tilt: f32,
    /// Główne twarze ucięte lub dotykające brzegu.
    pub cut: u32,
    /// Położenie głównego tematu w ułamkach szerokości i wysokości.
    pub spot: [f32; 2],
}

/// Ogląda zdjęcie ustawione prosto i zmniejszone tak jak dla [`faces::detect`].
pub fn framing(small: &RgbImage, found: &[Face]) -> Framing {
    let g = gray(small);
    let tilt = straighten(&g);
    let main = main_faces(found);
    if main.is_empty() {
        // bez ludzi tematem jest miejsce, wokół którego skupiają się szczegóły
        let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
        if g.w >= 64 && g.h >= 64 {
            for p in interest(&g) {
                x += p.0 / g.w as f32 * p.2 * p.2;
                y += p.1 / g.h as f32 * p.2 * p.2;
                n += p.2 * p.2;
            }
        }
        let spot = if n > 0.0 { [x / n, y / n] } else { [0.5, 0.5] };
        return Framing { score: 100.0 - lean(tilt), tilt, cut: 0, spot };
    }
    let (mut worst, mut sum, mut cut) = (0f32, 0.0, 0);
    for f in main {
        // brakujące miejsce w szerokościach twarzy; nad twarzą trzeba jeszcze zmieścić włosy
        let near = (0.25 - f.x / f.w).max(0.25 - (1.0 - f.x - f.w) / f.w).max(0.4 - f.y / f.h).max(0.3 - (1.0 - f.y - f.h) / f.h).clamp(0.0, 0.6) / 0.6;
        worst = worst.max(near);
        sum += near;
        cut += u32::from(near > 0.4);
    }
    let n = main.len() as f32;
    let [x0, x1] = [main.iter().map(|f| f.x).fold(1.0, f32::min), main.iter().map(|f| f.x + f.w).fold(0.0, f32::max)];
    let y = main.iter().map(|f| f.y + f.h * 0.45).sum::<f32>() / n;
    // pusta górna połowa nad głowami albo twarze przy samym dole
    let low = ((y - 0.62) / 0.3).clamp(0.0, 1.0);
    let score = (100.0 - 45.0 * worst - 25.0 * sum / n - 25.0 * low - lean(tilt)).max(0.0);
    Framing { score, tilt, cut, spot: [(x0 + x1) / 2.0, y] }
}

/// Kara za przechył. Niewielka, bo łatwo go poprawić, a na części zdjęć nie da się go zmierzyć.
fn lean(tilt: f32) -> f32 {
    (tilt.abs() * 5.0).min(25.0)
}

/// Miejsca w kadrze, w których wzorzec kompozycji umieszcza temat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    /// Środek albo trójpodział, zależnie od tego, co bliżej.
    #[default]
    Auto,
    Thirds,
    Golden,
    Center,
}

impl Pattern {
    fn away(self, v: f32) -> f32 {
        let at: &[f32] = match self {
            Self::Auto => &[1.0 / 3.0, 0.5, 2.0 / 3.0],
            Self::Thirds => &[1.0 / 3.0, 2.0 / 3.0],
            Self::Golden => &[0.382, 0.618],
            Self::Center => &[0.5],
        };
        at.iter().map(|t| (v - t).abs()).fold(f32::MAX, f32::min)
    }
}

/// Rzeczy potrzebne do ułożenia kadru, w pikselach względem środka obróconego zdjęcia.
struct Scene {
    w: f32,
    h: f32,
    turn: Turn,
    /// Środek, połowa szerokości i połowa wysokości twarzy.
    faces: Vec<[f32; 4]>,
    /// Położenie i udział pola w szczegółach całego zdjęcia.
    interest: Vec<(f32, f32, f32)>,
    pattern: Pattern,
}

/// Lewa, górna, prawa i dolna krawędź.
type Area = [f32; 4];

impl Scene {
    fn new(g: &Gray, faces: &[Face], angle: f32, pattern: Pattern) -> Self {
        let (w, h, turn) = (g.w as f32, g.h as f32, Turn::new(angle));
        // osoby w tle są dużo mniejsze i nie muszą zostać w kadrze
        let area = |f: &Face| f.w * f.h;
        let big = faces.first().map_or(0.0, area);
        let faces = faces
            .iter()
            .filter(|f| area(f) >= 0.12 * big)
            .map(|f| {
                let (x, y) = turn.go((f.x + f.w / 2.0 - 0.5) * w, (f.y + f.h / 2.0 - 0.5) * h);
                [x, y, f.w * w / 2.0, f.h * h / 2.0]
            })
            .collect();
        let interest = interest(g)
            .into_iter()
            .map(|(x, y, v)| {
                let (x, y) = turn.go(x - w / 2.0, y - h / 2.0);
                (x, y, v)
            })
            .collect();
        Self { w, h, turn, faces, interest, pattern }
    }

    /// Połowa szerokości i wysokości największego kadru o proporcjach `ratio` na środku.
    fn largest(&self, ratio: f32) -> (f32, f32) {
        let (ex, ey) = self.turn.extent(ratio, 1.0);
        let hh = (self.w / 2.0 / ex).min(self.h / 2.0 / ey);
        (hh * ratio, hh)
    }

    /// Miejsce potrzebne ludziom: włosy, ramiona i kawałek tułowia.
    fn people(&self) -> Option<Area> {
        self.faces
            .iter()
            .map(|&[x, y, w, h]| [x - 3.6 * w, y - 2.4 * h, x + 3.6 * w, y + 8.0 * h])
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    }

    /// Im mniej, tym lepszy kadr. `zoom` to udział pola największego możliwego kadru.
    fn cost(&self, c: Area, zoom: f32) -> f32 {
        let (cw, ch) = (c[2] - c[0], c[3] - c[1]);
        let kept: f32 = self.interest.iter().filter(|p| p.0 > c[0] && p.0 < c[2] && p.1 > c[1] && p.1 < c[3]).map(|p| p.2).sum();
        let lost = 1.0 - kept;
        let Some(p) = self.people() else {
            // widok: odcinamy tylko prawie puste brzegi i lekko porządkujemy środek ciężkości
            let (mut x, mut y) = (0.0, 0.0);
            for q in self.interest.iter().filter(|q| q.0 > c[0] && q.0 < c[2] && q.1 > c[1] && q.1 < c[3]) {
                x += (q.0 - c[0]) / cw * q.2;
                y += (q.1 - c[1]) / ch * q.2;
            }
            let n = kept.max(1e-6);
            return 1.5 * lost + 0.5 * zoom + (if self.pattern == Pattern::Auto { 0.15 } else { 0.5 }) * (self.pattern.away(x / n) + self.pattern.away(y / n));
        };
        // twarz ucięta albo przyklejona do brzegu jest gorsza niż każdy inny błąd
        let mut cut = 0.0;
        for &[x, y, w, h] in &self.faces {
            let near = ((c[0] - (x - 1.7 * w)) / w).max((x + 1.7 * w - c[2]) / w).max((c[1] - (y - 1.9 * h)) / h).max((y + 1.6 * h - c[3]) / h);
            cut += near.clamp(0.0, 2.0);
        }
        let missing = [c[0] - p[0], c[1] - p[1], p[2] - c[2], p[3] - c[3]].map(|v| v.max(0.0));
        let body = (missing[0] + missing[2]) / cw + (missing[1] + missing[3]) / ch;
        let fill = ((p[2] - p[0]) / cw).max((p[3] - p[1]) / ch).min(1.0);
        let n = self.faces.len() as f32;
        let (fx, fy) = (self.faces.iter().map(|f| f[0]).sum::<f32>() / n, self.faces.iter().map(|f| f[1]).sum::<f32>() / n);
        let (px, py) = ((fx - c[0]) / cw, (fy - c[1]) / ch);
        let side = if self.faces.len() == 1 { self.pattern.away(px) } else { (((p[0] + p[2]) / 2.0 - c[0]) / cw - 0.5).abs() };
        // twarze najlepiej wyglądają nieco powyżej środka, w grupie rzędy same wypełniają kadr
        let level = ((py - 0.38).abs() - 0.05).max(0.0);
        2.0 * cut + 0.8 * body + 1.6 * level + 0.6 * side + 0.7 * (0.72 - fill).max(0.0) + 0.35 * lost + 0.2 * (1.0 - zoom)
    }

    /// Temat zdjęcia: środek twarzy, a bez ludzi miejsce, wokół którego skupiają się szczegóły.
    fn subject(&self) -> (f32, f32) {
        let mean = |points: &mut dyn Iterator<Item = (f32, f32, f32)>| {
            let (x, y, n) = points.fold((0.0, 0.0, 0.0), |s, p| (s.0 + p.0 * p.2, s.1 + p.1 * p.2, s.2 + p.2));
            if n > 0.0 { (x / n, y / n) } else { (0.0, 0.0) }
        };
        if self.faces.is_empty() {
            mean(&mut self.interest.iter().map(|p| (p.0, p.1, p.2 * p.2)))
        } else {
            mean(&mut self.faces.iter().map(|f| (f[0], f[1], 1.0)))
        }
    }

    /// Ile ważnych twarzy mieści się w całości, z miejscem na włosy i choć część ramion.
    fn kept(&self, c: Area) -> usize {
        self.faces.iter().filter(|&&[x, y, w, h]| x - 2.4 * w >= c[0] && x + 2.4 * w <= c[2] && y - 1.6 * h >= c[1] && y + 1.6 * h <= c[3]).count()
    }

    /// Najlepszy kadr z tematem dokładnie w jednym z miejsc `spots` (ułamki kadru i kara za gorsze miejsce).
    /// `sizes` to najmniejszy i największy rozmiar względem całego zdjęcia. `None`, gdy taki kadr wychodzi poza zdjęcie.
    fn place(&self, ratio: f32, spots: &[(f32, f32, f32)], sizes: [f32; 2]) -> Option<Area> {
        let ((mw, mh), (sx, sy)) = (self.largest(ratio), self.subject());
        let steps = ((sizes[1] - sizes[0]) / 0.02).round().max(0.0) as usize;
        let mut best: Option<(f32, Area)> = None;
        for k in (0..=steps).map(|i| sizes[1] - 0.02 * i as f32) {
            let (hw, hh) = (mw * k, mh * k);
            let (ex, ey) = self.turn.extent(hw, hh);
            for &(fx, fy, worse) in spots {
                let (x, y) = (sx + (1.0 - 2.0 * fx) * hw, sy + (1.0 - 2.0 * fy) * hh);
                let (px, py) = self.turn.back(x, y);
                if px.abs() + ex > self.w / 2.0 || py.abs() + ey > self.h / 2.0 {
                    continue;
                }
                let area = [x - hw, y - hh, x + hw, y + hh];
                let cost = self.cost(area, k * k) + worse;
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, area));
                }
            }
        }
        best.map(|b| b.1)
    }

    fn crop(&self, a: Area, angle: f32) -> Crop {
        Crop { angle, x: (a[0] + a[2]) / 2.0 / self.w, y: (a[1] + a[3]) / 2.0 / self.h, w: (a[2] - a[0]) / self.w, h: (a[3] - a[1]) / self.h }
    }

    /// Kadry do wyboru dla zdjęcia o proporcjach `ratio`. Zasada, której nie da się spełnić bez ucinania ludzi, jest pomijana.
    fn ideas(&self, ratio: f32, angle: f32) -> Ideas {
        let people = !self.faces.is_empty();
        let (mw, mh) = self.largest(ratio);
        let whole = [-mw, -mh, mw, mh];
        let all = self.kept(whole);
        // człowiekowi zostawiamy głowę w górnej części kadru, widok może mieć temat także niżej
        let rows = |line: f32| -> Vec<(f32, f32)> {
            if people { vec![(line, 0.0), (0.42, 0.06), (0.47, 0.1)] } else { vec![(line, 0.0), (1.0 - line, 0.0), (0.5, 0.06)] }
        };
        let cross =
            |line: f32| -> Vec<(f32, f32, f32)> { [line, 1.0 - line].into_iter().flat_map(|x| rows(line).into_iter().map(move |(y, k)| (x, y, k))).collect() };
        let middle: Vec<_> = if people { [0.38, 0.42, 0.46, 0.5].map(|y| (0.5, y, 0.0)).to_vec() } else { vec![(0.5, 0.5, 0.0)] };
        let sizes = [if people { 0.56 } else { 0.66 }, 1.0];
        let mut areas = Vec::new();
        if angle != 0.0 {
            areas.push((Kind::Level, Some(whole)));
        }
        areas.push((Kind::Thirds, self.place(ratio, &cross(1.0 / 3.0), sizes)));
        areas.push((Kind::Golden, self.place(ratio, &cross(0.382), sizes)));
        areas.push((Kind::Center, self.place(ratio, &middle, sizes)));
        if let Some(p) = self.people() {
            // tyle, żeby zmieścili się ludzie, ale nie mniej niż mniej więcej jedna dziesiąta zdjęcia
            let k = (((p[2] - p[0]) / 2.0 / mw).max((p[3] - p[1]) / 2.0 / mh) * 1.04).max(0.32);
            if k < 0.85 {
                let near: Vec<_> = [0.5, 1.0 / 3.0, 2.0 / 3.0].into_iter().flat_map(|x| [1.0 / 3.0, 0.38, 0.44].map(|y| (x, y, 0.0))).collect();
                areas.push((Kind::Close, self.place(ratio, &near, [k, (k + 0.1).min(0.9)])));
            }
        }
        // format inny niż w zdjęciu; szeroki pas z pionowego zdjęcia to już prawie nic
        let shape = |kind, r: f32| {
            ((ratio - r).abs() > 0.03).then(|| self.compose(r, angle)).map(|c| {
                let (x, y, w, h) = (c.x * self.w, c.y * self.h, c.w * self.w / 2.0, c.h * self.h / 2.0);
                (kind, Some([x - w, y - h, x + w, y + h]))
            })
        };
        areas.extend(shape(Kind::Tall, 0.8));
        areas.extend(shape(Kind::Wide, 16.0 / 9.0).filter(|_| ratio > 1.0));

        let (sx, sy) = self.subject();
        let mut list: Vec<(Idea, f32)> = Vec::new();
        for (kind, a) in areas.into_iter().filter_map(|(k, a)| Some((k, a?))) {
            let crop = self.crop(a, angle);
            let same = |b: &Crop| [crop.x - b.x, crop.y - b.y, crop.w - b.w, crop.h - b.h].iter().all(|v| v.abs() < 0.012);
            if self.kept(a) < all || angle == 0.0 && same(&Crop::FULL) || list.iter().any(|i| same(&i.0.crop)) {
                continue;
            }
            let spot = [(sx - a[0]) / (a[2] - a[0]), (sy - a[1]) / (a[3] - a[1])];
            // inne proporcje to wybór użytkownika, a zbliżenie to inne zdjęcie, więc program sam ich nie poleca
            let cost = if matches!(kind, Kind::Level | Kind::Thirds | Kind::Golden | Kind::Center) {
                self.cost(a, (a[2] - a[0]).powi(2) / (4.0 * mw * mw))
            } else {
                f32::MAX
            };
            list.push((Idea { kind, crop, spot }, cost));
        }
        let plain = self.cost(whole, 1.0) - self.gain();
        let base = if angle == 0.0 { Kind::Keep } else { Kind::Level };
        let best = list.iter().filter(|i| i.1 < plain).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(base, |i| i.0.kind);
        list.push((Idea { kind: Kind::Keep, crop: Crop::FULL, spot: [0.5, 0.5] }, f32::MAX));
        Ideas { best, faces: self.faces.len(), list: list.into_iter().map(|i| i.0).collect() }
    }

    /// Drobna poprawa nie jest warta ruszania kadru, który wybrał fotograf.
    fn gain(&self) -> f32 {
        if self.faces.is_empty() && self.pattern == Pattern::Auto { 0.05 } else { 0.03 }
    }

    /// Kadr o proporcjach `ratio`: szerokość do wysokości.
    fn compose(&self, ratio: f32, angle: f32) -> Crop {
        let (mw, mh) = self.largest(ratio);
        let least = if self.faces.is_empty() { 0.8 } else { 0.7 };
        let mut best: Option<(f32, Area)> = None;
        let mut plain = f32::MAX;
        for step in 0.. {
            let k = 1.0 - 0.03 * step as f32;
            if k < least {
                break;
            }
            let (hw, hh) = (mw * k, mh * k);
            let (ex, ey) = self.turn.extent(hw, hh);
            let (rx, ry) = ((self.w / 2.0 - ex).max(0.0), (self.h / 2.0 - ey).max(0.0));
            for iy in -6..=6 {
                for ix in -6..=6 {
                    let (x, y) = self.turn.go(rx * ix as f32 / 6.0, ry * iy as f32 / 6.0);
                    let area = [x - hw, y - hh, x + hw, y + hh];
                    let cost = self.cost(area, k * k);
                    if step == 0 && ix == 0 && iy == 0 {
                        plain = cost;
                        best.get_or_insert((cost, area));
                    }
                    if best.is_none_or(|b| cost < b.0) {
                        best = Some((cost, area));
                    }
                }
            }
        }
        self.crop(best.filter(|b| b.0 < plain - self.gain()).map_or([-mw, -mh, mw, mh], |b| b.1), angle)
    }
}

/// Rodzaj propozycji kadru.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Samo wyprostowanie.
    Level,
    Thirds,
    Golden,
    Center,
    /// Ciaśniej na ludziach.
    Close,
    /// Pion 4:5.
    Tall,
    /// Szeroki 16:9.
    Wide,
    /// Zdjęcie bez zmian.
    Keep,
}

#[derive(Clone, Debug, Serialize)]
pub struct Idea {
    pub kind: Kind,
    pub crop: Crop,
    /// Miejsce tematu w tym kadrze, w ułamkach szerokości i wysokości.
    pub spot: [f32; 2],
}

#[derive(Clone, Debug, Serialize)]
pub struct Ideas {
    /// Kadr, który program poleca. `Keep`, gdy zdjęcie jest już dobrze skadrowane.
    pub best: Kind,
    pub faces: usize,
    pub list: Vec<Idea>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub crop: Crop,
    /// Wszystkie ważne twarze i te, które w całości mieszczą się w kadrze.
    pub faces: usize,
    pub kept: usize,
}

/// Propozycja kadru dla zdjęcia ustawionego prosto. Bez `ratio` zostają proporcje oryginału.
///
/// `tilt` to przechył zmierzony przy ocenie. Podgląd różni się od oryginału na tyle, że drugi pomiar
/// potrafi dać inny wynik i zdjęcie opisane jako krzywe nie byłoby prostowane.
pub fn suggest(img: &RgbImage, tilt: Option<f32>, ratio: Option<f32>, pattern: Pattern) -> Suggestion {
    let (scene, angle) = look(img, tilt, pattern);
    let ratio = ratio.filter(|r| r.is_finite() && (0.2..=5.0).contains(r)).unwrap_or(img.width() as f32 / img.height() as f32);
    // proporcje podajemy dla oryginału, a pomniejszony obraz różni się od nich o ułamek piksela
    let c = scene.compose(ratio * (scene.w / scene.h) / (img.width() as f32 / img.height() as f32), angle);
    let kept = scene
        .faces
        .iter()
        .filter(|f| (f[0] - c.x * scene.w).abs() + f[2] <= c.w * scene.w / 2.0 && (f[1] - c.y * scene.h).abs() + f[3] <= c.h * scene.h / 2.0)
        .count();
    Suggestion { crop: c, faces: scene.faces.len(), kept }
}

/// Kilka kadrów do wyboru, według zasad kompozycji i w popularnych formatach. `tilt` jak w [`suggest`].
pub fn ideas(img: &RgbImage, tilt: Option<f32>, pattern: Pattern) -> Ideas {
    let (scene, angle) = look(img, tilt, pattern);
    scene.ideas(scene.w / scene.h, angle)
}

fn look(img: &RgbImage, tilt: Option<f32>, pattern: Pattern) -> (Scene, f32) {
    let (w, h) = faces::input_size(img.width(), img.height());
    let small = shrink_rgb(img, w, h);
    let g = gray(&small);
    let angle = tilt.filter(|a| a.is_finite() && a.abs() <= MAX_TILT).unwrap_or_else(|| straighten(&g));
    // bez modelu zostaje kadrowanie według szczegółów
    let found = faces::detect(&small).unwrap_or_default();
    (Scene::new(&g, &found, angle, pattern), angle)
}

/// Obrócony i przycięty obraz w oryginalnej rozdzielczości.
pub fn cut(img: &RgbImage, crop: &Crop) -> Result<RgbImage, String> {
    let (w, h) = (img.width() as f32, img.height() as f32);
    if !crop.fits(w, h) {
        return Err("Kadr wychodzi poza zdjęcie".into());
    }
    let (nw, nh) = (((crop.w * w).round() as u32).clamp(1, img.width()), ((crop.h * h).round() as u32).clamp(1, img.height()));
    if nw < 16 || nh < 16 {
        return Err("Kadr jest za mały".into());
    }
    let (x0, y0) = (crop.x * w + (w - nw as f32) / 2.0, crop.y * h + (h - nh as f32) / 2.0);
    if crop.angle == 0.0 {
        // same wycięcie nie zmienia ani jednego piksela
        let at = |v: f32, max: u32| (v.round().max(0.0) as u32).min(max);
        return Ok(image::imageops::crop_imm(img, at(x0, img.width() - nw), at(y0, img.height() - nh), nw, nh).to_image());
    }
    let turn = Turn::new(crop.angle);
    let (iw, ih, src) = (img.width() as i64, img.height() as i64, img.as_raw());
    let mut out = vec![0u8; nw as usize * nh as usize * 3];
    out.par_chunks_exact_mut(nw as usize * 3).enumerate().for_each(|(row, line)| {
        for (col, px) in line.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = turn.back(x0 + col as f32 + 0.5 - w / 2.0, y0 + row as f32 + 0.5 - h / 2.0);
            let (x, y) = (x + w / 2.0 - 0.5, y + h / 2.0 - 0.5);
            let (fx, fy) = (x.floor(), y.floor());
            let (kx, ky) = (cubic(x - fx), cubic(y - fy));
            let mut sum = [0f32; 3];
            for (j, ky) in ky.iter().enumerate() {
                let sy = (fy as i64 + j as i64 - 1).clamp(0, ih - 1);
                for (i, kx) in kx.iter().enumerate() {
                    let sx = (fx as i64 + i as i64 - 1).clamp(0, iw - 1);
                    let p = ((sy * iw + sx) * 3) as usize;
                    let k = kx * ky;
                    for c in 0..3 {
                        sum[c] += k * f32::from(src[p + c]);
                    }
                }
            }
            *px = sum.map(|v| (v + 0.5).clamp(0.0, 255.0) as u8);
        }
    });
    RgbImage::from_raw(nw, nh, out).ok_or_else(|| "nieprawidłowy rozmiar kadru".into())
}

/// Wagi czterech sąsiednich punktów (Catmull-Rom), prawie bez utraty ostrości.
fn cubic(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(-t3 + 2.0 * t2 - t) / 2.0, (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0, (-3.0 * t3 + 4.0 * t2 + t) / 2.0, (t3 - t2) / 2.0]
}

/// Końcówki nazw zapisanych kopii. Po nich poznajemy, do której serii należą.
pub(crate) const SUFFIX: &str = "_kadr";
pub(crate) const LIGHT_SUFFIX: &str = "_korekta";
pub(crate) const SIGN_SUFFIX: &str = "_znak";

/// Nazwa oryginału (bez rozszerzenia), jeśli `stem` to nazwa kopii zapisanej w programie.
pub fn original(stem: &str) -> Option<&str> {
    [SUFFIX, LIGHT_SUFFIX, SIGN_SUFFIX].iter().find_map(|s| {
        let (base, n) = stem.rsplit_once(s)?;
        (!base.is_empty() && n.chars().all(|c| c.is_ascii_digit())).then_some(base)
    })
}

/// Zapisuje kopię obok `path`, pod pierwszą wolną nazwą z końcówką `suffix`.
pub(crate) fn beside(path: &Path, data: &[u8], suffix: &str) -> Result<PathBuf, String> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map_or_else(|| "jpg".into(), |e| e.to_string_lossy().into_owned());
    for n in 1..1000 {
        let name = if n == 1 { format!("{stem}{suffix}.{ext}") } else { format!("{stem}{suffix}{n}.{ext}") };
        let target = path.with_file_name(name);
        // `create_new` nigdy nie nadpisze istniejącego pliku
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Nie udało się zapisać kopii: {e}")),
        };
        if let Err(e) = f.write_all(data).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = std::fs::remove_file(&target);
            return Err(format!("Nie udało się zapisać kopii: {e}"));
        }
        return Ok(target);
    }
    Err("Jest już bardzo dużo kopii tego zdjęcia".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze;

    /// Budynek z oknami: linie poziome i pionowe, obrócone o `deg`.
    fn building(deg: f32) -> RgbImage {
        let t = Turn::new(deg);
        // średnia z 16 punktów daje gładkie krawędzie, takie jak z obiektywu
        RgbImage::from_fn(900, 600, |x, y| {
            let lit = (0..16)
                .filter(|i| {
                    let (u, v) = t.back(x as f32 - 450.0 + (i % 4) as f32 / 4.0, y as f32 - 300.0 + (i / 4) as f32 / 4.0);
                    u.rem_euclid(150.0) < 70.0 && v.rem_euclid(120.0) < 60.0
                })
                .count() as u8;
            image::Rgb([70 + 8 * lit, 75 + 8 * lit, 80 + 7 * lit])
        })
    }

    #[test]
    fn straightens_what_was_tilted() {
        for deg in [-6.0, -2.0, -0.8, 0.0, 1.2, 4.0] {
            let a = straighten(&analyze::gray(&building(deg)));
            assert!((a + deg).abs() < 0.25, "{deg}: {a}");
        }
        assert_eq!(straighten(&Gray { w: 400, h: 300, px: vec![0.5; 120_000] }), 0.0);
    }

    #[test]
    fn suggestion_always_fits_and_keeps_faces() {
        let g = analyze::gray(&building(3.0));
        let face = |x: f32, y: f32| Face { x, y, w: 0.06, h: 0.1, eyes: [(x, y); 2], score: 0.9 };
        for list in [vec![], vec![face(0.7, 0.55)], vec![face(0.05, 0.4), face(0.85, 0.45)]] {
            for angle in [0.0, -3.0, 7.5] {
                let s = Scene::new(&g, &list, angle, Pattern::Auto);
                for ratio in [1.5, 1.0, 0.8, 16.0 / 9.0] {
                    let c = s.compose(ratio, angle);
                    assert!(c.fits(900.0, 600.0), "{c:?}");
                    assert!((c.w * 900.0 / (c.h * 600.0) - ratio).abs() < 0.01);
                    // dwie osoby na przeciwnych brzegach nie zmieszczą się w wąskim kadrze
                    if list.len() < 2 || ratio >= 1.5 && angle == 0.0 {
                        for f in &s.faces {
                            assert!((f[0] - c.x * 900.0).abs() + f[2] <= c.w * 450.0 && (f[1] - c.y * 600.0).abs() + f[3] <= c.h * 300.0, "{list:?} {c:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn ideas_follow_their_rules_and_never_cut_people() {
        let g = analyze::gray(&building(3.0));
        let face = |x: f32, y: f32| Face { x, y, w: 0.06, h: 0.1, eyes: [(x, y); 2], score: 0.9 };
        for list in [vec![], vec![face(0.55, 0.45)], vec![face(0.05, 0.4), face(0.85, 0.45)], vec![face(0.45, 0.4), face(0.56, 0.42)]] {
            for angle in [0.0, -3.0, 7.5] {
                let s = Scene::new(&g, &list, angle, Pattern::Auto);
                let r = s.ideas(1.5, angle);
                assert!(r.list.iter().any(|i| i.kind == r.best) && r.list.last().unwrap().kind == Kind::Keep, "{r:?}");
                assert_eq!(r.list.iter().any(|i| i.kind == Kind::Level), angle != 0.0);
                let all = s.kept([-s.largest(1.5).0, -s.largest(1.5).1, s.largest(1.5).0, s.largest(1.5).1]);
                for i in &r.list {
                    let (c, near) = (i.crop, |t: f32| (i.spot[0] - t).abs().min((i.spot[0] - 1.0 + t).abs()) < 0.002);
                    assert!(c.fits(900.0, 600.0), "{i:?}");
                    let (x, y, w, h) = (c.x * 900.0, c.y * 600.0, c.w * 450.0, c.h * 300.0);
                    assert!(i.kind == Kind::Keep || s.kept([x - w, y - h, x + w, y + h]) >= all, "{i:?}");
                    match i.kind {
                        Kind::Thirds => assert!(near(1.0 / 3.0), "{i:?}"),
                        Kind::Golden => assert!(near(0.382), "{i:?}"),
                        Kind::Center => assert!(near(0.5), "{i:?}"),
                        Kind::Tall => assert!((w / h - 0.8).abs() < 0.01, "{i:?}"),
                        Kind::Wide => assert!((w / h - 16.0 / 9.0).abs() < 0.01, "{i:?}"),
                        Kind::Close => assert!(!list.is_empty() && c.w < 0.9, "{i:?}"),
                        Kind::Level | Kind::Keep => {}
                    }
                }
            }
        }
        // osoba na środku ma do wyboru wszystkie zasady
        let kinds: Vec<_> = Scene::new(&g, &[face(0.47, 0.4)], 0.0, Pattern::Auto).ideas(1.5, 0.0).list.iter().map(|i| i.kind).collect();
        assert_eq!(kinds, [Kind::Thirds, Kind::Golden, Kind::Center, Kind::Close, Kind::Tall, Kind::Wide, Kind::Keep]);
    }

    #[test]
    fn suggestion_uses_the_tilt_from_the_rating() {
        // sam obraz jest prosty, więc drugi pomiar dałby zero
        let c = suggest(&building(0.0), Some(-2.5), None, Pattern::Auto).crop;
        assert!(c.angle == -2.5 && c.w * c.h < 0.95 && c.fits(900.0, 600.0), "{c:?}");
        assert_eq!(suggest(&building(3.0), Some(0.0), None, Pattern::Auto).crop.angle, 0.0);
        assert!((suggest(&building(3.0), None, None, Pattern::Auto).crop.angle + 3.0).abs() < 0.25);
    }

    #[test]
    fn framing_notices_cut_faces_and_tilt() {
        let face = |x: f32, y: f32| Face { x, y, w: 0.1, h: 0.15, eyes: [(x, y); 2], score: 0.9 };
        let flat = building(0.0);
        let good = framing(&flat, &[face(0.3, 0.25)]);
        let edge = framing(&flat, &[face(0.3, 0.25), face(-0.02, 0.3)]);
        let tilted = framing(&building(3.0), &[face(0.3, 0.25)]);
        assert_eq!((good.score, good.cut, edge.cut), (100.0, 0, 1));
        assert!(edge.score < 70.0 && (83.0..87.0).contains(&tilted.score), "{edge:?} {tilted:?}");
        assert!((good.spot[0] - 0.35).abs() < 1e-5);
        assert_eq!(framing(&RgbImage::new(40, 30), &[]).spot, [0.5, 0.5]);
    }

    #[test]
    fn cut_turns_the_right_way() {
        // po wyprostowaniu ma wyjść to samo co bez przechyłu
        let (tilted, flat) = (building(5.0), building(0.0));
        let c = Crop { angle: -5.0, x: 0.1, y: -0.05, w: 0.5, h: 0.5 };
        let (a, b) = (cut(&tilted, &c).unwrap(), cut(&flat, &Crop { angle: 0.0, ..c }).unwrap());
        assert_eq!(a.dimensions(), (450, 300));
        let off = a.as_raw().iter().zip(b.as_raw()).filter(|(a, b)| a.abs_diff(**b) > 60).count();
        assert!(off * 50 < a.as_raw().len(), "{off}");
        assert_eq!(cut(&flat, &Crop::FULL).unwrap(), flat);
        assert!(cut(&flat, &Crop { x: 0.3, ..Crop::FULL }).is_err());
        assert!(cut(&flat, &Crop { angle: 3.0, ..Crop::FULL }).is_err());
        assert!(cut(&flat, &Crop { w: f32::NAN, ..Crop::FULL }).is_err());
    }

    #[test]
    fn names_of_copies() {
        assert_eq!(original("DSCF1_kadr"), Some("DSCF1"));
        assert_eq!(original("DSCF1_kadr12"), Some("DSCF1"));
        assert_eq!(original("DSCF1_korekta2"), Some("DSCF1"));
        assert_eq!(original("DSCF1_korekta_znak3"), Some("DSCF1_korekta"));
        assert_eq!(original("DSCF1_kadr_korekta"), Some("DSCF1_kadr"));
        assert_eq!(original("DSCF1_korekta_kadr"), Some("DSCF1_korekta"));
        assert_eq!(original("DSCF1_kadry"), None);
        assert_eq!(original("_kadr"), None);
        assert_eq!(original("DSCF1"), None);
    }
}
