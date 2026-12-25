//! Kod QR z krótkim adresem: bajty, korekcja M, wersje 1–6 (do 106 znaków).

/// Dla wersji 1–6: (bajty danych w bloku, bajty korekcji w bloku, liczba bloków).
const SIZES: [(usize, usize, usize); 6] = [(16, 10, 1), (28, 16, 1), (44, 26, 1), (32, 18, 2), (43, 24, 2), (27, 16, 4)];

fn mul(a: u8, b: u8) -> u8 {
    let (mut a, mut b, mut out) = (u16::from(a), b, 0);
    while b > 0 {
        if b & 1 == 1 {
            out ^= a
        }
        a <<= 1;
        if a > 255 {
            a ^= 0x11D
        }
        b >>= 1;
    }
    out as u8
}

/// Reszta Reeda-Solomona z `n` bajtów.
fn correction(data: &[u8], n: usize) -> Vec<u8> {
    let mut poly = vec![0; n];
    poly[n - 1] = 1;
    let mut root = 1;
    for _ in 0..n {
        for i in 0..n {
            poly[i] = mul(poly[i], root) ^ poly.get(i + 1).copied().unwrap_or(0);
        }
        root = mul(root, 2);
    }
    let mut out = vec![0; n];
    for &b in data {
        let k = b ^ out.remove(0);
        out.push(0);
        for (o, &p) in out.iter_mut().zip(&poly) {
            *o ^= mul(p, k)
        }
    }
    out
}

struct Grid {
    n: usize,
    dark: Vec<bool>,
    fixed: Vec<bool>,
}
impl Grid {
    fn set(&mut self, x: usize, y: usize, v: bool) {
        self.dark[y * self.n + x] = v;
        self.fixed[y * self.n + x] = true;
    }
    fn at(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.n + x]
    }

    /// Znaczniki w rogach, linie i kwadracik w środku.
    fn frame(&mut self, version: usize) {
        let n = self.n;
        for i in 0..n {
            self.set(6, i, i % 2 == 0);
            self.set(i, 6, i % 2 == 0);
        }
        for (cx, cy) in [(3, 3), (n - 4, 3), (3, n - 4)] {
            for y in (cy as i32 - 4)..=(cy as i32 + 4) {
                for x in (cx as i32 - 4)..=(cx as i32 + 4) {
                    if (0..n as i32).contains(&x) && (0..n as i32).contains(&y) {
                        let d = (x - cx as i32).abs().max((y - cy as i32).abs());
                        self.set(x as usize, y as usize, d != 2 && d != 4);
                    }
                }
            }
        }
        if version > 1 {
            for y in 0..5 {
                for x in 0..5 {
                    self.set(n - 9 + x, n - 9 + y, x.abs_diff(2).max(y.abs_diff(2)) != 1)
                }
            }
        }
        self.format(0);
    }
    /// Zapis poziomu korekcji (M) i maski, w dwóch miejscach.
    fn format(&mut self, mask: u32) {
        let mut rest = mask;
        for _ in 0..10 {
            rest = (rest << 1) ^ ((rest >> 9) * 0x537)
        }
        let bits = (mask << 10 | rest) ^ 0x5412;
        let n = self.n;
        for i in 0..15 {
            let v = bits >> i & 1 == 1;
            match i {
                0..=5 => self.set(8, i, v),
                6 => self.set(8, 7, v),
                7 => self.set(8, 8, v),
                8 => self.set(7, 8, v),
                _ => self.set(14 - i, 8, v),
            }
            if i < 8 { self.set(n - 1 - i, 8, v) } else { self.set(8, n - 15 + i, v) }
        }
        self.set(8, n - 8, true);
    }
    fn fill(&mut self, bytes: &[u8]) {
        let (n, mut i) = (self.n, 0);
        let mut right = n as i32 - 1;
        while right >= 1 {
            if right == 6 {
                right = 5
            }
            for step in 0..n {
                for x in [right as usize, right as usize - 1] {
                    let y = if (right + 1) & 2 == 0 { n - 1 - step } else { step };
                    if !self.fixed[y * n + x] {
                        self.dark[y * n + x] = bytes.get(i / 8).is_some_and(|b| b >> (7 - i % 8) & 1 == 1);
                        i += 1;
                    }
                }
            }
            right -= 2;
        }
    }
    fn mask(&mut self, m: u32) {
        for y in 0..self.n {
            for x in 0..self.n {
                let flip = match m {
                    0 => (x + y) % 2,
                    1 => y % 2,
                    2 => x % 3,
                    3 => (x + y) % 3,
                    4 => (x / 3 + y / 2) % 2,
                    5 => x * y % 2 + x * y % 3,
                    6 => (x * y % 2 + x * y % 3) % 2,
                    _ => ((x + y) % 2 + x * y % 3) % 2,
                } == 0;
                self.dark[y * self.n + x] ^= flip && !self.fixed[y * self.n + x];
            }
        }
    }
    /// Im mniej, tym łatwiej odczytać kod.
    fn penalty(&self) -> usize {
        let n = self.n;
        let mut out = 0;
        for turned in [false, true] {
            let at = |a: usize, b: usize| if turned { self.at(a, b) } else { self.at(b, a) };
            for a in 0..n {
                let line: Vec<bool> = (0..n).map(|b| at(a, b)).collect();
                out += line.chunk_by(|p, q| p == q).filter(|r| r.len() >= 5).map(|r| r.len() - 2).sum::<usize>();
                const MARK: [bool; 11] = [true, false, true, true, true, false, true, false, false, false, false];
                out += 40 * line.windows(11).filter(|w| **w == MARK || w.iter().rev().eq(&MARK)).count();
            }
        }
        for y in 1..n {
            for x in 1..n {
                let v = self.at(x, y);
                if v == self.at(x - 1, y) && v == self.at(x, y - 1) && v == self.at(x - 1, y - 1) {
                    out += 3
                }
            }
        }
        let dark = self.dark.iter().filter(|d| **d).count() * 100 / (n * n);
        out + dark.abs_diff(50) / 5 * 10
    }
}

/// Rzędy kodu, `true` to ciemne pole. `None`, gdy tekst jest za długi.
pub fn encode(text: &str) -> Option<Vec<Vec<bool>>> {
    let version = SIZES.iter().position(|s| text.len() + 2 <= s.0 * s.2)? + 1;
    draw(text, version, None)
}

fn draw(text: &str, version: usize, only: Option<u32>) -> Option<Vec<Vec<bool>>> {
    let (data, extra, blocks) = SIZES[version - 1];
    // rodzaj „bajty” (4 bity), długość (8 bitów), tekst i wypełnienie
    let mut bytes = vec![0x40 | (text.len() >> 4) as u8];
    let mut low = (text.len() as u8) << 4;
    for b in text.bytes() {
        bytes.push(low | b >> 4);
        low = b << 4;
    }
    bytes.push(low);
    bytes.extend([0xEC, 0x11].into_iter().cycle().take((data * blocks).checked_sub(bytes.len())?));
    let parts: Vec<(&[u8], Vec<u8>)> = bytes.chunks(data).map(|c| (c, correction(c, extra))).collect();
    let mut all: Vec<u8> = (0..data).flat_map(|i| parts.iter().map(move |p| p.0[i])).collect();
    all.extend((0..extra).flat_map(|i| parts.iter().map(move |p| p.1[i])));

    let n = 17 + 4 * version;
    let mut g = Grid { n, dark: vec![false; n * n], fixed: vec![false; n * n] };
    g.frame(version);
    g.fill(&all);
    let mut look = |m: u32| {
        g.mask(m);
        g.format(m);
        let out = (g.penalty(), g.dark.chunks(n).map(<[bool]>::to_vec).collect());
        g.mask(m);
        out
    };
    match only {
        Some(m) => Some(look(m).1),
        None => (0..8).map(look).min_by_key(|l: &(usize, Vec<Vec<bool>>)| l.0).map(|l| l.1),
    }
}

/// Kod jako SVG, z białym marginesem wymaganym przez czytniki.
pub fn svg(text: &str) -> Option<String> {
    let rows = encode(text)?;
    let n = rows.len() + 8;
    let path: String =
        rows.iter().enumerate().flat_map(|(y, r)| r.iter().enumerate().filter(|c| *c.1).map(move |(x, _)| format!("M{} {}h1v1h-1z", x + 4, y + 4))).collect();
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges" role="img" aria-label="Kod QR"><path fill="#fff" d="M0 0h{n}v{n}H0z"/><path d="{path}"/></svg>"##
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wzory z niezależnego kodera (reportlab): każda wersja i każda maska.
    #[test]
    fn matches_other_encoder() {
        let mut n = 0;
        for line in include_str!("../tests/qr.txt").lines() {
            let mut p = line.split(' ');
            let (version, mask, text, want) = (p.next().unwrap().parse().unwrap(), p.next().unwrap().parse().unwrap(), p.next().unwrap(), p.next().unwrap());
            let got: String = draw(text, version, Some(mask)).unwrap().concat().iter().map(|d| if *d { '1' } else { '0' }).collect();
            assert!(got == want, "wersja {version}, maska {mask}");
            n += 1;
        }
        assert_eq!(n, 48);
    }

    #[test]
    fn picks_size() {
        assert_eq!(encode("http://192.168.1.20:8642/abcdefghijklmnop/").unwrap().len(), 29);
        assert!(encode(&"x".repeat(106)).is_some() && encode(&"x".repeat(107)).is_none());
    }
}
