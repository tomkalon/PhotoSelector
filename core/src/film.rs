//! Ustawienia obrazu z aparatów Fujifilm: symulacja filmu i reszta tego, co użytkownicy nazywają recipe.
//! Zapisane są w danych producenta w JPG, także w tym zaszytym w RAF.
use crate::meta;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Pola danych producenta, które coś znaczą dla wyglądu: numer i wartość. Pole z kilkoma liczbami jest tu kilka razy.
/// Zapisujemy same liczby, więc słowa można poprawić bez czytania plików od nowa.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Film(Vec<(u16, i32)>);

const SHARP: u16 = 0x1001;
const WHITE: u16 = 0x1002;
const COLOR: u16 = 0x1003;
const KELVIN: u16 = 0x1005;
const SHIFT: u16 = 0x100A;
const NOISE: u16 = 0x100E;
const CLARITY: u16 = 0x100F;
const SHADOWS: u16 = 0x1040;
const LIGHTS: u16 = 0x1041;
const GRAIN: u16 = 0x1047;
const CHROME: u16 = 0x1048;
const GRAIN_SIZE: u16 = 0x104C;
const BLUE: u16 = 0x104E;
const MODE: u16 = 0x1401;
const RANGE: u16 = 0x1403;
const AUTO_RANGE: u16 = 0x140B;
const KNOWN: [u16; 16] = [SHARP, WHITE, COLOR, KELVIN, SHIFT, NOISE, CLARITY, SHADOWS, LIGHTS, GRAIN, CHROME, GRAIN_SIZE, BLUE, MODE, RANGE, AUTO_RANGE];

/// Dane producenta zaczynają się od nazwy firmy, a położenia liczą się od tego miejsca, zawsze od młodszego bajtu.
fn read(b: &[u8]) -> Option<Film> {
    if !b.starts_with(b"FUJIFILM") {
        return None;
    }
    let u16 = |o: usize| b.get(o..o + 2).map(|v| u16::from_le_bytes([v[0], v[1]]));
    let u32 = |o: usize| b.get(o..o + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]));
    let at = u32(8)? as usize;
    let n = usize::from(u16(at).filter(|_| at < 4096)?);
    if n > 500 {
        return None;
    }
    let mut out = Vec::new();
    for e in (0..n).map(|i| at + 2 + i * 12) {
        let Some((tag, kind, count)) = u16(e).zip(u16(e + 2)).zip(u32(e + 4)).map(|((t, k), c)| (t, k, c as usize)) else { break };
        let size = match kind {
            3 | 8 => 2,
            4 | 9 => 4,
            _ => continue,
        };
        if !KNOWN.contains(&tag) {
            continue;
        }
        let from = if count > 4 / size { u32(e + 8)? as usize } else { e + 8 };
        let one = |k: usize| match kind {
            3 => u16(from + k * 2).map(i32::from),
            8 => u16(from + k * 2).map(|v| i32::from(v as i16)),
            _ => u32(from + k * 4).map(|v| v as i32),
        };
        out.extend((0..count.min(2)).map_while(one).map(|v| (tag, v)));
    }
    Some(Film(out))
}

/// Recipe zdjęcia `path`. Czyta tylko początek pliku, bez obrazu. Puste: inny aparat albo plik bez tych danych.
pub fn of(path: &Path) -> Film {
    let head = || {
        let mut f = File::open(path).ok()?;
        if meta::ext(path) == "raf" {
            // w RAF te dane są w zaszytym podglądzie JPG
            let mut h = [0; 88];
            f.read_exact(&mut h).ok()?;
            f.seek(SeekFrom::Start(u64::from(u32::from_be_bytes([h[84], h[85], h[86], h[87]])))).ok()?;
        } else if !meta::is_jpg(path) {
            return None;
        }
        let mut b = Vec::new();
        f.take(70_000).read_to_end(&mut b).ok()?;
        Some(b)
    };
    head().and_then(|b| find(&b)).unwrap_or_default()
}
/// Nazwa firmy jest też wcześniej, jako marka aparatu, więc sprawdzamy każde miejsce.
fn find(b: &[u8]) -> Option<Film> {
    b.windows(8).enumerate().filter(|(_, w)| w == b"FUJIFILM").find_map(|(at, _)| read(&b[at..]))
}

/// Recipe zdjęć, które już otwarto. Każde nowe to jeden wiersz dopisany do pliku, więc zapis nie zwalnia razem z ich liczbą.
pub struct Films {
    path: PathBuf,
    known: Option<HashMap<String, Film>>,
}
impl Films {
    pub fn new(path: PathBuf) -> Self {
        Self { path, known: None }
    }
    /// `key` zmienia się razem z plikiem zdjęcia. `read` wołamy tylko przy nieznanym.
    pub fn get(&mut self, key: &str, read: impl FnOnce() -> Film) -> Film {
        // uszkodzony wiersz, na przykład po nagłym wyłączeniu komputera, przeczytamy jeszcze raz ze zdjęcia
        let known = self.known.get_or_insert_with(|| {
            let text = std::fs::read(&self.path).unwrap_or_default();
            text.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice::<(String, Film)>(l).ok()).collect()
        });
        if let Some(f) = known.get(key) {
            return f.clone();
        }
        let film = read();
        if let Ok(line) = serde_json::to_string(&(key, &film)) {
            // bez zapisu wszystko działa, tylko po ponownym uruchomieniu trzeba zajrzeć do pliku zdjęcia
            let _ = OpenOptions::new().create(true).append(true).open(&self.path).and_then(|mut f| f.write_all(format!("\n{line}").as_bytes()));
        }
        known.insert(key.into(), film.clone());
        film
    }
}

impl Film {
    fn all(&self, tag: u16) -> impl Iterator<Item = i32> {
        self.0.iter().filter(move |f| f.0 == tag).map(|f| f.1)
    }
    fn get(&self, tag: u16) -> Option<i32> {
        self.all(tag).next()
    }
    /// Przesunięcie bieli tak jak na ekranie aparatu: „R+4 B−5”.
    fn shift(&self) -> Option<String> {
        let mut v = self.all(SHIFT).map(|v| v / 20);
        let (r, b) = (v.next()?, v.next()?);
        (r != 0 || b != 0).then(|| format!("R{} B{}", sign(r), sign(b)))
    }
    /// Recipe do pokazania: nazwa ustawienia i jego wartość. Zera pomijamy, a bez symulacji filmu lista jest pusta.
    pub fn rows(&self) -> Vec<(&'static str, String)> {
        let Some(name) = film(self) else { return Vec::new() };
        let mut out = vec![(FILM, name.to_string())];
        let white = [white(self), self.shift()].into_iter().flatten().collect::<Vec<_>>().join(", ");
        // skala tonów idzie w przeciwną stronę niż na ekranie aparatu, a pół kroku to 8
        let tone = |tag| {
            self.get(tag).filter(|v| *v != 0 && v.abs() <= 64).map(|v| {
                let half = if v % 16 != 0 { ",5" } else { "" };
                format!("{}{}{half}", if v < 0 { "+" } else { "−" }, v.abs() / 16)
            })
        };
        let power = |tag| match self.get(tag)? {
            32 => Some("słaby"),
            64 => Some("mocny"),
            _ => None,
        };
        let grain = match self.get(GRAIN) {
            Some(32) => Some("słabe"),
            Some(64) => Some("mocne"),
            _ => None,
        };
        let size = match self.get(GRAIN_SIZE) {
            Some(16) => ", małe",
            Some(32) => ", duże",
            _ => "",
        };
        let range = self.get(RANGE).or_else(|| self.get(AUTO_RANGE)).filter(|v| matches!(v, 200 | 400 | 800));
        let rest = [
            (WHITES, Some(white).filter(|w| !w.is_empty())),
            ("Zakres dynamiczny", range.map(|v| format!("DR{v}"))),
            ("Kolor", self.get(COLOR).and_then(color)),
            ("Światła", tone(LIGHTS)),
            ("Cienie", tone(SHADOWS)),
            ("Ostrość", self.get(SHARP).and_then(sharp)),
            ("Klarowność", self.get(CLARITY).map(|v| v / 1000).filter(|v| *v != 0).map(sign)),
            ("Odszumianie", self.get(NOISE).and_then(noise)),
            (GRAINS, grain.map(|g| format!("{g}{size}"))),
            (CHROMES, power(CHROME).map(str::to_string)),
            ("Color Chrome FX Blue", power(BLUE).map(str::to_string)),
        ];
        out.extend(rest.into_iter().filter_map(|(k, v)| Some((k, v?))));
        out
    }
    /// To samo w jednym krótkim wierszu, od najważniejszego.
    pub fn words(&self) -> Vec<String> {
        let short = |(k, v): (&'static str, String)| match k {
            FILM => Some(v),
            WHITES => self.shift(),
            "Kolor" | "Światła" | "Cienie" => Some(format!("{k} {v}")),
            GRAINS | CHROMES => Some(k.to_string()),
            _ => None,
        };
        self.rows().into_iter().filter_map(short).collect()
    }
}
const FILM: &str = "Symulacja filmu";
const WHITES: &str = "Balans bieli";
const GRAINS: &str = "Ziarno";
const CHROMES: &str = "Color Chrome";

fn film(f: &Film) -> Option<&'static str> {
    // czarno-białe są zapisane w polu nasycenia
    let mono = match f.get(COLOR).unwrap_or(0) {
        0x300 => "Monochrome",
        0x301 => "Monochrome R",
        0x302 => "Monochrome Ye",
        0x303 => "Monochrome G",
        0x310 => "Sepia",
        0x500 => "Acros",
        0x501 => "Acros R",
        0x502 => "Acros Ye",
        0x503 => "Acros G",
        _ => "",
    };
    if !mono.is_empty() {
        return Some(mono);
    }
    Some(match f.get(MODE)? {
        0x000 => "Provia",
        0x120 => "Astia",
        0x200 | 0x400 => "Velvia",
        0x500 => "Pro Neg. Std",
        0x501 => "Pro Neg. Hi",
        0x600 => "Classic Chrome",
        0x700 => "Eterna",
        0x800 => "Classic Neg",
        0x900 => "Eterna Bleach Bypass",
        0xA00 => "Nostalgic Neg",
        0xB00 => "Reala Ace",
        _ => return None,
    })
}

fn white(f: &Film) -> Option<String> {
    Some(
        match f.get(WHITE)? {
            0x000 => "Auto",
            0x001 => "Auto, priorytet bieli",
            0x002 => "Auto, priorytet nastroju",
            0x100 => "Światło dzienne",
            0x200 => "Cień",
            0x300..=0x304 => "Świetlówki",
            0x400 => "Żarówki",
            0x500 => "Lampa błyskowa",
            0x600 => "Pod wodą",
            0xF00..=0xF05 => "Własny",
            0xFF0 => return Some(f.get(KELVIN).filter(|k| (2000..=15_000).contains(k)).map_or("Kelwiny".into(), |k| format!("{k} K"))),
            _ => return None,
        }
        .into(),
    )
}
fn color(v: i32) -> Option<String> {
    step(v, [0x4E0, 0x4C0, 0x400, 0x180, 0x080, 0x100, 0x0C0, 0x0E0])
}
fn sharp(v: i32) -> Option<String> {
    step(v, [0, 1, 2, 0x82, 0x84, 4, 5, 6])
}
fn noise(v: i32) -> Option<String> {
    step(v, [0x2E0, 0x2C0, 0x200, 0x280, 0x180, 0x100, 0x1C0, 0x1E0])
}
/// Aparat zapisuje kroki od −4 do +4 osobnymi numerami. Zera i nieznanych numerów nie pokazujemy.
fn step(v: i32, all: [i32; 8]) -> Option<String> {
    let i = all.iter().position(|x| *x == v)? as i32;
    Some(sign(if i < 4 { i - 4 } else { i - 3 }))
}
fn sign(v: i32) -> String {
    match v {
        0 => "0".into(),
        1.. => format!("+{v}"),
        _ => format!("−{}", -v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dane producenta z podanymi polami: numer, rodzaj i wartości.
    fn note(all: &[(u16, u16, &[i32])]) -> Vec<u8> {
        let mut b = b"FUJIFILM\x0C\0\0\0".to_vec();
        b.extend((all.len() as u16).to_le_bytes());
        let mut far = 12 + 2 + all.len() * 12 + 4;
        let mut tail: Vec<u8> = Vec::new();
        for (tag, kind, v) in all {
            let data: Vec<u8> = v.iter().flat_map(|v| if *kind == 9 { v.to_le_bytes().to_vec() } else { (*v as i16).to_le_bytes().to_vec() }).collect();
            b.extend(tag.to_le_bytes());
            b.extend(kind.to_le_bytes());
            b.extend((v.len() as u32).to_le_bytes());
            if data.len() > 4 {
                b.extend((far as u32).to_le_bytes());
                far += data.len();
                tail.extend(data);
            } else {
                b.extend(data.iter().copied().chain([0; 4]).take(4));
            }
        }
        b.extend([0; 4]);
        b.extend(tail);
        b
    }

    #[test]
    fn a_recipe_is_told_in_words() {
        // tak zapisał ustawienia X-S20
        let f = [(0x1003, 3, [192].as_slice()), (0x100A, 9, &[80, -100]), (0x1040, 9, &[-16]), (0x1041, 9, &[24]), (0x1047, 9, &[64]), (0x1401, 3, &[0x800])];
        let f = read(&note(&f)).unwrap();
        assert_eq!(f.words(), ["Classic Neg", "R+4 B−5", "Kolor +3", "Światła −1,5", "Cienie +1", "Ziarno"]);
        // zapis przy zdjęciu niczego nie gubi
        assert_eq!(serde_json::from_str::<Film>(&serde_json::to_string(&f).unwrap()).unwrap(), f);
        let f = [(0x1003, 3, [0x501].as_slice()), (0x100A, 9, &[0, 0]), (0x1040, 9, &[0]), (0x1041, 9, &[0]), (0x1401, 3, &[0])];
        assert_eq!(read(&note(&f)).unwrap().words(), ["Acros R"]);
        assert!(read(b"NIKON").is_none() && read(b"FUJIFILM\xFF\xFF\xFF\xFF").is_none() && read(b"FUJIFILM").is_none());
        assert!(Film::default().rows().is_empty());
        // w prawdziwym pliku nazwa firmy jest najpierw marką aparatu
        let whole = [b"\xFF\xD8 Exif FUJIFILM\0X-S20\0 ".as_slice(), &note(&[(0x1401, 3, &[0x120])]), &[0; 50]].concat();
        assert_eq!(find(&whole).unwrap().words(), ["Astia"]);
    }

    #[test]
    fn a_known_photo_is_not_read_again() {
        let dir = std::env::temp_dir().join(format!("photoselector-film-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let body = [b"\xFF\xD8 FUJIFILM\0X-S20\0 ".as_slice(), &note(&[(0x1401, 3, &[0x800])])].concat();
        let mut raf = vec![0; 100];
        raf[84..88].copy_from_slice(&100u32.to_be_bytes());
        std::fs::write(dir.join("a.jpg"), &body).unwrap();
        std::fs::write(dir.join("a.raf"), [raf, body].concat()).unwrap();
        std::fs::write(dir.join("a.nef"), "FUJIFILM").unwrap();
        for (name, n) in [("a.jpg", 1), ("a.raf", 1), ("a.nef", 0), ("brak.jpg", 0)] {
            assert_eq!(of(&dir.join(name)).words().len(), n, "{name}");
        }
        let file = dir.join("recipe.jsonl");
        let mut all = Films::new(file.clone());
        let film = all.get("a", || of(&dir.join("a.jpg")));
        assert_eq!((film.words(), all.get("b", Film::default)), (vec!["Classic Neg".to_string()], Film::default()));
        // po ponownym uruchomieniu wszystko jest w pliku, także po urwanym wierszu
        OpenOptions::new().append(true).open(&file).unwrap().write_all(b"\n[\"c").unwrap();
        let mut again = Films::new(file.clone());
        assert_eq!((again.get("a", || panic!("drugi odczyt")), again.get("b", || panic!("drugi odczyt"))), (film.clone(), Film::default()));
        assert_eq!(again.get("c", || film.clone()), film);
        assert_eq!(Films::new(file).get("c", || panic!("drugi odczyt")), film);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_setting_has_its_row() {
        let f = [
            (0x1001, 3, [2].as_slice()),
            (0x1002, 3, &[0xFF0]),
            (0x1005, 3, &[5200]),
            (0x100A, 9, &[20, -40]),
            (0x100E, 3, &[0x2E0]),
            (0x100F, 9, &[-3000]),
            (0x1047, 9, &[32]),
            (0x1048, 9, &[64]),
            (0x104C, 3, &[32]),
            (0x104E, 9, &[32]),
            (0x1401, 3, &[0x600]),
            (0x1403, 3, &[400]),
        ];
        let rows: Vec<_> = read(&note(&f)).unwrap().rows().into_iter().map(|(k, v)| format!("{k}: {v}")).collect();
        assert_eq!(
            rows,
            [
                "Symulacja filmu: Classic Chrome",
                "Balans bieli: 5200 K, R+1 B−2",
                "Zakres dynamiczny: DR400",
                "Ostrość: −2",
                "Klarowność: −3",
                "Odszumianie: −4",
                "Ziarno: słabe, duże",
                "Color Chrome: mocny",
                "Color Chrome FX Blue: słaby"
            ]
        );
    }
}
