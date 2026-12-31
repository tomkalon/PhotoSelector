//! Ocena zdjęcia: ostrość, szum, ekspozycja i podpis do szukania podobnych.
//!
//! Podpis (`signature`) opiera się na `crates/pipeline/src/cull.rs` z projektu LightCraft
//! (MIT OR Apache-2.0, © 2026 ArtCraft Team and the LightCraft contributors), zmieniony tutaj.
use crate::under::{self, Under, most};
use crate::{crop, faces, light, meta};
use fast_image_resize as fir;
use image::{DynamicImage, ImageDecoder, RgbImage, codecs::jpeg::JpegDecoder, metadata::Orientation};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Dłuższy bok, na którym mierzymy ostrość. Wspólny, żeby porównywać JPG z podglądem z RAW-a.
/// Ocenę mniejszego zdjęcia przeliczamy na ten rozmiar, bo inaczej samo zmniejszenie pliku podnosiłoby ocenę.
pub(crate) const EDGE: usize = 3000;
const THUMB: u32 = 720;
/// Podgląd na ekran. Oryginał wczytujemy dopiero w powiększeniu 100%. Z podglądu powstaje też
/// obraz do szukania twarzy, więc po zmianie rozmiaru trzeba podnieść wersję w `store.rs`.
const VIEW: u32 = 2560;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Analysis {
    pub sharp: f32,
    pub expo: f32,
    pub total: f32,
    /// O ile EV korekta światła zmieniłaby ekspozycję. Zero przy dobrej.
    #[serde(default)]
    pub ev: f32,
    /// Szum luminancji w poziomach 8-bitowego JPG, przed skalowaniem.
    pub noise: Option<f32>,
    /// Udział prześwietleń i zupełnej czerni, 0..1.
    pub blown: f32,
    pub crushed: f32,
    pub width: u32,
    pub height: u32,
    /// Główne twarze, ich średnia ostrość i liczba tych, które mogą mieć zamknięte oczy.
    #[serde(default)]
    pub faces: u32,
    #[serde(default)]
    pub face: Option<f32>,
    #[serde(default)]
    pub closed: u32,
    /// Kadr: błędy, przechył w stopniach, twarze przy brzegu i położenie tematu.
    #[serde(default)]
    pub frame: f32,
    #[serde(default)]
    pub tilt: f32,
    #[serde(default)]
    pub cut: u32,
    #[serde(default)]
    pub spot: [f32; 2],
    /// Gdzie w pliku z ramką leży samo zdjęcie: od lewej, od góry, szerokość i wysokość.
    #[serde(default)]
    pub photo: Option<[u32; 4]>,
    /// Czy efekty kopii są już odróżnione od zdjęcia. Oceny kopii sprzed 0.10.2 liczymy przez to raz jeszcze.
    #[serde(default)]
    pub apart: bool,
    /// Czy małe zdjęcie zmierzono już tak samo jak duże. Oceny małych plików sprzed 0.15.0 liczymy raz jeszcze.
    #[serde(default)]
    pub even: bool,
    /// Czy oczy oceniły już modele z 0.17.1. W starszych ocenach liczymy raz jeszcze same oczy.
    #[serde(default)]
    pub lids: bool,
    #[serde(default)]
    pub sig: Vec<f32>,
    /// Mały kolorowy obrazek do łączenia w serie, patrz `alike`.
    #[serde(default)]
    pub look: Vec<u8>,
    /// Rozkład jasności od czerni do bieli, 0..100 względem najwyższego słupka.
    #[serde(default)]
    pub hist: Vec<u8>,
    /// Ostrość kolejnych pól kadru, wierszami, 0..100. Zero to także pole bez detali.
    #[serde(default)]
    pub map: Vec<u8>,
    #[serde(default)]
    pub map_cols: u32,
}

/// Gdy są twarze, liczy się głównie ich ostrość: ostre tło nie uratuje nieostrego człowieka.
fn total(sharp: f32, face: Option<f32>, expo: f32) -> f32 {
    0.75 * face.map_or(sharp, |f| 0.6 * f + 0.4 * sharp) + 0.25 * expo
}

impl Analysis {
    /// Umowna skala do rankingu. 0 poziomów szumu daje 100 pkt, 6 daje 50 pkt.
    pub fn clarity(&self) -> Option<f32> {
        self.noise.map(|sigma| 600.0 / (6.0 + sigma))
    }
}

pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub px: Vec<f32>,
}

/// Pola źródła przypadające na kolejne z `n` punktów wyniku.
fn spans(from: usize, n: usize) -> Vec<(usize, usize)> {
    (0..n).map(|i| (i * from / n, ((i + 1) * from / n).max(i * from / n + 1))).collect()
}

/// Uśrednia `sw` × `sh` punktów do `w` × `h`. `add` dodaje podany wiersz źródła do sumy.
/// Najpierw całe wiersze, potem kolumny: procesor liczy to wektorowo i czyta pamięć po kolei.
fn average(sw: usize, sh: usize, w: usize, h: usize, mut add: impl FnMut(usize, &mut [f32])) -> Gray {
    let cols = spans(sw, w);
    let mut px = Vec::with_capacity(w * h);
    let mut sum = vec![0f32; sw];
    for (y0, y1) in spans(sh, h) {
        sum.fill(0.0);
        (y0..y1).for_each(|y| add(y, &mut sum));
        px.extend(cols.iter().map(|&(a, b)| sum[a..b].iter().sum::<f32>() / ((b - a) * (y1 - y0)) as f32));
    }
    Gray { w, h, px }
}

pub fn shrink(g: &Gray, w: usize, h: usize) -> Gray {
    average(g.w, g.h, w, h, |y, sum| sum.iter_mut().zip(&g.px[y * g.w..][..g.w]).for_each(|(s, v)| *s += v))
}

fn luma(p: &[u8; 3]) -> f32 {
    (0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])) / 255.0
}

/// To samo co `shrink(&gray(rgb), w, h)`, ale bez kopii całego zdjęcia w pamięci.
pub fn shrink_gray(rgb: &RgbImage, w: usize, h: usize) -> Gray {
    let (sw, src) = (rgb.width() as usize, rgb.as_raw().as_chunks::<3>().0);
    average(sw, rgb.height() as usize, w, h, |y, sum| sum.iter_mut().zip(&src[y * sw..][..sw]).for_each(|(s, p)| *s += luma(p)))
}

/// Zmniejszenie w kolorze przez uśrednianie.
#[allow(clippy::expect_used, reason = "bufor ma dokładnie tyle bajtów, ile wynika z w × h")]
pub fn shrink_rgb(rgb: &RgbImage, w: u32, h: u32) -> RgbImage {
    let cols = spans(rgb.width() as usize, w as usize);
    let out = spans(rgb.height() as usize, h as usize).into_iter().flat_map(|y| shrink_row(rgb, &cols, y)).collect();
    RgbImage::from_raw(w, h, out).expect("rozmiar bufora wynika z wymiarów")
}

/// To samo na wszystkich rdzeniach. Nie dla oceny katalogu, która i tak zajmuje je wszystkie innymi zdjęciami.
#[allow(clippy::expect_used, reason = "bufor ma dokładnie tyle bajtów, ile wynika z w × h")]
pub(crate) fn shrink_rgb_fast(rgb: &RgbImage, w: u32, h: u32) -> RgbImage {
    let cols = spans(rgb.width() as usize, w as usize);
    let out: Vec<Vec<u8>> = spans(rgb.height() as usize, h as usize).into_par_iter().map(|y| shrink_row(rgb, &cols, y)).collect();
    RgbImage::from_raw(w, h, out.concat()).expect("rozmiar bufora wynika z wymiarów")
}

/// Jeden wiersz pomniejszenia z wierszy `y0..y1`.
fn shrink_row(rgb: &RgbImage, cols: &[(usize, usize)], (y0, y1): (usize, usize)) -> Vec<u8> {
    let row = rgb.width() as usize * 3;
    let mut sum = vec![0u32; row];
    for y in y0..y1 {
        sum.iter_mut().zip(&rgb.as_raw()[y * row..][..row]).for_each(|(s, v)| *s += u32::from(*v));
    }
    let px = sum.as_chunks::<3>().0;
    cols.iter()
        .flat_map(|&(a, b)| {
            let n = ((b - a) * (y1 - y0)) as u32;
            let mut all = [n / 2; 3];
            for p in &px[a..b] {
                for c in 0..3 {
                    all[c] += p[c];
                }
            }
            all.map(|v| (v / n) as u8)
        })
        .collect()
}

/// Średni kwadrat laplasjanu w polach `tile` × `tile`.
pub fn detail(g: &Gray, tile: usize) -> Vec<f32> {
    let (cols, w) = (g.w / tile, g.w);
    let mut out = Vec::with_capacity(cols * (g.h / tile));
    // kwadraty laplasjanu z jednego wiersza pól, dodane w pionie; skrajne kolumny zostają zerem
    let mut sum = vec![0f32; w];
    for ty in 0..g.h / tile {
        sum.fill(0.0);
        let (y0, y1) = ((ty * tile).max(1), ((ty + 1) * tile).min(g.h - 1));
        for y in y0..y1 {
            let (up, mid, down) = (&g.px[(y - 1) * w..][..w], &g.px[y * w..][..w], &g.px[(y + 1) * w..][..w]);
            for x in 1..w - 1 {
                let l = 4.0 * mid[x] - mid[x - 1] - mid[x + 1] - up[x] - down[x];
                sum[x] += l * l;
            }
        }
        for tx in 0..cols {
            let (x0, x1) = ((tx * tile).max(1), ((tx + 1) * tile).min(w - 1));
            out.push(sum[x0..x1].iter().sum::<f32>() / ((x1 - x0) * y1.saturating_sub(y0)).max(1) as f32);
        }
    }
    out
}

/// Energia szumu po przeskalowaniu zależy m.in. od kompresji JPG. Mierzymy
/// ją w tych samych trzech skalach co ostrość, na polach bez wyraźnych krawędzi.
fn noise_floor(quarter: &Gray, fine: &[f32], middle: &[f32], coarse: &[f32]) -> [f32; 3] {
    let cols = quarter.w / 16;
    let mut flat = Vec::new();
    for (i, &c) in coarse.iter().enumerate() {
        let (f, m) = (fine[i], middle[i]);
        // Szum traci energię przy uśrednianiu, krawędzie najczęściej zyskują.
        if f < 1.5 * m || m < 1.5 * c || f < 1e-6 {
            continue;
        }
        let base = i / cols * 16 * quarter.w + i % cols * 16;
        let (mut low, mut high) = (1.0_f32, 0.0_f32);
        for y in (0..16).step_by(4) {
            for x in (0..16).step_by(4) {
                let mean = (0..4)
                    .map(|row| {
                        let start = base + (y + row) * quarter.w + x;
                        quarter.px[start..start + 4].iter().sum::<f32>()
                    })
                    .sum::<f32>()
                    / 16.0;
                low = low.min(mean);
                high = high.max(mean);
            }
        }
        if low > 0.05 && high < 0.95 && high - low < 0.05 {
            flat.push([f, m, c]);
        }
    }
    if flat.len() < 8 {
        return [0.0; 3];
    }
    let mid = flat.len() / 2;
    std::array::from_fn(|k| {
        flat.select_nth_unstable_by(mid, |a, b| a[k].total_cmp(&b[k]));
        flat[mid][k]
    })
}

/// Ostrość 0..100. Patrzy na najbardziej kontrastowe fragmenty i porównuje w nich drobne
/// szczegóły z czterokrotnie grubszymi: rozmycie zabiera najpierw te drobne, a wynik mało
/// zależy od kontrastu sceny. Bierze ostrzejszą część tych pól, więc rozmyte tło nie szkodzi.
/// Skala dobrana na zdjęciach z X-S20 rozmywanych sztucznie (`examples/calib.rs`).
pub fn sharpness(g: &Gray) -> f32 {
    sharpness_and_floor(g).0
}

/// Ostrość całego kadru i poziom szumu potrzebny do [`sharpness_in`].
pub fn sharpness_and_floor(g: &Gray) -> (f32, Floor) {
    let (sharp, floor, _) = sharpness_map(g, 1.0, 1, 1);
    (sharp, floor)
}

/// Jak [`sharpness_and_floor`], a do tego ostrość w siatce `cols` × `rows` pól kadru. `k` jak w [`measured`].
fn sharpness_map(g: &Gray, k: f32, cols: usize, rows: usize) -> (f32, Floor, Vec<u8>) {
    if g.w < 256 || g.h < 256 {
        return (0.0, Floor { noise: [0.0; 3], k }, vec![0; cols * rows]);
    }
    let l = Layers::new(g, 64);
    let floor = Floor { noise: noise_floor(&l.quarter, &l.fine, &l.middle, &l.coarse), k };
    (l.score(floor, 10).unwrap_or(0.0), floor, l.map(floor, cols, rows))
}

/// Ostrość małego wycinka, na przykład twarzy, w skali tej samej co całe zdjęcie.
/// Szum trzeba zmierzyć na całym zdjęciu, bo wycinek ma na to za mało gładkich pól.
pub fn sharpness_in(g: &Gray, floor: Floor) -> Option<f32> {
    if g.w < SMALL || g.h < SMALL { None } else { Layers::new(g, 16).score(floor, 3) }
}

/// Najmniejszy wycinek, który da się zmierzyć. Na zdjęciach grupowych twarze mają po 40–70 px, a przy progu 64 px
/// ułamek piksela decydował, czy ocena w ogóle uwzględnia twarze. Poniżej 40 px wynik jest przypadkowy.
const SMALL: usize = 40;

/// Energia szumu w skali pełnej, 1/2 i 1/4 oraz `k`, czyli ile razy zdjęcie jest mniejsze niż [`EDGE`].
#[derive(Clone, Copy)]
pub struct Floor {
    noise: [f32; 3],
    k: f32,
}

struct Layers {
    quarter: Gray,
    fine: Vec<f32>,
    middle: Vec<f32>,
    coarse: Vec<f32>,
    cols: [usize; 3],
    rows: usize,
}

impl Layers {
    fn new(g: &Gray, tile: usize) -> Self {
        let (half, quarter) = (shrink(g, g.w / 2, g.h / 2), shrink(g, g.w / 4, g.h / 4));
        Self {
            fine: detail(g, tile),
            middle: detail(&half, tile / 2),
            coarse: detail(&quarter, tile / 4),
            cols: [g.w / tile, half.w / (tile / 2), quarter.w / (tile / 4)],
            rows: (g.h / tile).min(half.h / (tile / 2)).min(quarter.h / (tile / 4)),
            quarter,
        }
    }

    fn width(&self) -> usize {
        self.cols[0].min(self.cols[1]).min(self.cols[2])
    }

    /// Drobne szczegóły pola, grubsze szczegóły i ziarno.
    fn tile(&self, x: usize, y: usize, [nf, nm, nc]: [f32; 3]) -> (f32, f32, f32) {
        let [fw, mw, cw] = self.cols;
        let f = (self.fine[y * fw + x] - nf).max(0.0);
        let m = (self.middle[y * mw + x] - nm).max(0.0);
        let c = (self.coarse[y * cw + x] - nc).max(0.0);
        // Szum i ziarno filmu (Grain Effect) słabną 4 razy z każdym zmniejszeniem, a krawędzie
        // nie. Drobna skala silniejsza od średniej to więc ziarno: odejmujemy je, żeby
        // nieostre zdjęcie z ziarnem nie wyszło na ostre.
        let grain = ((f - m) * 4.0 / 3.0).clamp(0.0, f);
        // pole zdominowane przez ziarno jest słabym dowodem ostrości, stąd ziarno w mianowniku
        (f - grain, (c - grain / 16.0).max(0.0), (grain + nf) / 4.0)
    }

    /// Ta sama miara co w [`Self::score`], osobno dla każdej części kadru.
    fn map(&self, floor: Floor, cols: usize, rows: usize) -> Vec<u8> {
        let (w, h) = (self.width(), self.rows);
        let mut out = Vec::with_capacity(cols * rows);
        for (y0, y1) in spans(h, rows) {
            for (x0, x1) in spans(w, cols) {
                let mut r: Vec<f32> = (y0..y1.min(h))
                    .flat_map(|y| (x0..x1.min(w)).map(move |x| (x, y)))
                    .map(|(x, y)| self.tile(x, y, floor.noise))
                    .filter(|v| v.1 > 1e-4)
                    .map(ratio)
                    .collect();
                r.sort_by(f32::total_cmp);
                out.push(r.get(r.len() * 4 / 5).map_or(0, |v| points(widened(*v, floor.k)) as u8));
            }
        }
        out
    }

    /// Patrzy na `1/share` najbardziej kontrastowych pól.
    fn score(&self, floor: Floor, share: usize) -> Option<f32> {
        let mut t: Vec<_> = (0..self.rows).flat_map(|y| (0..self.width()).map(move |x| (x, y))).map(|(x, y)| self.tile(x, y, floor.noise)).collect();
        t.sort_by(|a, b| b.1.total_cmp(&a.1));
        t.truncate((t.len() / share).max(4));
        // jednolita powierzchnia: nie ma na czym mierzyć
        t.retain(|v| v.1 > 1e-5);
        if t.is_empty() {
            return None;
        }
        let mut r: Vec<f32> = t.into_iter().map(ratio).collect();
        r.sort_by(f32::total_cmp);
        Some(points(widened(r[r.len() * 4 / 5], floor.k)))
    }
}

fn ratio((fine, coarse, grain): (f32, f32, f32)) -> f32 {
    (fine / (coarse + grain)).sqrt()
}

/// Wynik [`ratio`], jaki dałoby to samo zdjęcie w dużym pliku. Zmniejszenie zwęża rozmyte krawędzie i małe zdjęcie
/// wychodzi na ostrzejsze. Rozmyta krawędź o szerokości `t` (w pikselach, do kwadratu) ma w pełnej skali
/// `(t/16 + 1) / (t + 1)` energii z ćwiartki, a w pliku `k` razy większym jest `k` razy szersza razem z pikselem.
/// Liczymy to z wyniku, a nie z powiększonego zdjęcia, bo rozciągnięte ziarno wyglądałoby jak szczegóły.
fn widened(v: f32, k: f32) -> f32 {
    if k <= 1.0 || v <= 0.0 {
        return v;
    }
    let u = v.powf(4.0 / 3.0);
    // tak rozmytego zdjęcia już nic nie pogorszy
    if u <= 1.0 / 16.0 + 1e-3 {
        return v;
    }
    let t = k * k * ((1.0 - u) / (u - 1.0 / 16.0) + 1.0) - 1.0;
    ((t / 16.0 + 1.0) / (t + 1.0)).powf(0.75).min(v)
}

fn points(v: f32) -> f32 {
    (100.0 * (v / 0.1).ln() / 15f32.ln()).clamp(0.0, 100.0)
}

/// 64 słupki. Skrajne przycinamy do najwyższego ze środkowych, żeby przepalone niebo nie spłaszczyło reszty.
fn histogram(g: &Gray) -> Vec<u8> {
    let mut n = [0u32; 64];
    g.px.iter().for_each(|v| n[((v * 64.0) as usize).min(63)] += 1);
    let top = n[1..63].iter().copied().max().unwrap_or(0).max(1);
    n.iter().map(|v| (u64::from(*v) * 100 / u64::from(top)).min(100) as u8).collect()
}

/// Jasność 0..1.
pub fn gray(rgb: &RgbImage) -> Gray {
    let px = rgb.as_raw().as_chunks::<3>().0.iter().map(luma).collect();
    Gray { w: rgb.width() as usize, h: rgb.height() as usize, px }
}

/// Podpis zdjęcia ustawionego prosto. Plik o orientacji `o` może leżeć na boku, a jego poprawiona kopia już nie.
fn signature(g: &Gray, o: u16) -> Vec<f32> {
    let s = shrink(g, 8, 8).px;
    let order = image::GrayImage::from_fn(8, 8, |x, y| image::Luma([(y * 8 + x) as u8]));
    let mut s: Vec<f32> = turn(order.into(), o).into_luma8().as_raw().iter().map(|i| s[usize::from(*i)]).collect();
    let mean = s.iter().sum::<f32>() / 64.0;
    s.iter_mut().for_each(|v| *v -= mean);
    let norm = s.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    s.iter_mut().for_each(|v| *v /= norm);
    s
}

/// Szacuje szum w gładkich partiach obrazu. Próbkujemy do 32 × 32 pól
/// w natywnej rozdzielczości, żeby pomiar nie zależał od skali miniatury.
pub fn noise_sigma(g: &Gray) -> Option<f32> {
    noise_in(g.w, g.h, |x, y, out| out.copy_from_slice(&g.px[y * g.w + x..][..out.len()]))
}

/// Jak [`noise_sigma`], ale liczy jasność tylko w próbkowanych polach.
fn noise_rgb(rgb: &RgbImage) -> Option<f32> {
    let (w, src) = (rgb.width() as usize, rgb.as_raw().as_chunks::<3>().0);
    noise_in(w, rgb.height() as usize, |x, y, out| out.iter_mut().zip(&src[y * w + x..]).for_each(|(o, p)| *o = luma(p)))
}

/// `read(x, y, wiersz)` wypełnia fragment wiersza `y` od kolumny `x`.
fn noise_in(w: usize, h: usize, read: impl Fn(usize, usize, &mut [f32])) -> Option<f32> {
    const TILE: usize = 32;
    let (nx, ny) = ((w / TILE).min(32), (h / TILE).min(32));
    let mut samples = Vec::new();
    let mut px = [0f32; TILE * TILE];
    for row in 0..ny {
        for col in 0..nx {
            let (left, top) = ((col * w / nx) / TILE * TILE, (row * h / ny) / TILE * TILE);
            px.as_chunks_mut::<TILE>().0.iter_mut().enumerate().for_each(|(i, r)| read(left, top + i, r));
            let (x, y) = (0, 0);
            // Rozstęp średnich 8 × 8 pozwala odrzucić krawędzie, głębokie cienie
            // i przepalenia niezależnie od szumu pojedynczych pikseli.
            let (mut low, mut high) = (1.0_f32, 0.0_f32);
            let mut residual = 0.0;
            for by in (y..y + TILE).step_by(8) {
                for bx in (x..x + TILE).step_by(8) {
                    let mut sum = 0.0;
                    for j in (by..by + 8).step_by(2) {
                        let k = j * TILE + bx;
                        let (a, b) = (&px[k..k + 8], &px[k + TILE..k + TILE + 8]);
                        for i in [0, 2, 4, 6] {
                            sum += a[i] + a[i + 1] + b[i] + b[i + 1];
                            // Diagonalna różnica Haara usuwa liniowy gradient.
                            residual += ((a[i] - a[i + 1]) - (b[i] - b[i + 1])).abs();
                        }
                    }
                    low = low.min(sum / 64.0);
                    high = high.max(sum / 64.0);
                }
            }
            if low > 0.05 && high < 0.95 && high - low < 0.12 {
                // Dla niezależnego szumu gaussowskiego E|a-b-c+d| = 2σ√(2/π).
                let sigma = residual * (255.0 * (std::f32::consts::PI / 2.0).sqrt() / (2.0 * 256.0));
                samples.push((high - low, sigma));
            }
        }
    }
    if samples.len() < 8 {
        return None;
    }
    samples.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    samples.truncate((samples.len() / 4).max(8));
    let mid = samples.len() / 2;
    samples.select_nth_unstable_by(mid, |a, b| a.1.total_cmp(&b.1));
    Some(samples[mid].1)
}

/// Ekspozycja: (ocena, prześwietlenia, czerń). `ev` to brakujące albo nadmiarowe światło.
fn exposure(g: &Gray, ev: f32) -> (f32, f32, f32) {
    let n = g.px.len().max(1) as f32;
    let blown = g.px.iter().filter(|v| **v > 0.985).count() as f32 / n;
    let crushed = g.px.iter().filter(|v| **v < 0.012).count() as f32 / n;
    // ta sama miara co w korekcie światła: 100 punktów tylko wtedy, gdy nie ma czego poprawiać
    let score = 100.0 - (blown * 250.0).min(50.0) - (crushed * 150.0).min(35.0) - (ev.abs() * 20.0).min(60.0);
    (score.clamp(0.0, 100.0), blown, crushed)
}

/// Ustawia prosto obraz o orientacji EXIF `o`.
pub fn turn(mut img: DynamicImage, o: u16) -> DynamicImage {
    if let Some(o) = u8::try_from(o).ok().and_then(Orientation::from_exif) {
        img.apply_orientation(o);
    }
    img
}

/// `icc` to profil kolorów oryginału. Bez niego Adobe RGB wyglądałoby na wyblakłe.
fn encode(img: &RgbImage, icc: Option<&[u8]>, exif: Option<&[u8]>, q: u8, sampling: jpeg_encoder::SamplingFactor) -> Result<Vec<u8>, String> {
    encode_part(img.as_raw(), img.dimensions(), icc, exif, q, sampling, 0)
}

/// `every`: co ile bloków znacznik wznowienia, zero to bez znaczników.
fn encode_part(
    px: &[u8],
    (w, h): (u32, u32),
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    q: u8,
    sampling: jpeg_encoder::SamplingFactor,
    every: u16,
) -> Result<Vec<u8>, String> {
    let size = |v: u32| u16::try_from(v).map_err(|_| "obraz jest za duży na JPG".to_string());
    let mut b = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut b, q);
    e.set_sampling_factor(sampling);
    e.set_restart_interval(every);
    if let Some(exif) = exif {
        e.add_app_segment(1, exif.to_vec()).map_err(|e| e.to_string())?;
    }
    if let Some(icc) = icc {
        e.add_icc_profile(icc).map_err(|e| e.to_string())?;
    }
    e.encode(px, size(w)?, size(h)?, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(b)
}

/// Ten sam JPG co z `encode`, ale poziome pasy zdjęcia liczą się równolegle. Rozdziela je zwykły znacznik wznowienia
/// (RST), po którym zapis i tak zaczyna się od nowa, więc pasy można złożyć bez żadnej różnicy w obrazie.
pub(crate) fn encode_fast(img: &RgbImage, icc: Option<&[u8]>, exif: Option<&[u8]>, q: u8, half: bool) -> Result<Vec<u8>, String> {
    let sampling = if half { jpeg_encoder::SamplingFactor::F_2_2 } else { jpeg_encoder::SamplingFactor::F_1_1 };
    let (w, h) = img.dimensions();
    let block = if half { 16 } else { 8 };
    let (across, down) = (w.div_ceil(block), h.div_ceil(block));
    // odstęp między znacznikami mieści się w 16 bitach
    let rows = down.div_ceil(32).min(65_535 / across.max(1));
    if rows == 0 || down <= rows || h > 65_535 {
        return encode(img, icc, exif, q, sampling);
    }
    let strip = (rows * block) as usize;
    let parts = img
        .as_raw()
        .par_chunks(strip * w as usize * 3)
        .enumerate()
        .map(|(i, px)| {
            let first = i == 0;
            encode_part(px, (w, (px.len() / 3 / w as usize) as u32), icc.filter(|_| first), exif.filter(|_| first), q, sampling, (rows * across) as u16)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::with_capacity(parts.iter().map(Vec::len).sum());
    for (i, p) in parts.iter().enumerate() {
        let (size, data) = scan_start(p).ok_or("Nie udało się zapisać JPG")?;
        if i == 0 {
            out.extend_from_slice(&p[..data]);
            // nagłówek pierwszego pasa opisuje odtąd całe zdjęcie
            out[size..size + 2].copy_from_slice(&(h as u16).to_be_bytes());
        } else {
            out.extend([0xFF, 0xD0 + ((i - 1) % 8) as u8]);
        }
        out.extend_from_slice(&p[data..p.len() - 2]);
    }
    out.extend([0xFF, 0xD9]);
    Ok(out)
}

/// Gdzie w JPG jest zapisana wysokość i gdzie zaczynają się dane obrazu.
fn scan_start(b: &[u8]) -> Option<(usize, usize)> {
    let (mut at, mut size) = (2, None);
    loop {
        let (kind, len) = (*b.get(at + 1)?, u16::from_be_bytes([*b.get(at + 2)?, *b.get(at + 3)?]) as usize);
        match kind {
            0xC0 | 0xC1 => size = Some(at + 5),
            0xDA => return b.ends_with(&[0xFF, 0xD9]).then_some((size?, at + 2 + len)),
            _ => {}
        }
        at += 2 + len;
    }
}

/// Zmniejszenie do podglądu, jeszcze przed obrotem. `None`, gdy oryginał jest nie większy.
pub fn screen(rgb: &RgbImage) -> Result<Option<RgbImage>, String> {
    shrink_to(rgb, VIEW)
}

/// Zmniejsza do dłuższego boku `side`. `None`, gdy obraz już jest taki albo mniejszy.
pub fn shrink_to(rgb: &RgbImage, side: u32) -> Result<Option<RgbImage>, String> {
    let (w, h) = rgb.dimensions();
    if w.max(h) <= side {
        return Ok(None);
    }
    let k = f64::from(side) / f64::from(w.max(h));
    resized(rgb, ((f64::from(w) * k) as u32).max(1), ((f64::from(h) * k) as u32).max(1)).map(Some)
}
/// Zdjęcie w dokładnie takim rozmiarze.
pub(crate) fn resized(rgb: &RgbImage, nw: u32, nh: u32) -> Result<RgbImage, String> {
    let (w, h) = rgb.dimensions();
    let src = fir::images::ImageRef::new(w, h, rgb.as_raw(), fir::PixelType::U8x3).map_err(|e| e.to_string())?;
    let mut dst = fir::images::Image::new(nw, nh, fir::PixelType::U8x3);
    let o = fir::ResizeOptions::new().resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Hamming));
    fir::Resizer::new().resize(&src, &mut dst, &o).map_err(|e| e.to_string())?;
    RgbImage::from_raw(nw, nh, dst.into_vec()).ok_or_else(|| "pusty obraz".into())
}

pub fn encode_view(img: RgbImage, icc: Option<&[u8]>, o: u16) -> Result<Vec<u8>, String> {
    encode(&turn(img.into(), o).into_rgb8(), icc, None, 85, jpeg_encoder::SamplingFactor::F_2_2)
}

/// Zdekodowane zdjęcie bez obrotu, jego orientacja i profil kolorów.
struct Loaded {
    rgb: RgbImage,
    o: u16,
    icc: Option<Vec<u8>>,
}

/// Więcej niż w największych aparatach i panoramach.
const MOST_PIXELS: u64 = 400_000_000;

pub(crate) fn decode(b: &[u8]) -> Result<(RgbImage, Option<Vec<u8>>), String> {
    let mut d = JpegDecoder::new(std::io::Cursor::new(b)).map_err(|e| e.to_string())?;
    let (w, h) = d.dimensions();
    // uszkodzony plik może podawać 65 535 × 65 535, a na to zabrakłoby pamięci i program by się zamknął
    if u64::from(w) * u64::from(h) > MOST_PIXELS {
        return Err(format!("zdjęcie jest za duże: {w} × {h}"));
    }
    let icc = d.icc_profile().ok().flatten();
    Ok((DynamicImage::from_decoder(d).map_err(|e| e.to_string())?.into_rgb8(), icc))
}

/// Obraz z bajtów JPG ustawiony prosto i jego profil kolorów.
pub fn upright(b: &[u8]) -> Result<(RgbImage, Option<Vec<u8>>), String> {
    let (rgb, icc) = decode(b)?;
    if rgb.width() == 0 || rgb.height() == 0 {
        return Err("pusty obraz".into());
    }
    Ok((turn(rgb.into(), meta::jpg_orientation(b)).into_rgb8(), icc))
}

/// JPG najwyższej jakości, bez zmniejszania koloru, z danymi `exif` oryginału.
pub fn encode_copy(img: &RgbImage, icc: Option<&[u8]>, exif: Option<&[u8]>) -> Result<Vec<u8>, String> {
    encode_fast(img, icc, exif, 100, false)
}

/// Podgląd zmieniany na żywo, liczony na wszystkich rdzeniach.
pub fn encode_live(img: &RgbImage, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    encode_fast(img, icc, None, 85, true)
}

/// `b` to JPG z pliku `path` albo podgląd z RAW-a.
fn load(path: &Path, b: &[u8]) -> Result<Loaded, String> {
    let o = if meta::is_jpg(path) { meta::jpg_orientation(b) } else { meta::read(path).map(|m| m.orientation).unwrap_or(1) };
    let (rgb, icc) = decode(b)?;
    if rgb.width() == 0 || rgb.height() == 0 { Err("pusty obraz".into()) } else { Ok(Loaded { rgb, o, icc }) }
}

/// Podgląd, gdy nie ma go jeszcze w pamięci podręcznej. `None`, gdy wystarczy oryginał.
pub fn view(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let b = meta::jpg_bytes(path).map_err(|e| e.to_string())?;
    let (w, h) = JpegDecoder::new(std::io::Cursor::new(&b)).map_err(|e| e.to_string())?.dimensions();
    if w.max(h) <= VIEW {
        return Ok(None);
    }
    let l = load(path, &b)?;
    screen(&l.rgb)?.map(|v| encode_view(v, l.icc.as_deref(), l.o)).transpose()
}

/// Sama miniatura, bez oceny. Dla biblioteki, w której większości zdjęć nikt jeszcze nie oceniał.
pub fn thumb(path: &Path) -> Result<Vec<u8>, String> {
    let l = load(path, &meta::jpg_bytes(path).map_err(|e| e.to_string())?)?;
    let small = shrink_to(&l.rgb, THUMB)?.unwrap_or(l.rgb);
    encode(&turn(small.into(), l.o).into_rgb8(), l.icc.as_deref(), None, 82, jpeg_encoder::SamplingFactor::F_2_2)
}

/// Kafelek z podglądu, który przysłał aparat, ustawiony prosto. `None`, gdy podgląd jest uszkodzony.
pub fn tile(jpg: &[u8], o: u16) -> Option<Vec<u8>> {
    let (rgb, icc) = decode(jpg).ok()?;
    let small = shrink_to(&rgb, 480).ok()?.unwrap_or(rgb);
    encode(&turn(small.into(), o).into_rgb8(), icc.as_deref(), None, 82, jpeg_encoder::SamplingFactor::F_2_2).ok()
}

/// Tyle początku pliku wystarcza na dane i mały podgląd, które aparat zapisuje przed zdjęciem.
const HEAD: u64 = 256 * 1024;

/// Mała miniatura z podglądu, który Fuji zapisuje na początku JPG. Wielokrotnie szybsza od [`thumb`], ale mniej dokładna,
/// więc tylko na czas czekania na tamtą. `None`, gdy podglądu nie ma albo nie pasuje do zdjęcia.
pub fn quick(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    if !meta::is_jpg(path) {
        return None;
    }
    let mut b = Vec::new();
    std::fs::File::open(path).ok()?.take(HEAD).read_to_end(&mut b).ok()?;
    let (preview, wide, high) = inside(&b)?;
    let (rgb, _) = decode(preview).ok()?;
    let cut = unbarred(&rgb, wide, high)?;
    encode(&turn(cut.into(), meta::jpg_orientation(&b)).into_rgb8(), None, None, 88, jpeg_encoder::SamplingFactor::F_2_2).ok()
}

/// Podgląd Fuji z początku pliku JPG i rozmiar samego zdjęcia.
fn inside(b: &[u8]) -> Option<(&[u8], u32, u32)> {
    let (mut pos, mut preview) = (2, None);
    loop {
        let &[0xFF, kind, hi, lo] = b.get(pos..pos + 4)? else { return None };
        let end = pos + 2 + usize::from(u16::from_be_bytes([hi, lo]));
        let body = b.get(pos + 4..end)?;
        match kind {
            0xE2 if body.starts_with(b"FPXR\0") => {
                // podgląd podzielony na kilka części nie ma tu końca i odpada
                let from = body.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]);
                let to = body.windows(2).rposition(|w| w == [0xFF, 0xD9]);
                preview = from.zip(to).and_then(|(from, to)| body.get(from..to + 2)).or(preview);
            }
            // profil kolorów dopisuje program do obróbki, a wtedy podgląd może być sprzed zmian
            0xE2 if body.starts_with(b"ICC_PROFILE\0") => return None,
            0xC0..=0xC2 => {
                let &[_, h1, h0, w1, w0, ..] = body else { return None };
                return Some((preview?, u16::from_be_bytes([w1, w0]).into(), u16::from_be_bytes([h1, h0]).into()));
            }
            0xDA => return None,
            _ => {}
        }
        pos = end;
    }
}

/// Podgląd bez czarnych pasów, które dopełniają go do 4:3. `None`, gdy pasy nie zgadzają się z proporcjami zdjęcia
/// `wide` × `high`: ktoś je wtedy obrócił albo przyciął i zostawił stary podgląd.
fn unbarred(rgb: &RgbImage, wide: u32, high: u32) -> Option<RgbImage> {
    let (w, h) = rgb.dimensions();
    if w.min(h) < 64 || wide == 0 || high == 0 {
        return None;
    }
    let k = (f64::from(w) / f64::from(wide)).min(f64::from(h) / f64::from(high));
    let bar = |side: u32, full: u32| ((f64::from(side) - f64::from(full) * k) / 2.0).max(0.0);
    let (x, y) = (bar(w, wide), bar(h, high));
    // sam brzeg pasa miesza się ze zdjęciem
    let (dark_x, dark_y) = ((x as u32).saturating_sub(3), (y as u32).saturating_sub(3));
    let bars = rgb.enumerate_pixels().filter(|&(x, y, _)| x < dark_x || x >= w - dark_x || y < dark_y || y >= h - dark_y);
    let (sum, n) = bars.fold((0u64, 0u64), |(sum, n), (_, _, c)| (sum + u64::from(c.0[0].max(c.0[1]).max(c.0[2])), n + 1));
    if sum > n * 8 {
        return None;
    }
    let edge = |v: f64| if v > 0.5 { v.ceil() as u32 + 2 } else { 0 };
    let (x, y) = (edge(x), edge(y));
    Some(image::imageops::crop_imm(rgb, x, y, w - 2 * x, h - 2 * y).to_image())
}

/// Pełny JPG dla przeglądarki. Podgląd z RAW-a bez własnej informacji o obrocie jest obracany.
pub fn full(path: &Path) -> Result<Vec<u8>, String> {
    let b = meta::jpg_bytes(path).map_err(|e| e.to_string())?;
    if meta::is_jpg(path) {
        return Ok(b);
    }
    let want = meta::read(path).map(|m| m.orientation).unwrap_or(1);
    if want == 1 || meta::jpg_orientation(&b) == want {
        return Ok(b);
    }
    let (img, icc) = decode(&b)?;
    encode(&turn(img.into(), want).into_rgb8(), icc.as_deref(), None, 92, jpeg_encoder::SamplingFactor::F_1_1)
}

/// Wynik analizy jednego zdjęcia razem z obrazami do pamięci podręcznej.
pub struct Analyzed {
    pub info: Analysis,
    pub thumb: Vec<u8>,
    /// `None`, gdy nie był potrzebny albo oryginał jest na tyle mały, że podgląd nic nie daje.
    pub view: Option<Vec<u8>>,
}

/// Obraz, na którym mierzymy ostrość, i `k`, czyli ile razy całe zdjęcie jest mniejsze niż [`EDGE`]. `full` to dłuższy bok
/// zdjęcia, z którego jest ten obraz: kadr z dużego zdjęcia ma tyle szczegółów, ile miał przed przycięciem.
fn measured(rgb: &RgbImage, full: u32) -> (Gray, f32) {
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let long = w.max(h);
    let k = EDGE as f64 / long.max(full as usize).min(EDGE.max(long)) as f64;
    let size = |v: usize| ((v as f64 * k.min(1.0)) as usize).max(1);
    (shrink_gray(rgb, size(w), size(h)), k.max(1.0) as f32)
}

/// Obraz do szukania twarzy, ustawiony prosto. `size` to rozmiar całego zdjęcia, a `rgb` może być już jego podglądem.
fn to_search(rgb: &RgbImage, (w, h): (u32, u32), o: u16) -> DynamicImage {
    // rozmiar dla ustawionego prosto, a zmniejszamy jeszcze przed obrotem
    let (iw, ih) = if o >= 5 {
        let (a, b) = faces::input_size(h, w);
        (b, a)
    } else {
        faces::input_size(w, h)
    };
    turn(shrink_rgb(rgb, iw, ih).into(), o)
}

/// Twarz głównej osoby do okna z twarzami.
#[derive(Clone, Debug, PartialEq)]
pub struct Portrait {
    /// Środek i szerokość, w częściach dłuższego boku zdjęcia ustawionego prosto. Po nich program łączy tę samą osobę w serii.
    pub spot: [f32; 3],
    /// Na ile pewne jest, że oboje oczu jest zamkniętych. `None`, gdy twarz jest na to za mała.
    pub eyes: Option<faces::Eyes>,
    /// Wycinek JPG ustawiony prosto.
    pub jpg: Vec<u8>,
}
/// Bok wycinka z twarzą. Na ekranie bywa większy od kafelka, bo Windows powiększa obraz.
const PORTRAIT: u32 = 320;

/// Główne twarze ze zdjęcia, te same, które liczy [`analyze`], od lewej. Liczone dopiero na życzenie.
pub fn portraits(path: &Path) -> Result<Vec<Portrait>, String> {
    let Loaded { rgb, o, icc } = load(path, &meta::jpg_bytes(path).map_err(|e| e.to_string())?)?;
    let (w, h) = rgb.dimensions();
    let small = to_search(screen(&rgb)?.as_ref().unwrap_or(&rgb), (w, h), o).into_rgb8();
    let found = faces::detect(&small)?;
    let main = faces::main_faces(&found);
    if main.is_empty() {
        return Ok(vec![]);
    }
    let (uw, uh) = if o >= 5 { (h as f32, w as f32) } else { (w as f32, h as f32) };
    let long = uw.max(uh);
    let mut out = main
        .par_iter()
        .map(|f| {
            let at = f.unturned(o);
            // kwadrat z włosami i brodą; przy brzegu zdjęcia przesuwa się do środka
            let side = ((at.w * w as f32).max(at.h * h as f32) * 1.5).clamp(1.0, w.min(h) as f32) as u32;
            let from = |mid: f32, n: u32| (mid * n as f32 - side as f32 / 2.0).clamp(0.0, (n - side) as f32) as u32;
            let cut = image::imageops::crop_imm(&rgb, from(at.x + at.w / 2.0, w), from(at.y + at.h / 2.0, h), side, side).to_image();
            let cut = if side > PORTRAIT { shrink_rgb(&cut, PORTRAIT, PORTRAIT) } else { cut };
            Ok(Portrait {
                spot: [(f.x + f.w / 2.0) * uw / long, (f.y + f.h / 2.0) * uh / long, f.w * uw / long],
                eyes: faces::Gaze::new(&rgb, f, o).map(|g| g.eyes()).transpose()?,
                jpg: encode(&turn(cut.into(), o).into_rgb8(), icc.as_deref(), None, 85, jpeg_encoder::SamplingFactor::F_2_2)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    out.sort_by(|a, b| a.spot[0].total_cmp(&b.spot[0]));
    Ok(out)
}

/// Ile osób ma zamknięte oczy, bez liczenia reszty oceny. `photo` jak w [`Analysis`].
pub fn closed(path: &Path, photo: Option<[u32; 4]>) -> Result<u32, String> {
    let Loaded { mut rgb, o, .. } = load(path, &meta::jpg_bytes(path).map_err(|e| e.to_string())?)?;
    if let Some([x, y, w, h]) = photo {
        rgb = image::imageops::crop_imm(&rgb, x, y, w, h).to_image();
    }
    let small = to_search(screen(&rgb)?.as_ref().unwrap_or(&rgb), rgb.dimensions(), o).into_rgb8();
    faces::closed(&small, &rgb, o)
}

/// Ostrość, ostrość twarzy i szum ustawionego prosto zdjęcia, liczone tak samo jak w [`analyze`].
/// `full` jak w [`measured`].
pub fn rate(rgb: &RgbImage, full: u32) -> (f32, Option<f32>, Option<f32>) {
    let (g, k) = measured(rgb, full);
    let (sharp, floor, _) = sharpness_map(&g, k, 1, 1);
    let (w, h) = faces::input_size(rgb.width(), rgb.height());
    let small = match screen(rgb) {
        Ok(Some(v)) => shrink_rgb(&v, w, h),
        _ => shrink_rgb(rgb, w, h),
    };
    (sharp, faces::look(&small, &g, None, 1, floor).unwrap_or_default().sharp, noise_rgb(rgb))
}

pub fn analyze(path: &Path, with_view: bool) -> Result<Analyzed, String> {
    let bytes = meta::jpg_bytes(path).map_err(|e| e.to_string())?;
    let Loaded { mut rgb, o, icc } = load(path, &bytes)?;
    // program zapisuje kopie już ustawione prosto
    let note = if o == 1 { Under::read(&bytes, rgb.dimensions()) } else { None };
    // o dawnych kopiach i o podglądzie z RAW-a nie wiadomo, z jak dużego są zdjęcia, więc ich nie powiększamy
    let copy = note.is_some() || path.file_stem().is_some_and(|s| crop::original(&s.to_string_lossy()).is_some());
    let full = match note.and_then(|u| u.from) {
        Some(v) => v,
        None if copy || !meta::is_jpg(path) => EDGE as u32,
        None => 0,
    };
    let under = note.or_else(|| if o == 1 { under::guess(path, &rgb) } else { None });
    drop(bytes);
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let view = screen(&rgb)?;
    let mut small = to_search(view.as_ref().unwrap_or(&rgb), (w as u32, h as u32), o);
    let view = view.filter(|_| with_view).map(|v| encode_view(v, icc.as_deref(), o)).transpose()?;
    let thumb = encode(&small.thumbnail(THUMB, THUMB).into_rgb8(), icc.as_deref(), None, 82, jpeg_encoder::SamplingFactor::F_2_2)?;
    let (mut g, mut k) = measured(&rgb, full);
    let (cols, rows) = if h > w { (8, 12) } else { (12, 8) };
    // mapa leży na całym obrazie, a oceniamy samo zdjęcie, bez ramki
    let (mut sharp, mut floor, map) = sharpness_map(&g, k, cols, rows);
    let hist = histogram(&g);
    let framed = under.filter(Under::framed).map(|u| u.photo);
    if let Some([x, y, w, h]) = framed {
        rgb = image::imageops::crop_imm(&rgb, x, y, w, h).to_image();
        (g, k) = measured(&rgb, full);
        (sharp, floor, _) = sharpness_map(&g, k, 1, 1);
        let (sw, sh) = faces::input_size(w, h);
        small = shrink_rgb(&rgb, sw, sh).into();
    }
    let mut noise = noise_rgb(&rgb);
    let map = image::GrayImage::from_raw(cols as u32, rows as u32, map).map(|m| turn(m.into(), o).into_luma8()).unwrap_or_default();
    // bez modelu ocena nadal ma sens, a jego awarię zgłasza `faces::check` przy starcie
    let small = small.into_rgb8();
    let mut look = faces::look(&small, &g, Some(&rgb), o, floor).unwrap_or_default();
    drop(rgb);
    if let Some(u) = under {
        sharp = sharp.min(u.sharp.unwrap_or(100.0));
        look.sharp = look.sharp.map(|v| v.min(u.face.unwrap_or(100.0)));
        noise = most(noise, u.noise);
    }
    let framing = crop::framing(&small, &look.found);
    let need = light::Scene::with(&small, &look.found, noise).need();
    let (expo, blown, crushed) = exposure(&g, need);
    let sig = signature(&g, o);
    let (w, h) = if o >= 5 { (h, w) } else { (w, h) };
    let info = Analysis {
        sharp,
        expo,
        total: total(sharp, look.sharp, expo),
        ev: need,
        faces: look.main,
        face: look.sharp,
        closed: look.closed,
        frame: framing.score,
        tilt: framing.tilt,
        cut: framing.cut,
        spot: framing.spot,
        photo: framed,
        apart: true,
        even: true,
        lids: true,
        noise,
        blown,
        crushed,
        width: w as u32,
        height: h as u32,
        sig,
        look: crate::alike::look(&thumb),
        hist,
        map_cols: map.width(),
        map: map.into_raw(),
    };
    Ok(Analyzed { info, thumb, view })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_NOISE: Floor = Floor { noise: [0.0; 3], k: 1.0 };

    /// Złożony z pasów plik jest co do bajta taki, jaki koder zapisałby sam, z danymi i przy każdym rozmiarze.
    #[test]
    fn strips_make_the_same_jpg() {
        let icc = vec![7u8; 500];
        let exif = [&b"Exif\0\0"[..], &[1; 60]].concat();
        for (w, h) in [(1, 1), (7, 9), (64, 8), (200, 257), (333, 600), (16, 2000), (900, 512)] {
            let img = RgbImage::from_fn(w, h, |x, y| image::Rgb([((x * 7) ^ (y * 3)) as u8, (x + y * 5) as u8, (x * y / 9) as u8]));
            for half in [false, true] {
                let (block, sampling) = if half { (16, jpeg_encoder::SamplingFactor::F_2_2) } else { (8, jpeg_encoder::SamplingFactor::F_1_1) };
                let fast = encode_fast(&img, Some(&icc), Some(&exif), 90, half).unwrap();
                let rows = h.div_ceil(block).div_ceil(32);
                let every = if h.div_ceil(block) > rows { (rows * w.div_ceil(block)) as u16 } else { 0 };
                assert!(fast == encode_part(img.as_raw(), (w, h), Some(&icc), Some(&exif), 90, sampling, every).unwrap(), "{w} {h} {half}");
                // i ten sam obraz co bez znaczników
                assert!(decode(&fast).unwrap() == decode(&encode(&img, Some(&icc), None, 90, sampling).unwrap()).unwrap(), "{w} {h} {half}");
            }
        }
    }

    #[test]
    fn shrinking_on_all_cores_gives_the_same() {
        let img = RgbImage::from_fn(701, 433, |x, y| image::Rgb([(x * y) as u8, x as u8, (x ^ y) as u8]));
        for (w, h) in [(640, 395), (100, 62), (1, 1)] {
            assert!(shrink_rgb(&img, w, h) == shrink_rgb_fast(&img, w, h));
        }
    }

    /// JPG jak z Fuji: przed zdjęciem `w` × `h` jest podgląd 640 × 480 z obrazem `iw` × `ih` między czarnymi pasami.
    fn fuji(w: u32, h: u32, iw: u32, ih: u32, icc: Option<&[u8]>) -> Vec<u8> {
        let half = jpeg_encoder::SamplingFactor::F_2_2;
        let (x, y) = ((640 - iw) / 2, (480 - ih) / 2);
        // lewa połowa czerwona, prawa niebieska
        let small = RgbImage::from_fn(640, 480, |px, py| {
            let inside = (x..x + iw).contains(&px) && (y..y + ih).contains(&py);
            image::Rgb(if !inside {
                [0; 3]
            } else if px < 320 {
                [220, 40, 40]
            } else {
                [40, 40, 220]
            })
        });
        let small = encode(&small, None, None, 90, half).unwrap();
        let body = [&b"FPXR\0\0\x02\0\x02"[..], &[0; 40], &small, &[0; 20]].concat();
        let mut b = encode(&RgbImage::from_pixel(w, h, image::Rgb([90; 3])), icc, None, 90, half).unwrap();
        let part = [&[0xFF, 0xE2][..], &(body.len() as u16 + 2).to_be_bytes(), &body].concat();
        b.splice(2..2, part);
        b
    }

    #[test]
    fn quick_thumb_comes_from_the_camera_preview() {
        let dir = std::env::temp_dir().join(format!("photoselector-quick-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let try_it = |name: &str, b: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, b).unwrap();
            quick(&path).map(|b| decode(&b).unwrap().0)
        };
        for (w, h, iw, ih) in [(1200, 800, 640, 426), (800, 1200, 320, 480), (1200, 900, 640, 480), (900, 900, 480, 480)] {
            let img = try_it("a.jpg", &fuji(w, h, iw, ih, None)).unwrap();
            let (gw, gh) = img.dimensions();
            assert!((gw as f32 / gh as f32 - w as f32 / h as f32).abs() < 0.02, "{w} × {h}: {gw} × {gh}");
            // bez resztek pasów na brzegach; na styku kolorów w środku same się ściemniają
            let dark = img.enumerate_pixels().find(|(x, _, p)| x.abs_diff(gw / 2) > 12 && p.0.iter().max() < Some(&180));
            assert!(dark.is_none(), "{w} × {h}: {dark:?}");
            assert!(img.get_pixel(5, 5).0[0] > 180 && img.get_pixel(gw - 5, 5).0[2] > 180);
        }
        // zdjęcie obrócone albo przycięte z zostawionym starym podglądem
        assert!(try_it("a.jpg", &fuji(800, 1200, 640, 426, None)).is_none());
        assert!(try_it("a.jpg", &fuji(1600, 600, 640, 426, None)).is_none());
        // plik po obróbce, z innym rozszerzeniem, ucięty i bez podglądu
        assert!(try_it("a.jpg", &fuji(1200, 800, 640, 426, Some(&[7; 300]))).is_none());
        let good = fuji(1200, 800, 640, 426, None);
        assert!(try_it("a.raf", &good).is_none());
        assert!(try_it("a.jpg", &good[..900]).is_none());
        assert!(try_it("a.jpg", &encode(&RgbImage::new(300, 200), None, None, 90, jpeg_encoder::SamplingFactor::F_2_2).unwrap()).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Uszkodzony plik nie może zająć całej pamięci.
    #[test]
    fn a_false_giant_is_refused() {
        let mut b = encode(&RgbImage::new(64, 64), None, None, 80, jpeg_encoder::SamplingFactor::F_1_1).unwrap();
        let (at, _) = scan_start(&b).unwrap();
        b[at..at + 4].copy_from_slice(&[0xFF; 4]);
        assert!(decode(&b).unwrap_err().contains("za duże"));
    }
    fn noise(w: usize, h: usize) -> Gray {
        // plamy różnej wielkości: szczegóły w każdej skali
        let mut r = 1u32;
        let mut next = || {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (r >> 16) as f32 / 65_535.0
        };
        let mut px = vec![0.0; w * h];
        for k in [1, 2, 4, 8] {
            let cells: Vec<f32> = (0..(w / k + 1) * (h / k + 1)).map(|_| next() / 4.0).collect();
            for y in 0..h {
                for x in 0..w {
                    px[y * w + x] += cells[y / k * (w / k + 1) + x / k];
                }
            }
        }
        Gray { w, h, px }
    }
    /// Rozmycie; nierozmyta ramka przy krawędziach jest odcinana.
    fn soft(g: &Gray, r: usize) -> Gray {
        let (w, h) = (g.w - 2 * r, g.h - 2 * r);
        let n = 2 * r + 1;
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                px.push((y..y + n).map(|yy| g.px[yy * g.w + x..yy * g.w + x + n].iter().sum::<f32>()).sum::<f32>() / (n * n) as f32);
            }
        }
        Gray { w, h, px }
    }
    /// Twarze na zdjęciu grupowym są małe, a mimo to muszą się liczyć i odróżniać ostre od rozmytych.
    #[test]
    fn small_faces_are_measured() {
        let (sharp, blurred) = (noise(80, 80), soft(&noise(80, 80), 3));
        let cut = |g: &Gray, n: usize| Gray { w: n, h: n, px: (0..n).flat_map(|y| g.px[y * g.w..][..n].to_vec()).collect() };
        for n in [40, 52, 63, 64] {
            let (a, b) = (sharpness_in(&cut(&sharp, n), NO_NOISE).unwrap(), sharpness_in(&cut(&blurred, n), NO_NOISE).unwrap());
            assert!(a > b + 25.0, "{n}: {a} {b}");
        }
        assert_eq!(sharpness_in(&cut(&sharp, 39), NO_NOISE), None);
    }
    /// To samo miękkie zdjęcie w małym pliku nie może zyskać na ziarnie.
    #[test]
    fn grain_of_a_small_file_does_not_pass_for_sharpness() {
        let picture = |w: u32, level: i32| {
            let mut r = 7u32;
            RgbImage::from_fn(w, w * 2 / 3, |x, y| {
                r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let wave = |v: u32| ((v as f32 / w as f32 * 25.0).sin() * 6.0).clamp(-1.0, 1.0);
                let grain = ((r >> 24) as i32 - 128) * level / 128;
                image::Rgb([(128 + (70.0 * wave(x) * wave(y)) as i32 + grain) as u8; 3])
            })
        };
        for w in [900, 1600, 2048] {
            let [clean, light, heavy] = [0, 8, 24].map(|n| rate(&picture(w, n), 0).0);
            assert!(light <= clean + 2.0 && heavy <= clean + 2.0, "{w}: {clean} {light} {heavy}");
        }
    }
    #[test]
    fn one_pass_shrinking_matches_the_plain_definition() {
        let mut r = 3u32;
        let mut next = || {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (r >> 24) as u8
        };
        let rgb = RgbImage::from_fn(97, 61, |_, _| image::Rgb([next(), next(), next()]));
        let (g, small, color) = (gray(&rgb), shrink_gray(&rgb, 40, 25), shrink_rgb(&rgb, 40, 25));
        for (i, v) in small.px.iter().enumerate() {
            let (x, y) = (i % 40, i / 40);
            let (xs, ys) = (x * 97 / 40..(x + 1) * 97 / 40, y * 61 / 25..(y + 1) * 61 / 25);
            let n = (xs.len() * ys.len()) as f32;
            let mean: f32 = ys.clone().flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| g.px[y * 97 + x]).sum::<f32>() / n;
            let red: f32 = ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| f32::from(rgb.get_pixel(x as u32, y as u32)[0])).sum::<f32>() / n;
            assert!((v - mean).abs() < 1e-5);
            assert!((f32::from(color.get_pixel(x as u32, y as u32)[0]) - red).abs() <= 0.51);
        }
        assert_eq!(noise_rgb(&rgb), noise_sigma(&g));
    }
    #[test]
    fn noise_tracks_grain_and_ignores_gradients_and_edges() {
        let (w, h) = (513, 333);
        let mut g = Gray { w, h, px: vec![0.0; w * h] };
        for (i, p) in g.px.iter_mut().enumerate() {
            let x = i % w;
            *p = 0.2 + x as f32 * 0.0004 + if x >= 169 { 0.35 } else { 0.0 };
        }
        assert!(noise_sigma(&g).unwrap() < 0.01);
        for sigma in [2.0, 6.0, 12.0] {
            let mut r = 11u32;
            let px =
                g.px.iter()
                    .map(|p| {
                        let v: f32 = (0..12)
                            .map(|_| {
                                r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                (r >> 16) as f32 / 65_535.0
                            })
                            .sum();
                        p + (v - 6.0) * sigma / 255.0
                    })
                    .collect();
            let measured = noise_sigma(&Gray { w, h, px }).unwrap();
            assert!((measured - sigma).abs() < 0.1 * sigma, "{sigma} vs {measured}");
        }
    }
    #[test]
    fn noise_needs_enough_unclipped_smooth_regions() {
        let mut g = Gray { w: 256, h: 256, px: vec![1.0; 256 * 256] };
        assert_eq!(noise_sigma(&g), None);
        for (i, p) in g.px.iter_mut().enumerate() {
            *p = if i % 16 < 8 { 0.25 } else { 0.75 };
        }
        assert_eq!(noise_sigma(&g), None);
        assert_eq!(noise_sigma(&noise(8, 8)), None);
    }
    #[test]
    fn blur_lowers_score_step_by_step() {
        let g = noise(640, 512);
        let s: Vec<f32> = [sharpness(&g), sharpness(&soft(&g, 1)), sharpness(&soft(&g, 3))].into();
        assert!(s[0] > s[1] + 10.0 && s[1] > s[2] + 10.0, "{s:?}");
        let dim = Gray { w: g.w, h: g.h, px: g.px.iter().map(|v| v * 0.5).collect() };
        assert!((sharpness(&dim) - s[0]).abs() < 1.0, "kontrast nie zmienia oceny");
    }
    #[test]
    fn grain_does_not_pass_for_sharpness() {
        let g = noise(640, 512);
        let mut r = 7u32;
        let mut s = soft(&g, 6);
        for v in &mut s.px {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *v += ((r >> 16) as f32 / 65_535.0 - 0.5) * 0.12;
        }
        assert!(sharpness(&s) < sharpness(&g) - 25.0, "{} {}", sharpness(&s), sharpness(&g));
    }
    #[test]
    fn map_shows_where_the_photo_is_sharp() {
        let g = noise(1280, 1024);
        let soft = soft(&g, 6);
        let mut half = Gray { w: soft.w, h: soft.h, px: soft.px.clone() };
        for y in 0..half.h {
            let w = half.w;
            half.px[y * w..][..w / 2].copy_from_slice(&g.px[(y + 6) * g.w + 6..][..w / 2]);
        }
        let (_, _, map) = sharpness_map(&half, 1.0, 4, 2);
        assert!(map.chunks(4).all(|r| r[0] > r[3] + 25), "{map:?}");
        assert!(sharpness_map(&Gray { w: 512, h: 512, px: vec![0.5; 512 * 512] }, 1.0, 4, 2).2.iter().all(|v| *v == 0));
    }
    #[test]
    fn histogram_keeps_the_middle_readable() {
        let mut g = Gray { w: 100, h: 1, px: vec![1.0; 100] };
        g.px[..10].fill(0.5);
        let h = histogram(&g);
        assert_eq!((h.len(), h[32], h[63], h[0]), (64, 100, 100, 0));
    }
    #[test]
    fn flat_image_is_safe() {
        let g = Gray { w: 512, h: 512, px: vec![1.0; 512 * 512] };
        assert_eq!(sharpness(&g), 0.0);
        assert!(exposure(&g, 0.0).0 <= 50.0);
    }
}
