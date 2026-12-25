//! Co naprawdę przyszło z telefonu: rodzaj pliku i to, czy zostało miejsce zrobienia zdjęcia.
use std::path::Path;

/// Rodzaj pliku po pierwszych bajtach, bo nazwa z telefonu bywa myląca.
pub fn kind(head: &[u8]) -> &'static str {
    match head {
        [0xFF, 0xD8, 0xFF, ..] => "JPG",
        [0x89, b'P', b'N', b'G', ..] => "PNG",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "WebP",
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => "TIFF albo DNG",
        [_, _, _, _, b'f', b't', b'y', b'p', a, b, c, d, ..] => match &[*a, *b, *c, *d] {
            b"heic" | b"heix" | b"hevc" | b"mif1" | b"msf1" | b"heim" | b"heis" => "HEIC",
            b"avif" => "AVIF",
            _ => "film",
        },
        _ => "nieznany",
    }
}

/// Czy w JPG jest niezerowe położenie GPS. `None`, gdy nie ma czego sprawdzić.
pub fn has_place(path: &Path) -> Option<bool> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(path).ok()?.take(300_000).read_to_end(&mut b).ok()?;
    let at = b.windows(6).position(|w| w == b"Exif\0\0")? + 6;
    place(&b[at..])
}

fn place(t: &[u8]) -> Option<bool> {
    let le = t.starts_with(b"II");
    let num = |at: usize, n: usize| -> Option<usize> {
        let b = t.get(at..at.checked_add(n)?)?;
        Some(if le { b.iter().rev().fold(0, |s, v| s << 8 | *v as usize) } else { b.iter().fold(0, |s, v| s << 8 | *v as usize) })
    };
    let find = |dir: usize, tag: usize| (0..num(dir, 2)?.min(500)).map(|i| dir + 2 + i * 12).find(|e| num(*e, 2) == Some(tag));
    let Some(gps) = find(num(4, 4)?, 0x8825) else { return Some(false) };
    let Some(lat) = find(num(gps + 8, 4)?, 2) else { return Some(false) };
    let off = num(lat + 8, 4)?;
    Some((0..3).any(|i| num(off + i * 8, 4).is_some_and(|v| v > 0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        assert_eq!(kind(&[0xFF, 0xD8, 0xFF, 0xE1]), "JPG");
        assert_eq!(kind(b"\0\0\0\x18ftypheic\0\0"), "HEIC");
        assert_eq!(kind(b"\0\0\0\x18ftypisom\0\0"), "film");
        assert_eq!(kind(b""), "nieznany");
    }

    #[test]
    fn place_in_exif() {
        let make = |lat: u32, with: bool| {
            let mut t = b"II*\0\x08\0\0\0".to_vec();
            t.extend([1, 0]);
            t.extend(if with { 0x8825u16 } else { 0x0110 }.to_le_bytes());
            t.extend([4, 0, 1, 0, 0, 0, 26, 0, 0, 0, 0, 0, 0, 0]);
            t.extend([1, 0, 2, 0, 5, 0, 3, 0, 0, 0, 44, 0, 0, 0, 0, 0, 0, 0]);
            for v in [lat, 1, 0, 1, 0, 1] {
                t.extend(v.to_le_bytes())
            }
            t
        };
        assert_eq!((place(&make(52, true)), place(&make(0, true)), place(&make(52, false)), place(b"II*")), (Some(true), Some(false), Some(false), None));
    }
}
