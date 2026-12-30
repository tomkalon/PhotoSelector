//! Standardowa rozmowa PTP/IP: dwa połączenia TCP, polecenia i zdarzenia. Tak rozmawiają aparaty Nikon.
//! Są tu tylko polecenia, które czytają. Stan sprawdzeń z aparatem jest w `camera/NIKON.md`.
use crate::session::{Dial, Item, Kind, Link, Log, item, list, lost, text, u16_at, u32_at, words};
use crate::{CLIENT, Fault, Result};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const PORT: u16 = 15740;
/// Po tym numerze aparat rozpoznaje sparowany komputer, więc każdy komputer musi mieć własny, losowy i stały.
pub type Guid = [u8; 16];

const DEVICE: u16 = 0x1001;
const OPEN: u16 = 0x1002;
const CLOSE: u16 = 0x1003;
const STORAGES: u16 = 0x1004;
const HANDLES: u16 = 0x1007;
const INFO: u16 = 0x1008;
const THUMB: u16 = 0x100a;
const PART: u16 = 0x101b;
/// Rozmiar pliku i jego kawałek: polecenia Nikona z długimi liczbami. Działają też wtedy, gdy zwykłe są zablokowane.
const SIZE: u16 = 0x9421;
const LONG_PART: u16 = 0x9431;
/// Aparat pokazuje kod parowania i podaje go programowi.
const CODE: u16 = 0x952b;
/// Program potwierdza, że użytkownik porównał kody.
const CONFIRM: u16 = 0x935a;
/// Zdarzenie: aparat przyjął parowanie. Z5II wysyła je od razu, nie czekając na przycisk OK.
const CHANGED: u16 = 0x4008;
const OK: u16 = 0x2001;
const FOLDER: u16 = 0x3001;

/// Największy pakiet, jaki przyjmiemy. Zdjęcia i tak idą kawałkami.
const MOST: usize = 64 << 20;

/// Co aparat mówi o sobie. Bez numeru seryjnego.
#[derive(Debug, Default, PartialEq)]
pub struct Device {
    pub maker: String,
    pub model: String,
    pub version: String,
    pub operations: Vec<u16>,
}

/// Opis aparatu (DeviceInfo).
fn device(b: &[u8]) -> Option<Device> {
    let (_, mut at) = text(b, 8)?;
    at += 2;
    let mut lists = vec![];
    for _ in 0..5 {
        let n = u32_at(b, at)? as usize;
        let end = at + 4 + n.checked_mul(2)?;
        lists.push(b.get(at + 4..end)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
        at = end;
    }
    let (maker, at) = text(b, at)?;
    let (model, at) = text(b, at)?;
    let (version, _) = text(b, at)?;
    Some(Device { maker, model, version, operations: lists.swap_remove(0) })
}

pub struct Client {
    link: Box<dyn Link>,
    /// Drugie połączenie, na zdarzenia. Czytamy z niego tylko przy parowaniu, ale aparat zawsze go wymaga.
    events: Box<dyn Link>,
    stop: Arc<AtomicBool>,
    log: Log,
    tid: u32,
}

/// Cały pakiet: rodzaj i treść. Czeka do `limit`, bo aparat może pytać użytkownika o zgodę.
pub(crate) fn packet(link: &mut dyn Link, stop: &AtomicBool, limit: Duration) -> Result<(u32, Vec<u8>)> {
    let start = Instant::now();
    let mut fill = |buf: &mut [u8]| -> Result<()> {
        let mut at = 0;
        while at < buf.len() {
            if stop.load(Ordering::SeqCst) {
                return Err(Fault::Stopped);
            }
            match link.read(&mut buf[at..]) {
                Ok(0) => return Err(lost(io::ErrorKind::UnexpectedEof.into())),
                Ok(n) => at += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) && start.elapsed() < limit => {}
                Err(e) => return Err(lost(e)),
            }
        }
        Ok(())
    };
    let mut head = [0; 8];
    fill(&mut head)?;
    let n = u32_at(&head, 0).unwrap_or(0) as usize;
    if !(8..=MOST).contains(&n) {
        return Err(Fault::Odd(format!("pakiet o długości {n}")));
    }
    let mut body = vec![0; n - 8];
    fill(&mut body)?;
    Ok((u32_at(&head, 4).unwrap_or(0), body))
}

pub(crate) fn send(link: &mut dyn Link, kind: u32, body: &[u8]) -> Result<()> {
    let all = [&words(&[8 + body.len() as u32, kind])[..], body].concat();
    link.write_all(&all).and_then(|()| link.flush()).map_err(lost)
}

fn whole(d: Vec<u8>, len: u32) -> Result<Vec<u8>> {
    if d.is_empty() || d.len() > len as usize { Err(Fault::Odd(format!("kawałek {} B zamiast {len}", d.len()))) } else { Ok(d) }
}

impl Client {
    /// Wita się z aparatem i otwiera sesję. `wait` to czas na zgodę na ekranie aparatu.
    pub fn open(dial: &Dial, guid: &Guid, stop: Arc<AtomicBool>, log: Log, wait: Duration) -> Result<Self> {
        let refused = |what: &str, b: &[u8]| match u32_at(b, 0) {
            Some(1) => Fault::Needs(format!(
                "Aparat odrzucił {what}: ten profil sieci jest związany z innym urządzeniem. Utwórz w aparacie nowy profil w „Połącz z komputerem”."
            )),
            code => Fault::Needs(format!("Aparat odrzucił {what} (powód {}).", code.unwrap_or(0))),
        };
        let call = || dial().map_err(|e| if e.kind() == io::ErrorKind::NotConnected { Fault::Gone } else { lost(e) });
        let mut link = call()?;
        let name: Vec<u8> = CLIENT.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        send(&mut *link, 1, &[&guid[..], &name, &words(&[0x0001_0000])].concat())?;
        let number = match packet(&mut *link, &stop, wait)? {
            (2, b) => u32_at(&b, 0).ok_or(Fault::Odd("powitanie".into()))?,
            (5, b) => return Err(refused("powitanie", &b)),
            (kind, _) => return Err(Fault::Odd(format!("powitanie, pakiet {kind}"))),
        };
        log("powitanie przyjęte");
        let mut events = call()?;
        send(&mut *events, 3, &words(&[number]))?;
        match packet(&mut *events, &stop, wait)? {
            (4, _) => log("połączenie zdarzeń przyjęte"),
            (5, b) => return Err(refused("połączenie zdarzeń", &b)),
            (kind, _) => return Err(Fault::Odd(format!("połączenie zdarzeń, pakiet {kind}"))),
        }
        let mut c = Self { link, events, stop, log, tid: 0 };
        // otwarcie sesji ma numer zero, tak jak w standardzie
        c.run(OPEN, &[1], wait)?;
        Ok(c)
    }

    pub fn command(&mut self, op: u16, args: &[u32]) -> Result<Vec<u8>> {
        self.run(op, args, Duration::from_secs(12))
    }
    fn run(&mut self, op: u16, args: &[u32], limit: Duration) -> Result<Vec<u8>> {
        let start = Instant::now();
        let r = self.exchange(op, args, limit);
        // przy setkach zdjęć wystarczą same kłopoty
        if r.is_err() || !matches!(op, STORAGES | INFO | THUMB | PART | SIZE | LONG_PART) {
            let end = r.as_ref().map_or_else(ToString::to_string, |d| format!("{} B", d.len()));
            (self.log)(&format!("{op:04x}: {end}, {} ms", start.elapsed().as_millis()));
        }
        r
    }
    fn exchange(&mut self, op: u16, args: &[u32], limit: Duration) -> Result<Vec<u8>> {
        // przerwanie w połowie odpowiedzi zepsułoby dalszą rozmowę, więc na polecenia zawsze czekamy do końca
        let stop = if op == OPEN { self.stop.clone() } else { Arc::default() };
        let tid = self.tid;
        self.tid += 1;
        send(&mut *self.link, 6, &[&words(&[1])[..], &op.to_le_bytes(), &words(&[tid]), &words(args)].concat())?;
        let mut data = vec![];
        loop {
            let (kind, body) = packet(&mut *self.link, &stop, limit)?;
            let own = |at| if u32_at(&body, at) == Some(tid) { Ok(()) } else { Err(Fault::Odd("inny numer operacji".into())) };
            match kind {
                7 => {
                    own(2)?;
                    return match u16_at(&body, 0) {
                        Some(OK) => Ok(data),
                        code => Err(Fault::Refused(op, code.unwrap_or(0))),
                    };
                }
                9 => own(0)?,
                10 | 12 => {
                    own(0)?;
                    data.extend_from_slice(&body[4..]);
                    if data.len() > MOST {
                        return Err(Fault::Odd("za dużo danych naraz".into()));
                    }
                }
                // pytanie, czy jeszcze jesteśmy
                13 => send(&mut *self.link, 14, &[])?,
                _ => return Err(Fault::Odd(format!("nieznany rodzaj pakietu {kind}"))),
            }
        }
    }

    /// Kod parowania, ten sam, który aparat ma na ekranie. Musi być pierwszym poleceniem po otwarciu.
    pub fn pairing_code(&mut self) -> Result<String> {
        let b = self.command(CODE, &[])?;
        let n = u32_at(&b, 0).unwrap_or(0) as usize;
        let digits = b.get(4..4 + n.min(16)).filter(|d| (1..=8).contains(&d.len()) && d.iter().all(|x| *x < 10));
        digits.map(|d| d.iter().map(|x| char::from(b'0' + x)).collect()).ok_or(Fault::Odd("kod parowania".into()))
    }
    /// Kończy parowanie. Wołać dopiero, gdy użytkownik porównał kody, bo aparat przyjmuje je bez pytania. Potem trzeba połączyć się od nowa, bez zamykania sesji.
    pub fn pair(mut self, wait: Duration) -> Result<()> {
        self.command(CONFIRM, &[u32::from(OK)])?;
        let start = Instant::now();
        loop {
            let left = wait.checked_sub(start.elapsed()).ok_or(Fault::Needs("Parowania nie potwierdzono na aparacie.".into()))?;
            match packet(&mut *self.events, &self.stop, left) {
                Ok((8, b)) if u16_at(&b, 0) == Some(CHANGED) => return Ok(()),
                Ok((13, _)) => send(&mut *self.events, 14, &[])?,
                Ok((kind, b)) => (self.log)(&format!("zdarzenie, pakiet {kind}, kod {:04x}", u16_at(&b, 0).unwrap_or(0))),
                Err(Fault::Lost(e)) if start.elapsed() < wait => {
                    // aparat po potwierdzeniu uruchamia Wi-Fi od nowa, więc zdarzenie może nie zdążyć dojść
                    (self.log)(&format!("koniec połączenia przy parowaniu: {e}"));
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn device(&mut self) -> Result<Device> {
        device(&self.command(DEVICE, &[])?).ok_or(Fault::Odd("opis aparatu".into()))
    }
    /// Karty, także puste gniazda.
    pub fn storages(&mut self) -> Result<Vec<u32>> {
        list(&self.command(STORAGES, &[])?)
    }
    /// Numery wszystkich plików na karcie, razem z folderami.
    pub fn handles(&mut self, storage: u32) -> Result<Vec<u32>> {
        list(&self.command(HANDLES, &[storage, 0, 0])?)
    }
    /// Opis pliku. Folder to `None`.
    pub fn info(&mut self, handle: u32) -> Result<Option<Item>> {
        let b = self.command(INFO, &[handle])?;
        Ok(item(handle, &b).filter(|i| u16_at(&b, 4) != Some(FOLDER) && (i.kind != Kind::Other || i.size > 0)))
    }
    pub fn thumb(&mut self, handle: u32) -> Result<Vec<u8>> {
        self.command(THUMB, &[handle])
    }
    /// Kawałek pliku od `from`.
    pub fn part(&mut self, handle: u32, from: u32, len: u32) -> Result<Vec<u8>> {
        let d = self.command(PART, &[handle, from, len])?;
        whole(d, len)
    }
    pub fn size(&mut self, handle: u32) -> Result<u64> {
        let b = self.command(SIZE, &[handle])?;
        b.try_into().map(u64::from_le_bytes).map_err(|_| Fault::Odd("rozmiar pliku".into()))
    }
    /// To samo co `part`, innym poleceniem.
    pub fn long_part(&mut self, handle: u32, from: u64, len: u32) -> Result<Vec<u8>> {
        let d = self.command(LONG_PART, &[handle, from as u32, (from >> 32) as u32, len, 0])?;
        whole(d, len)
    }
    pub fn close(mut self) {
        let _ = self.command(CLOSE, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;

    const GUID: Guid = *b"komputer-testowy";

    fn string(s: &str) -> Vec<u8> {
        let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
        [&[units.len() as u8][..], &units.iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<_>>()].concat()
    }
    fn about() -> Vec<u8> {
        let codes = |v: &[u16]| [&words(&[v.len() as u32])[..], &v.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>()].concat();
        let lists = [codes(&[OPEN, PART]), codes(&[]), codes(&[1]), codes(&[]), codes(&[])].concat();
        [vec![100, 0, 10, 0, 0, 0, 100, 0], string("ext"), vec![0, 0], lists, string("Nikon"), string("Z 5_2"), string("1.0"), string("tajny")].concat()
    }
    fn described(name: &str, format: u16, size: u32) -> Vec<u8> {
        let mut b = vec![0; 52];
        b[4..6].copy_from_slice(&format.to_le_bytes());
        b[8..12].copy_from_slice(&size.to_le_bytes());
        [b, string(name), string("20261230T120000")].concat()
    }

    /// Atrapa aparatu: jedno zdjęcie NEF po 2500 B i folder.
    fn camera(refuse: bool) -> (Dial, mpsc::Receiver<Vec<u16>>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = server.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (stop, wait) = (AtomicBool::new(false), Duration::from_secs(5));
            let mut c = server.accept().unwrap().0;
            let (kind, b) = packet(&mut c, &stop, wait).unwrap();
            assert_eq!((kind, &b[..16], b.len()), (1, &GUID[..], 16 + (CLIENT.len() + 1) * 2 + 4));
            if refuse {
                return send(&mut c, 5, &words(&[1])).unwrap();
            }
            send(&mut c, 2, &words(&[7, 0, 0, 0, 0, 0, 0])).unwrap();
            let mut e = server.accept().unwrap().0;
            assert_eq!(packet(&mut e, &stop, wait).unwrap(), (3, words(&[7])));
            send(&mut e, 4, &[]).unwrap();
            let mut seen = vec![];
            while let Ok((6, b)) = packet(&mut c, &stop, wait) {
                let (op, tid) = (u16_at(&b, 4).unwrap(), u32_at(&b, 6).unwrap());
                assert_eq!(tid as usize, seen.len());
                seen.push(op);
                let arg = |n: usize| u32_at(&b, 10 + n * 4).unwrap();
                let data = match op {
                    DEVICE => about(),
                    CODE => [&words(&[4])[..], &[1, 6, 5, 2]].concat(),
                    STORAGES => words(&[1, 0x1_0001]),
                    HANDLES => words(&[2, 5, 6]),
                    INFO if arg(0) == 5 => described("100NZ5_2", FOLDER, 0),
                    INFO => described("DSC_0001.NEF", 0x3000, 2500),
                    PART => (arg(1)..(arg(1) + arg(2)).min(2500)).map(|i| i as u8).collect(),
                    _ => vec![],
                };
                let code = if op == THUMB { 0x2010u16 } else { OK };
                if !data.is_empty() {
                    // pytanie o obecność w środku rozmowy i dane w dwóch pakietach
                    send(&mut c, 13, &[]).unwrap();
                    assert_eq!(packet(&mut c, &stop, wait).unwrap().0, 14);
                    send(&mut c, 9, &words(&[tid, data.len() as u32, 0])).unwrap();
                    let (a, z) = data.split_at(data.len() / 2);
                    send(&mut c, 10, &[&words(&[tid])[..], a].concat()).unwrap();
                    send(&mut c, 12, &[&words(&[tid])[..], z].concat()).unwrap();
                }
                send(&mut c, 7, &[&code.to_le_bytes()[..], &words(&[tid])].concat()).unwrap();
                if op == CONFIRM {
                    assert_eq!(arg(0), 0x2001);
                    send(&mut e, 8, &[&0x4004u16.to_le_bytes()[..], &words(&[0])].concat()).unwrap();
                    send(&mut e, 8, &[&CHANGED.to_le_bytes()[..], &words(&[0])].concat()).unwrap();
                }
            }
            tx.send(seen).unwrap();
        });
        let dial: Dial = Box::new(move || {
            let c = TcpStream::connect(at)?;
            c.set_read_timeout(Some(Duration::from_millis(200)))?;
            Ok(Box::new(c))
        });
        (dial, rx)
    }

    #[test]
    fn photos_are_listed_and_read_in_parts() {
        let (dial, seen) = camera(false);
        let mut c = Client::open(&dial, &GUID, Arc::default(), Box::new(|_| {}), Duration::from_secs(5)).unwrap();
        let d = c.device().unwrap();
        assert_eq!((d.maker.as_str(), d.model.as_str(), d.operations), ("Nikon", "Z 5_2", vec![OPEN, PART]));
        assert_eq!((c.storages().unwrap(), c.handles(0x1_0001).unwrap()), (vec![0x1_0001], vec![6, 5]));
        assert_eq!(c.info(5).unwrap(), None);
        let i = c.info(6).unwrap().unwrap();
        assert_eq!((i.name.as_str(), i.kind, i.size, i.taken.as_deref()), ("DSC_0001.NEF", Kind::Raw, 2500, Some("20261230T120000")));
        assert_eq!(c.thumb(6), Err(Fault::Refused(THUMB, 0x2010)));
        let all = [c.part(6, 0, 2000).unwrap(), c.part(6, 2000, 2000).unwrap()].concat();
        assert_eq!(all, (0..2500).map(|i| i as u8).collect::<Vec<_>>());
        c.close();
        // aparat dostał wyłącznie polecenia, które czytają
        assert_eq!(seen.recv().unwrap(), [OPEN, DEVICE, STORAGES, HANDLES, INFO, INFO, THUMB, PART, PART, CLOSE]);
    }

    #[test]
    fn a_computer_is_paired_with_the_code_from_the_screen() {
        let (dial, seen) = camera(false);
        let mut c = Client::open(&dial, &GUID, Arc::default(), Box::new(|_| {}), Duration::from_secs(5)).unwrap();
        assert_eq!(c.pairing_code().unwrap(), "1652");
        c.pair(Duration::from_secs(5)).unwrap();
        // bez zamykania sesji, bo aparat czeka na samo rozłączenie
        assert_eq!(seen.recv().unwrap(), [OPEN, CODE, CONFIRM]);
    }

    #[test]
    fn refusal_is_said_plainly() {
        let (dial, _seen) = camera(true);
        let e = Client::open(&dial, &GUID, Arc::default(), Box::new(|_| {}), Duration::from_secs(5)).err().unwrap();
        assert!(e.to_string().contains("związany z innym urządzeniem"), "{e}");
    }

    #[test]
    fn damaged_descriptions_do_not_crash() {
        let all = about();
        assert!((0..all.len() - string("tajny").len()).all(|n| device(&all[..n]).is_none()));
    }
}
