//! Podpis pod zdjęciem: tytuł i autor, wydrukowane farbą na kartce albo na ramce.
//!
//! Farba lekko rozlewa się w papier, więc litery mają nierówny brzeg, nierówne krycie i miejscami prześwitują.
//! Wszystko liczy się względem wielkości liter, więc podgląd i pełny plik wyglądają tak samo.
use super::leaf::{Article, Leaf, Run};
use super::{Wave, blend};
use crate::light::step;
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};
use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};
use std::sync::LazyLock;

/// Tyle znaków i wierszy ma najdłuższy tytuł. Tak samo liczy okno.
pub const LETTERS: usize = 160;
pub const LINES: usize = 6;

/// Znaczniki w tekście: od każdego krój zmienia się na drugi, najdalej do końca wiersza. Nie ma ich na klawiaturze
/// ani w kroju pisma, więc nie mylą się z treścią, a starsza wersja programu po prostu je pominie.
pub const TO_BOLD: char = '\u{E001}';
pub const TO_ITALIC: char = '\u{E002}';
/// Te dwa zmieniają wielkość liter: na mniejsze, na większe i z powrotem.
pub const TO_SMALL: char = '\u{E003}';
pub const TO_LARGE: char = '\u{E004}';
fn is_mark(c: char) -> bool {
    matches!(c, TO_BOLD | TO_ITALIC | TO_SMALL | TO_LARGE)
}
/// Sama treść, bez znaczników.
pub(super) fn bare(text: &str) -> String {
    text.chars().filter(|c| !is_mark(*c)).collect()
}
/// Tekst ucięty do `most` znaków, nie licząc znaczników, i bez innych znaków sterujących niż koniec wiersza.
pub(super) fn clipped(text: &str, most: usize) -> String {
    let mut n = 0;
    let all = text.replace("\r\n", "\n");
    let all = all.chars().take_while(|c| {
        n += usize::from(!is_mark(*c));
        n <= most
    });
    let all: String = all.map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect();
    if bare(&all).trim().is_empty() { String::new() } else { all.trim().to_string() }
}
/// Treść jednego wiersza i miejsca, od których zmienia się w nim krój albo wielkość liter.
pub(super) fn faces(line: &str) -> (String, Vec<(usize, usize)>) {
    let (mut text, mut all, mut face) = (String::new(), vec![(0, PLAIN)], PLAIN);
    for c in line.chars() {
        match c {
            TO_BOLD => face ^= BOLD,
            TO_ITALIC => face ^= ITALIC,
            TO_SMALL => face = (face ^ LITTLE) & !LARGE,
            TO_LARGE => face = (face ^ LARGE) & !LITTLE,
            _ => {
                if all.last().is_some_and(|l| l.1 != face) {
                    all.push((text.len(), face));
                }
                text.push(c);
            }
        }
    }
    (text, all)
}
/// Wiersz podzielony na kawałki z jednym krojem i jego szerokość. `base` to krój bez znaczników.
pub(super) fn runs(line: &str, base: usize) -> (Vec<Run>, f32) {
    let (text, all) = faces(line);
    let (mut out, mut x) = (Vec::new(), 0.0);
    for (n, (from, face)) in all.iter().enumerate() {
        let part = &text[*from..all.get(n + 1).map_or(text.len(), |l| l.0)];
        if !part.is_empty() {
            let (k, face) = (sized(*face), (face & FACE) ^ base);
            out.push(Run { face, text: part.into(), x, k });
            x += width(face, part) * k;
        }
    }
    (out, x)
}

/// Ile razy litery są większe od zwykłych.
fn sized(face: usize) -> f32 {
    match face & !FACE {
        LITTLE => 0.7,
        LARGE => 1.4,
        _ => 1.0,
    }
}
/// Największe litery w wierszu. Od nich zależy, ile zajmuje miejsca.
fn tallest(line: &str) -> f32 {
    let k = runs(line, PLAIN).0.iter().filter(|r| !r.text.trim().is_empty()).map(|r| r.k).fold(0.0, f32::max);
    if k > 0.0 { k } else { 1.0 }
}
/// Linie kolejnych wierszy i to, o ile niżej kończy się ostatni niż jeden zwykły wiersz, w wielkościach liter.
/// Zero to miejsce, w którym stoi pierwszy wiersz zwykłych liter. Tak samo liczy okno (`stack`).
pub(super) fn stack(lines: &[&str], step: f32) -> (Vec<f32>, f32) {
    let tall: Vec<f32> = lines.iter().map(|l| tallest(l)).collect();
    let mut at = 0.72 * (tall.first().unwrap_or(&1.0) - 1.0);
    let mut all = vec![at];
    for t in tall.windows(2) {
        // większe litery odsuwają się od wiersza nad sobą, a trochę też od tego pod sobą
        at += step * (0.3 * t[0] + 0.7 * t[1]);
        all.push(at);
    }
    (all, at + 0.23 * (tall.last().unwrap_or(&1.0) - 1.0))
}

/// Krótki napis, który kopiuje się razem z resztą ustawień.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Words(Article);
impl Words {
    pub const EMPTY: Self = Self(Article::EMPTY);
    /// Za długi napis jest ucięty, a nie odrzucony, żeby jeden podpis nie zablokował wczytania poprawek.
    pub fn new(text: &str) -> Self {
        Self(Article::new(&clipped(text, LETTERS).splitn(LINES, '\n').map(|l| l.replace('\n', " ")).collect::<Vec<_>>().join("\n")))
    }
    pub fn as_str(&self) -> &'static str {
        self.0.as_str()
    }
    /// Kolejne wiersze. Pusty napis nie ma żadnego.
    pub(super) fn lines(&self) -> Vec<&'static str> {
        if self.0.is_empty() { Vec::new() } else { self.as_str().split('\n').map(str::trim).collect() }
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
    /// Leksykon: cała strona z nagłówkiem i hasłami w kolumnach. Na ramce wygląda jak książka.
    Lexicon,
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
    /// Odstęp między wierszami.
    #[serde(skip_serializing_if = "usual")]
    pub lead: f32,
    /// Hasła na stronie leksykonu, każde w osobnym akapicie.
    #[serde(skip_serializing_if = "Article::is_empty")]
    pub text: Article,
    /// Własny nagłówek strony. Bez niego są w nim pierwsze i ostatnie hasło.
    #[serde(skip_serializing_if = "Article::is_empty")]
    pub head: Article,
    /// Numer strony, a zero to strona bez numeru.
    #[serde(skip_serializing_if = "none")]
    pub number: u16,
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn none(n: &u16) -> bool {
    *n == 0
}
/// Zwykły odstęp między wierszami.
const USUAL: f32 = 0.3;
#[allow(clippy::trivially_copy_pass_by_ref, clippy::float_cmp)]
fn usual(v: &f32) -> bool {
    *v == USUAL
}
impl Default for Caption {
    fn default() -> Self {
        Self {
            title: Words::EMPTY,
            author: Words::EMPTY,
            form: Form::Book,
            size: 0.4,
            gap: 0.35,
            lead: USUAL,
            text: Article::default(),
            head: Article::default(),
            number: 0,
        }
    }
}

/// Jeden wiersz w układzie. Wymiary jako część wielkości liter tytułu.
struct Spot {
    author: bool,
    /// Który to wiersz tytułu albo autora.
    line: usize,
    em: f32,
    /// Linia, na której stoją litery, licząc od góry napisu.
    base: f32,
    /// 0 od lewej, 0,5 na środku, 1 od prawej.
    side: f32,
}
/// Autor jest mniejszy od tytułu, a wzdłuż boku jeszcze mniejszy.
const SMALL: f32 = 0.66;
const TINY: f32 = 0.56;
/// Zwykły odstęp między wierszami tytułu albo autora, w wielkościach ich liter.
const STEP: f32 = 1.2;

impl Caption {
    pub fn is_blank(&self) -> bool {
        let page = self.form == Form::Lexicon && (!self.text.is_empty() || !self.head.is_empty() || self.number > 0);
        self.title.as_str().is_empty() && self.author.as_str().is_empty() && !page
    }
    pub fn valid(&self) -> bool {
        [self.size, self.gap, self.lead].iter().all(|v| (0.0..=1.0).contains(v))
    }
    /// Wielkość liter tytułu przy krótszym boku `short`.
    fn em(&self, short: f32) -> f32 {
        short * (0.02 + 0.042 * self.size)
    }
    /// Odstęp między wierszami w wielkościach liter i to, ile razy jest większy od zwykłego.
    pub(super) fn step(&self) -> (f32, f32) {
        let step = 0.9 + self.lead;
        (step, step / STEP)
    }
    /// Wiersze pod zdjęciem i ich wspólna wysokość.
    fn plan(&self) -> (Vec<Spot>, f32) {
        let (step, loose) = self.step();
        let (title, author) = (self.title.lines(), self.author.lines());
        let (names, signs) = (stack(&title, step), stack(&author, step));
        let mut all = Vec::new();
        // zwraca, o ile niżej kończy się ostatni wiersz niż pierwszy zwykły
        let mut put = |author, (at, more): &(Vec<f32>, f32), em: f32, base: f32, side| {
            all.extend(at.iter().enumerate().map(|(line, at)| Spot { author, line, em, base: base + at * em, side }));
            more * em
        };
        let (mut tall, mut under) = (0.0, 0.72);
        if self.form == Form::Etching && !author.is_empty() {
            let more = put(true, &signs, TINY, 0.42, 0.0);
            (tall, under) = (0.56 + more, 0.42 + more + 1.2 * loose);
        }
        // tytuł i autor w jednym wierszu stoją na tej samej linii, nawet gdy mają różne litery
        let lift = names.0[0].max(signs.0[0] * SMALL);
        let row = self.form == Form::Postcard && !title.is_empty() && !author.is_empty();
        let side = if self.form == Form::Plate { 0.5 } else { 0.0 };
        if !title.is_empty() {
            let side = match self.form {
                Form::Postcard => 1.0,
                Form::Etching => 0.5,
                _ => side,
            };
            let base = if row { under + lift - names.0[0] } else { under };
            let more = put(false, &names, 1.0, base, side);
            tall = base + more + 0.23;
            under = base + more + 0.94 * loose;
        }
        if !author.is_empty() && !matches!(self.form, Form::Etching | Form::Press) {
            let base = match (title.is_empty(), row) {
                (true, _) => 0.5,
                (_, true) => 0.72 + lift - signs.0[0] * SMALL,
                _ => under,
            };
            let more = put(true, &signs, SMALL, base, side);
            tall = tall.max(base + more + 0.16);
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
        let side = 1.4 + stack(&self.author.lines(), self.step().0).1;
        [if self.upright() { em * TINY * side } else { 0.0 }, if tall > 0.0 { em * (tall + self.gap()) } else { 0.0 }]
    }
    /// Najwęższy brzeg ramki z boku i u dołu, w którym mieści się napis, jako część krótszego boku.
    pub(super) fn margin(&self) -> [f32; 2] {
        let [side, below] = self.room(1.0);
        let em = self.em(1.0);
        [if side > 0.0 { side + em * 0.3 } else { 0.0 }, if below > 0.0 { below + em * 0.9 } else { 0.0 }]
    }
}

/// Kroje: zwykły, pochyły i gruby. Suma dwóch ostatnich to krój gruby i pochyły naraz.
pub(super) const PLAIN: usize = 0;
pub(super) const ITALIC: usize = 1;
pub(super) const BOLD: usize = 2;
/// Krój bez wielkości. Mniejsze i większe litery to dwa następne bity.
pub(super) const FACE: usize = 3;
const LITTLE: usize = 4;
const LARGE: usize = 8;
static BOOK: LazyLock<Option<[FontRef<'static>; 3]>> = LazyLock::new(|| {
    let read = |data| FontRef::try_from_slice(data).ok();
    Some([
        read(include_bytes!("../../fonts/OldStandard-Regular.ttf"))?,
        read(include_bytes!("../../fonts/OldStandard-Italic.ttf"))?,
        read(include_bytes!("../../fonts/OldStandard-Bold.ttf"))?,
    ])
});

/// O tyle grubsze są kreski pochyłych liter w kroju grubym i pochyłym naraz. Osobnego takiego kroju nie ma.
const HEAVY: f32 = 0.034;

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
        let set = |words: Words, base: usize| -> Vec<(Vec<Run>, f32)> { words.lines().into_iter().map(|l| runs(l, base)).collect() };
        let (title, author) = (set(c.title, PLAIN), set(c.author, ITALIC));
        let text = |s: &Spot| if s.author { &author[s.line] } else { &title[s.line] };
        let salt = |author: bool, line: usize| seed.wrapping_add(u32::from(author) * 50 + line as u32 * 13);
        // za długi napis robi się mniejszy, ale nie wychodzi poza zdjęcie; dwa w jednym wierszu maleją razem
        let room = right - left;
        let widest = |all: &[(Vec<Run>, f32)]| all.iter().map(|l| l.1).fold(0.0, f32::max);
        let wide = |author: bool| spots.iter().filter(|s| s.author == author).map(|s| em * s.em * text(s).1).fold(0.0, f32::max);
        let fit = |all: f32| (room / all.max(1.0)).min(1.0);
        let both = !title.is_empty() && !author.is_empty();
        let row = (c.form == Form::Postcard).then(|| fit(wide(false) + wide(true) + if both { em * 1.4 } else { 0.0 }));
        let line = |s: &Spot| {
            let (size, (runs, long)) = (em * s.em * row.unwrap_or_else(|| fit(wide(s.author))), text(s));
            Line::set(fonts?, runs, size, [left + (room - long * size) * s.side, y + em * s.base], 72.0, salt(s.author, s.line))
        };
        let mut lines: Vec<Line> = spots.iter().filter_map(line).collect();
        if c.upright() {
            let small = em * TINY;
            let size = small * ((low - top) / (small * widest(&author)).max(1.0)).min(1.0);
            let at = stack(&c.author.lines(), c.step().0).0;
            lines.extend(author.iter().enumerate().filter_map(|(n, (runs, _))| {
                let along = Line::set(fonts?, runs, size, [0.0; 2], 72.0, salt(true, n))?;
                Some(along.upright([right + small * (1.05 + at[n]), low]))
            }));
        }
        Self { lines, dark }
    }
    /// Strona leksykonu szeroka na `wide` punktów. Liczą się tylko wiersze, które widać w wycinku `area`.
    pub(super) fn leaf(l: &Leaf, wide: f32, area: [u32; 4], seed: u32) -> Self {
        let Some(fonts) = BOOK.as_ref() else { return Self { lines: Vec::new(), dark: false } };
        let (from, to) = (area[1] as f32, (area[1] + area[3]) as f32);
        let seen = |top: f32, low: f32| low >= from && top <= to;
        let rows = l.rows.par_iter().enumerate().filter_map(|(n, r)| {
            let (em, base) = (r.em * wide, r.base * wide);
            if em < 0.5 || !seen(base - 1.1 * em - 2.0, base + 0.5 * em + 2.0) {
                return None;
            }
            // strona ma dużo wierszy, więc drobne liczymy w mniejszym powiększeniu niż sam podpis
            Line::set(fonts, &r.runs, em, [r.x * wide, base], if l.rows.len() > 12 { 40.0 } else { 72.0 }, seed.wrapping_add(n as u32 * 50))
        });
        let mut lines: Vec<Line> = rows.collect();
        lines.extend(l.rules.iter().map(|r| r.map(|v| v * wide)).filter(|r| seen(r[1] - 2.0, r[3] + 2.0)).map(|r| Line::rule(r, seed)));
        Self { lines, dark: false }
    }
    /// Wiersze, które przechodzą przez wysokość `y`.
    pub(super) fn row(&self, y: f32) -> PrintedRow<'_> {
        let at = |l: &&Line| (0..l.h as i32).contains(&(y as i32 - l.from[1]));
        PrintedRow { lines: self.lines.iter().filter(at).collect(), dark: self.dark }
    }
}
/// Część podpisu na jednej wysokości.
pub(super) struct PrintedRow<'a> {
    lines: Vec<&'a Line>,
    dark: bool,
}
impl PrintedRow<'_> {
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

/// Litery jednego kroju z ich początkami i ich wielkość.
type Part = (&'static FontRef<'static>, Vec<(GlyphId, f32)>, f32);

/// Krój z zestawu. Gruby i pochyły naraz to pochyły z pogrubionymi kreskami.
fn font_of(fonts: &'static [FontRef<'static>; 3], face: usize) -> &'static FontRef<'static> {
    &fonts[if face == BOLD | ITALIC { ITALIC } else { face }]
}
/// Litery z ich początkami i szerokość całego napisu przy wielkości 1. Znaki spoza kroju są pominięte.
fn spread(fonts: &'static [FontRef<'static>; 3], face: usize, text: &str) -> (Vec<(GlyphId, f32)>, f32) {
    let font = font_of(fonts, face);
    let one = font.as_scaled(unit(font));
    let heavy = face == BOLD | ITALIC;
    let (mut all, mut wide): (Vec<(GlyphId, f32)>, f32) = (Vec::new(), 0.0);
    for g in text.chars().map(|c| font.glyph_id(c)).filter(|g| g.0 != 0) {
        wide += all.last().map_or(0.0, |l| one.kern(l.0, g));
        all.push((g, wide));
        if heavy {
            all.extend([(g, wide + HEAVY / 2.0), (g, wide + HEAVY)]);
            wide += HEAVY;
        }
        wide += one.h_advance(g);
    }
    (all, wide)
}
/// Szerokość napisu wybranym krojem, w wielkościach liter.
pub(super) fn width(face: usize, text: &str) -> f32 {
    BOOK.as_ref().map_or(0.0, |f| spread(f, face, text).1)
}
/// Skala, w której firet ma wielkość 1.
fn unit(font: &FontRef<'static>) -> PxScale {
    PxScale::from(font.height_unscaled() / font.units_per_em().unwrap_or(1000.0))
}

impl Line {
    /// Wiersz złożony z kilku kawałków, każdy swoim krojem. Zaczyna się w `at`.
    fn set(fonts: &'static [FontRef<'static>; 3], runs: &[Run], em: f32, at: [f32; 2], least: f32, seed: u32) -> Option<Self> {
        // miarą są największe litery w wierszu, bo do nich pasuje rysunek farby
        let top = runs.iter().map(|r| r.k).fold(0.0, f32::max);
        let em = em * top;
        let mut wide = 0.0f32;
        let parts: Vec<Part> = runs
            .iter()
            .map(|r| {
                let (glyphs, long) = spread(fonts, r.face, &r.text);
                let (x, k) = (r.x / top, r.k / top);
                wide = wide.max(x + long * k);
                (font_of(fonts, r.face), glyphs.into_iter().map(|(g, at)| (g, x + at * k)).collect(), k)
            })
            .collect();
        (wide > 0.0 && em > 0.0).then(|| Self::drawn(&parts, wide, em, at, least, seed)).flatten()
    }
    /// Prosta kreska, z farbą tak nierówną jak w literach.
    fn rule([x0, y0, x1, y1]: [f32; 4], seed: u32) -> Self {
        let from = [x0.floor(), y0.floor()];
        let (w, h) = ((x1 - from[0]).ceil() as usize + 1, (y1 - from[1]).ceil() as usize + 1);
        let over = |a: f32, b: f32, at: f32| (b.min(at + 1.0) - a.max(at)).clamp(0.0, 1.0);
        let long = (x1 - x0).max(y1 - y0);
        let (load, bare) = (Wave::new(26.0 / long, 0.4, seed.wrapping_add(7), 0.10), Wave::new(140.0 / long, 1.4, seed.wrapping_add(8), 0.07));
        let ink = (0..w * h).map(|n| {
            let (x, y) = ((n % w) as f32, (n / w) as f32);
            over(x0, x1, x + from[0]) * over(y0, y1, y + from[1]) * (0.8 + load.at(x, y) + bare.at(x, y)).clamp(0.0, 1.0)
        });
        Self { from: from.map(|v| v as i32), w, h, ink: ink.collect() }
    }
    /// `least` to najmniejsza wielkość liter, przy której rysunek farby jest jeszcze wyraźny.
    fn drawn(parts: &[Part], wide: f32, em: f32, [left, low]: [f32; 2], least: f32, seed: u32) -> Option<Self> {
        let base = [left, low];
        // małe litery liczymy w powiększeniu, bo inaczej na podglądzie farba by je zalała
        let more = (least / em).ceil().clamp(1.0, 16.0);
        let (big, edge) = (em * more, 0.3 * em + 2.0);
        let from = [(left - edge).floor(), (base[1] - 1.05 * em - 1.0).floor()];
        let (w, h) = ((wide * em + 2.0 * edge).ceil() as usize + 1, (1.5 * em).ceil() as usize + 3);
        let (bw, bh) = (w * more as usize, h * more as usize);
        let mut mask = vec![0.0f32; bw * bh];
        for (font, g, x, k) in parts.iter().flat_map(|(font, all, k)| all.iter().map(move |(g, x)| (*font, *g, *x, *k))) {
            let origin = point((left + x * em - from[0]) * more, (base[1] - from[1]) * more);
            let Some(shape) = font.outline_glyph(g.with_scale_and_position(PxScale::from(unit(font).y * big * k), origin)) else { continue };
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
        // nowe wiersze zostają, ale nie więcej niż się mieści, a same znaczniki to pusty napis
        assert_eq!(Words::new(" a\r\nb\tc ").as_str(), "a\nb c");
        assert_eq!(Words::new("1\n2\n3\n4\n5\n6\n7\n8").lines(), ["1", "2", "3", "4", "5", "6 7 8"]);
        assert!(Words::new(&format!("{TO_BOLD} {TO_ITALIC}")) == Words::EMPTY && Words::EMPTY.lines().is_empty());
        // znaczniki nie zabierają miejsca literom
        assert_eq!(bare(Words::new(&format!("{TO_BOLD}ż{TO_BOLD}").repeat(500)).as_str()).chars().count(), LETTERS);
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
    fn marks_change_the_face_until_the_end_of_the_line() {
        let of = |text: &str, base| runs(text, base).0.into_iter().map(|r| (r.face, r.text)).collect::<Vec<_>>();
        let (b, i) = (TO_BOLD, TO_ITALIC);
        assert_eq!(of("Pasikonik", PLAIN), [(PLAIN, "Pasikonik".into())]);
        assert_eq!(
            of(&format!("{b}Pasikonik {b}{i}mały{b} żółty"), PLAIN),
            [(BOLD, "Pasikonik ".into()), (ITALIC, "mały".into()), (BOLD | ITALIC, " żółty".into())]
        );
        // autor jest pochyły sam z siebie, więc kursywa go prostuje
        assert_eq!(of(&format!("fot. {i}Jan"), ITALIC), [(ITALIC, "fot. ".into()), (PLAIN, "Jan".into())]);
        let (all, wide) = runs(&format!("{b}Pasikonik{b} mały"), PLAIN);
        assert!((all[1].x - width(BOLD, "Pasikonik")).abs() < 1e-5 && (wide - all[1].x - width(PLAIN, " mały")).abs() < 1e-5);
        assert!(width(BOLD | ITALIC, "Pasikonik") > width(ITALIC, "Pasikonik"));
    }

    #[test]
    fn letters_have_three_sizes_and_lines_their_own_spacing() {
        let (s, l, i) = (TO_SMALL, TO_LARGE, TO_ITALIC);
        let of = |text: &str| runs(text, PLAIN).0.into_iter().map(|r| (r.k, r.face, r.text)).collect::<Vec<_>>();
        assert_eq!(
            of(&format!("{l}Konik {s}{i}mały{s} zwykły")),
            [(1.4, PLAIN, "Konik ".into()), (0.7, ITALIC, "mały".into()), (1.0, ITALIC, " zwykły".into())]
        );
        let long = |t: &str| runs(t, PLAIN).1;
        assert!((long(&format!("{s}Konik")) - 0.7 * long("Konik")).abs() < 1e-5 && (long(&format!("{l}Konik")) - 1.4 * long("Konik")).abs() < 1e-5);
        // zwykłe litery i zwykły odstęp są tam, gdzie były
        assert!(stack(&["a", "b", "c"], STEP).0.iter().zip([0.0, 1.2, 2.4]).all(|(a, b)| (a - b).abs() < 1e-5));
        let one = Caption { title: Words::new("Konik\nChorthippus"), ..words(Form::Book) };
        let with = |title: String| Caption { title: Words::new(&title), ..one };
        let (small, large) = (with(format!("{s}Konik\n{s}Chorthippus")), with(format!("{l}Konik\nChorthippus")));
        assert!(small.margin()[1] < one.margin()[1] && one.margin()[1] < large.margin()[1]);
        let (tight, loose) = (Caption { lead: 0.0, ..one }, Caption { lead: 1.0, ..one });
        assert!(tight.margin()[1] < one.margin()[1] && one.margin()[1] < loose.margin()[1]);
        assert!(!Caption { lead: 1.1, ..one }.valid() && !serde_json::to_string(&one).unwrap().contains("lead"));
        assert_eq!(serde_json::from_str::<Caption>(&serde_json::to_string(&loose).unwrap()).unwrap(), loose);
        // większy wiersz odsuwa następny, więc litery na siebie nie wchodzą, i wszystko mieści się na ramce
        let frame = Some(Frame { width: 0.0, ..Frame::default() });
        for form in ALL {
            for lead in [0.0, 0.3, 1.0] {
                let c = Caption {
                    title: Words::new(&format!("{l}Konik pospolity\n{s}{i}Chorthippus brunneus")),
                    author: Words::new(&format!("{l}fot. Jan\n{s}Kraków")),
                    lead,
                    ..words(form)
                };
                let e = Effects { seed: 3, frame, caption: Some(c), ..Effects::default() };
                let none = Caption { title: Words::new(&format!("{l}漢\n{s}漢")), author: Words::new(&format!("{l}漢\n{s}漢")), ..c };
                let [x0, y0, x1, y1] = changed(&done(&e, 900, 600), &done(&Effects { caption: Some(none), ..e }, 900, 600)).unwrap();
                let ([x, y, pw, ph], size) = (e.place(900, 600, [0, 0, 900, 600]), e.size(900, 600));
                assert!(x0 + 2 >= x && x1 < size.0 - 1 && y1 < size.1 - 1, "{form:?} {lead}: {x0} {y0} {x1} {y1} {size:?}");
                assert!(if form == Form::Press { x1 > x + pw } else { y0 >= y + ph - 1 && x1 <= x + pw + 1 }, "{form:?} {lead}: {x0} {y0} {x1} {y1}");
            }
        }
    }
    /// Okno liczy brzeg ramki samo, żeby podgląd nie skakał. Te same liczby ma `styles` w `tests/ui.cjs`.
    #[test]
    fn the_window_knows_the_same_margin() {
        let (s, l, b) = (TO_SMALL, TO_LARGE, TO_BOLD);
        let got = ALL.map(|form| {
            Caption {
                title: Words::new(&format!("{l}Konik {b}pospolity\nmały\n{s}Chorthippus")),
                author: Words::new(&format!("fot. {l}Jan\n{s}Kraków")),
                size: 0.6,
                gap: 0.5,
                lead: 0.7,
                ..words(form)
            }
            .margin()
        });
        for (g, want) in got.iter().flatten().zip(MARGINS.iter().flatten()) {
            assert!((g - want).abs() < 0.0001, "{got:?}");
        }
    }
    const MARGINS: [[f32; 2]; 5] = [[0.0, 0.38618], [0.0, 0.38618], [0.0, 0.28273], [0.0, 0.35835], [0.09139, 0.28273]];

    #[test]
    fn more_lines_take_more_room_and_stay_on_the_paper() {
        let (b, i) = (TO_BOLD, TO_ITALIC);
        let page = Some(Page { kind: BackKind::White, size: 0.95, ..Page::default() });
        let frame = Some(Frame { width: 0.0, ..Frame::default() });
        let base = Effects { seed: 3, ..Effects::default() };
        for form in ALL {
            let one = words(form);
            let more = Caption {
                title: Words::new(&format!("{b}Konik pospolity\n{i}Chorthippus brunneus\n{b}{i}trzeci")),
                author: Words::new("fot. Jan\nKraków"),
                ..one
            };
            assert!(more.room(1.0).iter().zip(one.room(1.0)).all(|(a, b)| *a >= b) && more.margin()[1] > one.margin()[1], "{form:?}");
            for clean in [Effects { page, ..base }, Effects { frame, ..base }] {
                let with = Effects { caption: Some(more), ..clean };
                let out = done(&with, 900, 600);
                let none = Caption { title: Words::new("漢\n漢\n漢"), author: Words::new("漢\n漢"), ..more };
                let [l, t, r, d] = changed(&out, &done(&Effects { caption: Some(none), ..clean }, 900, 600)).unwrap();
                let ([x, y, pw, ph], size) = (with.place(900, 600, [0, 0, 900, 600]), with.size(900, 600));
                assert!(l + 2 >= x && r < size.0 - 1 && d < size.1 - 1, "{form:?}: {l} {t} {r} {d} {size:?}");
                assert!(if form == Form::Press { r > x + pw } else { t >= y + ph - 1 && r <= x + pw + 1 }, "{form:?}");
            }
        }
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
