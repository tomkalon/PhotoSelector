//! Zapis pobieranych plików. Do końca leżą obok pod nazwą z „.part”, więc niepełne zdjęcie nigdy nie udaje gotowego.
use crate::session::{Item, Kind};
use crate::talk::Talk;
use crate::{Fault, Result};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Saved {
    /// Pobrane teraz: ścieżka i ile bajtów przyszło z aparatu.
    New(PathBuf, u64),
    /// Taki plik już tu był.
    Already(PathBuf),
}

fn disk(e: std::io::Error) -> Fault {
    Fault::Disk(e.to_string())
}

/// Czy plik zaczyna się tak, jak powinien plik tego rodzaju.
fn looks_right(head: &[u8], kind: Kind) -> bool {
    match kind {
        Kind::Jpg => head.starts_with(&[0xff, 0xd8, 0xff]),
        // RAF z Fujifilm, a NEF to zwykły TIFF
        Kind::Raw => [&b"FUJIFILMCCD-RAW"[..], b"II*\0", b"MM\0*"].iter().any(|m| head.starts_with(m)),
        Kind::Other => true,
    }
}

/// Pobiera plik do folderu, a z podaną nazwą tylko wtedy, gdy pod tym numerem nadal jest ten plik. Przerwane pobieranie zaczyna od miejsca, w którym się skończyło. Niczego nie nadpisuje.
pub fn save(s: &mut dyn Talk, handle: u32, name: Option<&str>, dir: &Path, progress: &mut dyn FnMut(&Item, u64)) -> Result<Saved> {
    s.ready()?;
    let item = s.item(handle)?.ok_or(Fault::Needs("Tego zdjęcia nie ma już na karcie.".into()))?;
    if let Some(name) = name.filter(|n| *n != item.name) {
        return Err(Fault::Needs(format!("Na karcie nie ma już pliku {name}.")));
    }
    if item.size == 0 || item.size > u32::MAX as u64 {
        return Err(Fault::Odd(format!("aparat podał zły rozmiar {}: {}", item.name, item.size)));
    }
    let path = dir.join(&item.name);
    if let Ok(m) = fs::metadata(&path) {
        return if m.len() == item.size { Ok(Saved::Already(path)) } else { Err(Fault::Taken(item.name)) };
    }
    // rozmiar w nazwie: po zmianie karty pod tą samą nazwą może być inne zdjęcie
    let part = dir.join(format!("{}.{}.part", item.name, item.size));
    let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&part).map_err(disk)?;
    let old = file.metadata().map_err(disk)?.len();
    let from = if old > item.size {
        0
    } else if old == item.size {
        old
    } else {
        s.resume_at(old)
    };
    file.set_len(from).and_then(|_| file.seek(SeekFrom::End(0))).map_err(disk)?;
    let mut got = from;
    progress(&item, got);
    s.fetch(&item, from, &mut |b| {
        file.write_all(b)?;
        got += b.len() as u64;
        progress(&item, got);
        Ok(())
    })?;
    let mut head = [0; 16];
    let whole = file.metadata().map_err(disk)?.len() == item.size;
    let n = file.seek(SeekFrom::Start(0)).and_then(|_| file.read(&mut head)).map_err(disk)?;
    drop(file);
    if !whole || !looks_right(&head[..n], item.kind) {
        let _ = fs::remove_file(&part);
        return Err(Fault::Odd(format!("{} przyszedł uszkodzony", item.name)));
    }
    // mógł się pojawić w trakcie, a zmiana nazwy w Windows zastępuje istniejący plik
    if path.exists() {
        return Err(Fault::Taken(item.name));
    }
    fs::rename(&part, &path).map_err(disk)?;
    Ok(Saved::New(path, item.size - from))
}
