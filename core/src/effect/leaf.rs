//! Strona ze starego leksykonu: nagłówek z numerem, zdjęcie z tytułem i hasła w dwóch wyjustowanych kolumnach.
//!
//! Wszystko liczy się w szerokościach strony, więc podgląd i pełny plik mają te same wiersze. Gdy haseł jest więcej,
//! najpierw wydłuża się strona, potem maleje zdjęcie, a na końcu litery. Reszta się nie drukuje i mówi o tym `Leaf::cut`.
use super::caption::{BOLD, Caption, FACE, ITALIC, PLAIN, bare, clipped, faces, runs, stack, width};
use hypher::{Lang, hyphenate};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

/// Tyle znaków mieści się w hasłach. Tak samo liczy okno.
pub const LONG: usize = 6000;

/// Dłuższy tekst, który kopiuje się razem z resztą ustawień. Ten sam tekst jest w pamięci raz, do końca pracy programu.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Article(&'static str);
impl Article {
    pub const EMPTY: Self = Self("");
    pub fn new(text: &str) -> Self {
        static ALL: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
        let text = clipped(text, LONG);
        let text = text.as_str();
        if text.is_empty() {
            return Self::default();
        }
        let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
        Self(all.get(text).copied().unwrap_or_else(|| {
            let kept: &'static str = Box::leak(text.into());
            all.insert(kept);
            kept
        }))
    }
    pub fn as_str(&self) -> &'static str {
        self.0
    }
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl std::fmt::Debug for Article {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl Serialize for Article {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}
impl<'de> Deserialize<'de> for Article {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::new(&String::deserialize(d)?))
    }
}

/// Kawałek wiersza jednym krojem. `x` to początek w wielkościach liter, licząc od początku wiersza.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub face: usize,
    pub text: String,
    pub x: f32,
    /// Ile razy litery są większe od zwykłych w tym wierszu.
    pub k: f32,
}
/// Wiersz na stronie: lewy brzeg, linia, na której stoją litery, i ich wielkość.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub runs: Vec<Run>,
    pub x: f32,
    pub base: f32,
    pub em: f32,
}
/// Gotowy układ strony, w szerokościach strony.
#[derive(Clone, Debug)]
pub(super) struct Leaf {
    pub high: f32,
    /// Lewy i górny brzeg zdjęcia oraz jego szerokość i wysokość.
    pub photo: [f32; 4],
    pub rows: Vec<Row>,
    /// Kreski: lewy, górny, prawy i dolny brzeg.
    pub rules: Vec<[f32; 4]>,
    /// Od czego zaczyna się tekst, który się nie zmieścił.
    pub cut: Option<String>,
}

/// Najwyższa strona, jaką program sam robi. To proporcje książki.
const BOOK: f32 = 1.5;
/// Do ilu maleje zdjęcie i litery, żeby zmieścić wszystkie hasła.
const LEAST: f32 = 0.62;
const SMALLER: [f32; 5] = [1.0, 0.94, 0.88, 0.82, 0.76];
/// Odstęp między wierszami i między kolumnami, w wielkościach liter.
const LEAD: f32 = 1.25;
const GUTTER: f32 = 2.1;
/// Zwykła spacja i wcięcie akapitu.
const SPACE: f32 = 0.27;
const INDENT: f32 = 1.0;
/// Średnia szerokość litery, z której wynika wysokość strony. Tak samo liczy okno (`leafShape`).
const LETTER: f32 = 0.47;

/// Ile bajtów na początku hasła to jego nazwa: słowa pisane wielkimi literami, aż do przecinka.
/// Kropka po skrócie, jak w „KOPUŁA ŚW. PIOTRA”, nazwy nie kończy.
fn heading(entry: &str) -> usize {
    let (mut end, mut least) = (0, 2);
    for (at, word) in words(entry) {
        let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.is_empty() || letters.iter().any(|c| !c.is_uppercase()) || letters.len() < least {
            break;
        }
        end = at + word.len();
        let short = word.ends_with('.') && letters.len() < 4;
        if word.ends_with([',', '.', ';', ':']) && !short {
            break;
        }
        // po kropce jedna wielka litera to już początek zdania: „BĄK. W lasach”
        least = if short { 2 } else { 1 };
    }
    end
}
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_whitespace().map(move |w| (w.as_ptr() as usize - text.as_ptr() as usize, w))
}
fn entries(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split('\n').map(str::trim).filter(|p| !p.is_empty())
}
/// Nagłówek strony: pierwsze i ostatnie hasło.
fn head(text: &str) -> String {
    let name = |p: &str| p[..heading(p)].trim_end_matches([',', '.', ';', ':']).to_string();
    let mut all = entries(text).map(name).filter(|n| !n.is_empty());
    match (all.next(), all.next_back()) {
        (Some(a), Some(b)) if a != b => format!("{a} — {b}"),
        (Some(a), _) => a,
        _ => String::new(),
    }
}

/// Najmniejsza część tekstu, za którą można złamać wiersz.
struct Piece {
    text: String,
    wide: f32,
    face: usize,
    /// Zaczyna nowe słowo.
    first: bool,
    /// Co jest za nią: koniec słowa, środek słowa z łącznikiem do dodania albo znak, po którym łącznika nie trzeba.
    after: After,
}
#[derive(Clone, Copy, PartialEq)]
enum After {
    Word,
    Hyphen,
    Free,
}

fn pieces(entry: &str, room: f32) -> Vec<Piece> {
    let (entry, marks) = faces(entry);
    let entry = entry.as_str();
    let bold = heading(entry);
    let mut out = Vec::new();
    for (at, word) in words(entry) {
        // krój słowa to krój jego pierwszej litery, więc przecinek za kursywą też jest pochyły
        let letter = at + word.find(char::is_alphanumeric).unwrap_or(0);
        let own = marks.iter().rev().find(|m| m.0 <= letter).map_or(PLAIN, |m| m.1 & FACE);
        let face = if at < bold { own | BOLD } else { own };
        let mut parts: Vec<(String, After)> = Vec::new();
        for joined in word.split_inclusive(['-', '–', '/']) {
            let from = joined.find(char::is_alphabetic).unwrap_or(0);
            let to = joined.char_indices().rev().find(|(_, c)| c.is_alphabetic()).map_or(from, |(i, c)| i + c.len_utf8());
            let core = &joined[from..to];
            let plain = core.chars().all(char::is_alphabetic) && core.chars().count() > 4;
            // nazwy haseł, skrótowce i nazwiska z wielkich liter zostają w całości, o ile mieszczą się w wierszu
            let split = plain && (core.chars().skip(1).all(char::is_lowercase) || width(face, core) > room * 0.7);
            let cuts: Vec<usize> = if split {
                let low = core.to_lowercase();
                // po zamianie na małe litery długość w bajtach musi zostać ta sama, bo inaczej miejsca by się rozjechały
                if low.len() == core.len() {
                    hyphenate(&low, Lang::Polish)
                        .scan(0, |n, s| {
                            *n += s.len();
                            Some(*n)
                        })
                        .collect()
                } else {
                    vec![core.len()]
                }
            } else {
                vec![core.len()]
            };
            let mut start = 0;
            for (n, cut) in cuts.iter().enumerate() {
                let last = n + 1 == cuts.len();
                let end = if last { joined.len() } else { from + cut };
                parts.push((joined[start..end].to_string(), if last { After::Free } else { After::Hyphen }));
                start = end;
            }
        }
        // bardzo długi ciąg bez podziału, na przykład adres strony
        let mut parts: Vec<(String, After)> = parts
            .into_iter()
            .flat_map(|(text, after)| {
                if width(face, &text) <= room * 0.9 {
                    return vec![(text, after)];
                }
                let all: Vec<char> = text.chars().collect();
                let mut some: Vec<(String, After)> = all.chunks(8).map(|c| (c.iter().collect(), After::Free)).collect();
                if let Some(l) = some.last_mut() {
                    l.1 = after;
                }
                some
            })
            .collect();
        if let Some(l) = parts.last_mut() {
            l.1 = After::Word;
        }
        out.extend(parts.into_iter().enumerate().map(|(n, (text, after))| Piece { wide: width(face, &text), text, face, first: n == 0, after }));
    }
    out
}

/// Dzieli hasło na wiersze tak, żeby odstępy w całym akapicie były jak najrówniejsze. `room` to szerokość kolumny
/// w wielkościach liter.
fn broken(all: &[Piece], room: f32) -> Vec<(usize, usize)> {
    let hyphen = width(PLAIN, "-");
    // najlepszy podział do każdego miejsca: koszt i początek ostatniego wiersza
    let mut best = vec![(f32::INFINITY, 0usize); all.len() + 1];
    best[0].0 = 0.0;
    for to in 1..=all.len() {
        let end = all[to - 1].after;
        let last = to == all.len();
        let (mut wide, mut gaps) = (if end == After::Hyphen && !last { hyphen } else { 0.0 }, 0usize);
        for from in (0..to).rev() {
            wide += all[from].wide;
            if from + 1 < to && all[from + 1].first {
                gaps += 1;
            }
            let room = if from == 0 { room - INDENT } else { room };
            let (n, free) = (gaps as f32, room - wide - gaps as f32 * SPACE);
            // spacje mogą się zwęzić najwyżej o jedną trzecią
            if free < -n * SPACE * 0.33 - 0.01 && from + 1 < to {
                break;
            }
            let pull = free / (n.max(0.35) * SPACE);
            let slack = if last {
                pull.min(0.0) / 0.33
            } else if pull < 0.0 {
                pull / 0.33
            } else {
                pull / 0.9
            };
            let mut cost = (1.0 + 8.0 * slack.abs().powi(3)).powi(2);
            cost += match end {
                After::Hyphen if !last => 14.0,
                After::Free => 6.0,
                _ => 0.0,
            };
            // samotne „w” albo „i” na końcu wiersza i sam ogon słowa w ostatnim
            if !last && all[to - 1].first && all[to - 1].text.chars().count() == 1 {
                cost += 10.0;
            }
            if last && from > 0 && wide < 2.5 {
                cost += 30.0;
            }
            let sum = best[from].0 + cost;
            if sum < best[to].0 {
                best[to] = (sum, from);
            }
        }
    }
    let mut lines = Vec::new();
    let mut to = all.len();
    while to > 0 {
        let from = best[to].1;
        lines.push((from, to));
        to = from;
    }
    lines.reverse();
    lines
}

/// Złożony wiersz hasła i czy od niego zaczyna się hasło.
struct Set {
    runs: Vec<Run>,
    first: bool,
    last: bool,
}
fn set(text: &str, room: f32) -> Vec<Set> {
    let mut out = Vec::new();
    for entry in entries(text) {
        let all = pieces(entry, room);
        for (from, to) in broken(&all, room) {
            let mut runs: Vec<Run> = Vec::new();
            for p in &all[from..to] {
                match runs.last_mut() {
                    Some(r) if !p.first => r.text.push_str(&p.text),
                    _ => runs.push(Run { face: p.face, text: p.text.clone(), x: 0.0, k: 1.0 }),
                }
            }
            let (first, last) = (from == 0, to == all.len());
            if let Some(r) = runs.last_mut().filter(|_| !last && all[to - 1].after == After::Hyphen) {
                r.text.push('-');
            }
            let indent = if first { INDENT } else { 0.0 };
            let wide: Vec<f32> = runs.iter().map(|r| width(r.face, &r.text)).collect();
            let free = room - indent - wide.iter().sum::<f32>();
            let gaps = (runs.len() as f32 - 1.0).max(1.0);
            // ostatni wiersz hasła nie jest rozciągany, ale może być lekko ściśnięty
            let space = if last { (free / gaps).min(SPACE) } else { free / gaps };
            let mut x = indent;
            for (r, w) in runs.iter_mut().zip(wide) {
                r.x = x;
                x += w + space;
            }
            out.push(Set { runs, first, last });
        }
    }
    out
}

/// Ile wierszy zajmą hasła. Tylko w przybliżeniu, bo to samo liczy okno, a ono nie zna kroju pisma.
fn guess(text: &str, room: f32) -> f32 {
    entries(text).map(|p| ((p.chars().count() + 3) as f32 * LETTER / room).ceil()).sum()
}
fn columns(text: &str) -> usize {
    if text.chars().count() < 160 { 1 } else { 2 }
}

impl Leaf {
    /// Strona ze zdjęciem o wysokości `photo` szerokości. `tall` to wysokość strony, jeśli jest wybrana z góry, a `wide`
    /// to szerokość druku.
    pub(super) fn new(c: &Caption, photo: f32, tall: Option<f32>, wide: f32) -> Arc<Self> {
        type Key = (Caption, u32, Option<u32>, u32);
        static LAST: Mutex<Option<(Key, Arc<Leaf>)>> = Mutex::new(None);
        // podgląd pyta o tę samą stronę kilka razy z rzędu
        let key = (*c, photo.to_bits(), tall.map(f32::to_bits), wide.to_bits());
        let last = |l: &Option<(Key, Arc<Leaf>)>| l.as_ref().filter(|(k, _)| *k == key).map(|(_, l)| l.clone());
        if let Some(l) = last(&LAST.lock().unwrap_or_else(PoisonError::into_inner)) {
            return l;
        }
        let made = Arc::new(Self::made(c, photo, tall, wide));
        *LAST.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, made.clone()));
        made
    }
    fn made(c: &Caption, photo: f32, tall: Option<f32>, wide: f32) -> Self {
        let (text, plain) = (c.text.as_str(), bare(c.text.as_str()));
        let plain = plain.as_str();
        let edge = (1.0 - wide) / 2.0;
        let title = 0.0115 + 0.038 * c.size;
        let (small, body) = (0.76 * title, 0.6 * title);
        let (mut rows, mut rules) = (Vec::new(), Vec::new());
        let line = |face: usize, text: &str, em: f32, x: f32, base: f32, room: f32, right: bool| {
            let long = width(face, text);
            let em = em * (room / (long * em).max(room));
            Row { runs: vec![Run { face, text: text.into(), x: 0.0, k: 1.0 }], x: if right { x + room - long * em } else { x }, base, em }
        };

        let own = c.head.as_str();
        let name = if own.is_empty() { head(plain) } else { bare(own) };
        let number = if c.number > 0 { c.number.to_string() } else { String::new() };
        let mut top = edge;
        if !name.is_empty() || !number.is_empty() {
            let base = 0.72 * edge + 0.9 * small;
            let side = if number.is_empty() { 0.0 } else { (width(PLAIN, &number) + 1.5) * small };
            rows.push(line(PLAIN, &name, small, edge, base, wide - side, false));
            rows.push(line(PLAIN, &number, small, edge, base, wide, true));
            let rule = base + 0.62 * small;
            rules.push([edge, rule, edge + wide, rule + 0.0019]);
            top = rule + 1.1 * small;
        }

        // tytuł i autor pod zdjęciem, licząc od jego dolnego brzegu
        let space = title * (0.9 + 2.1 * c.gap);
        let (step, loose) = c.step();
        let lead = LEAD * loose;
        let mut under = Vec::new();
        let mut below = 0.0;
        for (words, face, em) in [(c.title, PLAIN, title), (c.author, ITALIC, 0.62 * title)] {
            let words = words.lines();
            if words.is_empty() {
                continue;
            }
            let first = if under.is_empty() { space } else { below + 0.95 * title * loose };
            let (at, more) = stack(&words, step);
            let lines: Vec<_> = words.into_iter().map(|l| runs(l, face)).collect();
            let long = lines.iter().map(|l| l.1).fold(0.0, f32::max);
            for ((runs, _), at) in lines.into_iter().zip(at) {
                under.push(Row { runs, x: edge, base: first + at * em, em: em * (wide / (long * em).max(wide)) });
            }
            below = first + more * em;
        }
        below = match (under.is_empty(), text.is_empty()) {
            (true, true) => 0.0,
            (true, false) => 0.8 * space,
            (false, true) => below + 0.25 * title,
            (false, false) => below + 1.35 * title,
        };

        let cols = columns(plain);
        let column = |b: f32| (wide - (cols - 1) as f32 * GUTTER * b) / cols as f32;
        let bottom = 1.25 * edge;
        let need = (guess(plain, column(body) / body) / cols as f32).ceil() * lead * body;
        let high = tall.unwrap_or_else(|| (top + wide * photo + below + need + bottom).min(BOOK));

        // miejsce na zdjęcie i hasła razem; dolny margines może oddać dwa wiersze, żeby zdjęcie nie zwężało się o włos
        let both = (high - top - below - bottom).max(0.05);
        let full = (wide * photo).min(both);
        let (mut lines, mut b, mut shown) = (Vec::new(), body, full);
        for (n, k) in SMALLER.into_iter().enumerate() {
            if text.is_empty() {
                break;
            }
            b = body * k;
            lines = set(text, column(b) / b);
            let need = lines.len().div_ceil(cols) as f32 * lead * b;
            shown = if full + need <= both + 0.4 * bottom { full } else { (both - need).min(full) };
            if shown >= LEAST * full {
                break;
            }
            if n + 1 == SMALLER.len() {
                shown = LEAST * full;
            }
        }
        let fits = (((both + 0.4 * bottom - shown) / (lead * b) + 0.01).floor() as usize) * cols;
        let cut = lines.get(fits).map(|_| {
            let words: Vec<&str> = lines[fits..].iter().flat_map(|l| l.runs.iter().map(|r| r.text.as_str())).take(5).collect();
            words.join(" ")
        });
        lines.truncate(fits);

        let photo = [edge + (wide - shown / photo) / 2.0, top, shown / photo, shown];
        rows.extend(under.into_iter().map(|r| Row { base: r.base + top + shown, ..r }));
        let start = top + shown + below;
        let mut half = lines.len().div_ceil(cols);
        // pierwszy wiersz hasła nie zostaje sam na dole kolumny, a ostatni sam na górze następnej
        let lonely = |n: usize| n > 0 && n < lines.len() && (lines[n - 1].first && !lines[n - 1].last || lines[n].last && !lines[n].first);
        if cols == 2 && cut.is_none() && lonely(half) && !lonely(half + 1) {
            half += 1;
        }
        let base = |n: usize| start + (0.8 + lead * n as f32) * b;
        if cols == 2 && lines.len() > 1 {
            rules.push([0.5 - 0.00065, start + 0.12 * b, 0.5 + 0.00065, base(half - 1) + 0.3 * b]);
        }
        for (n, l) in lines.into_iter().enumerate() {
            let (col, n) = if n < half { (0.0, n) } else { (1.0, n - half) };
            rows.push(Row { runs: l.runs, x: edge + col * (column(b) + GUTTER * b), base: base(n), em: b });
        }
        rows.retain(|r| r.runs.iter().any(|r| !r.text.is_empty()));
        Self { high, photo, rows, rules, cut }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::caption::{Form, TO_BOLD, TO_ITALIC, Words};
    use crate::effect::{Back, BackKind, BackShape, Effects, Frame, Page};
    use image::{Rgb, RgbImage};

    const TEXT: &str = "BAZYLIKA (gr. basilike, królewska), w starożytnym Rzymie obszerna hala publiczna, miejsce sądów i handlu, podzielona rzędami kolumn na nawy. U chrześcijan typ kościoła o nawie środkowej wyższej od bocznych i oświetlonej własnymi oknami.\nBAZYLISZEK, w podaniach potwór o ciele węża i głowie koguta, zabijający wzrokiem. Według legendy warszawskiej mieszkał w piwnicach Starego Miasta i zginął, ujrzawszy własne odbicie w lustrze.\n\nBĄK, ptak z rodziny czaplowatych, zamieszkuje trzcinowiska. Głos samca, niski i donośny, słychać wiosną z odległości kilku kilometrów.";
    fn note(text: &str) -> Caption {
        Caption {
            title: Words::new("Santa Croce"),
            author: Words::new("fot. Jan"),
            form: Form::Lexicon,
            text: Article::new(text),
            number: 117,
            ..Caption::default()
        }
    }
    fn all_text(l: &Leaf) -> String {
        l.rows.iter().flat_map(|r| &r.runs).map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn headings_are_capitals_at_the_start() {
        let name = |t: &str| t[..heading(t)].to_string();
        assert_eq!(name("BAZYLIKA SANTA CROCE, kościół"), "BAZYLIKA SANTA CROCE,");
        assert_eq!(name("BAZYLIKA (gr. basilike)"), "BAZYLIKA");
        assert_eq!(name("ŻÓŁĆ. PŁYN ustrojowy"), "ŻÓŁĆ.");
        assert_eq!(name("KOPUŁA ŚW. PIOTRA, nad grobem"), "KOPUŁA ŚW. PIOTRA,");
        assert_eq!(name("BĄK. W lasach"), "BĄK.");
        assert_eq!(name("ULICA W MIEŚCIE, droga"), "ULICA W MIEŚCIE,");
        for plain in ["W Rzymie", "Bazylika, kościół", "", "1294 rok", "— tak"] {
            assert_eq!(name(plain), "", "{plain}");
        }
        assert_eq!(head(TEXT), "BAZYLIKA — BĄK");
        assert_eq!(head("BĄK, ptak"), "BĄK");
        assert_eq!(head("Zwykły tekst"), "");
    }

    #[test]
    fn a_long_text_is_kept_once_and_survives_saving() {
        let (a, b) = (Article::new(" Ala\r\nma\tkota "), Article::new("Ala\nma kota"));
        assert!(a == b && std::ptr::eq(a.as_str(), b.as_str()));
        assert_eq!(Article::new(&"ż".repeat(LONG + 50)).as_str().chars().count(), LONG);
        let c = note(TEXT);
        assert_eq!(serde_json::from_str::<Caption>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        // zwykły podpis zapisuje się tak jak dotąd
        assert_eq!(serde_json::to_string(&Caption::default()).unwrap(), r#"{"title":"","author":"","form":"book","size":0.4,"gap":0.35}"#);
        // same hasła to już nie pusty podpis, ale tylko w leksykonie
        let only = Caption { text: Article::new("BĄK"), form: Form::Lexicon, ..Caption::default() };
        assert!(!only.is_blank() && Caption { form: Form::Book, ..only }.is_blank());
    }

    #[test]
    fn columns_are_justified_and_no_word_is_lost() {
        let room = 24.0;
        let lines = set(TEXT, room);
        let joined: String = lines
            .iter()
            .map(|l| {
                let line = l.runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
                // łącznik na końcu wiersza znika, a słowo zrasta się z następnym
                if !l.last && line.ends_with('-') { line.trim_end_matches('-').to_string() } else { line + " " }
            })
            .collect();
        assert_eq!(joined.split_whitespace().collect::<Vec<_>>(), TEXT.split_whitespace().collect::<Vec<_>>());
        for l in &lines {
            let r = l.runs.last().unwrap();
            let end = r.x + width(r.face, &r.text);
            assert!(if l.last { end <= room + 0.02 } else { (end - room).abs() < 0.02 }, "{end} {:?}", l.runs);
            assert_eq!(l.runs[0].x > 0.0, l.first);
            // nigdzie nie ma dziury ani sklejonych słów
            for p in l.runs.windows(2) {
                let gap = p[1].x - p[0].x - width(p[0].face, &p[0].text);
                assert!((0.15..1.0).contains(&gap), "{gap} {:?}", l.runs);
            }
        }
        assert_eq!(lines.iter().filter(|l| l.runs[0].face == BOLD).count(), 3);
        // adres bez spacji też się dzieli
        let url = format!("Adres {}", "https://przyklad.pl/".repeat(8));
        assert!(set(&url, 12.0).iter().all(|l| l.runs.iter().all(|r| r.x + width(r.face, &r.text) <= 12.5)));
    }

    #[test]
    fn own_faces_work_in_the_title_and_in_the_entries() {
        let (b, i) = (TO_BOLD, TO_ITALIC);
        let marked = format!("KONIK, owad ({i}Chorthippus brunneus{i}), {b}pospolity{b} na łąkach.");
        let faces: Vec<_> = set(&marked, 60.0).into_iter().flat_map(|l| l.runs).map(|r| (r.face, r.text)).collect();
        let want =
            [(BOLD, "KONIK,"), (PLAIN, "owad"), (ITALIC, "(Chorthippus"), (ITALIC, "brunneus),"), (BOLD, "pospolity"), (PLAIN, "na"), (PLAIN, "łąkach.")];
        assert_eq!(faces, want.map(|(f, t)| (f, t.to_string())));
        // znaczniki nie zmieniają kształtu strony ani nagłówka, a wiersz tytułu go wydłuża
        let made = |c: &Caption| Leaf::made(c, 0.667, None, 0.847);
        let (plain, own) = (made(&note(&bare(&marked))), made(&note(&marked)));
        assert!(plain.high == own.high && all_text(&own).starts_with("KONIK 117"));
        let two = made(&Caption { title: Words::new(&format!("Konik\n{i}Chorthippus")), ..note(&marked) });
        assert!(two.high > own.high && two.rows.iter().any(|r| r.runs[0].face == ITALIC && r.runs[0].text == "Chorthippus"));
    }

    #[test]
    fn a_page_grows_then_the_photo_and_the_letters_shrink() {
        let made = |n: usize, photo: f32, tall| Leaf::made(&note(&vec![TEXT; n].join("\n")), photo, tall, 0.847);
        let (one, two, six) = (made(1, 0.667, None), made(2, 0.667, None), made(6, 0.667, None));
        assert!(one.high < two.high && two.high <= BOOK && six.high == BOOK);
        for l in [&one, &two] {
            assert!(l.cut.is_none() && (l.photo[2] - 0.847).abs() < 1e-4, "{:?}", l.photo);
        }
        let em = |l: &Leaf| l.rows.last().unwrap().em;
        let many = made(5, 1.0, None);
        assert!(many.photo[2] < 0.84 && many.photo[2] >= LEAST * 0.84, "{:?}", many.photo);
        assert!(em(&six) <= em(&one));
        // reszta nie znika po cichu
        let over = made(9, 1.3, None);
        assert!(over.cut.as_ref().is_some_and(|c| !c.is_empty()) && em(&over) < em(&one));
        // wszystko mieści się na stronie, a wiersze nie wchodzą na zdjęcie
        for l in [one, two, six, many, over, made(1, 1.5, Some(1.0)), made(0, 0.667, None), made(1, 1.5, None)] {
            let [x, y, w, h] = l.photo;
            assert!(x > 0.0 && x + w < 1.0 && y + h < l.high);
            for r in &l.rows {
                let end = r.runs.last().map(|p| r.x + r.em * (p.x + width(p.face, &p.text))).unwrap();
                assert!(r.x > 0.03 && end < 0.97 && r.base < l.high - 0.02 && (r.base < y || r.base > y + h), "{r:?} {}", l.high);
            }
        }
    }

    #[test]
    fn the_header_uses_the_entries_until_it_has_its_own() {
        let l = Leaf::made(&note(TEXT), 0.7, None, 0.8);
        assert!(all_text(&l).starts_with("BAZYLIKA — BĄK 117 Santa Croce fot. Jan BAZYLIKA (gr."), "{}", all_text(&l));
        let own = Leaf::made(&Caption { head: Article::new("Kościoły"), number: 0, ..note(TEXT) }, 0.7, None, 0.8);
        assert!(all_text(&own).starts_with("Kościoły Santa Croce"));
        // bez nagłówka i numeru nie ma też kreski
        let none = Leaf::made(&Caption { number: 0, ..note("Zwykły tekst.") }, 0.7, None, 0.8);
        assert!(none.rules.is_empty() && none.photo[1] < own.photo[1]);
    }

    #[test]
    fn the_window_knows_the_same_shape() {
        // te same liczby sprawdza `tests/ui.cjs` dla `leafHigh`
        let shape = |text: &str, ratio: f32, size: f32| {
            Effects { page: Some(Page { size, ..Page::default() }), caption: Some(note(text)), ..Effects::default() }.shape(ratio)
        };
        let got = [shape("", 1.5, 0.75), shape(TEXT, 1.5, 0.75), shape(TEXT, 1.0, 0.5), shape("BĄK, ptak.", 0.8, 0.95), shape(TEXT, 0.667, 0.75)];
        for (g, want) in got.iter().zip(SHAPES) {
            assert!((g - want).abs() < 0.001, "{got:?}");
        }
        // dwa wiersze tytułu i dwa autora
        let c = Caption { title: Words::new("Konik\nChorthippus"), author: Words::new("fot. Jan\nKraków"), ..note(TEXT) };
        let got = Effects { page: Some(Page { size: 0.75, ..Page::default() }), caption: Some(c), ..Effects::default() }.shape(1.5);
        assert!((got - MORE).abs() < 0.001, "{got}");
    }
    const MORE: f32 = 0.9564;
    const SHAPES: [f32; 5] = [1.1846, 1.0064, 0.7723, 0.7107, 0.6667];

    #[test]
    fn the_page_is_printed_on_paper_and_a_frame_gets_a_plain_caption() {
        let page = Some(Page { kind: BackKind::Pulp, ..Page::default() });
        let e = Effects { seed: 4, page, caption: Some(note(TEXT)), ..Effects::default() };
        let photo = RgbImage::from_pixel(900, 600, Rgb([90, 120, 150]));
        let out = e.finish(photo.clone(), 1.0, None);
        assert_eq!(out.dimensions(), e.size(900, 600));
        assert!(e.cut(1.5).is_none() && Effects { caption: Some(note(&[TEXT; 9].join("\n"))), ..e }.cut(0.8).is_some());
        // pod zdjęciem jest druk, którego nie ma na pustej stronie tego samego kształtu
        let [x, y, w, h] = e.place(900, 600, [0, 0, 900, 600]);
        let dark = |img: &RgbImage| img.enumerate_pixels().filter(|(px, py, p)| (x..x + w).contains(px) && *py > y + h + 5 && p.0[0] < 110).count();
        assert!(dark(&out) > 1500, "{}", dark(&out));
        // to samo na tle i z ramką na zdjęciu; na samej ramce jest zwykły podpis
        let on = Effects { back: Some(Back::default()), frame: Some(Frame::default()), ..e };
        assert_eq!(on.finish(photo.clone(), 1.0, None).dimensions(), on.size(900, 600));
        let framed = Effects { page: None, frame: Some(Frame::default()), ..e };
        let book = Effects { caption: Some(Caption { form: Form::Book, ..note("") }), ..framed };
        assert!(framed.finish(photo.clone(), 1.0, None) == book.finish(photo, 1.0, None));
        // kwadrat i 4:5 zostają kwadratem i 4:5
        for (shape, want) in [(BackShape::Square, 1.0), (BackShape::Portrait, 0.8)] {
            assert!((Effects { page: Some(Page { shape, ..Page::default() }), ..e }.shape(1.5) - want).abs() < 0.001);
        }
    }
}
