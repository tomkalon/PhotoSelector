//! Podpis pod zdjęciem: tytuł i autor, wydrukowane farbą na kartce albo na ramce.
//!
//! Farba lekko rozlewa się w papier, więc litery mają nierówny brzeg, nierówne krycie i miejscami prześwitują.
//! Wszystko liczy się względem wielkości liter, więc podgląd i pełny plik wyglądają tak samo.
use super::{Wave, blend};
use crate::light::step;
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};
use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::LazyLock;

/// Tyle znaków ma najdłuższy tytuł. Tak samo liczy okno.
pub const LETTERS: usize = 80;
const BYTES: usize = 200;

/// Krótki napis, który kopiuje się razem z resztą ustawień.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Words {
    len: u8,
    text: [u8; BYTES],
}
impl Words {
    pub const EMPTY: Self = Self { len: 0, text: [0; BYTES] };
    /// Za długi napis jest ucięty, a nie odrzucony, żeby jeden podpis nie zablokował wczytania poprawek.
    pub fn new(text: &str) -> Self {
        let mut out = Self::EMPTY;
        for c in text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(LETTERS) {
            let at = usize::from(out.len);
            if at + c.len_utf8() > BYTES {
                break;
            }
            out.len += c.encode_utf8(&mut out.text[at..]).len() as u8;
        }
        out
    }
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.text[..usize::from(self.len)]).unwrap_or_default().trim()
    }
}
impl std::fmt::Debug for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_str().fmt(f)
    }
}
impl Serialize for Words {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}
impl<'de> Deserialize<'de> for Words {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::new(&String::deserialize(d)?))
    }
}

/// Układ podpisu, taki jak w druku.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    /// Książka: tytuł od lewej, pod nim autor.
    #[default]
    Book,
    /// Tablica z atlasu: oba wiersze na środku.
    Plate,
    /// Pocztówka: autor po lewej, tytuł po prawej, w jednym wierszu.
    Postcard,
    /// Rycina: autor drobno po lewej tuż pod obrazem, tytuł niżej na środku.
    Etching,
    /// Magazyn: tytuł od lewej, a autor pionowo wzdłuż prawego boku.
    Press,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Caption {
    pub title: Words,
    pub author: Words,
    pub form: Form,
    pub size: f32,
    /// Odstęp od zdjęcia.
    pub gap: f32,
}
impl Default for Caption {
    fn default() -> Self {
        Self { title: Words::EMPTY, author: Words::EMPTY, form: Form::Book, size: 0.4, gap: 0.35 }
    }
}

/// Jeden wiersz w układzie. Wymiary jako część wielkości liter tytułu.
struct Spot {
    author: bool,
    em: f32,
    /// Linia, na której stoją litery, licząc od góry napisu.
    base: f32,
    /// 0 od lewej, 0,5 na środku, 1 od prawej.
    side: f32,
}
/// Autor jest mniejszy od tytułu, a wzdłuż boku jeszcze mniejszy.
const SMALL: f32 = 0.66;
const TINY: f32 = 0.56;

impl Caption {
    pub fn is_blank(&self) -> bool {
        self.title.as_str().is_empty() && self.author.as_str().is_empty()
    }
    pub fn valid(&self) -> bool {
        [self.size, self.gap].iter().all(|v| (0.0..=1.0).contains(v))
    }
    /// Wielkość liter tytułu przy krótszym boku `short`.
    fn em(&self, short: f32) -> f32 {
        short * (0.02 + 0.042 * self.size)
    }
    /// Wiersze pod zdjęciem i ich wspólna wysokość.
    fn plan(&self) -> (Vec<Spot>, f32) {
        let (title, author) = (!self.title.as_str().is_empty(), !self.author.as_str().is_empty());
        let one = |author, em, base, side| Spot { author, em, base, side };
        let side = if self.form == Form::Plate { 0.5 } else { 0.0 };
        let mut all = Vec::new();
        let mut tall = 0.0;
        if self.form == Form::Etching && author {
            all.push(one(true, TINY, 0.42, 0.0));
            tall = 0.56;
        }
        if title {
            let side = match self.form {
                Form::Postcard => 1.0,
                Form::Etching => 0.5,
                _ => side,
            };
            let base = if tall > 0.0 { 1.62 } else { 0.72 };
            all.push(one(false, 1.0, base, side));
            tall = base + 0.23;
        }
        if author && !matches!(self.form, Form::Etching | Form::Press) {
            let base = match self.form {
                Form::Postcard if title => 0.72,
                _ if title => 1.66,
                _ => 0.5,
            };
            all.push(one(true, SMALL, base, side));
            tall = tall.max(base + 0.16);
        }
        (all, tall)
    }
    /// Odstęp między zdjęciem a napisem. Autor ryciny stoi tuż pod obrazem.
    fn gap(&self) -> f32 {
        (0.2 + 1.86 * self.gap) * self.near()
    }
    fn near(&self) -> f32 {
        if self.form == Form::Etching && !self.author.as_str().is_empty() { 0.5 } else { 1.0 }
    }
    fn upright(&self) -> bool {
        self.form == Form::Press && !self.author.as_str().is_empty()
    }
    /// Miejsce potrzebne na kartce obok zdjęcia i pod nim, razem z odstępem.
    pub(super) fn room(&self, short: f32) -> [f32; 2] {
        let (em, tall) = (self.em(short), self.plan().1);
        [if self.upright() { em * TINY * 1.4 } else { 0.0 }, if tall > 0.0 { em * (tall + self.gap()) } else { 0.0 }]
    }
    /// Najwęższy brzeg ramki z boku i u dołu, w którym mieści się napis, jako część krótszego boku.
    pub(super) fn margin(&self) -> [f32; 2] {
        let [side, below] = self.room(1.0);
        let em = self.em(1.0);
        [if side > 0.0 { side + em * 0.3 } else { 0.0 }, if below > 0.0 { below + em * 0.9 } else { 0.0 }]
    }
}

static BOOK: LazyLock<Option<[FontRef<'static>; 2]>> = LazyLock::new(|| {
    let read = |data| FontRef::try_from_slice(data).ok();
    Some([read(include_bytes!("../../fonts/OldStandard-Regular.ttf"))?, read(include_bytes!("../../fonts/OldStandard-Italic.ttf"))?])
});

/// Kolor farby na jasnym papierze i na ciemnym.
const INK: [f32; 3] = [0.135, 0.115, 0.108];
const CHALK: [f32; 3] = [0.9, 0.88, 0.83];

/// Jeden wydrukowany wiersz: ile farby leży w każdym punkcie.
struct Line {
    from: [i32; 2],
    w: usize,
    h: usize,
    ink: Vec<f32>,
}
/// Podpis gotowy do nałożenia, w punktach obrazu, na którym leży.
pub(super) struct Printed {
    lines: Vec<Line>,
    dark: bool,
}

impl Printed {
    /// `photo` to miejsce zdjęcia: lewy, górny, prawy i dolny brzeg. `short` to bok, od którego zależy wielkość liter,
    /// a `dark` mówi, że pod spodem jest ciemno. W ramce o dolnym brzegu `margin` napis stoi w jego połowie.
    pub(super) fn new(c: &Caption, photo: [f32; 4], margin: Option<f32>, short: f32, seed: u32, dark: bool) -> Self {
        let em = c.em(short);
        let (spots, tall) = c.plan();
        let [left, top, right, low] = photo;
        let gap = c.gap() * em;
        // szeroki dół ramki dzieli się w tej samej proporcji, więc domyślnie napis stoi w jego połowie
        let free = |m: f32| (m - tall * em).max(0.0);
        let y = low + margin.map_or(gap, |m| (free(m) * (c.gap / 0.7).min(0.7) * c.near()).max(gap));
        let fonts = BOOK.as_ref().filter(|_| em > 0.5 && right - left > 4.0);
        let text = |author: bool| if author { c.author.as_str() } else { c.title.as_str() };
        let salt = |author: bool| seed.wrapping_add(u32::from(author) * 50);
        // za długi napis robi się mniejszy, ale nie wychodzi poza zdjęcie; dwa w jednym wierszu maleją razem
        let room = right - left;
        let wide = |s: &Spot| fonts.map_or(0.0, |f| em * s.em * width(&f[usize::from(s.author)], text(s.author)));
        let fit = |all: f32| (room / all.max(1.0)).min(1.0);
        let row = (c.form == Form::Postcard).then(|| fit(spots.iter().map(wide).sum::<f32>() + if spots.len() > 1 { em * 1.4 } else { 0.0 }));
        let line = |s: &Spot| {
            let size = em * s.em * row.unwrap_or_else(|| fit(wide(s)));
            Line::new(&fonts?[usize::from(s.author)], text(s.author), size, [left, y + em * s.base], room, s.side, salt(s.author))
        };
        let mut lines: Vec<Line> = spots.iter().filter_map(line).collect();
        if c.upright() {
            let small = em * TINY;
            let along = fonts.and_then(|f| {
                let size = small * ((low - top) / (small * width(&f[1], text(true))).max(1.0)).min(1.0);
                Line::new(&f[1], text(true), size, [0.0; 2], low - top, 0.0, salt(true))
            });
            lines.extend(along.map(|l| l.upright([right + small * 1.05, low])));
        }
        Self { lines, dark }
    }
    #[inline(always)]
    pub(super) fn put(&self, c: &mut [f32; 3], x: f32, y: f32) {
        for l in &self.lines {
            let (i, j) = (x as i32 - l.from[0], y as i32 - l.from[1]);
            if i < 0 || j < 0 || i as usize >= l.w || j as usize >= l.h {
                continue;
            }
            let k = l.ink[j as usize * l.w + i as usize];
            if k > 0.0 {
                // farba przyciemnia papier, więc widać pod nią włókna, a kreda zakrywa ciemny karton
                *c = if self.dark { blend(*c, CHALK, k * 0.92) } else { std::array::from_fn(|n| c[n] * (1.0 - k * (1.0 - INK[n]))) };
            }
        }
    }
}

/// Rozmycie Gaussa, osobno w poziomie i w pionie.
fn soften(px: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let r = (sigma * 2.6).ceil() as usize;
    let weight: Vec<f32> = (0..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let all = weight[0] + 2.0 * weight[1..].iter().sum::<f32>();
    let pass = |src: &[f32], step: usize, long: usize, place: fn(usize, usize) -> usize| {
        let mut out = vec![0.0; src.len()];
        out.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
            for (x, v) in row.iter_mut().enumerate() {
                let (here, at) = (y * w + x, place(x, y));
                let mut sum = src[here] * weight[0];
                for (i, k) in weight.iter().enumerate().skip(1) {
                    if at >= i {
                        sum += src[here - i * step] * k;
                    }
                    if at + i < long {
                        sum += src[here + i * step] * k;
                    }
                }
                *v = sum / all;
            }
        });
        out
    };
    pass(&pass(px, 1, w, |x, _| x), w, h, |_, y| y)
}

/// Litery z ich początkami i szerokość całego napisu przy wielkości 1. Znaki spoza kroju są pominięte.
fn spread(font: &FontRef<'static>, text: &str) -> (Vec<(GlyphId, f32)>, f32) {
    let one = font.as_scaled(unit(font));
    let (mut all, mut wide): (Vec<(GlyphId, f32)>, f32) = (Vec::new(), 0.0);
    for g in text.chars().map(|c| font.glyph_id(c)).filter(|g| g.0 != 0) {
        wide += all.last().map_or(0.0, |l| one.kern(l.0, g));
        all.push((g, wide));
        wide += one.h_advance(g);
    }
    (all, wide)
}
fn width(font: &FontRef<'static>, text: &str) -> f32 {
    spread(font, text).1
}
/// Skala, w której firet ma wielkość 1.
fn unit(font: &FontRef<'static>) -> PxScale {
    PxScale::from(font.height_unscaled() / font.units_per_em().unwrap_or(1000.0))
}

impl Line {
    /// `base` to początek miejsca na napis i linia, na której stoją litery, a `room` szerokość tego miejsca.
    fn new(font: &FontRef<'static>, text: &str, em: f32, base: [f32; 2], room: f32, side: f32, seed: u32) -> Option<Self> {
        let (glyphs, wide) = spread(font, text);
        if wide <= 0.0 || em <= 0.0 {
            return None;
        }
        let left = base[0] + (room - wide * em) * side;
        // małe litery liczymy w powiększeniu, bo inaczej na podglądzie farba by je zalała
        let more = (72.0 / em).ceil().clamp(1.0, 16.0);
        let (big, edge) = (em * more, 0.3 * em + 2.0);
        let from = [(left - edge).floor(), (base[1] - 1.05 * em - 1.0).floor()];
        let (w, h) = ((wide * em + 2.0 * edge).ceil() as usize + 1, (1.5 * em).ceil() as usize + 3);
        let (bw, bh) = (w * more as usize, h * more as usize);
        let mut mask = vec![0.0f32; bw * bh];
        for (g, x) in glyphs {
            let origin = point((left + x * em - from[0]) * more, (base[1] - from[1]) * more);
            let Some(shape) = font.outline_glyph(g.with_scale_and_position(PxScale::from(unit(font).y * big), origin)) else { continue };
            let min = shape.px_bounds().min;
            shape.draw(|x, y, k| {
                let (x, y) = (min.x as i32 + x as i32, min.y as i32 + y as i32);
                if (0..bw as i32).contains(&x) && (0..bh as i32).contains(&y) {
                    let v = &mut mask[y as usize * bw + x as usize];
                    *v = (*v + k).min(1.0);
                }
            });
        }
        let near = soften(&mask, bw, bh, big * 0.017);
        let wide = soften(&mask, bw, bh, big * 0.045);
        let wave = |freq: f32, n: u32, gain: f32| Wave::new(freq / big, 0.4 + n as f32, seed.wrapping_add(n), gain);
        let (rough, bays) = (wave(34.0, 0, 0.12), wave(12.0, 1, 0.075));
        let (load, bare) = (wave(1.1, 2, 0.11), wave(38.0, 3, 1.0));
        let mut full = vec![0.0f32; bw * bh];
        full.par_chunks_exact_mut(bw).enumerate().for_each(|(y, row)| {
            for (x, v) in row.iter_mut().enumerate() {
                let (m, deep) = (near[y * bw + x], wide[y * bw + x]);
                if m < 0.04 {
                    continue;
                }
                let (x, y) = (x as f32, y as f32);
                let k = step(0.21, 0.45, m + rough.at(x, y) + bays.at(x, y));
                // w grubych kreskach farba nie wszędzie przylgnęła do papieru, a na brzegu zebrało się jej więcej
                let gap = step(0.75, 1.7, bare.at(x, y)) * step(0.4, 0.8, deep) * 0.42;
                *v = (k * (0.86 + load.at(x, y) - gap + 0.12 * (1.0 - deep))).clamp(0.0, 1.0);
            }
        });
        let n = more as usize;
        let ink = if n == 1 {
            full
        } else {
            let mut small = vec![0.0; w * h];
            small.par_chunks_exact_mut(w).enumerate().for_each(|(y, row)| {
                for (x, v) in row.iter_mut().enumerate() {
                    *v = (0..n).map(|j| full[(y * n + j) * bw + x * n..][..n].iter().sum::<f32>()).sum::<f32>() / (n * n) as f32;
                }
            });
            small
        };
        Some(Self { from: from.map(|v| v as i32), w, h, ink })
    }
    /// Wiersz czytany z dołu do góry. `at` to miejsce, w którym zaczyna się na swojej linii.
    fn upright(self, at: [f32; 2]) -> Self {
        let (w, h) = (self.h, self.w);
        let ink = (0..w * h).map(|n| self.ink[(n % w) * self.w + self.w - 1 - n / w]).collect();
        Self { from: [at[0].round() as i32 + self.from[1], at[1].round() as i32 - self.from[0] - h as i32], w, h, ink }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{BackKind, Effects, Frame, FrameColor, FrameKind, Over, Page};
    use image::{Rgb, RgbImage};

    const ALL: [Form; 5] = [Form::Book, Form::Plate, Form::Postcard, Form::Etching, Form::Press];
    fn words(form: Form) -> Caption {
        Caption { title: Words::new("Bazylika Santa Croce, Florencja"), author: Words::new("fot. Żółć Gęślą"), form, ..Caption::default() }
    }
    fn done(e: &Effects, w: u32, h: u32) -> RgbImage {
        e.finish(RgbImage::from_pixel(w, h, Rgb([90, 120, 150])), 1.0, None)
    }
    /// Prostokąt, w którym dwa obrazy się różnią: lewy, górny, prawy i dolny brzeg.
    fn changed(a: &RgbImage, b: &RgbImage) -> Option<[u32; 4]> {
        assert_eq!(a.dimensions(), b.dimensions());
        let far = |a: &Rgb<u8>, b: &Rgb<u8>| (0..3).any(|i| a.0[i].abs_diff(b.0[i]) > 12);
        a.enumerate_pixels().zip(b.pixels()).filter(|((_, _, p), q)| far(p, q)).fold(None, |all, ((x, y, _), _)| {
            let [l, t, r, d] = all.unwrap_or([x, y, x, y]);
            Some([l.min(x), t.min(y), r.max(x), d.max(y)])
        })
    }

    #[test]
    fn words_are_cut_and_never_refused() {
        let long = "ż".repeat(500);
        assert_eq!(Words::new(&long).as_str().chars().count(), LETTERS);
        assert!(Words::new(&"🙂".repeat(500)).as_str().len() <= BYTES);
        assert_eq!(Words::new(" a\nb ").as_str(), "a b");
        let c: Caption = serde_json::from_str(&format!(r#"{{"title":"{long}","form":"etching"}}"#)).unwrap();
        assert_eq!((c.title.as_str().chars().count(), c.form, c.size, c.gap), (LETTERS, Form::Etching, 0.4, 0.35));
        assert_eq!(serde_json::from_str::<Caption>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        assert!(c.valid() && !Caption { gap: 1.1, ..c }.valid() && !Caption { size: f32::NAN, ..c }.valid());
        // wszystkie polskie litery są w kroju
        let font = &BOOK.as_ref().unwrap()[0];
        assert!("ĄĆĘŁŃÓŚŹŻąćęłńóśźż„”–©".chars().all(|c| font.glyph_id(c).0 != 0));
    }

    #[test]
    fn a_caption_is_printed_only_on_paper() {
        let e = Effects { seed: 3, ..Effects::default() };
        let on = |e: Effects, form| Effects { caption: Some(words(form)), ..e };
        let film = Effects { frame: Some(Frame { kind: FrameKind::Film, ..Frame::default() }), ..e };
        for form in ALL {
            // bez kartki i bez ramki albo na kliszy nie ma go gdzie wydrukować
            assert_eq!(done(&on(e, form), 600, 400), done(&e, 600, 400));
            assert_eq!(done(&on(film, form), 600, 400), done(&film, 600, 400));
            // na ramce i na kartce nie dotyka zdjęcia i cały się mieści
            for (w, h) in [(900, 600), (600, 900)] {
                for (clean, paper) in [
                    (Effects { page: Some(Page { kind: BackKind::White, size: 0.95, ..Page::default() }), ..e }, true),
                    (Effects { frame: Some(Frame { color: FrameColor::Black, width: 0.0, ..Frame::default() }), ..e }, false),
                ] {
                    let with = on(clean, form);
                    let size = with.size(w, h);
                    let out = done(&with, w, h);
                    assert_eq!(out.dimensions(), size, "{form:?}");
                    let [x, y, pw, ph] = with.place(w, h, [0, 0, w, h]);
                    // ta sama kartka albo ramka z podpisem, w którym nie ma żadnej znanej litery
                    let none = Caption { title: Words::new("漢"), author: Words::new("漢"), ..words(form) };
                    let [l, t, r, d] = changed(&out, &done(&Effects { caption: Some(none), ..clean }, w, h)).unwrap();
                    assert!(l + 2 >= x && r < size.0 - 1 && d < size.1 - 1, "{form:?} {paper}: {l} {t} {r} {d} {size:?}");
                    assert!(if form == Form::Press { r > x + pw && t < y + ph } else { t >= y + ph - 1 && r <= x + pw + 1 }, "{form:?} {paper}");
                }
            }
        }
    }

    #[test]
    fn every_layout_puts_the_lines_where_its_name_says() {
        let e = Effects { frame: Some(Frame { width: 1.0, ..Frame::default() }), ..Effects::default() };
        let blank = Caption { title: Words::new("漢"), author: Words::new("漢"), ..Caption::default() };
        let at = |c: Caption| {
            // te same wiersze ze znakiem spoza kroju, więc ramka jest taka sama, ale pusta
            let gone = |w: Words, blank: Words| if w.as_str().is_empty() { w } else { blank };
            let base = Effects { caption: Some(Caption { title: gone(c.title, blank.title), author: gone(c.author, blank.author), ..c }), ..e };
            changed(&done(&Effects { caption: Some(c), ..e }, 1200, 800), &done(&base, 1200, 800)).unwrap()
        };
        let one = |form, title: &str, author: &str| at(Caption { title: Words::new(title), author: Words::new(author), form, ..Caption::default() });
        let edge = e.margins(1200, 800)[0];
        let (left, right) = (edge, edge + 1200);
        let mid = |[l, _, r, _]: [u32; 4]| (l + r) / 2;
        for form in [Form::Book, Form::Press] {
            assert!(one(form, "Tytuł", "").first().unwrap().abs_diff(left) < 8);
        }
        assert!(mid(one(Form::Plate, "Tytuł", "fot. Jan")).abs_diff(edge + 600) < 8);
        assert!(one(Form::Postcard, "Tytuł", "")[2].abs_diff(right) < 8);
        let both = one(Form::Postcard, "Tytuł", "fot. Jan");
        assert!(both[0].abs_diff(left) < 8 && both[2].abs_diff(right) < 8);
        // autor ryciny stoi tuż pod obrazem, a tytuł niżej na środku
        let c = Caption { author: Words::new("fot. Jan"), form: Form::Etching, ..Caption::default() };
        assert!(at(c)[0].abs_diff(left) < 8 && mid(one(Form::Etching, "Tytuł", "")).abs_diff(edge + 600) < 8);
        assert!(one(Form::Press, "Tytuł", "fot. Jan")[2] > right);
        // odstęp odsuwa napis od zdjęcia, a większe litery zajmują więcej miejsca
        let put = |gap, size| at(Caption { title: Words::new("Tytuł"), gap, size, ..Caption::default() });
        let (near, mid, far) = (put(0.0, 0.4), put(0.35, 0.4), put(1.0, 0.4));
        assert!(near[1] + 6 < mid[1] && mid[1] + 6 < far[1], "{near:?} {mid:?} {far:?}");
        assert!(put(0.35, 1.0)[2] > mid[2] + 20);
    }

    #[test]
    fn a_long_title_shrinks_and_the_top_frame_carries_the_words() {
        let title = Words::new(&"Bardzo długi tytuł zdjęcia ".repeat(3));
        let frame = Some(Frame::default());
        let e = Effects { frame, caption: Some(Caption { title, size: 1.0, ..words(Form::Postcard) }), ..Effects::default() };
        let plain = Effects { caption: Some(Caption { title: Words::new("漢"), author: Words::new("漢"), ..e.caption.unwrap() }), ..e };
        let edge = e.margins(500, 800)[0];
        let [l, _, r, _] = changed(&done(&e, 500, 800), &done(&plain, 500, 800)).unwrap();
        assert!(l + 2 >= edge && r <= edge + 502, "{l} {r}");
        // druga ramka przejmuje podpis, a pierwsza wraca do swojej szerokości
        let two = Effects { over: Some(Over { frame, ..Over::default() }), ..e };
        let [.., low] = two.margins(500, 800);
        let bare = Effects { caption: None, ..two }.margins(500, 800);
        let first = Effects { caption: None, ..e }.margins(500, 800);
        assert!(low > bare[3] && two.top().unwrap().caption == e.caption && two.first().margins(500, 800) == first);
        // sam podpis bez słów to brak efektów
        assert!(Effects { caption: Some(Caption::default()), ..Effects::default() }.is_none());
    }
}
