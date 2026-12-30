//! Zdjęcie pod efektami. Ziarno, kurz i ramka to ozdoba, a nie jakość zdjęcia, więc przy zapisie zostaje w pliku,
//! gdzie leży samo zdjęcie i jak wypadło bez nich. Ocena korzysta z tego także po zmianie nazwy albo folderu.
//!
//! Kopie zapisane do 0.10.1 nie mają tej notatki. Odtwarza ją porównanie z oryginałem, który leży obok.
use crate::analyze::{self, Gray, gray, shrink};
use crate::crop;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::path::Path;

const NOTE: &[u8] = b"PhotoSelector: efekty ";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Under {
    /// Wymiary całego pliku. Gdy się nie zgadzają, plik zmienił ktoś inny i notatka jest nieaktualna.
    pub size: [u32; 2],
    /// Samo zdjęcie bez ramki: od lewej, od góry, szerokość i wysokość.
    pub photo: [u32; 4],
    /// Efekty nie dodają ostrości, więc wynik nie może być wyższy niż przed nimi.
    pub sharp: Option<f32>,
    pub face: Option<f32>,
    /// Szum razem z nałożonym ziarnem. Wynik nie może być niższy.
    pub noise: Option<f32>,
    /// Dłuższy bok całego zdjęcia przed kadrowaniem. Notatki sprzed 0.15.0 go nie mają.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u32>,
}

impl Under {
    /// Notatka z gotowego JPG o wymiarach `size`.
    pub fn read(jpg: &[u8], size: (u32, u32)) -> Option<Self> {
        let mut pos = 2;
        while let Some(&[0xFF, kind, a, b]) = jpg.get(pos..pos + 4) {
            let end = pos + 2 + usize::from(u16::from_be_bytes([a, b]));
            if kind == 0xDA || end < pos + 4 {
                return None;
            }
            if let Some(text) = jpg.get(pos + 4..end).filter(|_| kind == 0xFE).and_then(|v| v.strip_prefix(NOTE)) {
                return serde_json::from_slice::<Self>(text).ok().filter(|u| u.fits(size));
            }
            pos = end;
        }
        None
    }
    fn fits(&self, size: (u32, u32)) -> bool {
        let [x, y, w, h] = self.photo;
        let inside = |from: u32, len: u32, all: u32| len > 0 && from.checked_add(len).is_some_and(|end| end <= all);
        let fair = |v: Option<f32>| v.is_none_or(|v| v.is_finite() && v >= 0.0);
        self.size == [size.0, size.1] && inside(x, w, size.0) && inside(y, h, size.1) && fair(self.sharp) && fair(self.face) && fair(self.noise)
    }
    pub fn framed(&self) -> bool {
        self.photo != [0, 0, self.size[0], self.size[1]]
    }
    pub fn write(&self, jpg: &mut Vec<u8>) {
        crate::meta::comment(jpg, &[NOTE, &serde_json::to_vec(self).unwrap_or_default()].concat());
    }
}

/// Gdzie w kopii `size` leży całe zdjęcie `photo`. Ramka ma zawsze równe boki, a wyższy bywa tylko dół.
fn place(size: (u32, u32), photo: (u32, u32)) -> Option<[u32; 4]> {
    let (dw, dh) = (size.0.checked_sub(photo.0)?, size.1.checked_sub(photo.1)?);
    let top = match (dw, dh) {
        (_, 0) => 0,
        // klisza na szerokim zdjęciu
        (0, _) => dh / 2,
        _ if dw == dh || (f64::from(dh) - 2.3 * f64::from(dw)).abs() <= 3.0 => dw / 2,
        _ => return None,
    };
    Some([dw / 2, top, photo.0, photo.1])
}

/// Ile ziarna przybyło w `new` względem `old`, w skali 0–255. W gładkich miejscach odejmujemy to, co wynika z oryginału
/// i z równej zmiany tonów, a zostaje samo ziarno. Mediana pomija pola z rysą albo pyłkiem.
fn added_grain(old: &Gray, new: &Gray) -> Option<f32> {
    const T: usize = 32;
    let (nx, ny) = ((old.w / T).min(48), (old.h / T).min(48));
    let mut found = Vec::new();
    for (row, col) in (0..ny).flat_map(|r| (0..nx).map(move |c| (r, c))) {
        let (x0, y0) = (col * old.w / nx / T * T, row * old.h / ny / T * T);
        // odchylenia od płaszczyzny: na równej siatce położenie w poziomie i w pionie są od siebie niezależne
        let flat = |g: &Gray| {
            let at = |i: usize| g.px[(y0 + i / T) * g.w + x0 + i % T];
            let mid = (T as f32 - 1.0) / 2.0;
            let (mut s, mut sx, mut sy, mut sq) = (0.0, 0.0, 0.0, 0.0);
            for i in 0..T * T {
                let (v, dx, dy) = (at(i), (i % T) as f32 - mid, (i / T) as f32 - mid);
                (s, sx, sy, sq) = (s + v, sx + v * dx, sy + v * dy, sq + dx * dx);
            }
            let (mean, kx, ky) = (s / (T * T) as f32, sx / sq, sy / sq);
            let rest: Vec<f32> = (0..T * T).map(|i| at(i) - mean - kx * ((i % T) as f32 - mid) - ky * ((i / T) as f32 - mid)).collect();
            (mean, (kx.abs() + ky.abs()) * T as f32, rest)
        };
        let ((ma, slope, a), (mb, _, b)) = (flat(old), flat(new));
        if !(0.05..0.95).contains(&ma) || !(0.05..0.95).contains(&mb) || slope > 0.1 {
            continue;
        }
        let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>() / (T * T) as f32;
        let (aa, ab, bb) = (dot(&a, &a), dot(&a, &b), dot(&b, &b));
        found.push((aa, (bb - if aa > 1e-9 { ab * ab / aa } else { 0.0 }).max(0.0)));
    }
    if found.len() < 8 {
        return None;
    }
    // najgładsza ćwiartka pól
    found.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate((found.len() / 4).max(8));
    let mid = found.len() / 2;
    found.select_nth_unstable_by(mid, |a, b| a.1.total_cmp(&b.1));
    Some(found[mid].1.sqrt() * 255.0)
}

/// Czy to ten sam obraz, tylko inaczej wykończony.
fn alike(a: &Gray, b: &Gray) -> bool {
    let (a, b) = (shrink(a, 24, 24).px, shrink(b, 24, 24).px);
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let (ma, mb) = (mean(&a), mean(&b));
    let dot = |x: &[f32], mx: f32, y: &[f32], my: f32| x.iter().zip(y).map(|(x, y)| (x - mx) * (y - my)).sum::<f32>();
    dot(&a, ma, &b, mb) > 0.7 * (dot(&a, ma, &a, ma) * dot(&b, mb, &b, mb)).sqrt()
}

/// Notatka dla kopii, która jej nie ma, o ile obok leży oryginał z tym samym kadrem.
pub fn guess(path: &Path, copy: &RgbImage) -> Option<Under> {
    let base = path.with_file_name(crop::original(path.file_stem()?.to_str()?)?).into_os_string();
    let from = [base, ".".into(), path.extension()?.into()].into_iter().collect::<std::ffi::OsString>();
    let old = analyze::upright(&std::fs::read(from).ok()?).ok()?.0;
    let photo = place(copy.dimensions(), old.dimensions())?;
    let [x, y, w, h] = photo;
    let framed = copy.dimensions() != (w, h);
    let (a, b) = (gray(&old), if framed { gray(&image::imageops::crop_imm(copy, x, y, w, h).to_image()) } else { gray(copy) });
    if a.w < 256 || a.h < 256 || !alike(&a, &b) {
        return None;
    }
    // drobne różnice robi sama kompresja i zmiana kolorów
    let grain = added_grain(&a, &b).filter(|g| *g > 1.5);
    if grain.is_none() && !framed {
        return None;
    }
    let (sharp, face, noise) = analyze::rate(&old, analyze::EDGE as u32);
    let noise = noise.map(|n| n.hypot(grain.unwrap_or(0.0))).or(grain);
    Some(Under { size: [copy.width(), copy.height()], photo, sharp: Some(sharp), face, noise, from: None })
}

/// Mniejsza z dwóch liczb, o ile obie są znane.
pub fn least(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    a.zip(b).map(|(a, b)| a.min(b)).or(a).or(b)
}
pub fn most(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    a.zip(b).map(|(a, b)| a.max(b)).or(a).or(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_found_from_the_size() {
        use crate::effect::{Effects, Frame, FrameKind};
        for kind in [FrameKind::Print, FrameKind::Instant, FrameKind::Deckle, FrameKind::Film] {
            for (w, h) in [(6000, 4000), (4000, 6000), (3807, 4160)] {
                for width in [0.0, 0.33, 1.0] {
                    let e = Effects { frame: Some(Frame { kind, width, ..Frame::default() }), ..Effects::default() };
                    let [l, t, r, b] = e.margins(w, h);
                    assert_eq!(place((w + l + r, h + t + b), (w, h)), Some([l, t, w, h]), "{kind:?} {w}x{h} {width}");
                }
            }
        }
        // kadr jest mniejszy, a obcy obraz ma inne marginesy
        assert_eq!((place((5000, 4000), (6000, 4000)), place((6100, 4500), (6000, 4000))), (None, None));
    }

    #[test]
    fn a_note_stays_in_the_file_and_a_foreign_one_is_ignored() {
        let mut jpg = crate::analyze::encode_copy(&image::RgbImage::new(60, 40), None, None).unwrap();
        assert_eq!(Under::read(&jpg, (60, 40)), None);
        let u = Under { size: [60, 40], photo: [5, 5, 50, 20], sharp: Some(41.5), face: None, noise: Some(3.0), from: Some(80) };
        u.write(&mut jpg);
        crate::meta::note_sign(&mut jpg);
        assert_eq!(Under::read(&jpg, (60, 40)), Some(u));
        assert_eq!(image::load_from_memory(&jpg).unwrap().width(), 60);
        // plik po zmianie rozmiaru w innym programie
        assert_eq!(Under::read(&jpg, (30, 20)), None);
        for photo in [[20, 5, 50, 20], [0, 0, 0, 40], [u32::MAX, 0, 9, 9]] {
            let mut bad = crate::analyze::encode_copy(&image::RgbImage::new(60, 40), None, None).unwrap();
            Under { photo, ..u }.write(&mut bad);
            assert_eq!(Under::read(&bad, (60, 40)), None);
        }
        assert_eq!(
            (least(Some(1.0), None), least(Some(1.0), Some(2.0)), most(Some(1.0), Some(2.0)), most(None, None)),
            (Some(1.0), Some(1.0), Some(2.0), None)
        );
    }
}
