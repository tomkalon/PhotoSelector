//! Minimalny odczyt EXIF/TIFF i podglądu JPG zaszytego w plikach RAW. Tylko odczyt.
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Ustawienia aparatu do pokazania przy zdjęciu.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    /// Ogniskowa w milimetrach.
    pub focal: Option<f32>,
    pub aperture: Option<f32>,
    /// Czas naświetlania w sekundach.
    pub exposure: Option<f32>,
    pub iso: Option<u32>,
}
impl Settings {
    /// Słowami: „35 mm, f/1.8, 1/60 s, ISO 3200”. Pusty tekst, gdy aparat nic nie zapisał.
    pub fn words(&self) -> String {
        let good = |v: Option<f32>| v.filter(|v| v.is_finite() && *v > 0.0);
        let time = |t: f32| if t >= 0.3 { format!("{} s", (t * 10.0).round() / 10.0) } else { format!("1/{:.0} s", 1.0 / t) };
        let all = [
            good(self.focal).map(|v| format!("{v:.0} mm")),
            good(self.aperture).map(|v| format!("f/{}", (v * 10.0).round() / 10.0)),
            good(self.exposure).map(time),
            self.iso.map(|v| format!("ISO {v}")),
        ];
        all.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Meta {
    /// Czas wykonania w sekundach (zegar aparatu).
    pub time: Option<i64>,
    pub subsec: u32,
    pub camera: String,
    pub lens: String,
    /// Szerokość i wysokość z EXIF, przed obrotem.
    pub dims: Option<(u32, u32)>,
    pub orientation: u16,
    /// Położenie największego podglądu JPG w pliku RAW: (offset, długość).
    pub preview: Option<(u64, u64)>,
    pub settings: Settings,
    /// Program dodał już na stałe znak wodny.
    #[serde(default)]
    pub signed: bool,
    /// Kopia ma w sobie przepis, więc można ją dalej zmieniać od oryginału.
    #[serde(default)]
    pub recipe: bool,
    /// To kolaż zapisany z układem, więc można go otworzyć i poprawić.
    #[serde(default)]
    pub collage: bool,
}

impl Meta {
    /// Proporcje zdjęcia ustawionego prosto.
    pub fn ratio(&self) -> Option<f32> {
        let (w, h) = self.dims.filter(|d| d.0 > 0 && d.1 > 0)?;
        let r = w as f32 / h as f32;
        Some(if self.orientation >= 5 { 1.0 / r } else { r })
    }
}

fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m)
}

pub fn ext(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}
/// Końcówki, pod którymi strony i telefony zapisują czasem zwykłe JPG-i.
const GUISES: [&str; 5] = ["png", "webp", "heic", "jfif", "jpe"];
/// Czy to JPG. Plik ze złą końcówką poznajemy po zawartości, więc musi być na dysku.
pub fn is_jpg(path: &Path) -> bool {
    let kind = ext(path);
    let start = || {
        let mut b = [0; 3];
        File::open(path).and_then(|mut f| f.read_exact(&mut b)).is_ok_and(|()| b == [0xFF, 0xD8, 0xFF])
    };
    matches!(kind.as_str(), "jpg" | "jpeg") || GUISES.contains(&kind.as_str()) && start()
}
/// Czy pod taką nazwą może być JPG. Nie zagląda do pliku.
pub fn may_be_jpg(path: &Path) -> bool {
    let kind = ext(path);
    matches!(kind.as_str(), "jpg" | "jpeg") || GUISES.contains(&kind.as_str())
}
pub fn is_raw(path: &Path) -> bool {
    matches!(ext(path).as_str(), "raf" | "nef" | "arw")
}

/// "2026:06:21 11:36:48" → sekundy.
pub fn parse_time(s: &str) -> Option<i64> {
    let n: Vec<i64> = s.trim_matches(['\0', ' ']).split([':', ' ']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [y, m, d, h, mi, sec] = n[..] else { return None };
    let days_in_month = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1970..=9999).contains(&y) || !(1..=days_in_month).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&sec) {
        return None;
    }
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m2 + 2) / 5 + d - 1 - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + sec)
}

/// Sekundy → "2026:06:21 11:36:48".
fn show_time(t: i64) -> Option<String> {
    let (days, s) = (t.div_euclid(86_400) + 719_468, t.rem_euclid(86_400));
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    (1970..=9999).contains(&y).then(|| format!("{y:04}:{m:02}:{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60))
}

struct Tiff<'a, R> {
    r: &'a mut R,
    base: u64,
    le: bool,
}

struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    raw: [u8; 4],
}

impl<R: Read + Seek> Tiff<'_, R> {
    fn u16(&self, b: &[u8]) -> u16 {
        let a = [b[0], b[1]];
        if self.le { u16::from_le_bytes(a) } else { u16::from_be_bytes(a) }
    }
    fn u32(&self, b: &[u8]) -> u32 {
        let a = [b[0], b[1], b[2], b[3]];
        if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
    }
    fn at(&mut self, off: u32, buf: &mut [u8]) -> io::Result<()> {
        self.r.seek(SeekFrom::Start(self.base + u64::from(off)))?;
        self.r.read_exact(buf)
    }
    fn ifd(&mut self, off: u32) -> io::Result<(Vec<Entry>, u32)> {
        let mut n = [0; 2];
        self.at(off, &mut n)?;
        let n = self.u16(&n) as usize;
        if n > 1000 {
            return Err(bad("uszkodzony katalog TIFF"));
        }
        let mut b = vec![0; n * 12 + 4];
        self.r.read_exact(&mut b)?;
        let e = b[..n * 12]
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| Entry { tag: self.u16(c), kind: self.u16(&c[2..]), count: self.u32(&c[4..]), raw: [c[8], c[9], c[10], c[11]] })
            .collect();
        Ok((e, self.u32(&b[n * 12..])))
    }
    fn num(&self, e: &Entry) -> u32 {
        if e.kind == 3 { u32::from(self.u16(&e.raw)) } else { self.u32(&e.raw) }
    }
    fn text(&mut self, e: &Entry) -> io::Result<String> {
        let n = e.count.min(256) as usize;
        let mut b = vec![0; n];
        if n <= 4 {
            b.copy_from_slice(&e.raw[..n]);
        } else {
            let off = self.u32(&e.raw);
            self.at(off, &mut b)?;
        }
        Ok(String::from_utf8_lossy(&b).trim_matches(['\0', ' ']).to_string())
    }
    /// Dodatni ułamek. Zero w EXIF oznacza brak danych, na przykład obiektyw bez styków.
    fn ratio(&mut self, e: &Entry) -> Option<f32> {
        let mut b = [0; 8];
        let off = self.u32(&e.raw);
        self.at(off, &mut b).ok()?;
        let v = self.u32(&b) as f32 / self.u32(&b[4..]) as f32;
        (e.kind == 5 && v.is_finite() && v > 0.0).then_some(v)
    }
    fn offsets(&mut self, e: &Entry) -> io::Result<Vec<u32>> {
        if e.count == 1 {
            return Ok(vec![self.u32(&e.raw)]);
        }
        let mut b = vec![0; e.count.min(16) as usize * 4];
        let off = self.u32(&e.raw);
        self.at(off, &mut b)?;
        Ok(b.as_chunks::<4>().0.iter().map(|c| self.u32(c)).collect())
    }
}

fn read_tiff<R: Read + Seek>(r: &mut R, base: u64) -> io::Result<Meta> {
    let mut h = [0; 8];
    r.seek(SeekFrom::Start(base))?;
    r.read_exact(&mut h)?;
    let le = match &h[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err(bad("to nie jest TIFF")),
    };
    let mut t = Tiff { r, base, le };
    let mut m = Meta { orientation: 1, ..Meta::default() };
    let mut todo = vec![t.u32(&h[4..])];
    let mut seen = Vec::new();
    let (mut wide, mut high) = (0, 0);
    while let Some(off) = todo.pop() {
        if off == 0 || seen.contains(&off) || seen.len() > 32 {
            continue;
        }
        let main = seen.is_empty();
        seen.push(off);
        // uszkodzony katalog poboczny nie przekreśla reszty danych
        let (entries, next) = match t.ifd(off) {
            Ok(v) => v,
            Err(e) if main => return Err(e),
            Err(_) => continue,
        };
        let (mut jo, mut jl) = (0, 0);
        for e in &entries {
            match e.tag {
                0x0110 if main => m.camera = t.text(e).unwrap_or_default(),
                0x0112 if main => m.orientation = t.num(e) as u16,
                0x8769 | 0x014A => todo.extend(t.offsets(e).unwrap_or_default()),
                0x9003 => m.time = t.text(e).ok().and_then(|s| parse_time(&s)).or(m.time),
                0x9291 => {
                    let s: String = t.text(e).unwrap_or_default().chars().filter(char::is_ascii_digit).chain("000".chars()).take(3).collect();
                    m.subsec = s.parse().unwrap_or(0);
                }
                0x829A => m.settings.exposure = t.ratio(e),
                0x829D => m.settings.aperture = t.ratio(e),
                0x920A => m.settings.focal = t.ratio(e),
                0x8827 => m.settings.iso = Some(t.num(e)).filter(|v| *v > 0),
                // Canon wpisuje „1-65535mm”, gdy nie zna obiektywu
                0xA434 => m.lens = t.text(e).ok().filter(|s| !s.contains("65535")).unwrap_or_default(),
                0xA002 => wide = t.num(e),
                0xA003 => high = t.num(e),
                0x0201 => jo = t.num(e),
                0x0202 => jl = t.num(e),
                _ => {}
            }
        }
        if jo > 0 && jl > 0 && m.preview.is_none_or(|p| p.1 < u64::from(jl)) {
            m.preview = Some((base + u64::from(jo), u64::from(jl)));
        }
        todo.push(next);
    }
    m.dims = (wide > 0 && high > 0).then_some((wide, high));
    if !(1..=8).contains(&m.orientation) {
        m.orientation = 1;
    }
    Ok(m)
}

/// Dane EXIF z JPG do wstawienia w obróconej prosto i przyciętej kopii `w` × `h`: data, aparat
/// i ustawienia zostają, a obrót, rozmiar i stara miniatura już by się nie zgadzały.
pub fn exif_for_copy(jpg: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut pos = 2;
    let mut b = loop {
        let head = jpg.get(pos..pos + 4)?;
        if head[0] != 0xFF || head[1] == 0xDA {
            return None;
        }
        let end = pos + 2 + usize::from(u16::from_be_bytes([head[2], head[3]]));
        let body = jpg.get(pos + 4..end)?;
        if head[1] == 0xE1 && body.starts_with(b"Exif\0\0") {
            break body.to_vec();
        }
        pos = end;
    };
    let base = 6;
    let le = match b.get(base..base + 2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let get = |b: &[u8], at: usize, n: usize| {
        b.get(at..at + n).map(|v| {
            let one = |s: u32, v: &u8| s << 8 | u32::from(*v);
            if le { v.iter().rev().fold(0, one) } else { v.iter().fold(0, one) }
        })
    };
    let put = |b: &mut [u8], at: usize, n: usize, v: u32| {
        for i in 0..n {
            b[at + if le { i } else { n - 1 - i }] = (v >> (8 * i)) as u8;
        }
    };
    let first = base + get(&b, base + 4, 4)? as usize;
    let mut todo = vec![(first, true)];
    while let Some((ifd, main)) = todo.pop() {
        let n = get(&b, ifd, 2)? as usize;
        for at in (0..n).map(|i| ifd + 2 + i * 12) {
            let (tag, kind) = (get(&b, at, 2)?, get(&b, at + 2, 2)?);
            get(&b, at + 8, 4)?;
            let size = if kind == 3 { 2 } else { 4 };
            match tag {
                0x0112 if main => put(&mut b, at + 8, size, 1),
                0x8769 if main => todo.push((base + get(&b, at + 8, 4)? as usize, false)),
                0xA002 if !main => put(&mut b, at + 8, size, w),
                0xA003 if !main => put(&mut b, at + 8, size, h),
                _ => {}
            }
        }
        if main {
            // drugi katalog opisuje miniaturę nieprzyciętego zdjęcia
            get(&b, ifd + 2 + n * 12, 4)?;
            put(&mut b, ifd + 2 + n * 12, 4, 0);
        }
    }
    Some(b)
}

/// Komentarz w pliku ze znakiem wodnym. Idzie za plikiem także po zmianie nazwy, folderu albo komputera.
const SIGNED: &[u8] = b"PhotoSelector: znak wodny";

/// Zapisuje w gotowym JPG, że ma znak wodny.
pub fn note_sign(jpg: &mut Vec<u8>) {
    comment(jpg, SIGNED);
}

/// Dodaje komentarz za danymi EXIF, bo te powinny być na początku pliku.
pub fn comment(jpg: &mut Vec<u8>, text: &[u8]) {
    let (mut pos, mut to) = (2, 2);
    while let Some(&[0xFF, kind @ 0xE0..=0xEF, a, b]) = jpg.get(pos..pos + 4) {
        let end = pos + 2 + usize::from(u16::from_be_bytes([a, b]));
        if end > jpg.len() {
            break;
        }
        let exif = kind == 0xE1 && jpg[pos + 4..end].starts_with(b"Exif\0\0");
        if exif || kind == 0xE0 {
            to = end;
        }
        if exif {
            break;
        }
        pos = end;
    }
    let size = (text.len() as u16 + 2).to_be_bytes();
    jpg.splice(to..to, [&[0xFF, 0xFE][..], &size, text].concat());
}

/// Komentarz zaczynający się od `note`, już bez tego początku.
pub(crate) fn find_comment<'a>(jpg: &'a [u8], note: &[u8]) -> Option<&'a [u8]> {
    let mut pos = 2;
    while let Some(&[0xFF, kind, a, b]) = jpg.get(pos..pos + 4) {
        let end = pos + 2 + usize::from(u16::from_be_bytes([a, b]));
        if kind == 0xDA || end < pos + 4 {
            return None;
        }
        if let Some(text) = jpg.get(pos + 4..end).filter(|_| kind == 0xFE).and_then(|v| v.strip_prefix(note)) {
            return Some(text);
        }
        pos = end;
    }
    None
}

/// Same daty i rozmiar, bez aparatu: tyle wystarcza, żeby zdjęcie złożone w programie stanęło na swoim miejscu w sesji.
pub fn exif_with_time(time: i64, w: u32, h: u32) -> Option<Vec<u8>> {
    let date = [show_time(time)?.as_bytes(), b"\0"].concat();
    let entry =
        |tag: u16, kind: u16, count: u32, value: u32| [&tag.to_le_bytes()[..], &kind.to_le_bytes(), &count.to_le_bytes(), &value.to_le_bytes()].concat();
    // nagłówek 8, pierwszy katalog 2 + 2 × 12 + 4, drugi 2 + 4 × 12 + 4, potem data
    let (first, second, text) = (8u32, 38u32, 92u32);
    let size = date.len() as u32;
    let mut b = [b"Exif\0\0II*\0".as_slice(), &first.to_le_bytes()].concat();
    b.extend([&2u16.to_le_bytes()[..], &entry(0x0132, 2, size, text), &entry(0x8769, 4, 1, second), &[0; 4]].concat());
    b.extend([&4u16.to_le_bytes()[..], &entry(0x9003, 2, size, text), &entry(0x9004, 2, size, text)].concat());
    b.extend([&entry(0xA002, 4, 1, w)[..], &entry(0xA003, 4, 1, h), &[0; 4], &date].concat());
    Some(b)
}

/// Notatki programu w komentarzach od pozycji `pos`: znak wodny, przepis i układ kolażu.
fn notes<R: Read + Seek>(r: &mut R, mut pos: u64) -> [bool; 3] {
    let mut out = [false; 3];
    // każda notatka to osobny komentarz, a jest ich najwyżej kilka
    for _ in 0..8 {
        let mut b = Vec::with_capacity(4 + SIGNED.len());
        let read = r.seek(SeekFrom::Start(pos)).and_then(|_| r.by_ref().take(4 + SIGNED.len() as u64).read_to_end(&mut b));
        if read.is_err() || b.len() < 4 || b[..2] != [0xFF, 0xFE] {
            break;
        }
        out[0] |= b[4..] == *SIGNED;
        out[1] |= b[4..].starts_with(crate::recipe::NOTE);
        out[2] |= b[4..].starts_with(crate::collage::NOTE);
        pos += 2 + u64::from(u16::from_be_bytes([b[2], b[3]]));
    }
    out
}

/// Metadane JPG zaczynającego się na pozycji `start`.
fn read_jpg<R: Read + Seek>(r: &mut R, start: u64) -> io::Result<Meta> {
    let mut b = [0; 2];
    r.seek(SeekFrom::Start(start))?;
    r.read_exact(&mut b)?;
    if b != [0xFF, 0xD8] {
        return Err(bad("to nie jest JPG"));
    }
    let mut pos = start + 2;
    let mut plain = Meta { orientation: 1, ..Meta::default() };
    for _ in 0..64 {
        let mut h = [0; 10];
        r.seek(SeekFrom::Start(pos))?;
        if r.read_exact(&mut h).is_err() || h[0] != 0xFF || h[1] == 0xDA {
            break;
        }
        if h[1] == 0xE1 && &h[4..10] == b"Exif\0\0" {
            let next = pos + 2 + u64::from(u16::from_be_bytes([h[2], h[3]]));
            let [signed, recipe, collage] = notes(r, next);
            let (signed, recipe, collage) = (plain.signed || signed, plain.recipe || recipe, plain.collage || collage);
            return Ok(Meta { preview: None, signed, recipe, collage, ..read_tiff(r, pos + 10).unwrap_or(plain) });
        }
        if h[1] == 0xFE {
            let [signed, recipe, collage] = notes(r, pos);
            plain.signed |= signed;
            plain.recipe |= recipe;
            plain.collage |= collage;
        }
        pos += 2 + u64::from(u16::from_be_bytes([h[2], h[3]]));
    }
    Ok(plain)
}

pub fn read(path: &Path) -> io::Result<Meta> {
    let mut r = BufReader::new(File::open(path)?);
    match ext(path).as_str() {
        "raf" => {
            let mut h = [0; 92];
            r.read_exact(&mut h)?;
            if &h[..8] != b"FUJIFILM" {
                return Err(bad("to nie jest RAF"));
            }
            let off = u64::from(u32::from_be_bytes([h[84], h[85], h[86], h[87]]));
            let len = u64::from(u32::from_be_bytes([h[88], h[89], h[90], h[91]]));
            Ok(Meta { preview: Some((off, len)), ..read_jpg(&mut r, off)? })
        }
        "nef" | "arw" => read_tiff(&mut r, 0),
        _ => read_jpg(&mut r, 0),
    }
}

/// Bajty JPG do pokazania: cały JPG albo podgląd z RAW-a.
pub fn jpg_bytes(path: &Path) -> io::Result<Vec<u8>> {
    if is_jpg(path) {
        return std::fs::read(path);
    }
    let (off, len) = read(path)?.preview.ok_or_else(|| bad("RAW nie ma podglądu"))?;
    let mut f = File::open(path)?;
    if off.saturating_add(len) > f.metadata()?.len() {
        return Err(bad("podgląd wychodzi poza plik"));
    }
    f.seek(SeekFrom::Start(off))?;
    let mut b = vec![0; len as usize];
    f.read_exact(&mut b)?;
    if b.starts_with(&[0xFF, 0xD8]) { Ok(b) } else { Err(bad("podgląd nie jest JPG")) }
}

/// Czy same bajty JPG niosą informację o obrocie.
pub fn jpg_orientation(bytes: &[u8]) -> u16 {
    read_jpg(&mut io::Cursor::new(bytes), 0).map(|m| m.orientation).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time() {
        assert_eq!(parse_time("1970:01:02 00:00:01\0"), Some(86_401));
        assert_eq!(parse_time("2024:03:01 00:00:00").unwrap() - parse_time("2024:02:29 00:00:00").unwrap(), 86_400);
        assert_eq!(parse_time("0000:00:00 00:00:00"), None);
        assert_eq!(parse_time("2025:02:29 00:00:00"), None);
        assert_eq!(parse_time("2024:04:31 00:00:00"), None);
        assert_eq!(parse_time("2024:03:01 24:00:00"), None);
        assert_eq!(parse_time("2024:01:01 12:60:00"), None);
        assert_eq!(parse_time("999999999999999:12:01 12:00:00"), None);
        assert_eq!(parse_time("    :  :     :  :  "), None);
        for s in ["1970:01:01 00:00:00", "2024:02:29 23:59:59", "2026:12:31 07:08:09", "2100:03:01 12:00:00"] {
            assert_eq!(show_time(parse_time(s).unwrap()).as_deref(), Some(s));
        }
    }
}
