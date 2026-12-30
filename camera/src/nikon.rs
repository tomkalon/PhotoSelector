//! Aparat Nikon: lista z obu kart, pary JPG i RAW, miniatury i pobieranie. Ustalenia z prób są w `camera/NIKON.md`.
//! Ten sam aparat rozmawia na dwa sposoby. We własnym Wi-Fi opisuje pliki, a sparowany z komputerem w domowej sieci
//! odmawia opisów, ale oddaje rozmiar i dowolny kawałek pliku.
use crate::exif::{Far, File};
use crate::import::{Air, Desk, Phase, Say};
use crate::ptpip::{Client, Device, Guid};
use crate::session::{Dial, Item, Kind};
use crate::talk::{Photo, Talk};
use crate::{Fault, Result, home};
use std::collections::HashMap;
use std::io;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Większe kawałki idą trochę szybciej, a postęp jest nadal płynny.
const STEP: u64 = 2 << 20;
/// Odmowa opisu pliku w połączeniu z komputerem.
const DENIED: u16 = 0x200f;
/// Przerwy przed kolejnymi próbami wznowienia, w sekundach.
const PAUSES: [u64; 5] = [0, 1, 2, 4, 8];
const HELLO: Duration = Duration::from_secs(20);

/// Co program wie o tym komputerze i czego chce od miniatur.
#[derive(Clone)]
pub struct Own {
    /// Po tym numerze aparat poznaje sparowany komputer.
    pub guid: Guid,
    /// Trzy znaki, od których zaczynają się nazwy zdjęć. Potrzebne tylko tam, gdzie aparat nie podaje nazw.
    pub prefix: String,
    /// Obraca i zmniejsza miniaturę. `None`: obraz jest uszkodzony.
    pub polish: fn(&[u8], u16) -> Option<Vec<u8>>,
}

/// Początek nazwy, jaki da się ustawić w aparacie.
pub fn prefix(text: &str) -> Option<String> {
    let t = text.trim().to_ascii_uppercase();
    (t.len() == 3 && t.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(t)
}

/// Jedno ujęcie: pliki o tej samej nazwie i niemal tym samym czasie, także z różnych kart.
struct Shot {
    secs: Option<i64>,
    jpg: Option<Photo>,
    raw: Option<(u32, String)>,
}

pub struct Nikon {
    dial: Dial,
    own: Own,
    stop: Arc<AtomicBool>,
    log: Say,
    link: Option<Client>,
    model: String,
    /// Aparat odmawia opisów, więc czytamy je z samych plików.
    locked: bool,
    shots: HashMap<String, Vec<Shot>>,
    again: usize,
}

/// „20261230T200018” na sekundy, tylko do porównywania.
fn secs(t: &str) -> Option<i64> {
    let n = |a: usize, b: usize| t.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(4, 6)?, n(6, 8)?);
    // dni od umownego początku; rok zaczyna się tu w marcu, żeby luty był ostatni
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d;
    Some(((days * 24 + n(9, 11)?) * 60 + n(11, 13)?) * 60 + n(13, 15)?)
}

/// Nazwa taka, jak na karcie. Numer zdjęcia aparat zapisuje w numerze pliku.
fn name(prefix: &str, handle: u32, adobe: bool, raw: bool) -> String {
    let (n, ext) = (handle & 0x3fff, if raw { "NEF" } else { "JPG" });
    if adobe { format!("_{prefix}{n:04}.{ext}") } else { format!("{prefix}_{n:04}.{ext}") }
}
fn title(d: &Device) -> String {
    let model = d.model.replace("_2", "II").replace("_3", "III");
    if model.to_ascii_lowercase().contains("nikon") { model } else { format!("Nikon {model}") }
}

fn far<T>(c: &mut Client, locked: bool, h: u32, size: u64, f: impl FnOnce(&mut Far) -> Result<T>) -> Result<T> {
    f(&mut Far::new(size, &mut |at, len| piece(c, locked, h, at, len)))
}
fn piece(c: &mut Client, locked: bool, h: u32, at: u64, len: u32) -> Result<Vec<u8>> {
    if locked { c.long_part(h, at, len) } else { c.part(h, u32::try_from(at).map_err(|_| Fault::Odd("za duży plik".into()))?, len) }
}
/// Odmowa to brak odpowiedzi, a nie kłopot z połączeniem.
fn maybe<T>(r: Result<T>) -> Result<Option<T>> {
    match r {
        Ok(x) => Ok(Some(x)),
        Err(Fault::Refused(..)) => Ok(None),
        Err(e) => Err(e),
    }
}

impl Nikon {
    pub fn open(dial: Dial, own: Own, stop: Arc<AtomicBool>, log: Say) -> Result<Self> {
        let mut n = Self { dial, own, stop, log, link: None, model: String::new(), locked: false, shots: HashMap::new(), again: 0 };
        let mut c = n.join()?;
        let d = c.device()?;
        (n.log)(&format!("{} {}, wersja {}", d.maker, d.model, d.version));
        if !d.maker.to_ascii_lowercase().contains("nikon") {
            c.close();
            return Err(Fault::Needs("Odpowiedział aparat innej marki niż Nikon.".into()));
        }
        n.model = title(&d);
        n.link = Some(c);
        Ok(n)
    }
    fn join(&self) -> Result<Client> {
        let log = self.log.clone();
        Client::open(&self.dial, &self.own.guid, self.stop.clone(), Box::new(move |t| log(t)), HELLO)
    }
    fn check(&self) -> Result<()> {
        if self.stop.load(SeqCst) { Err(Fault::Stopped) } else { Ok(()) }
    }
    /// Wykonuje jeden krok, a po zerwaniu łączy się od nowa i powtarza go, coraz rzadziej.
    fn with<T>(&mut self, mut f: impl FnMut(&mut Client) -> Result<T>) -> Result<T> {
        let mut last = Fault::Lost("brak połączenia".into());
        for pause in [0].into_iter().chain(PAUSES) {
            for _ in 0..pause * 10 {
                self.check()?;
                sleep(Duration::from_millis(100));
            }
            self.check()?;
            if self.link.is_none() {
                match self.join() {
                    Ok(c) => {
                        self.link = Some(c);
                        self.again += 1;
                    }
                    // sieci aparatu już nie ma, więc kolejne próby nic nie dadzą
                    Err(e @ (Fault::Gone | Fault::Stopped)) => return Err(e),
                    Err(e) => {
                        last = e;
                        continue;
                    }
                }
            }
            let Some(c) = &mut self.link else { continue };
            match f(c) {
                Err(e @ (Fault::Lost(_) | Fault::Odd(_))) => {
                    (self.log)(&format!("połączenie od nowa: {e}"));
                    self.link = None;
                    last = e;
                }
                done => return done,
            }
        }
        Err(last)
    }

    /// Opis z samego pliku, gdy aparat go nie podaje.
    fn told(c: &mut Client, h: u32, prefix: &str) -> Result<Option<Item>> {
        let Some(size) = maybe(c.size(h))?.filter(|s| *s > 0) else { return Ok(None) };
        let read = far(c, true, h, size, |f| Ok((f.file()?, f.exif()?)));
        let Some((file, exif)) = maybe(read)?.filter(|r| r.0 != File::Other) else { return Ok(None) };
        let raw = file == File::Tiff;
        Ok(Some(Item { handle: h, name: name(prefix, h, exif.adobe, raw), kind: if raw { Kind::Raw } else { Kind::Jpg }, size, taken: exif.taken }))
    }

    /// Dokłada plik do jego ujęcia. Zwraca zdjęcie, gdy jest nowe albo właśnie znalazł się jego RAW.
    fn add(&mut self, i: Item) -> Option<Photo> {
        let stem = i.name.rsplit_once('.').map_or(&*i.name, |n| n.0).to_ascii_lowercase();
        let at = i.taken.as_deref().and_then(secs);
        let all = self.shots.entry(stem).or_default();
        // na drugiej karcie to samo zdjęcie ma czas inny o sekundę, a po przekręceniu licznika nazwy się powtarzają
        let near = |s: &Shot| at.zip(s.secs).is_none_or(|(a, b)| (a - b).abs() <= 2);
        let n = all.iter().position(near).unwrap_or_else(|| {
            all.push(Shot { secs: at, jpg: None, raw: None });
            all.len() - 1
        });
        let shot = &mut all[n];
        match i.kind {
            Kind::Jpg if shot.jpg.is_none() => {
                let (raw, raw_name) = shot.raw.clone().unzip();
                shot.jpg = Some(Photo { handle: i.handle, name: i.name, taken: i.taken, raw, raw_name });
                shot.jpg.clone()
            }
            Kind::Raw if shot.raw.is_none() => {
                shot.raw = Some((i.handle, i.name.clone()));
                let p = shot.jpg.as_mut()?;
                (p.raw, p.raw_name) = (Some(i.handle), Some(i.name));
                shot.jpg.clone()
            }
            _ => None,
        }
    }
}

impl Talk for Nikon {
    fn name(&self) -> Option<String> {
        Some(self.model.clone())
    }
    fn list(&mut self) -> Result<Vec<u32>> {
        let mut all = vec![];
        for (n, card) in self.with(|c| c.storages())?.into_iter().enumerate() {
            // puste gniazdo to odmowa
            let files = self.with(|c| maybe(c.handles(card)))?.unwrap_or_default();
            (self.log)(&format!("karta {}: {} plików i folderów", n + 1, files.len()));
            all.extend(files);
        }
        // folder i numer zdjęcia są w dolnych bitach, więc pliki jednego ujęcia z obu kart idą obok siebie
        all.sort_by_key(|h| std::cmp::Reverse((h & 0x00ff_ffff, *h)));
        self.shots.clear();
        Ok(all)
    }
    fn photo(&mut self, handle: u32) -> Result<Option<Photo>> {
        Ok(self.item(handle)?.and_then(|i| self.add(i)))
    }
    fn small(&mut self, h: u32) -> Result<Option<Vec<u8>>> {
        let locked = self.locked;
        let own = self.with(|c| {
            let size = if locked { maybe(c.size(h))? } else { maybe(c.info(h))?.flatten().map(|i| i.size) };
            Ok(match size.filter(|s| *s > 0) {
                Some(size) => maybe(far(c, locked, h, size, |f| f.small()))?.flatten(),
                None => None,
            })
        })?;
        if let Some(b) = own.and_then(|(b, turn)| (self.own.polish)(&b, turn)) {
            return Ok(Some(b));
        }
        if locked {
            return Ok(None);
        }
        Ok(self.with(|c| maybe(c.thumb(h)))?.filter(|b| b.starts_with(&[0xff, 0xd8])))
    }
    fn beat(&mut self) -> Result<()> {
        self.with(|c| c.storages()).map(|_| ())
    }
    fn item(&mut self, h: u32) -> Result<Option<Item>> {
        if !self.locked {
            match self.with(|c| c.info(h)) {
                Err(Fault::Refused(_, DENIED)) => {
                    (self.log)("aparat nie opisuje plików, czytam opisy z nich samych");
                    self.locked = true;
                }
                r => return maybe(r).map(Option::flatten),
            }
        }
        let prefix = self.own.prefix.clone();
        self.with(|c| Self::told(c, h, &prefix))
    }
    fn resume_at(&self, at: u64) -> u64 {
        at / STEP * STEP
    }
    fn fetch(&mut self, item: &Item, from: u64, write: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> Result<()> {
        let mut at = from;
        while at < item.size {
            let (ask, locked) = ((item.size - at).min(STEP) as u32, self.locked);
            let b = self.with(|c| piece(c, locked, item.handle, at, ask))?;
            write(&b).map_err(|e| Fault::Disk(e.to_string()))?;
            at += b.len() as u64;
        }
        Ok(())
    }
    fn alive(&self) -> bool {
        self.link.is_some()
    }
    fn again(&self) -> usize {
        self.again
    }
    fn end(mut self: Box<Self>) {
        if let Some(c) = self.link.take() {
            c.close();
        }
    }
}

/// Aparat w tej samej sieci co komputer. Za pierwszym razem trzeba je sparować.
pub struct Home {
    own: Own,
    found: Vec<home::Found>,
}
impl Home {
    pub fn new(own: Own) -> Self {
        Self { own, found: vec![] }
    }
    fn pair(&self, at: Ipv4Addr, desk: &Desk) -> Result<Ipv4Addr> {
        let log = desk.log.clone();
        let mut c = Client::open(&home::dial(at), &self.own.guid, desk.stop.clone(), Box::new(move |t| log(t)), HELLO)?;
        let code = c.pairing_code()?;
        desk.code(&code)?;
        desk.phase(Phase::Join);
        c.pair(Duration::from_secs(120))?;
        (desk.log)("sparowano, czekam na powrót aparatu do sieci");
        // aparat uruchamia teraz Wi-Fi od nowa i może dostać inny adres
        let start = Instant::now();
        while start.elapsed().as_secs() < 100 {
            for _ in 0..20 {
                desk.check()?;
                sleep(Duration::from_millis(100));
            }
            let ready: Vec<_> = home::find(&desk.stop)?.0.into_iter().filter(|f| f.pairing == Some(false)).collect();
            if let Some(f) = ready.iter().find(|f| f.at == at).or(ready.first()) {
                return Ok(f.at);
            }
        }
        Err(Fault::Needs("Aparat jest sparowany, ale nie wrócił do sieci. Włącz w nim połączenie i spróbuj jeszcze raz.".into()))
    }
}
impl Air for Home {
    fn find(&mut self, stop: &AtomicBool) -> Result<Vec<String>> {
        // zaraz po włączeniu połączenia aparat jeszcze przez kilkanaście sekund wchodzi do sieci
        let start = Instant::now();
        self.found = home::find(stop)?.0;
        while self.found.is_empty() && !stop.load(SeqCst) && start.elapsed().as_secs() < 25 {
            sleep(Duration::from_millis(500));
            self.found = home::find(stop)?.0;
        }
        if self.found.is_empty() && !stop.load(SeqCst) {
            return Err(Fault::Needs(
                "Nie widać aparatu w tej sieci. Sprawdź, czy czeka na połączenie z komputerem i czy jest w tej samej sieci co komputer.".into(),
            ));
        }
        Ok(self.found.iter().map(|f| format!("Nikon, adres {}", f.at)).collect())
    }
    fn open(&mut self, which: usize, desk: &Desk) -> Result<Box<dyn Talk>> {
        desk.phase(Phase::Join);
        let cam = self.found.get(which).cloned().ok_or(Fault::Odd("wybór aparatu".into()))?;
        let paired = cam.pairing == Some(true);
        let at = if paired { self.pair(cam.at, desk)? } else { cam.at };
        let start = Instant::now();
        loop {
            match Nikon::open(home::dial(at), self.own.clone(), desk.stop.clone(), desk.log.clone()) {
                // zaraz po parowaniu aparat bywa jeszcze zajęty sobą
                Err(Fault::Lost(e)) if paired && start.elapsed().as_secs() < 30 => {
                    (desk.log)(&format!("jeszcze raz: {e}"));
                    for _ in 0..20 {
                        desk.check()?;
                        sleep(Duration::from_millis(100));
                    }
                }
                r => return Ok(Box::new(r?)),
            }
        }
    }
    fn back(&mut self, _: u64) -> bool {
        true
    }
}

/// Własne Wi-Fi aparatu: użytkownik wybiera sieć z listy i przepisuje hasło z ekranu.
#[cfg(windows)]
pub struct Direct {
    own: Own,
    near: Vec<crate::wifi::Near>,
    /// Ostatnia sieć, która zadziałała.
    vault: Arc<crate::vault::Vault>,
    wifi: Option<Arc<crate::wifi::Wifi>>,
}
#[cfg(windows)]
impl Direct {
    pub fn new(own: Own, vault: Arc<crate::vault::Vault>) -> Self {
        Self { own, near: vec![], vault, wifi: None }
    }
}
#[cfg(windows)]
impl Air for Direct {
    fn networks(&self) -> bool {
        true
    }
    fn known(&self) -> Option<usize> {
        self.near.iter().position(|n| self.vault.knows(&n.ssid))
    }
    fn find(&mut self, stop: &AtomicBool) -> Result<Vec<String>> {
        self.near = crate::wifi::near(stop)?;
        Ok(self.near.iter().map(|n| n.ssid.clone()).collect())
    }
    fn open(&mut self, which: usize, desk: &Desk) -> Result<Box<dyn Talk>> {
        let ssid = self.near.get(which).map(|n| n.ssid.clone()).ok_or(Fault::Odd("wybór sieci".into()))?;
        let net = match self.vault.get(&ssid) {
            Some(k) => k,
            None => crate::Network { ssid, password: desk.password()? },
        };
        desk.phase(Phase::Wifi);
        let old = self.wifi.take();
        let wifi = Arc::new(crate::wifi::Wifi::to(net.clone(), None, crate::ptpip::PORT, desk.stop.clone())?.or_before(old.as_deref()));
        self.wifi = Some(wifi.clone());
        let n = Nikon::open(wifi.dial(), self.own.clone(), desk.stop.clone(), desk.log.clone()).map_err(|e| match e {
            Fault::Lost(_) => {
                self.vault.doubt();
                Fault::Needs("Nie udało się wejść do sieci aparatu. Sprawdź hasło na jego ekranie i spróbuj jeszcze raz.".into())
            }
            e => e,
        })?;
        (desk.log)(&format!("łącze: {}", wifi.radio()));
        if let Err(e) = self.vault.keep(net) {
            (desk.log)(&format!("hasło nie zostało zapamiętane: {e}"));
        }
        Ok(Box::new(n))
    }
    fn back(&mut self, secs: u64) -> bool {
        self.wifi.take().is_none_or(|w| w.back(secs) || !w.can_return())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exif::sample::{jpg, nef};
    use crate::fetch::{Saved, save};
    use crate::import::{Import, Run, Step, Task, View};
    use crate::ptpip::{packet, send};
    use crate::session::{u16_at, u32_at, words};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    const ONE: u32 = 0x1_0001;
    const TWO: u32 = 0x2_0001;

    /// Atrapa Z5II: karta z JPG i karta z NEF, kopią JPG, filmem i folderem. Numery plików jak w prawdziwym aparacie.
    struct Card {
        files: Vec<(u32, u32, &'static str, Vec<u8>)>,
        /// Jak po sparowaniu z komputerem: bez opisów, miniatur i zwykłego czytania.
        locked: bool,
        /// Przy tym kawałku z kolei zrywa połączenie.
        cut: AtomicUsize,
        delay: u64,
        ops: Mutex<Vec<u16>>,
    }
    fn card(locked: bool) -> Card {
        let (a, b) = ("2026:12:30 20:00:18", "2026:12:30 20:00:19");
        let mut whole = nef(b);
        whole.resize(5_000_000, 3);
        let files = vec![
            (0x1019_0000, ONE, "100NZ5_2", vec![]),
            (0x2a19_0018, ONE, "NIK_0024.JPG", jpg(a, 6, 1)),
            (0x2a19_0017, ONE, "NIK_0023.JPG", jpg("2026:12:30 16:51:29", 1, 1)),
            // ten sam numer po przekręceniu licznika to inne zdjęcie
            (0x2a18_c018, ONE, "NIK_0024.JPG", jpg("2025:01:02 10:00:00", 1, 1)),
            (0x0919_0018, TWO, "NIK_0024.NEF", whole),
            (0x2919_0017, TWO, "NIK_0023.JPG", jpg("2026:12:30 16:51:30", 1, 1)),
            (0x5919_000b, TWO, "DSC_0011.MOV", b"\0\0\0\x18ftypqt  film".to_vec()),
        ];
        Card { files, locked, cut: AtomicUsize::new(0), delay: 0, ops: Mutex::default() }
    }
    fn info(card: u32, name: &str, data: &[u8]) -> Vec<u8> {
        let text = |s: &str| [&[s.len() as u8 + 1][..], &s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat();
        let mut b = [&words(&[card])[..], &(if data.is_empty() { 0x3001u16 } else { 0x3801 }).to_le_bytes(), &[0; 46]].concat();
        b[8..12].copy_from_slice(&(data.len() as u32).to_le_bytes());
        let time = crate::exif::Far::new(data.len() as u64, &mut |at, len| Ok(data[at as usize..(at + u64::from(len)) as usize].to_vec())).exif().unwrap();
        [b, text(name), text(&time.taken.unwrap_or("20260101T000000".into()))].concat()
    }
    fn about(maker: &str) -> Vec<u8> {
        let text = |s: &str| [&[s.len() as u8 + 1][..], &s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat();
        [vec![0; 8], text("x"), vec![0; 2 + 5 * 4], text(maker), text("Z5_2"), text("V1.20"), text("tajny")].concat()
    }
    /// Jedna rozmowa, aż do rozłączenia.
    fn serve(c: &mut TcpStream, card: &Card) -> Option<()> {
        let (stop, wait) = (AtomicBool::new(false), Duration::from_secs(20));
        loop {
            let (_, b) = packet(c, &stop, wait).ok()?;
            let (op, tid) = (u16_at(&b, 4)?, u32_at(&b, 6)?);
            let arg = |n: usize| u32_at(&b, 10 + n * 4).unwrap_or(0);
            card.ops.lock().unwrap().push(op);
            let file = card.files.iter().find(|f| f.0 == arg(0));
            let cut = |from: u64, len: u32| {
                let d = &file?.3;
                let from = (from as usize).min(d.len());
                Some(d[from..(from + len as usize).min(d.len())].to_vec())
            };
            let data = match op {
                0x1002 | 0x1003 => Some(vec![]),
                0x1001 => Some(about("Nikon Corporation")),
                0x1004 => Some(words(&[3, ONE, TWO, 0x3_0001])),
                0x1007 if arg(0) == 0x3_0001 => None,
                0x1007 => {
                    let l: Vec<u32> = card.files.iter().filter(|f| f.1 == arg(0)).map(|f| f.0).collect();
                    Some(words(&[&[l.len() as u32][..], &l].concat()))
                }
                0x1008 if !card.locked => file.map(|f| info(f.1, f.2, &f.3)),
                0x101b if !card.locked => cut(arg(1).into(), arg(2)),
                0x9421 => file.map(|f| (f.3.len() as u64).to_le_bytes().to_vec()),
                0x9431 => cut(u64::from(arg(1)) | u64::from(arg(2)) << 32, arg(3)),
                _ => None,
            };
            if matches!(op, 0x101b | 0x9431) && data.as_ref().is_some_and(|d| d.len() > 100_000) {
                std::thread::sleep(Duration::from_millis(card.delay));
                if card.cut.load(SeqCst) > 0 && card.cut.fetch_sub(1, SeqCst) == 1 {
                    return None;
                }
            }
            if let Some(d) = data.as_ref().filter(|d| !d.is_empty()) {
                send(c, 9, &words(&[tid, d.len() as u32, 0])).ok()?;
                send(c, 12, &[&words(&[tid])[..], d].concat()).ok()?;
            }
            send(c, 7, &[&(if data.is_some() { 0x2001u16 } else { DENIED }).to_le_bytes()[..], &words(&[tid])].concat()).ok()?;
        }
    }
    fn camera(card: Card) -> (Arc<Card>, SocketAddr) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, card) = (server.local_addr().unwrap(), Arc::new(card));
        let own = card.clone();
        std::thread::spawn(move || {
            loop {
                let (stop, wait) = (AtomicBool::new(false), Duration::from_secs(5));
                let mut c = server.accept().unwrap().0;
                packet(&mut c, &stop, wait).unwrap();
                send(&mut c, 2, &words(&[7, 0, 0, 0, 0, 0, 0])).unwrap();
                let mut e = server.accept().unwrap().0;
                packet(&mut e, &stop, wait).unwrap();
                send(&mut e, 4, &[]).unwrap();
                serve(&mut c, &own);
            }
        });
        (card, at)
    }
    fn dial(at: SocketAddr) -> Dial {
        Box::new(move || {
            let c = TcpStream::connect(at)?;
            c.set_read_timeout(Some(Duration::from_millis(500)))?;
            Ok(Box::new(c))
        })
    }
    fn own() -> Own {
        Own { guid: *b"komputer-testowy", prefix: "NIK".into(), polish: |b, turn| Some([b, &[turn as u8]].concat()) }
    }
    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("photoselector-nikon-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn both_ways_of_talking_give_the_same_photos() {
        for locked in [false, true] {
            let (card, at) = camera(card(locked));
            let mut n = Nikon::open(dial(at), own(), Arc::default(), Arc::new(|_| {})).unwrap();
            assert_eq!(n.name().unwrap(), "Nikon Z5II");
            let list = n.list().unwrap();
            assert_eq!(list.len(), 7);
            let mut photos: Vec<Photo> = vec![];
            for h in list {
                photos.extend(n.photo(h).unwrap());
            }
            // film, folder i kopia z drugiej karty odpadły, a RAW z drugiej karty trafił do swojego JPG
            let seen: Vec<_> = photos.iter().map(|p| (p.handle, &*p.name, p.taken.as_deref().unwrap(), p.raw, p.raw_name.as_deref())).collect();
            assert_eq!(
                seen,
                [
                    (0x2a19_0018, "NIK_0024.JPG", "20261230T200018", None, None),
                    (0x2a19_0018, "NIK_0024.JPG", "20261230T200018", Some(0x0919_0018), Some("NIK_0024.NEF")),
                    (0x2a19_0017, "NIK_0023.JPG", "20261230T165129", None, None),
                    (0x2a18_c018, "NIK_0024.JPG", "20250102T100000", None, None),
                ],
                "{locked}"
            );
            // większy podgląd zza zdjęcia, z obrotem
            let small = n.small(0x2a19_0018).unwrap().unwrap();
            assert_eq!((small[2], small.len(), small[50]), (2, 51, 6));
            assert_eq!(n.small(0x5919_000b).unwrap(), None);

            // zerwane połączenie w środku pliku
            let dir = folder(if locked { "dom" } else { "wifi" });
            card.cut.store(2, SeqCst);
            let saved = save(&mut n, 0x0919_0018, Some("NIK_0024.NEF"), &dir, &mut |_, _| {}).unwrap();
            assert_eq!((saved, n.again()), (Saved::New(dir.join("NIK_0024.NEF"), 5_000_000), 1));
            assert!(std::fs::read(dir.join("NIK_0024.NEF")).unwrap() == card.files[4].3);
            assert!(matches!(save(&mut n, 0x0919_0018, Some("DSC_0024.NEF"), &dir, &mut |_, _| {}), Err(Fault::Needs(_))));
            n.beat().unwrap();
            Box::new(n).end();
            // aparat dostał wyłącznie polecenia, które czytają
            let ops = card.ops.lock().unwrap();
            assert!(ops.iter().all(|o| [0x1001, 0x1002, 0x1003, 0x1004, 0x1007, 0x1008, 0x100a, 0x101b, 0x9421, 0x9431].contains(o)), "{ops:x?}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// Sieć aparatu bez Wi-Fi: wybór z listy, hasło, a potem zwykłe połączenie na tym komputerze.
    struct Wire(SocketAddr, usize);
    impl Air for Wire {
        fn networks(&self) -> bool {
            true
        }
        fn find(&mut self, _: &AtomicBool) -> Result<Vec<String>> {
            self.1 += 1;
            Ok(if self.1 == 1 { vec![] } else { vec!["Z5_2".into(), "Dom".into()] })
        }
        fn open(&mut self, which: usize, desk: &Desk) -> Result<Box<dyn Talk>> {
            assert_eq!((which, desk.password()?), (0, "tajnehaslo".into()));
            desk.code("1652")?;
            Ok(Box::new(Nikon::open(dial(self.0), own(), desk.stop.clone(), desk.log.clone())?))
        }
        fn back(&mut self, _: u64) -> bool {
            true
        }
    }
    fn until(i: &Import, f: impl Fn(&View) -> bool) -> View {
        let start = Instant::now();
        loop {
            let v = i.view(0, 0, vec![], true);
            if f(&v) {
                return v;
            }
            assert!(start.elapsed().as_secs() < 20, "{:?} {:?}", v.phase, v.error);
            sleep(Duration::from_millis(3));
        }
    }

    #[test]
    fn a_network_and_a_password_lead_to_the_photos() {
        let mut slow = card(true);
        slow.delay = 60;
        let (card, at) = camera(slow);
        let (i, log) = (Arc::new(Import::default()), Arc::new(Mutex::new(String::new())));
        let write = log.clone();
        i.connect(move || Wire(at, 0), move |t| write.lock().unwrap().push_str(t), || {}).unwrap();
        // pusta lista to nie błąd, bo można szukać jeszcze raz
        assert!(until(&i, |v| v.phase == Phase::Network).cams.is_empty());
        i.choose(None);
        assert_eq!(until(&i, |v| v.phase == Phase::Network && !v.cams.is_empty()).cams, ["Z5_2", "Dom"]);
        i.answer("za wcześnie".into());
        i.choose(Some(0));
        until(&i, |v| v.phase == Phase::Password);
        i.answer("tajnehaslo".into());
        assert_eq!(until(&i, |v| v.phase == Phase::Pair).code.as_deref(), Some("1652"));
        // bez zgody użytkownika aparat nie dostaje żadnego polecenia
        sleep(Duration::from_millis(150));
        assert!(i.view(0, 0, vec![], true).phase == Phase::Pair && card.ops.lock().unwrap().is_empty());
        i.answer(String::new());
        let v = until(&i, |v| v.phase == Phase::On && v.seen == v.total);
        assert_eq!((v.name.as_str(), v.code, v.photos.len(), v.total), ("Nikon Z5II", None, 4, 7));

        let dir = folder("kolejka");
        let p = i.photos(&[0x2a19_0018]).remove(0);
        let raw = Task { handle: p.raw.unwrap(), photo: p.handle, name: p.raw_name.unwrap(), raw: true, dir: dir.clone() };
        i.start(vec![Task { handle: p.handle, photo: p.handle, name: p.name, raw: false, dir: dir.clone() }, raw]).unwrap();
        // przerwanie w środku RAW i dokończenie bez nowego łączenia
        until(&i, |v| v.queue.as_ref().is_some_and(|q| q.done == [1, 0] && q.now.0 > 0));
        i.halt();
        sleep(Duration::from_millis(200));
        let v = i.view(0, 0, vec![], true);
        assert_eq!((v.phase, v.queue.unwrap().run), (Phase::On, Run::Halted));
        assert!(i.resume().unwrap());
        let q = until(&i, |v| v.phase == Phase::Off).queue.unwrap();
        assert_eq!((q.run, q.done, q.tape[1].3), (Run::Done, [1, 1], Step::Done));
        assert!(std::fs::read(dir.join("NIK_0024.NEF")).unwrap() == card.files[4].3);
        assert_eq!(card.ops.lock().unwrap().iter().filter(|o| **o == 0x1002).count(), 1);
        let log = log.lock().unwrap();
        assert!(!log.contains("tajnehaslo") && !log.contains("Dom") && !log.contains("127.0.0.1"), "{log}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn times_are_compared_across_midnight() {
        let s = |t| secs(t).unwrap();
        assert_eq!(s("20270101T000001") - s("20261231T235959"), 2);
        assert_eq!(s("20280301T000000") - s("20280228T000000"), 2 * 86400);
        assert_eq!((secs("20261"), secs("2026żółw")), (None, None));
    }
    #[test]
    fn names_follow_the_settings_of_the_camera() {
        assert_eq!((name("NIK", 0x2a19_0018, false, false), name("DSC", 0x0919_270f, true, true)), ("NIK_0024.JPG".into(), "_DSC9999.NEF".into()));
        assert_eq!((prefix(" nik "), prefix("NI"), prefix("ŻAB"), prefix("a/b")), (Some("NIK".into()), None, None, None));
        let d = |model: &str| title(&Device { model: model.into(), ..Default::default() });
        assert_eq!((d("Z5_2"), d("Z 8"), d("NIKON D780")), ("Nikon Z5II".into(), "Nikon Z 8".into(), "NIKON D780".into()));
    }
}
