//! Przepis w kopii: z którego zdjęcia powstała i z jakimi ustawieniami. Dzięki niemu kopię można dalej zmieniać od
//! oryginału, a plik z przezroczystym tłem zrobić także wtedy, gdy oryginału już nie ma.
//!
//! Przepis jest w samym JPG, więc idzie za kopią po zmianie nazwy, folderu i komputera. Nie ma w nim ścieżki.
use crate::edit::{Edit, Kit};
use crate::export::{Clear, Format, Ready};
use crate::store::Store;
use crate::{analyze, crop, effect, kept, lock, meta};
use image::{Rgb, RgbImage, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) const NOTE: &[u8] = b"PhotoSelector: przepis ";
/// Komentarz w JPG mieści najwyżej 65 533 bajty.
const ROOM: usize = 60_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Wersja efektów. Po zmianie kształtu brzegów stary kształt policzyłby się inaczej niż ten w pliku.
    look: u32,
    /// Nazwa pliku oryginału i odcisk jego obrazu.
    pub name: String,
    pub from: String,
    /// Odcisk obrazu tej kopii. Inny znaczy, że kopię zmienił ktoś inny i przepis już do niej nie pasuje.
    copy: String,
    /// Rozmiar zdjęcia przed dołożeniem ramki.
    photo: [u32; 2],
    /// Plik zajął miejsce oryginału, a oryginał leży obok w ukrytym folderze.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
    pub edit: Edit,
}

/// Odcisk samego obrazu z JPG. Zmiana daty, oceny albo opisu w pliku go nie zmienia.
pub fn print(jpg: &[u8]) -> Option<String> {
    let mut pos = 2;
    while let Some(&[0xFF, kind, a, b]) = jpg.get(pos..pos + 4) {
        if kind == 0xDA {
            let body = &jpg[pos..];
            // FNV po osiem bajtów naraz: liczy się szybko, a wynik jest taki sam w każdej wersji programu
            let (words, rest) = body.as_chunks::<8>();
            let step = |h: u64, v: u64| (h ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
            let h = words.iter().fold(0xcbf2_9ce4_8422_2325, |h, w| step(h, u64::from_le_bytes(*w)));
            let h = rest.iter().fold(h, |h, b| step(h, u64::from(*b)));
            return Some(format!("{:016x}-{}", step(h, h >> 32), body.len()));
        }
        pos += 2 + usize::from(u16::from_be_bytes([a, b]));
    }
    None
}

impl Recipe {
    /// Przepis dla kopii zdjęcia `original` (całe bajty pliku). `photo` to rozmiar zdjęcia przed ramką.
    pub(crate) fn new(name: &str, original: &[u8], photo: (u32, u32), edit: &Edit) -> Option<Self> {
        Some(Self {
            look: effect::LOOK,
            name: name.into(),
            from: print(original)?,
            copy: String::new(),
            photo: [photo.0, photo.1],
            over: false,
            edit: Edit { origin: false, auto_crop: false, auto_look: false, ..edit.clone() },
        })
    }
    /// Dopisuje przepis do gotowego pliku kopii.
    pub(crate) fn write(mut self, jpg: &mut Vec<u8>) {
        let Some(copy) = print(jpg) else { return };
        self.copy = copy;
        let text = [NOTE, &serde_json::to_vec(&self).unwrap_or_default()].concat();
        if text.len() < ROOM {
            meta::comment(jpg, &text);
        }
    }
    /// Przepis z kopii, o ile jej obrazu nikt nie zmienił.
    pub fn read(jpg: &[u8]) -> Option<Self> {
        let mut pos = 2;
        while let Some(&[0xFF, kind, a, b]) = jpg.get(pos..pos + 4) {
            let end = pos + 2 + usize::from(u16::from_be_bytes([a, b]));
            if kind == 0xDA || end < pos + 4 {
                return None;
            }
            if let Some(text) = jpg.get(pos + 4..end).filter(|_| kind == 0xFE).and_then(|v| v.strip_prefix(NOTE)) {
                let r = serde_json::from_slice::<Self>(text).ok()?;
                // sama nazwa pliku, bo z cudzej kopii mogłaby przyjść ścieżka
                let plain = Path::new(&r.name).file_name().is_some_and(|n| n == r.name.as_str()) && meta::may_be_jpg(Path::new(&r.name));
                let fair = plain && r.edit.valid() && r.photo.iter().all(|v| (1..=65_535).contains(v));
                return (fair && meta::jpg_orientation(jpg) <= 1 && print(jpg).as_ref() == Some(&r.copy)).then_some(r);
            }
            pos = end;
        }
        None
    }
    /// Ten sam plik jako zwykła kopia obok oryginału, który wrócił na swoje miejsce.
    pub fn beside(jpg: Vec<u8>) -> Vec<u8> {
        let Some(r) = Self::read(&jpg).filter(|r| r.over) else { return jpg };
        let mut pos = 2;
        while let Some(&[0xFF, kind, a, b]) = jpg.get(pos..pos + 4) {
            let end = pos + 2 + usize::from(u16::from_be_bytes([a, b]));
            if kind == 0xDA || end < pos + 4 {
                break;
            }
            if kind == 0xFE && jpg.get(pos + 4..end).is_some_and(|v| v.starts_with(NOTE)) {
                let mut out = [&jpg[..pos], &jpg[end..]].concat();
                Self { over: false, ..r }.write(&mut out);
                return out;
            }
            pos = end;
        }
        jpg
    }
    /// Czy z samej kopii da się wyciąć przezroczyste tło.
    pub fn cuts(&self) -> bool {
        // w wersji 2 zmieniło się tylko wykruszenie na ramce, więc pozostałe starsze kopie mają ten sam kształt
        let e = &self.edit.effects;
        (self.look == effect::LOOK || self.look == 1 && !(e.chips.is_some() && e.frame.is_some())) && e.has_holes()
    }
    /// Ile odbitki jest w każdym punkcie kopii `size`. Kształt zależy tylko od ustawień, więc wystarcza puste zdjęcie.
    fn shape(&self, size: (u32, u32)) -> Option<Vec<u8>> {
        let [w, h] = self.photo;
        let [left, top, right, low] = self.edit.effects.margins(w, h);
        if !self.cuts() || size != (w + left + right, h + top + low) {
            return None;
        }
        let e = &self.edit.effects;
        let over = e.over.map(|o| effect::Over { chips: o.chips, frame: o.frame, ..Default::default() });
        let only = effect::Effects { seed: e.seed, chips: e.chips, frame: e.frame, over, caption: e.caption, ..Default::default() };
        Some(only.finish_clear(&RgbImage::new(w, h)).pixels().map(|p| p.0[3]).collect())
    }
    /// Plik na stronę z samej kopii, bez oryginału. `more` to zmiany dodane teraz do gotowej kopii.
    pub fn export(&self, more: &Edit, path: &Path, kit: &Kit, format: Format, side: u32) -> Result<Ready, String> {
        match self.clear(more, &std::fs::read(path).map_err(|e| e.to_string())?, kit, format.most(side))? {
            Some((img, icc)) => format.pack(&img, icc),
            None => more.export(path, kit, format, side),
        }
    }
    /// To samo w pamięci. Bez wyniku: z tej kopii nie ma co wyciąć.
    pub(crate) fn clear(&self, more: &Edit, jpg: &[u8], kit: &Kit, most: u32) -> Result<Option<Clear>, String> {
        let (img, icc) = analyze::upright(jpg)?;
        let Some(shape) = self.shape(img.dimensions()) else { return Ok(None) };
        let img = spread(&img, &shape);
        let (w, h) = img.dimensions();
        let mask = RgbImage::from_fn(w, h, |x, y| Rgb([shape[(y * w + x) as usize]; 3]));
        let (img, mask) = match &more.crop {
            Some(c) => (crop::cut(&img, c)?, crop::cut(&mask, c)?),
            None => (img, mask),
        };
        let img = more.fitted(img, most)?;
        let (w, h) = img.dimensions();
        let mask = if mask.dimensions() == (w, h) { mask } else { analyze::resized(&mask, w, h)? };
        let mut out = more.sheet(img, kit)?;
        let [left, top, ..] = more.effects.margins(w, h);
        for (x, y, m) in mask.enumerate_pixels() {
            let a = &mut out.get_pixel_mut(x + left, y + top).0[3];
            *a = (u16::from(*a) * u16::from(m.0[0]) / 255) as u8;
        }
        // kopia dostała dopiero teraz papier albo tło, więc jej dziury je pokazują
        if more.effects.laid() {
            out = effect::solid(&more.effects.lay(&out, kit.card.as_deref()));
        }
        Ok(Some((out, icc)))
    }
}

/// Na miękkim brzegu kolor jest w JPG zmieszany z papierem, więc bierzemy go z najbliższych całych punktów.
fn spread(img: &RgbImage, shape: &[u8]) -> RgbImage {
    const WHOLE: u8 = 250;
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    out.as_flat_samples_mut().samples.par_chunks_exact_mut(w as usize * 3).enumerate().for_each(|(y, row)| {
        for (x, px) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = (x as i32, y as i32);
            if !(1..WHOLE).contains(&shape[(y * w + x) as usize]) {
                continue;
            }
            for r in 1..=8 {
                let (mut sum, mut n) = ([0u32; 3], 0);
                for (dx, dy) in (-r..=r).flat_map(|i| [(i, -r), (i, r), (-r, i), (r, i)]) {
                    let (nx, ny) = (x + dx, y + dy);
                    if (0..w).contains(&nx) && (0..h).contains(&ny) && shape[(ny * w + nx) as usize] >= WHOLE {
                        let p = img.get_pixel(nx as u32, ny as u32).0;
                        sum = std::array::from_fn(|i| sum[i] + u32::from(p[i]));
                        n += 1;
                    }
                }
                if n > 0 {
                    *px = sum.map(|v| (v / n) as u8);
                    break;
                }
            }
        }
    });
    out
}

/// Gdzie ostatnio leżały oryginały: odcisk obrazu i pełna ścieżka.
pub type Places = BTreeMap<String, String>;
const FILE: &str = "origins.json";
/// Najwięcej zapamiętanych miejsc. Bez wpisu oryginał i tak znajdzie się obok kopii.
const MOST: usize = 20_000;

/// Odciski policzonych już plików: ścieżka, rozmiar i data.
type Prints = HashMap<(PathBuf, u64, u64), Option<String>>;
#[derive(Default)]
pub struct Origins {
    prints: Mutex<Prints>,
    /// Miejsca z dysku, przeczytane przy pierwszym użyciu.
    places: Mutex<Option<Places>>,
}

impl Origins {
    fn print(&self, path: &Path) -> Option<String> {
        let (size, mtime) = crate::scan::stat(path).ok()?;
        let key = (path.to_path_buf(), size, mtime);
        if let Some(p) = lock(&self.prints).get(&key) {
            return p.clone();
        }
        let p = std::fs::read(path).ok().as_deref().and_then(print);
        let mut all = lock(&self.prints);
        if all.len() > 5000 {
            all.clear();
        }
        all.insert(key, p.clone());
        p
    }
}

impl Store {
    /// Oryginał kopii `copy`: obok niej pod dawną nazwą, w ukrytym folderze albo tam, gdzie program widział go ostatnio.
    /// Liczy się zawartość, więc nadpisany albo podmieniony plik nie jest już oryginałem.
    pub fn origin(&self, copy: &Path, r: &Recipe) -> Option<PathBuf> {
        self.photo(copy, &r.name, &r.from)
    }
    /// To samo dla dowolnego pliku `copy`, który pamięta nazwę zdjęcia i odcisk jego obrazu.
    pub fn photo(&self, copy: &Path, name: &str, from: &str) -> Option<PathBuf> {
        let known = self.places(|p| (p.get(from).map(PathBuf::from), false));
        let near = copy.with_file_name(name);
        let hidden = copy.parent().and_then(|d| kept::spot(d, from, name.as_ref()));
        [Some(near), hidden, known].into_iter().flatten().find(|p| meta::is_jpg(p) && p != copy && self.origins.print(p).as_deref() == Some(from))
    }
    /// Odcisk obrazu z pliku, liczony raz.
    pub fn print_of(&self, path: &Path) -> Option<String> {
        self.origins.print(path)
    }
    /// Zapamiętuje miejsce oryginału. Brak zapisu niczego nie psuje, więc nie zatrzymuje pracy.
    pub fn saw_origin(&self, from: &str, path: &Path) {
        let path = path.to_string_lossy().into_owned();
        self.places(|all| {
            if all.get(from) == Some(&path) {
                return ((), false);
            }
            while all.len() >= MOST {
                all.pop_first();
            }
            all.insert(from.into(), path);
            ((), true)
        });
    }
    /// Praca na zapamiętanych miejscach. Gdy `f` zwróci prawdę, zmiana trafia na dysk.
    fn places<T>(&self, f: impl FnOnce(&mut Places) -> (T, bool)) -> T {
        let mut now = lock(&self.origins.places);
        let all = now.get_or_insert_with(|| self.read_file(FILE).ok().flatten().unwrap_or_default());
        let (out, changed) = f(all);
        if changed {
            let _ = self.save_file(FILE, all, false);
        }
        out
    }
    /// Oryginał przeniesiony w programie ma od teraz nowe miejsce.
    pub(crate) fn carry_origin(&self, from: &Path, to: &Path) {
        let old = from.to_string_lossy();
        self.places(|all| {
            let mut moved = false;
            for v in all.values_mut().filter(|v| v.eq_ignore_ascii_case(&old)) {
                *v = to.to_string_lossy().into_owned();
                moved = true;
            }
            ((), moved)
        });
    }
}

/// Obraz z przezroczystością jako plik.
impl Format {
    /// Na chwilę do podglądu: szybciej, a plik może być większy.
    pub fn quick(self, img: &RgbaImage) -> Result<Vec<u8>, String> {
        match self {
            Self::Png => crate::export::png(img, None),
            Self::Webp | Self::Fine => crate::export::webp_quick(img),
        }
    }
    pub(crate) fn pack(self, img: &RgbaImage, icc: Option<Vec<u8>>) -> Result<Ready, String> {
        let data = match self {
            Self::Png => crate::export::png(img, icc)?,
            Self::Webp => crate::export::webp(img, icc.as_deref())?,
            Self::Fine => crate::export::webp_fine(img, icc.as_deref())?,
        };
        Ok(Ready { data, size: img.dimensions() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::effect::{Chips, Effects, Frame, FrameKind, Stain};
    use crate::light::Light;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("photoselector-przepis-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn photo(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, y| Rgb([(x * 170 / w) as u8 + 40, (y * 170 / h) as u8 + 40, 120]))
    }
    fn put(path: &Path, img: &RgbImage) {
        std::fs::write(path, analyze::encode_copy(img, None, None).unwrap()).unwrap();
    }
    fn torn() -> Effects {
        Effects { seed: 7, chips: Some(Chips::default()), ..Effects::default() }
    }
    fn of(path: &Path) -> Option<Recipe> {
        Recipe::read(&std::fs::read(path).unwrap())
    }

    #[test]
    fn a_copy_of_a_copy_still_starts_from_the_original() {
        let (dir, kit) = (folder("lancuch"), Kit::default());
        let store = Store::new(dir.join("dane")).unwrap();
        let first = dir.join("DSCF1.JPG");
        put(&first, &photo(600, 400));
        let warm = Edit { color: Color { warm: 0.4, ..Color::default() }, ..Edit::default() };
        let a = warm.save(&first, &kit).unwrap();
        let ra = of(&a).unwrap();
        assert_eq!((ra.name.as_str(), &ra.edit), ("DSCF1.JPG", &warm));
        assert!(meta::read(&a).unwrap().recipe && !meta::read(&first).unwrap().recipe);
        // druga kopia: ustawienia pierwszej i efekty, liczone od oryginału
        let source = store.origin(&a, &ra).unwrap();
        assert_eq!(source, first);
        let more = Edit { effects: torn(), origin: true, ..ra.edit };
        let b = more.save_near(&source, &a, &kit).unwrap();
        assert_eq!(b.file_name().unwrap(), "DSCF1_korekta2.JPG");
        std::fs::remove_file(&a).unwrap();
        let rb = of(&b).unwrap();
        assert_eq!((rb.name.as_str(), rb.edit.origin, rb.edit.effects), ("DSCF1.JPG", false, torn()));
        assert_eq!(store.origin(&b, &rb), Some(first.clone()));
        // nadpisany oryginał to już inne zdjęcie, a przeniesiony w programie nadal nim jest
        let moved = dir.join("inny");
        std::fs::create_dir_all(&moved).unwrap();
        store.saw_origin(&rb.from, &first);
        std::fs::rename(&first, moved.join("NOWA.JPG")).unwrap();
        assert_eq!(store.origin(&b, &rb), None);
        store.carry_origin(&first, &moved.join("NOWA.JPG"));
        assert_eq!(store.origin(&b, &rb), Some(moved.join("NOWA.JPG")));
        put(&first, &photo(500, 400));
        assert_eq!(store.origin(&b, &rb), Some(moved.join("NOWA.JPG")));
        put(&moved.join("NOWA.JPG"), &photo(500, 400));
        assert_eq!(store.origin(&b, &rb), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_copy_changed_elsewhere_loses_its_recipe() {
        let (dir, kit) = (folder("obca"), Kit::default());
        let first = dir.join("a.jpg");
        put(&first, &photo(300, 200));
        let e = Edit { light: Light { exposure: 0.5, ..Light::default() }, ..Edit::default() };
        let copy = std::fs::read(e.save(&first, &kit).unwrap()).unwrap();
        let r = Recipe::read(&copy).unwrap();
        // sama notatka w innym pliku nic nie znaczy
        let mut other = analyze::encode_copy(&photo(300, 200), None, None).unwrap();
        meta::comment(&mut other, &[NOTE, &serde_json::to_vec(&r).unwrap()].concat());
        assert_eq!(Recipe::read(&other), None);
        // opis dodany przez inny program nie zmienia obrazu
        let mut told = copy.clone();
        meta::comment(&mut told, b"opis");
        meta::note_sign(&mut told);
        assert_eq!(Recipe::read(&told), Some(r.clone()));
        for name in ["..\\a.jpg", "C:\\a.jpg", "b/a.jpg", "a.exe", ""] {
            let mut bad = analyze::encode_copy(&photo(300, 200), None, None).unwrap();
            Recipe { name: name.into(), ..r.clone() }.write(&mut bad);
            assert_eq!(Recipe::read(&bad), None, "{name}");
        }
        assert!(Recipe::read(&copy[..200]).is_none() && Recipe::read(b"").is_none() && print(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_background_can_be_cut_without_the_original() {
        let (dir, kit) = (folder("tlo"), Kit::default());
        let first = dir.join("a.jpg");
        put(&first, &photo(900, 600));
        let framed = |kind| Effects { frame: Some(Frame { kind, ..Frame::default() }), ..Effects { seed: 7, ..Effects::default() } };
        let see = |r: &Ready| image::load_from_memory(&r.data).unwrap().into_rgba8();
        for e in [torn(), framed(FrameKind::Deckle), framed(FrameKind::Instant), Effects { frame: Some(Frame::default()), ..torn() }] {
            let edit = Edit { effects: e, ..Edit::default() };
            let copy = edit.save(&first, &kit).unwrap();
            let r = of(&copy).unwrap();
            assert!(r.cuts());
            assert_eq!(Recipe { look: 1, ..r.clone() }.cuts(), e.chips.is_none() || e.frame.is_none());
            let (good, got) =
                (see(&edit.export(&first, &kit, Format::Png, 0).unwrap()), see(&r.export(&Edit::default(), &copy, &kit, Format::Png, 0).unwrap()));
            assert_eq!(good.dimensions(), got.dimensions());
            let mut far = 0;
            for (a, b) in good.pixels().zip(got.pixels()) {
                assert_eq!(a.0[3], b.0[3]);
                far += usize::from(a.0[3] > 0 && (0..3).any(|i| u16::from(a.0[i].abs_diff(b.0[i])) * u16::from(a.0[3]) / 255 > 40));
            }
            assert!(far * 200 < good.pixels().len(), "{far}");
            // plamy dodane do gotowej kopii nie wychodzą poza odbitkę, także po zmniejszeniu i kadrowaniu
            let stain = Edit {
                effects: Effects { seed: 3, stain: Some(Stain { amount: 1.0, power: 1.0, ..Stain::default() }), ..Effects::default() },
                ..Edit::default()
            };
            let dirty = see(&r.export(&stain, &copy, &kit, Format::Png, 0).unwrap());
            assert!(dirty.pixels().zip(got.pixels()).all(|(a, b)| a.0[3] == b.0[3]) && dirty != got);
            let small = r.export(&stain, &copy, &kit, Format::Png, 400).unwrap();
            assert_eq!(small.size.0.max(small.size.1), 400);
            assert_eq!(see(&small).get_pixel(0, 0).0[3], 0);
            let half = Edit { crop: Some(crop::Crop { w: 0.5, h: 0.5, ..crop::Crop::FULL }), ..Edit::default() };
            assert!(see(&r.export(&half, &copy, &kit, Format::Png, 0).unwrap()).pixels().all(|p| p.0[3] > 0));
        }
        // zwykła odbitka i dawny kształt efektów nie mają czego wycinać
        let copy = Edit { effects: framed(FrameKind::Print), ..Edit::default() }.save(&first, &kit).unwrap();
        assert!(!of(&copy).unwrap().cuts());
        assert!(!Recipe { look: effect::LOOK + 1, ..of(&Edit { effects: torn(), ..Edit::default() }.save(&first, &kit).unwrap()).unwrap() }.cuts());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
