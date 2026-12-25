//! Atrapa aparatu dla testów: prawdziwe TCP na tym komputerze, zmyślone zdjęcia.
#![allow(dead_code)]
use photoselector_camera::session::{Dial, Link};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Pliki na karcie i usterki do odegrania.
#[derive(Default)]
pub struct Card {
    pub files: Vec<(u32, &'static str, Vec<u8>)>,
    /// Tych plików aparat nie podaje na zwykłej liście.
    pub hidden: Vec<u32>,
    /// Tyle powitań odrzuci na początku.
    pub refuse_hello: AtomicUsize,
    /// Tyle razy odpowie, że czeka na MENU/OK.
    pub ask: AtomicUsize,
    /// Przy tych prośbach o kawałek zerwie połączenie w połowie danych.
    pub cut: Mutex<Vec<usize>>,
    /// Przy tej prośbie odda kawałek krótszy niż prośba.
    pub short: Mutex<Vec<usize>>,
    /// Po odpowiedzi na te operacje zamyka rozmowę: numer i ile razy.
    pub hang_up: Mutex<Vec<(u16, u32, usize)>>,
    /// Przy tych prośbach odda pusty kawałek.
    pub empty: Mutex<Vec<usize>>,
    /// Aparat podaje RAW tylko z filtrem.
    pub filtered: AtomicBool,
    /// Porcja, jaką aparat wczytuje naraz (D235). Zero: nie zna tej właściwości.
    pub portion: usize,
    /// Tyle milisekund czeka przed każdym kawałkiem.
    pub delay: u64,
    /// Wyłączony aparat zrywa każdą rozmowę.
    pub dead: AtomicBool,
    pub parts: AtomicUsize,
    pub bytes: AtomicUsize,
    pub greetings: AtomicUsize,
}

impl Card {
    fn list(&self) -> Vec<u8> {
        let h: Vec<u32> = self.files.iter().map(|f| f.0).filter(|h| self.filtered.load(SeqCst) || !self.hidden.contains(h)).collect();
        [h.len() as u32].into_iter().chain(h).flat_map(u32::to_le_bytes).collect()
    }
}

pub fn photo(raw: bool, len: usize) -> Vec<u8> {
    let mut b: Vec<u8> = (0..len).map(|i| (i * 31 + i / 251) as u8).collect();
    let head: &[u8] = if raw { b"FUJIFILMCCD-RAW 0201" } else { &[0xff, 0xd8, 0xff, 0xe1] };
    b[..head.len()].copy_from_slice(head);
    b
}
pub fn ptp_text(s: &str) -> Vec<u8> {
    let u: Vec<u8> = s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    [&[(u.len() / 2) as u8][..], &u].concat()
}

pub fn serve(mut c: TcpStream, card: &Card) -> std::io::Result<()> {
    let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let read = |c: &mut TcpStream| -> std::io::Result<Vec<u8>> {
        let mut n = [0; 4];
        c.read_exact(&mut n)?;
        let mut b = vec![0; u32::from_le_bytes(n) as usize - 4];
        c.read_exact(&mut b)?;
        Ok(b)
    };
    loop {
        let hello = read(&mut c)?;
        assert_eq!((hello.len(), word(&hello, 0)), (78, 1));
        if card.refuse_hello.try_update(SeqCst, SeqCst, |n| n.checked_sub(1)).is_ok() {
            c.write_all(&[12u32, 5, 0].map(u32::to_le_bytes).concat())?;
            continue;
        }
        card.greetings.fetch_add(1, SeqCst);
        let mut ack = vec![0u8; 68];
        ack[0] = 68;
        ack[4] = 2;
        c.write_all(&ack)?;
        break;
    }
    let (mut originals, mut real_size) = (0u16, 0u16);
    // jak w X-S20: plik wczytany w pamięci aparatu i miejsce, od którego się zaczyna
    let mut loaded: Option<(u32, usize)> = None;
    loop {
        let r = read(&mut c)?;
        if card.dead.load(SeqCst) {
            return Ok(());
        }
        let (op, tid) = (u16::from_le_bytes([r[2], r[3]]), word(&r, 4));
        let arg = |i: usize| word(&r, 8 + i * 4);
        let answer = |c: &mut TcpStream, code: u16, data: Option<&[u8]>| -> std::io::Result<()> {
            let head =
                |n: usize, kind: u16, code: u16| [&(n as u32 + 12).to_le_bytes()[..], &kind.to_le_bytes(), &code.to_le_bytes(), &tid.to_le_bytes()].concat();
            if let Some(d) = data {
                c.write_all(&[&head(d.len(), 2, op)[..], d].concat())?;
            }
            c.write_all(&head(0, 3, code))
        };
        let hang = card.hang_up.lock().unwrap().iter_mut().find(|h| h.0 == op && (h.1 == 0 || arg(0) == h.1) && h.2 > 0).map(|h| h.2 -= 1).is_some();
        if hang {
            return answer(&mut c, 0x200a, None);
        }
        match op {
            0x9051 => {
                let v = read(&mut c)?;
                let on = v[8..] == [1, 0, 0, 0, 8, 0, 0, 0, 4, 0xd6, 16, 0][..];
                assert!(on || v[8..] == [0; 4], "{v:x?}");
                card.filtered.store(on, SeqCst);
                answer(&mut c, 0x2001, None)?;
            }
            0x1002 | 0x9054 | 0x9055 | 0x9050 | 0x9053 => answer(&mut c, 0x2001, None)?,
            0x1003 => {
                answer(&mut c, 0x2001, None)?;
                return Ok(());
            }
            0x1015 if arg(0) == 0xd212 => {
                let wait = card.ask.try_update(SeqCst, SeqCst, |n| n.checked_sub(1)).is_ok();
                answer(&mut c, 0x2001, Some(&[&1u16.to_le_bytes()[..], &0xdf00u16.to_le_bytes(), &(if wait { 0u32 } else { 2 }).to_le_bytes()].concat()))?;
            }
            0x1015 if arg(0) == 0xd621 => answer(&mut c, 0x2001, Some(&card.list()))?,
            0x1015 if arg(0) == 0xd235 && card.portion > 0 => answer(&mut c, 0x2001, Some(&(card.portion as u32).to_le_bytes()))?,
            // tak odpowiada na nieznane właściwości
            0x1015 => answer(&mut c, 0x200a, None)?,
            0x1016 => {
                let value = read(&mut c)?;
                let v = u16::from_le_bytes([value[8], value[9]]);
                match arg(0) {
                    0xd226 => originals = v,
                    0xd227 => real_size = v,
                    _ => {}
                }
                answer(&mut c, 0x2001, None)?;
            }
            0x1008 => match card.files.iter().find(|f| f.0 == arg(0)) {
                None => answer(&mut c, 0x2009, None)?,
                Some((_, name, data)) => {
                    let mut b = vec![0u8; 52];
                    // poza trybem pobierania rozmiar jest zmyślony
                    b[8..12].copy_from_slice(&(if real_size == 1 { data.len() as u32 } else { 777 }).to_le_bytes());
                    b.extend(ptp_text(name));
                    b.extend(ptp_text("20261218T173000"));
                    answer(&mut c, 0x2001, Some(&b))?;
                }
            },
            0x100a => answer(&mut c, 0x2001, Some(&[0xff, 0xd8, 1, 2]))?,
            0x101b => {
                std::thread::sleep(Duration::from_millis(card.delay));
                // pobieranie poza trybem oryginałów
                if (originals, real_size) != (2, 1) {
                    answer(&mut c, 0x201d, None)?;
                    continue;
                }
                let data = &card.files.iter().find(|f| f.0 == arg(0)).unwrap().2;
                let (at, len) = (arg(1) as usize, arg(2) as usize);
                let n = card.parts.fetch_add(1, SeqCst);
                let mut block = &data[at..(at + len).min(data.len())];
                if card.portion > 0 {
                    let start = match loaded.filter(|l| l.0 == arg(0)) {
                        // od środka nie zacznie, dopóki nie przeczyta początku
                        None if at > 0 => {
                            answer(&mut c, 0x201d, None)?;
                            continue;
                        }
                        Some((_, start)) if (start..start + card.portion).contains(&at) => start,
                        _ => at,
                    };
                    loaded = Some((arg(0), start));
                    let end = start + card.portion;
                    // na prośbie przez granicę porcji prawdziwy aparat w końcu milknie
                    assert!(at + block.len() <= end, "prośba od {at} przechodzi przez {end}");
                    assert!(block.len() >= 512 || at + block.len() == data.len(), "drobna prośba od {at}");
                }
                if card.short.lock().unwrap().contains(&n) {
                    block = &block[..block.len() / 2 + 3];
                }
                if card.empty.lock().unwrap().contains(&n) {
                    block = &[];
                }
                if card.cut.lock().unwrap().contains(&n) {
                    c.write_all(
                        &[&(block.len() as u32 + 12).to_le_bytes()[..], &2u16.to_le_bytes(), &op.to_le_bytes(), &tid.to_le_bytes(), &block[..block.len() / 2]]
                            .concat(),
                    )?;
                    return Ok(());
                }
                card.bytes.fetch_add(block.len(), SeqCst);
                answer(&mut c, 0x2001, Some(block))?;
            }
            _ => panic!("nieznana operacja {op:04x}"),
        }
    }
}

pub fn camera(card: Card) -> (Arc<Card>, Dial) {
    let (card, l) = (Arc::new(card), TcpListener::bind("127.0.0.1:0").unwrap());
    let (at, own) = (l.local_addr().unwrap(), card.clone());
    std::thread::spawn(move || {
        for c in l.incoming() {
            let card = own.clone();
            if card.dead.load(SeqCst) {
                continue;
            }
            std::thread::spawn(move || {
                let _ = serve(c.unwrap(), &card);
            });
        }
    });
    (
        card,
        Box::new(move || {
            let c = TcpStream::connect(at)?;
            c.set_read_timeout(Some(Duration::from_secs(3)))?;
            Ok(Box::new(c) as Box<dyn Link>)
        }),
    )
}
pub fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("photoselector-cam-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir(&d).unwrap();
    d
}
