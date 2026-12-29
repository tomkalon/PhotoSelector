//! Plik na stronę internetową: WebP albo PNG z przezroczystym tłem tam, gdzie odbitki już nie ma. Program takich plików
//! nie pokazuje ani nie ocenia, więc nie ma w nich danych aparatu ani notatek dla oceny.
use crate::edit::{Edit, Kit};
use crate::{analyze, crop, meta};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Webp,
    /// WebP do zachowania, w najlepszej jakości.
    Fine,
    Png,
}
impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Webp | Self::Fine => "webp",
            Self::Png => "png",
        }
    }
    /// Największy dłuższy bok pliku. Zero w `side` oznacza pełny rozmiar.
    pub(crate) fn most(self, side: u32) -> u32 {
        let most = if side == 0 { u32::MAX } else { side.max(64) };
        if self == Self::Png { most } else { most.min(MOST) }
    }
}
/// Dłuższy bok razem z ramką. WebP nie może mieć więcej.
pub const MOST: u32 = 16_383;
const QUALITY: f32 = 90.0;

/// Zdjęcie z poprawką jako zwykły JPG. Bez zmian i w pełnym rozmiarze to dokładnie ten sam plik.
/// `quality` do 100: 92 na stronę, bo różnicy nie widać, a plik jest kilka razy mniejszy.
pub fn jpg(edit: &Edit, path: &Path, kit: &Kit, side: u32, quality: u8) -> Result<Vec<u8>, String> {
    if !meta::is_jpg(path) || !edit.valid() {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (img, icc) = edit.start(&bytes, path, kit)?;
    let most = if side == 0 { u32::MAX } else { side.max(64) };
    if edit.is_plain() && img.width().max(img.height()) <= most {
        return Ok(bytes);
    }
    let img = match &edit.crop {
        Some(c) => crop::cut(&img, c)?,
        None => img,
    };
    let whole = Edit { crop: None, ..edit.clone() };
    let img = whole.apply(whole.fitted(img, most)?, kit)?;
    let exif = meta::exif_for_copy(&bytes, img.width(), img.height());
    let mut out = analyze::encode_fast(&img, icc.as_deref(), exif.as_deref(), quality, false)?;
    // bez tej wiadomości taki plik, wrzucony z powrotem do sesji, wyglądałby na zdjęcie bez znaku
    if edit.sign.is_some() || meta::read(path).is_ok_and(|m| m.signed) {
        meta::note_sign(&mut out);
    }
    Ok(out)
}

/// Zdjęcie ustawione prosto i jego profil kolorów.
pub(crate) type Upright = (RgbImage, Option<Vec<u8>>);
/// To samo po poprawce, z przezroczystością.
pub(crate) type Clear = (RgbaImage, Option<Vec<u8>>);

/// Gotowy plik i jego rozmiar w punktach.
pub struct Ready {
    pub data: Vec<u8>,
    pub size: (u32, u32),
}

impl Ready {
    /// Zapis przez plik tymczasowy, więc przerwany nie niszczy pliku, który miał zastąpić.
    pub fn save(&self, to: &Path) -> Result<(), String> {
        crate::store::write(to, &self.data).map_err(|e| format!("Nie udało się zapisać {}: {e}", to.display()))
    }
}

impl Edit {
    /// Zdjęcie z poprawką jako plik na stronę. `side` to największy dłuższy bok, a zero oznacza pełny rozmiar.
    pub fn export(&self, path: &Path, kit: &Kit, format: Format, side: u32) -> Result<Ready, String> {
        if !meta::is_jpg(path) {
            return Err("Poprawiać można tylko JPG".into());
        }
        if !self.valid() {
            return Err("Nieprawidłowe ustawienia korekty".into());
        }
        let (img, icc) = self.clear(self.start(&std::fs::read(path).map_err(|e| e.to_string())?, path, kit)?, kit, format.most(side))?;
        format.pack(&img, icc)
    }
    /// Zdjęcie z poprawką, najwyżej tak duże jak `most` i przezroczyste poza odbitką.
    pub(crate) fn clear(&self, (img, icc): Upright, kit: &Kit, most: u32) -> Result<Clear, String> {
        let img = match &self.crop {
            Some(c) => crop::cut(&img, c)?,
            None => img,
        };
        // zdjęcie zmniejszamy przed efektami, żeby ziarno i ząbki pasowały do gotowego rozmiaru
        let img = self.fitted(img, most)?;
        Ok((self.apply_clear(img, kit)?, icc))
    }
    /// Zmniejsza zdjęcie tak, żeby razem z ramką zmieściło się w `most`.
    pub(crate) fn fitted(&self, img: RgbImage, most: u32) -> Result<RgbImage, String> {
        let (w, h) = img.dimensions();
        let long = |w: u32, h: u32| {
            let (w, h) = self.effects.size(w, h);
            w.max(h)
        };
        if long(w, h) <= most {
            return Ok(img);
        }
        let mut k = f64::from(most) / f64::from(long(w, h));
        let at = |k: f64| ((f64::from(w) * k).round().max(1.0) as u32, (f64::from(h) * k).round().max(1.0) as u32);
        // po zaokrągleniu może zabraknąć punktu
        while long(at(k).0, at(k).1) > most && k > 0.001 {
            k *= 0.9995;
        }
        let (nw, nh) = at(k);
        analyze::resized(&img, nw, nh)
    }
}

pub(crate) fn png(img: &RgbaImage, icc: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut to = PngEncoder::new(&mut out);
    if let Some(p) = icc {
        to.set_icc_profile(p).map_err(|e| e.to_string())?;
    }
    let (w, h) = img.dimensions();
    if img.pixels().all(|p| p.0[3] == 255) {
        let rgb: Vec<u8> = img.pixels().flat_map(|p| [p.0[0], p.0[1], p.0[2]]).collect();
        to.write_image(&rgb, w, h, ExtendedColorType::Rgb8)
    } else {
        to.write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
    }
    .map_err(|e| format!("Nie udało się zapisać PNG: {e}"))?;
    Ok(out)
}

pub(crate) fn webp_quick(img: &RgbaImage) -> Result<Vec<u8>, String> {
    webp_at(img, None, 0, QUALITY)
}
pub(crate) fn webp(img: &RgbaImage, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    webp_at(img, icc, 4, QUALITY)
}
pub(crate) fn webp_fine(img: &RgbaImage, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    webp_at(img, icc, 4, 97.0)
}
/// `method` od 0 do 6: im więcej, tym wolniej i tym mniejszy plik.
fn webp_at(img: &RgbaImage, icc: Option<&[u8]>, method: i32, quality: f32) -> Result<Vec<u8>, String> {
    let (w, h) = img.dimensions();
    let bad = |e: String| format!("Nie udało się zapisać WebP: {e}");
    let mut c = webp::WebPConfig::new().map_err(|()| bad("nieznana wersja biblioteki".into()))?;
    c.quality = quality;
    // dokładniejsze kolory na ostrych krawędziach
    c.use_sharp_yuv = i32::from(quality > QUALITY);
    c.method = method;
    c.alpha_quality = 100;
    c.thread_level = 1;
    let out = webp::Encoder::from_rgba(img.as_raw(), w, h).encode_advanced(&c).map_err(|e| bad(format!("{e:?}")))?;
    match icc {
        Some(p) => with_profile(&out, p, (w, h)).ok_or_else(|| bad("nieznany układ pliku".into())),
        None => Ok(out.to_vec()),
    }
}

/// Dokłada profil kolorów. Bez niego przeglądarka pokazałaby zdjęcie w Adobe RGB zbyt blado.
fn with_profile(file: &[u8], icc: &[u8], (w, h): (u32, u32)) -> Option<Vec<u8>> {
    const PROFILE: u8 = 0x20;
    const ALPHA: u8 = 0x10;
    let mut parts = Vec::new();
    let mut rest = file.strip_prefix(b"RIFF")?.get(4..)?.strip_prefix(b"WEBP")?;
    while rest.len() >= 8 {
        let (name, len) = (rest.first_chunk::<4>()?, u32::from_le_bytes(*rest.get(4..)?.first_chunk()?) as usize);
        parts.push((*name, rest.get(8..8 + len)?));
        rest = rest.get(8 + len + len % 2..).unwrap_or_default();
    }
    let clear = parts.iter().any(|(n, d)| n == b"ALPH" || n == b"VP8X" && d.first().is_some_and(|f| f & ALPHA != 0));
    let mut head = vec![PROFILE | if clear { ALPHA } else { 0 }, 0, 0, 0];
    for v in [w - 1, h - 1] {
        head.extend_from_slice(&v.to_le_bytes()[..3]);
    }
    let mut body = b"WEBP".to_vec();
    let all = [(*b"VP8X", head.as_slice()), (*b"ICCP", icc)].into_iter().chain(parts.into_iter().filter(|p| &p.0 != b"VP8X"));
    for (name, data) in all {
        body.extend_from_slice(&name);
        body.extend_from_slice(&u32::try_from(data.len()).ok()?.to_le_bytes());
        body.extend_from_slice(data);
        if data.len() % 2 == 1 {
            body.push(0);
        }
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&u32::try_from(body.len()).ok()?.to_le_bytes());
    out.extend_from_slice(&body);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::effect::{Chips, Effects, Frame, FrameKind, Stain};

    fn photo(name: &str, w: u32, h: u32, icc: Option<&[u8]>) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("photoselector-eksport-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 200 / w) as u8 + 30, (y * 200 / h) as u8 + 30, 120]));
        std::fs::write(dir.join("a.jpg"), analyze::encode_copy(&img, icc, None).unwrap()).unwrap();
        dir.join("a.jpg")
    }
    fn effects(kind: Option<FrameKind>, chips: bool) -> Effects {
        let frame = kind.map(|kind| Frame { kind, ..Frame::default() });
        Effects { seed: 7, frame, chips: chips.then(Chips::default), stain: Some(Stain::default()), ..Effects::default() }
    }

    #[test]
    fn files_for_the_web_are_clear_where_the_print_ends() {
        let path = photo("tlo", 900, 600, None);
        let kit = Kit::default();
        for (kind, chips, clear) in [
            (Some(FrameKind::Deckle), false, true),
            (Some(FrameKind::Instant), false, true),
            (None, true, true),
            (Some(FrameKind::Print), true, true),
            (Some(FrameKind::Print), false, false),
            (None, false, false),
        ] {
            let e = Edit { color: Color { style: "retro".into(), ..Color::default() }, effects: effects(kind, chips), ..Edit::default() };
            assert_eq!(e.effects.has_holes(), clear);
            let normal = e.apply(analyze::upright(&std::fs::read(&path).unwrap()).unwrap().0, &kit).unwrap();
            let png = e.export(&path, &kit, Format::Png, 0).unwrap();
            let img = image::load_from_memory(&png.data).unwrap().into_rgba8();
            assert_eq!((img.dimensions(), png.size), (normal.dimensions(), normal.dimensions()));
            assert_eq!(img.pixels().any(|p| p.0[3] == 0), clear, "{kind:?} {chips}");
            // żaden kawałek brzegu nie jest ucięty od linijki, a przejście jest miękkie
            if chips || kind == Some(FrameKind::Deckle) {
                let (w, h) = img.dimensions();
                assert!(img.enumerate_pixels().all(|(x, y, p)| (x > 0 && y > 0 && x < w - 1 && y < h - 1) || p.0[3] == 0), "{kind:?} {chips}");
                assert!(img.pixels().filter(|p| (1..255).contains(&p.0[3])).count() as u32 > w + h, "{kind:?} {chips}");
            }
            // tam, gdzie odbitka jest cała, plik jest taki sam jak zwykła kopia; na ramce wykruszenie zaczyna się w nim trochę głębiej
            let (w, h) = img.dimensions();
            let rim = if chips && kind.is_some() { 12 } else { 0 };
            let whole = |x: u32, y: u32| x.min(y).min(w - 1 - x).min(h - 1 - y) >= rim;
            let same = |a: &image::Rgba<u8>, b: &image::Rgb<u8>| a.0[3] < 255 || (0..3).all(|i| a.0[i].abs_diff(b.0[i]) <= 1);
            assert!(img.enumerate_pixels().zip(normal.pixels()).all(|((x, y, a), b)| !whole(x, y) || same(a, b)), "{kind:?} {chips}");
            assert!(img.pixels().filter(|p| p.0[3] == 255).count() * 10 > img.pixels().count() * 8);

            let web = e.export(&path, &kit, Format::Webp, 0).unwrap();
            let back = webp::Decoder::new(&web.data).decode().unwrap();
            assert_eq!((back.width(), back.height()), normal.dimensions());
            assert_eq!(back.is_alpha(), clear, "{kind:?} {chips}");
            assert!(web.data.len() < png.data.len());
            if clear {
                // przezroczystość WebP jest dokładna, choć kolor jest skompresowany
                assert!(back.as_chunks::<4>().0.iter().zip(img.pixels()).all(|(a, b)| a[3] == b.0[3]));
            }
        }
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_copied_photo_still_says_that_it_is_signed() {
        let path = photo("znak-w-kopii", 900, 600, None);
        let has = |data: Vec<u8>| {
            let to = path.with_file_name("kopia.jpg");
            std::fs::write(&to, data).unwrap();
            meta::read(&to).unwrap().signed
        };
        let mark = std::sync::Arc::new(RgbaImage::from_pixel(80, 20, image::Rgba([255; 4])));
        let sign = crate::sign::Sign { name: "Logo".into(), x: 1.0, y: 1.0, size: 0.2, power: 1.0, back: Default::default() };
        let kit = Kit { sign: Some(mark), ..Kit::default() };
        let (none, signed) = (Edit::default(), Edit { sign: Some(sign), ..Edit::default() });
        let bright = Edit { light: crate::light::Light { exposure: 0.5, ..Default::default() }, ..Edit::default() };
        // znak czeka w ustawieniach
        assert!(has(jpg(&signed, &path, &kit, 0, 92).unwrap()) && has(jpg(&signed, &path, &kit, 300, 92).unwrap()));
        assert!(!has(jpg(&none, &path, &kit, 300, 92).unwrap()) && !has(jpg(&bright, &path, &kit, 0, 92).unwrap()));
        // znak jest już w pliku: bez zmian, zmniejszony i poprawiony
        let mut data = std::fs::read(&path).unwrap();
        meta::note_sign(&mut data);
        std::fs::write(&path, data).unwrap();
        for (e, side) in [(&none, 0), (&none, 300), (&bright, 0), (&bright, 300)] {
            assert!(has(jpg(e, &path, &kit, side, 92).unwrap()), "{side}");
        }
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn the_longer_side_includes_the_frame_and_no_camera_data_is_kept() {
        let profile = [7u8; 333];
        let path = photo("bok", 1500, 1000, Some(&profile));
        let mut jpg = std::fs::read(&path).unwrap();
        crate::meta::note_sign(&mut jpg);
        std::fs::write(&path, &jpg).unwrap();
        for kind in [None, Some(FrameKind::Instant), Some(FrameKind::Deckle)] {
            let e = Edit { effects: effects(kind, false), ..Edit::default() };
            for (format, side) in [(Format::Png, 640), (Format::Webp, 641), (Format::Webp, 9000)] {
                let r = e.export(&path, &Kit::default(), format, side).unwrap();
                let long = r.size.0.max(r.size.1);
                assert!(if side == 9000 { long >= 1500 } else { (side - 2..=side).contains(&long) }, "{kind:?} {format:?} {long}");
                assert!(!r.data.windows(4).any(|w| w == b"Exif" || w == b"EXIF" || w == b"eXIf"));
                if format == Format::Webp {
                    let back = webp::Decoder::new(&r.data).decode().unwrap();
                    assert_eq!((back.width(), back.height()), r.size);
                    assert_eq!(back.is_alpha(), kind.is_some());
                    assert!(r.data.windows(12).any(|w| w[..4] == *b"ICCP" && w[8..] == profile[..4]));
                }
            }
        }
        assert!(Edit::default().export(Path::new("a.raf"), &Kit::default(), Format::Png, 0).is_err());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
