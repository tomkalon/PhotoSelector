//! Data, obrót i miniatura z początku pliku JPG albo NEF, czytane z aparatu małymi kawałkami.
use crate::Result;

/// Tyle czytamy naraz, bo kolejne potrzebne dane zwykle leżą obok.
const BLOCK: u32 = 4096;
/// Większy podgląd to już prawie całe zdjęcie.
const BIG: u32 = 2 << 20;

/// Plik czytany z daleka: `read` dostaje miejsce i długość.
pub struct Far<'a> {
    read: &'a mut dyn FnMut(u64, u32) -> Result<Vec<u8>>,
    size: u64,
    held: Vec<(u64, Vec<u8>)>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Exif {
    /// „20261230T200018”, jak w opisie pliku z aparatu.
    pub taken: Option<String>,
    /// Orientacja od 1 do 8.
    pub turn: u16,
    /// Zdjęcie w Adobe RGB. Aparaty zaczynają wtedy nazwę od podkreślenia.
    pub adobe: bool,
    /// Najmniejsza miniatura: miejsce i długość.
    thumb: Option<(u64, u32)>,
}

/// Wpis katalogu: numer, liczba, wartość.
type Entry = (u16, u32, u32);

#[derive(Clone, Copy, PartialEq)]
pub enum File {
    Jpg,
    Tiff,
    Other,
}

impl<'a> Far<'a> {
    pub fn new(size: u64, read: &'a mut dyn FnMut(u64, u32) -> Result<Vec<u8>>) -> Self {
        Self { read, size, held: vec![] }
    }
    /// Bajty z pliku albo `None`, gdy plik się wcześniej kończy.
    fn get(&mut self, at: u64, len: u32) -> Result<Option<Vec<u8>>> {
        let end = at.saturating_add(u64::from(len));
        if len == 0 || end > self.size {
            return Ok(None);
        }
        let cut = |from: u64, b: &[u8]| Some(b.get(usize::try_from(at.checked_sub(from)?).ok()?..usize::try_from(end - from).ok()?)?.to_vec());
        if let Some(b) = self.held.iter().find_map(|(from, b)| cut(*from, b)) {
            return Ok(Some(b));
        }
        let b = (self.read)(at, len.max(BLOCK).min(u32::try_from(self.size - at).unwrap_or(u32::MAX)))?;
        let out = cut(at, &b);
        self.held.push((at, b));
        Ok(out)
    }
    pub fn file(&mut self) -> Result<File> {
        Ok(match self.get(0, 4)?.as_deref() {
            Some([0xff, 0xd8, 0xff, _]) => File::Jpg,
            Some([b'I', b'I', 42, 0] | [b'M', b'M', 0, 42]) => File::Tiff,
            _ => File::Other,
        })
    }

    /// Wpisy katalogu TIFF i miejsce następnego katalogu.
    fn entries(&mut self, base: u64, at: u32, little: bool) -> Result<(Vec<Entry>, u32)> {
        let u16 = |b: &[u8]| if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) };
        let u32 = |b: &[u8]| if little { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) };
        let start = base + u64::from(at);
        let Some(n) = self.get(start, 2)?.map(|b| u32::from(u16(&b))).filter(|n| (1..=500).contains(n)) else { return Ok((vec![], 0)) };
        let Some(b) = self.get(start + 2, n * 12 + 4)? else { return Ok((vec![], 0)) };
        // krótkie wartości (typ 3) leżą na początku pola
        let all = b[..n as usize * 12]
            .as_chunks::<12>()
            .0
            .iter()
            .map(|e| (u16(e), u32(&e[4..]), if u16(&e[2..]) == 3 { u32::from(u16(&e[8..])) } else { u32(&e[8..]) }))
            .collect();
        Ok((all, u32(&b[n as usize * 12..])))
    }
    /// Kolejność bajtów i miejsce pierwszego katalogu.
    fn order(&mut self, base: u64) -> Result<Option<(bool, u32)>> {
        Ok(self.get(base, 8)?.and_then(|b| match &b[..4] {
            [b'I', b'I', 42, 0] => Some((true, u32::from_le_bytes([b[4], b[5], b[6], b[7]]))),
            [b'M', b'M', 0, 42] => Some((false, u32::from_be_bytes([b[4], b[5], b[6], b[7]]))),
            _ => None,
        }))
    }
    fn tiff(&mut self, base: u64) -> Result<Exif> {
        let mut out = Exif { turn: 1, ..Default::default() };
        let Some((little, at)) = self.order(base)? else { return Ok(out) };
        let (main, next) = self.entries(base, at, little)?;
        let value = |all: &[Entry], tag| all.iter().find(|e| e.0 == tag).map(|e| e.2);
        out.turn = value(&main, 0x112).and_then(|v| u16::try_from(v).ok()).filter(|v| (1..=8).contains(v)).unwrap_or(1);
        if let Some(at) = value(&main, 0x8769) {
            let (exif, _) = self.entries(base, at, little)?;
            out.adobe = value(&exif, 0xa001).is_some_and(|v| v != 1);
            if let Some(at) = value(&exif, 0x9003) {
                out.taken = self.get(base + u64::from(at), 19)?.and_then(|b| time(&b));
            }
        }
        if next != 0 {
            let (small, _) = self.entries(base, next, little)?;
            out.thumb = value(&small, 0x201).zip(value(&small, 0x202)).map(|(at, len)| (base + u64::from(at), len));
        }
        Ok(out)
    }
    /// Odcinki JPG przed obrazem: rodzaj, miejsce treści i jej długość.
    fn segments(&mut self) -> Result<Vec<(u8, u64, u32)>> {
        let (mut all, mut at) = (vec![], 2);
        while let Some(b) = self.get(at, 4)?
            && b[0] == 0xff
            && b[1] != 0xda
            && all.len() < 60
        {
            let len = u32::from(u16::from_be_bytes([b[2], b[3]]));
            if len < 2 {
                break;
            }
            all.push((b[1], at + 4, len - 2));
            at += 2 + u64::from(len);
        }
        Ok(all)
    }
    /// Wszystko, co wiadomo z początku pliku.
    pub fn exif(&mut self) -> Result<Exif> {
        match self.file()? {
            File::Tiff => self.tiff(0),
            File::Other => Ok(Exif { turn: 1, ..Default::default() }),
            // EXIF jest zawsze na początku, więc dalej nie szukamy
            File::Jpg => match self.get(2, 10)?.as_deref() {
                Some([0xff, 0xe1, _, _, b'E', b'x', b'i', b'f', 0, 0]) => self.tiff(12),
                _ => Ok(Exif { turn: 1, ..Default::default() }),
            },
        }
    }
    /// Najmniejszy podgląd (MPF), jaki aparat dołącza za zdjęciem. W Nikonie Z5II ma 640×424.
    fn preview(&mut self) -> Result<Option<(u64, u32)>> {
        for (kind, at, _) in self.segments()? {
            if kind != 0xe2 || self.get(at, 4)?.as_deref() != Some(b"MPF\0") {
                continue;
            }
            let base = at + 4;
            let Some((little, first)) = self.order(base)? else { return Ok(None) };
            let (list, _) = self.entries(base, first, little)?;
            let Some((len, from)) = list.iter().find(|e| e.0 == 0xb002).map(|e| (e.1.min(16 * 16), e.2)) else { return Ok(None) };
            let Some(b) = self.get(base + u64::from(from), len)? else { return Ok(None) };
            let u32 = |b: &[u8]| if little { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) };
            // pierwszy wpis to samo zdjęcie, z miejscem zero
            let all = b.as_chunks::<16>().0.iter().map(|e| (u32(&e[8..]), u32(&e[4..]))).filter(|(at, len)| *at > 0 && *len > 0);
            return Ok(all.min_by_key(|e| e.1).map(|(at, len)| (base + u64::from(at), len)));
        }
        Ok(None)
    }
    /// Miniatura JPG i obrót, jakiego wymaga.
    pub fn small(&mut self) -> Result<Option<(Vec<u8>, u16)>> {
        let exif = self.exif()?;
        for (at, len) in [self.preview()?, exif.thumb].into_iter().flatten().filter(|(_, len)| *len <= BIG) {
            if let Some(b) = self.get(at, len)?.filter(|b| b.starts_with(&[0xff, 0xd8])) {
                return Ok(Some((b, exif.turn)));
            }
        }
        Ok(None)
    }
}

/// „2026:12:30 20:00:18” na „20261230T200018”.
fn time(b: &[u8]) -> Option<String> {
    let digits: String = b.iter().filter(|c| c.is_ascii_digit()).map(|c| char::from(*c)).collect();
    (b.len() == 19 && digits.len() == 14 && !digits.starts_with("0000")).then(|| format!("{}T{}", &digits[..8], &digits[8..]))
}

/// Małe pliki o takim samym układzie jak z Z5II, dla testów rozmowy z aparatem.
#[cfg(test)]
pub mod sample {
    fn ifd(entries: &[(u16, u16, u32, u32)], next: u32) -> Vec<u8> {
        let mut b = (entries.len() as u16).to_le_bytes().to_vec();
        for (tag, kind, n, v) in entries {
            b.extend([&tag.to_le_bytes()[..], &kind.to_le_bytes(), &n.to_le_bytes(), &v.to_le_bytes()].concat());
        }
        b.extend(next.to_le_bytes());
        b
    }
    /// `far`: jak daleko od początku leży EXIF. W NEF to kilkadziesiąt kilobajtów.
    fn tiff(time: &str, turn: u32, space: u32, far: usize, small: &[u8]) -> Vec<u8> {
        let mut b = b"II*\0\x08\0\0\0".to_vec();
        let exif = 8 + 30 + far;
        let date = exif + 30;
        let next = date + 20;
        b.extend(ifd(&[(0x112, 3, 1, turn), (0x8769, 4, 1, exif as u32)], if small.is_empty() { 0 } else { next as u32 }));
        b.resize(exif, 0);
        b.extend(ifd(&[(0x9003, 2, 20, date as u32), (0xa001, 3, 1, space)], 0));
        b.extend([time.as_bytes(), &[0]].concat());
        if !small.is_empty() {
            b.extend(ifd(&[(0x201, 4, 1, next as u32 + 30), (0x202, 4, 1, small.len() as u32)], 0));
            b.extend(small);
        }
        b
    }
    pub fn nef(time: &str) -> Vec<u8> {
        let mut b = tiff(time, 1, 1, 35_000, &[]);
        b.resize(200_000, 7);
        b
    }
    /// JPG z miniaturą `FF D8 01` w EXIF i większym podglądem `FF D8 02` za zdjęciem.
    pub fn jpg(time: &str, turn: u32, space: u32) -> Vec<u8> {
        let exif = [b"Exif\0\0", &tiff(time, turn, space, 0, &[0xff, 0xd8, 1])[..]].concat();
        let segment = |kind: u8, b: &[u8]| [&[0xff, kind][..], &(b.len() as u16 + 2).to_be_bytes(), b].concat();
        let mut b = [&[0xff, 0xd8][..], &segment(0xe1, &exif), &segment(0xe1, &[9; 30_000])].concat();
        // zdjęcie ma razem 60000 bajtów, potem dwa podglądy: 90 i 50
        let base = b.len() + 8;
        let at = |n: usize| (n - base) as u32;
        let list: Vec<u8> = [[0, 60_000, 0, 0], [0, 90, at(60_000), 0], [0, 50, at(60_090), 0]].concat().iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
        let mpf = [&b"MPF\0II*\0\x08\0\0\0"[..], &ifd(&[(0xb002, 7, 48, 26)], 0), &list].concat();
        b.extend(segment(0xe2, &mpf));
        b.extend([0xff, 0xda]);
        b.resize(60_000, 5);
        b.extend([&[0xff, 0xd8, 3][..], &[0; 87], &[0xff, 0xd8, 2], &[0; 47]].concat());
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far<T>(b: &[u8], f: impl FnOnce(&mut Far) -> T) -> (T, usize) {
        let mut asked = 0;
        let mut read = |at: u64, len: u32| {
            asked += len as usize;
            Ok(b[at as usize..at as usize + len as usize].to_vec())
        };
        let r = f(&mut Far::new(b.len() as u64, &mut read));
        (r, asked)
    }

    #[test]
    fn time_and_preview_come_from_a_few_small_reads() {
        let jpg = sample::jpg("2026:12:30 20:00:18", 6, 1);
        let (e, asked) = far(&jpg, |f| f.exif().unwrap());
        assert_eq!((e.taken.as_deref(), e.turn, e.adobe, asked), (Some("20261230T200018"), 6, false, 4096));
        let ((b, turn), asked) = far(&jpg, |f| f.small().unwrap().unwrap());
        assert_eq!((b[2], b.len(), turn), (2, 50, 6));
        assert!(asked < 20_000, "{asked}");
        let (e, asked) = far(&sample::nef("2026:12:30 20:00:19"), |f| f.exif().unwrap());
        assert_eq!(e.taken.as_deref(), Some("20261230T200019"));
        assert!(asked < 20_000, "{asked}");
        assert!(far(&sample::jpg("2026:12:30 20:00:18", 1, 65535), |f| f.exif().unwrap()).0.adobe);
        assert_eq!(far(&sample::jpg("0000:00:00 00:00:00", 1, 1), |f| f.exif().unwrap()).0.taken, None);
    }

    #[test]
    fn damaged_files_do_not_crash() {
        for whole in [sample::jpg("2026:12:30 20:00:18", 1, 1), sample::nef("2026:12:30 20:00:18")] {
            for n in (0..300).chain((300..whole.len()).step_by(977)) {
                let _ = far(&whole[..n], |f| (f.exif().is_ok(), f.small().is_ok()));
                // zepsute liczby w nagłówkach
                let mut bad = whole.clone();
                bad[n] = 0xff;
                let _ = far(&bad, |f| (f.exif().is_ok(), f.small().is_ok()));
            }
        }
    }
}
