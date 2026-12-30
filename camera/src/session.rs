//! Rozmowa z aparatem po TCP: otwarcie sesji, lista plików, miniatury i pobieranie kawałkami.
use crate::talk::{Photo, Talk};
use crate::{CLIENT, Fault, Result};
use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub trait Link: Read + Write + Send {}
impl<T: Read + Write + Send> Link for T {}
/// Otwiera nowe połączenie. Wołane także po zerwaniu, więc samo dba o powrót do sieci aparatu.
/// Błąd `NotConnected` znaczy, że tej sieci już nie ma.
pub type Dial = Box<dyn Fn() -> io::Result<Box<dyn Link>> + Send>;
/// Przebieg rozmowy do raportu: numery operacji, rozmiary i czasy, bez danych.
pub type Log = Box<dyn Fn(&str) + Send>;

/// Kawałek, o jaki prosimy, gdy aparat nie podaje własnego rozmiaru.
pub const STEP: u64 = 1 << 20;
/// Przerwy przed kolejnymi próbami wznowienia, w sekundach.
const PAUSES: [u64; 5] = [0, 1, 2, 4, 8];
const CONSENT: Duration = Duration::from_secs(90);

const OPEN: u16 = 0x1002;
const CLOSE: u16 = 0x1003;
const HANDLES: u16 = 0x1007;
const INFO: u16 = 0x1008;
const THUMB: u16 = 0x100a;
const GET: u16 = 0x1015;
const SET: u16 = 0x1016;
const PART: u16 = 0x101b;
const FILTER: u16 = 0x9051;
const DATES: u16 = 0x9053;
const OK: u16 = 0x2001;

const EVENTS: u32 = 0xd212;
const ACCESS: u16 = 0xdf00;
const CLIENT_STATE: u32 = 0xdf01;
/// 2: oryginały zamiast pomniejszonych.
const ORIGINALS: u32 = 0xd226;
/// 1: w opisie pliku jest prawdziwy rozmiar.
const REAL_SIZE: u32 = 0xd227;
const VIEW_VERSION: u32 = 0xdf28;
/// Największy kawałek pliku. Aparat wczytuje plik takimi porcjami i prośba nie może przechodzić przez ich granicę.
const PORTION: u32 = 0xd235;
const COUNT: u32 = 0xd620;
const LIST: u32 = 0xd621;
/// Filtr rodzaju pliku z RAW. Bez niego aparat pokazuje z pary tylko JPG.
const WITH_RAW: [u8; 12] = [1, 0, 0, 0, 8, 0, 0, 0, 0x04, 0xd6, 16, 0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jpg,
    Raw,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub handle: u32,
    pub name: String,
    pub kind: Kind,
    /// Dokładny tylko w trybie pobierania.
    pub size: u64,
    /// „20261218T173000”, czas z aparatu.
    pub taken: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Hello,
    /// Aparat może pytać o zgodę przyciskiem MENU/OK.
    Consent,
    Listing,
}

pub struct Session {
    dial: Dial,
    link: Option<Box<dyn Link>>,
    stop: Arc<AtomicBool>,
    log: Log,
    tid: u32,
    /// Ostatnie dwie operacje, z najnowszą na końcu.
    last: [(u16, u32); 2],
    /// Nieobowiązkowe kroki, po których aparat zrywał rozmowę.
    avoid: Vec<(u16, u32)>,
    /// Wybrany tryb. Po zerwaniu aparat go zapomina, więc `reconnect` ustawia go od nowa.
    transfer: bool,
    /// Porcja, jaką aparat wczytuje naraz.
    portion: u64,
    /// Największy kawałek, o jaki prosimy.
    pub step: u64,
    /// Czy lista ma obejmować RAW.
    raw: bool,
    /// Pliki na karcie, od najnowszego, bez RAW z pary.
    pub handles: Vec<u32>,
    /// Ile razy wznowiono połączenie.
    pub reconnects: usize,
    /// Numery RAW i to, po której stronie numeru JPG leżą.
    pairs: (HashSet<u32>, Option<i32>),
}

pub(crate) fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
pub(crate) fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
pub(crate) fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
pub(crate) fn lost(e: io::Error) -> Fault {
    Fault::Lost(match e.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "aparat przestał odpowiadać".into(),
        io::ErrorKind::UnexpectedEof => "aparat zamknął połączenie".into(),
        _ => e.to_string(),
    })
}

/// Napis PTP: liczba znaków z zerem na końcu, potem UTF-16. Zwraca też, gdzie się kończy.
pub(crate) fn text(b: &[u8], at: usize) -> Option<(String, usize)> {
    let n = *b.get(at)? as usize;
    let end = at + 1 + n * 2;
    let units: Vec<u16> = b.get(at + 1..end)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some((String::from_utf16(&units).ok()?, end))
}

/// Nazwa z karty trafia do ścieżki na dysku, więc przepuszczamy tylko zwykłe nazwy plików.
fn safe(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    parts.len() == 2 && name.len() <= 64 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

/// Opis pliku (ObjectInfo). `None`, gdy to folder albo coś bez zwykłej nazwy.
pub(crate) fn item(handle: u32, b: &[u8]) -> Option<Item> {
    let (name, at) = text(b, 52)?;
    if !safe(&name) {
        return None;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let taken = text(b, at).map(|t| t.0).filter(|t| t.len() >= 15 && t.as_bytes()[8] == b'T');
    Some(Item {
        handle,
        kind: match ext.as_str() {
            "jpg" | "jpeg" => Kind::Jpg,
            "raf" | "nef" => Kind::Raw,
            _ => Kind::Other,
        },
        name,
        size: u32_at(b, 8)? as u64,
        taken,
    })
}

/// Liczba i tyle samo identyfikatorów.
pub(crate) fn list(b: &[u8]) -> Result<Vec<u32>> {
    if b.is_empty() {
        return Ok(vec![]);
    }
    let n = u32_at(b, 0).unwrap_or(u32::MAX) as usize;
    if n > 200_000 || b.len() < 4 + n * 4 {
        return Err(Fault::Odd("lista plików".into()));
    }
    let mut all: Vec<u32> = (0..n).filter_map(|i| u32_at(b, 4 + i * 4)).filter(|h| *h != 0 && *h != u32::MAX).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    all.dedup();
    Ok(all)
}

impl Session {
    pub fn open(dial: Dial, stop: Arc<AtomicBool>, log: Log, stage: &dyn Fn(Stage)) -> Result<Self> {
        let mut s = Self {
            dial,
            link: None,
            stop,
            log,
            tid: 0,
            last: [(0, 0); 2],
            avoid: vec![],
            transfer: false,
            portion: STEP,
            step: STEP,
            raw: false,
            handles: vec![],
            reconnects: 0,
            pairs: Default::default(),
        };
        let mut broke = None;
        for tries in 1.. {
            match s.begin(stage) {
                Ok(()) => break,
                Err(e @ (Fault::Lost(_) | Fault::Odd(_))) => {
                    s.link = None;
                    (s.log)(&format!("otwieranie sesji, próba {tries}: {e}"));
                    if tries == 6 {
                        return Err(e);
                    }
                    // jeden raz to przypadek; dwa razy w tym samym miejscu to krok, którego aparat nie znosi
                    if broke.replace(s.last[1]) == Some(s.last[1]) {
                        s.avoid.extend(s.last);
                    }
                    for _ in 0..10 {
                        s.check()?;
                        sleep(Duration::from_millis(100));
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Ok(s)
    }
    fn begin(&mut self, stage: &dyn Fn(Stage)) -> Result<()> {
        stage(Stage::Hello);
        self.connect()?;
        stage(Stage::Consent);
        self.consent()?;
        stage(Stage::Listing);
        self.gallery()
    }

    fn check(&self) -> Result<()> {
        if self.stop.load(Ordering::SeqCst) { Err(Fault::Stopped) } else { Ok(()) }
    }

    fn packet(&mut self) -> Result<Vec<u8>> {
        let link = self.link.as_mut().ok_or(Fault::Lost("brak połączenia".into()))?;
        let mut head = [0; 4];
        link.read_exact(&mut head).map_err(lost)?;
        let n = u32::from_le_bytes(head) as usize;
        if !(8..=self.step as usize + 65_536).contains(&n) {
            return Err(Fault::Odd(format!("pakiet o długości {n}")));
        }
        let mut rest = vec![0; n - 4];
        link.read_exact(&mut rest).map_err(lost)?;
        Ok(rest)
    }

    /// Jedna operacja. Po błędzie połączenia albo protokołu trzeba łączyć się od nowa, więc je zamykamy.
    fn command(&mut self, op: u16, args: &[u32], out: Option<&[u8]>) -> Result<Vec<u8>> {
        let (what, start) = ((op, args.first().copied().unwrap_or(0)), Instant::now());
        self.last = [self.last[1], what];
        let r = self.exchange(op, args, out);
        // przy setkach zdjęć wystarczą same kłopoty
        if r.is_err() || !matches!(op, INFO | THUMB | PART) {
            let end = match &r {
                Ok(d) => format!("{} B", d.len()),
                Err(e) => e.to_string(),
            };
            (self.log)(&format!("{op:04x} {:x}: {end}, {} ms", what.1, start.elapsed().as_millis()));
        }
        if matches!(r, Err(Fault::Lost(_) | Fault::Odd(_))) {
            self.link = None;
        }
        r
    }
    fn exchange(&mut self, op: u16, args: &[u32], out: Option<&[u8]>) -> Result<Vec<u8>> {
        self.tid += 1;
        let tid = self.tid;
        let block = |kind: u32, body: &[u8]| [&words(&[12 + body.len() as u32, kind | (op as u32) << 16, tid])[..], body].concat();
        let mut request = block(1, &words(args));
        if let Some(out) = out {
            request.extend(block(2, out));
        }
        let link = self.link.as_mut().ok_or(Fault::Lost("brak połączenia".into()))?;
        link.write_all(&request).and_then(|_| link.flush()).map_err(lost)?;
        let mut data: Option<Vec<u8>> = None;
        loop {
            let mut p = self.packet()?;
            let (kind, code, id) = (u16_at(&p, 0), u16_at(&p, 2).unwrap_or(0), u32_at(&p, 4));
            if id != Some(tid) {
                return Err(Fault::Odd("inny numer operacji".into()));
            }
            match kind {
                Some(3) if code == OK => return Ok(data.unwrap_or_default()),
                Some(3) => return Err(Fault::Refused(op, code)),
                Some(2) if code == op && data.is_none() => {
                    p.drain(..8);
                    data = Some(p);
                }
                _ => return Err(Fault::Odd("nieznany rodzaj pakietu".into())),
            }
        }
    }
    /// Odmowa aparatu to `None`, a nie błąd. Dla kroków, których część aparatów nie zna.
    fn maybe(&mut self, op: u16, args: &[u32], out: Option<&[u8]>) -> Result<Option<Vec<u8>>> {
        if self.avoid.contains(&(op, args.first().copied().unwrap_or(0))) {
            return Ok(None);
        }
        match self.command(op, args, out) {
            Ok(d) => Ok(Some(d)),
            Err(Fault::Refused(..)) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn set(&mut self, what: u32, value: u16) -> Result<()> {
        self.command(SET, &[what], Some(&value.to_le_bytes())).map(|_| ())
    }

    fn connect(&mut self) -> Result<()> {
        self.link = Some((self.dial)().map_err(|e| if e.kind() == io::ErrorKind::NotConnected { Fault::Gone } else { lost(e) })?);
        let mut hello = words(&[82, 1, 0x8f53_e4f2, 0x5d48_a5ad, 0x0b7f_b287, 0xd0de_d5d3, 0]);
        hello.extend(CLIENT.encode_utf16().flat_map(u16::to_le_bytes));
        hello.resize(82, 0);
        // pierwszą prośbę aparat potrafi odrzucić, choć na drugą odpowiada
        for _ in 0..3 {
            let link = self.link.as_mut().ok_or(Fault::Lost("brak połączenia".into()))?;
            link.write_all(&hello).and_then(|_| link.flush()).map_err(lost)?;
            match u32_at(&self.packet()?, 0) {
                Some(2) => {
                    // bez tej chwili aparat nie odpowiada na otwarcie sesji
                    sleep(Duration::from_millis(100));
                    self.tid = 0;
                    return self.command(OPEN, &[1], None).map(|_| ());
                }
                Some(5) => sleep(Duration::from_millis(200)),
                _ => return Err(Fault::Odd("powitanie".into())),
            }
        }
        self.link = None;
        Err(Fault::Needs("Aparat odrzucił połączenie. Wyłącz go, włącz ponownie i spróbuj jeszcze raz.".into()))
    }

    fn consent(&mut self) -> Result<()> {
        let start = Instant::now();
        loop {
            self.check()?;
            let e = self.command(GET, &[EVENTS], None)?;
            let n = u16_at(&e, 0).unwrap_or(0) as usize;
            if (0..n).any(|i| u16_at(&e, 2 + i * 6) == Some(ACCESS) && u32_at(&e, 4 + i * 6).is_some_and(|v| v != 0)) {
                return Ok(());
            }
            if start.elapsed() > CONSENT {
                return Err(Fault::Needs("Aparat czeka na zgodę. Naciśnij na nim MENU/OK i spróbuj jeszcze raz.".into()));
            }
            sleep(Duration::from_millis(400));
        }
    }

    fn gallery(&mut self) -> Result<()> {
        for code in [0xdf22, 0xdf25, 0xdf21, 0xdf24] {
            self.maybe(GET, &[code], None)?;
        }
        self.set(CLIENT_STATE, 20)?;
        if let Some(v) = self.maybe(GET, &[VIEW_VERSION], None)?.filter(|v| !v.is_empty()) {
            self.maybe(SET, &[VIEW_VERSION], Some(&v))?;
        }
        for what in [ORIGINALS, REAL_SIZE] {
            self.maybe(SET, &[what], Some(&[0, 0]))?;
        }
        for (op, args) in [(0x9054, &[0x1000_0001][..]), (0x9055, &[0x1000_0001]), (0x9050, &[])] {
            self.maybe(op, args, None)?;
        }
        self.maybe(GET, &[0xd22b], None)?;
        if let Some(p) = self.maybe(GET, &[PORTION], None)?.and_then(|d| u32_at(&d, 0)).filter(|p| (1 << 20..=64 << 20).contains(p)) {
            (self.portion, self.step) = (p as u64, p as u64);
        }
        self.listed()?;
        Ok(())
    }
    fn listed(&mut self) -> Result<()> {
        self.maybe(DATES, &[0, 30_000], None)?;
        self.maybe(GET, &[COUNT], None)?;
        let all = match self.maybe(GET, &[LIST], None)? {
            Some(d) if d.len() > 4 => d,
            _ => self.command(HANDLES, &[u32::MAX, 0, 0], None)?,
        };
        self.handles = list(&all)?;
        Ok(())
    }

    /// Numery RAW, od najnowszego. Aparat podaje je dopiero z filtrem, który zostaje do końca sesji.
    pub fn raws(&mut self) -> Result<Vec<u32>> {
        let jpgs = self.handles.clone();
        self.raw = self.maybe(FILTER, &[], Some(&WITH_RAW))?.is_some();
        if !self.raw {
            return Ok(vec![]);
        }
        let done = self.listed();
        let all = std::mem::replace(&mut self.handles, jpgs);
        done.map(|_| all.into_iter().filter(|h| self.handles.binary_search_by(|x| h.cmp(x)).is_err()).collect())
    }

    /// Tryb pobierania: oryginały i prawdziwe rozmiary. Poza nim aparat oddaje szybkie miniatury.
    pub fn transfer(&mut self, on: bool) -> Result<()> {
        if self.transfer == on {
            return Ok(());
        }
        self.transfer = on;
        self.steady(|s| s.mode()).inspect_err(|_| self.transfer = !on)
    }
    fn mode(&mut self) -> Result<()> {
        self.set(ORIGINALS, if self.transfer { 2 } else { 0 })?;
        self.set(REAL_SIZE, self.transfer as u16)
    }

    /// Powrót po zerwaniu, bez ponownego czytania listy.
    fn reconnect(&mut self) -> Result<()> {
        self.connect()?;
        self.set(CLIENT_STATE, 20)?;
        if self.raw {
            self.maybe(FILTER, &[], Some(&WITH_RAW))?;
        }
        self.mode()?;
        self.reconnects += 1;
        Ok(())
    }

    /// Wykonuje jeden krok, a po zerwaniu łączy się od nowa i powtarza go, coraz rzadziej.
    fn steady<T>(&mut self, mut f: impl FnMut(&mut Self) -> Result<T>) -> Result<T> {
        let mut last = Fault::Lost("brak połączenia".into());
        for pause in [None].into_iter().chain(PAUSES.map(Some)) {
            self.check()?;
            if let Some(pause) = pause {
                for _ in 0..pause * 10 {
                    self.check()?;
                    sleep(Duration::from_millis(100));
                }
            }
            if self.link.is_none()
                && let Err(e) = self.reconnect()
            {
                self.link = None;
                last = e;
                continue;
            }
            match f(self) {
                Err(e @ (Fault::Lost(_) | Fault::Odd(_))) => last = e,
                done => return done,
            }
        }
        Err(last)
    }

    /// Opis pliku. `None`, gdy to nie jest zwykły plik albo zniknął z karty.
    pub fn info(&mut self, handle: u32) -> Result<Option<Item>> {
        self.steady(|s| s.maybe(INFO, &[handle], None)).map(|d| d.and_then(|d| item(handle, &d)))
    }
    /// Miniatura JPG. Aparat oddaje ją tylko dla pliku, o którego opis właśnie zapytano.
    pub fn thumb(&mut self, handle: u32) -> Result<Option<Vec<u8>>> {
        self.steady(|s| {
            s.maybe(INFO, &[handle], None)?;
            s.maybe(THUMB, &[handle], None)
        })
        .map(|d| d.filter(|d| d.starts_with(&[0xff, 0xd8])))
    }
    /// Bez tego aparat po chwili bezczynności kończy sesję.
    pub fn keep_alive(&mut self) -> Result<()> {
        self.steady(|s| s.command(GET, &[EVENTS], None)).map(|_| ())
    }

    /// Najbliższe wcześniejsze miejsce, od którego można wznowić pobieranie.
    pub fn resume_at(&self, at: u64) -> u64 {
        let inside = at % self.portion;
        at - inside + inside / self.step * self.step
    }
    /// Pobiera plik od miejsca `from`, wziętego z `resume_at`. `write` dostaje kolejne kawałki.
    pub fn download(&mut self, item: &Item, from: u64, write: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> Result<()> {
        let (h, mut at, mut stuck) = (item.handle, from, 0);
        let mut ready = (from == 0).then_some(self.reconnects);
        while at < item.size {
            let ask = (item.size - at).min(self.step).min(self.portion - at % self.portion);
            let block = self.steady(|s| {
                // od środka pliku aparat czyta dopiero, gdy przeczyta jego początek
                if ready != Some(s.reconnects) {
                    s.maybe(INFO, &[h], None)?;
                    if at > 0 {
                        s.command(PART, &[h, 0, 4096.min(item.size) as u32], None)?;
                    }
                    ready = Some(s.reconnects);
                }
                s.command(PART, &[h, at as u32, ask as u32], None)
            })?;
            let n = block.len() as u64;
            if n > ask {
                return Err(Fault::Odd("za duży kawałek pliku".into()));
            }
            if n < ask {
                (self.log)(&format!("krótki kawałek {h:x}: od {at}, prośba {ask}, przyszło {n}"));
                stuck += 1;
                if stuck > 8 {
                    return Err(Fault::Odd("puste kawałki pliku".into()));
                }
            }
            if n == 0 {
                ready = None;
                // co drugi raz od nowa, bo sama powtórka może nie wystarczyć
                if stuck % 2 == 0 {
                    self.link = None;
                }
                sleep(Duration::from_millis(200));
                continue;
            }
            write(&block).map_err(|e| Fault::Disk(e.to_string()))?;
            at += n;
        }
        Ok(())
    }

    /// Czy ostatnia operacja zostawiła działające połączenie.
    pub fn alive(&self) -> bool {
        self.link.is_some()
    }

    /// Kończy sesję po dobroci. Błędy nie mają już znaczenia.
    pub fn close(mut self) {
        if self.link.is_some() {
            self.transfer = false;
            let _ = self.mode();
            if self.raw {
                let _ = self.command(FILTER, &[], Some(&[0; 4]));
            }
            let _ = self.command(CLOSE, &[], None);
            if let Some(l) = &mut self.link {
                let _ = l.write_all(&words(&[8, u32::MAX]));
            }
        }
    }
}

/// Po której stronie numeru JPG leży numer jego RAW. W X-S20 to o jeden mniej.
fn raw_side(s: &mut Session, raws: &HashSet<u32>) -> Result<Option<i32>> {
    for h in s.handles.iter().copied().take(40).collect::<Vec<_>>() {
        for side in [-1, 1] {
            let r = h.wrapping_add_signed(side);
            if raws.contains(&r)
                && let (Some(a), Some(b)) = (s.info(h)?, s.info(r)?)
                && b.kind == Kind::Raw
                && stem(&a.name).eq_ignore_ascii_case(&stem(&b.name))
            {
                return Ok(Some(side));
            }
        }
    }
    Ok(None)
}
fn stem(name: &str) -> String {
    Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

impl Talk for Session {
    fn list(&mut self) -> Result<Vec<u32>> {
        // mniejsze kawałki idą tak samo szybko, a postęp jest płynny i przerwać można od razu
        self.step = self.step.min(STEP);
        let raws: HashSet<u32> = self.raws()?.into_iter().collect();
        let side = raw_side(self, &raws)?;
        (self.log)(&format!("JPG na karcie: {}, RAW: {}, numer RAW względem JPG: {side:?}", self.handles.len(), raws.len()));
        self.pairs = (raws, side);
        Ok(self.handles.clone())
    }
    fn photo(&mut self, handle: u32) -> Result<Option<Photo>> {
        let (raws, side) = &self.pairs;
        let raw = side.map(|d| handle.wrapping_add_signed(d)).filter(|r| raws.contains(r));
        Ok(self.info(handle)?.filter(|x| x.kind == Kind::Jpg).map(|x| Photo {
            handle,
            raw_name: raw.map(|_| stem(&x.name) + ".RAF"),
            name: x.name,
            taken: x.taken,
            raw,
        }))
    }
    fn small(&mut self, handle: u32) -> Result<Option<Vec<u8>>> {
        self.transfer(false)?;
        self.thumb(handle)
    }
    fn beat(&mut self) -> Result<()> {
        self.keep_alive()
    }
    fn ready(&mut self) -> Result<()> {
        self.transfer(true)
    }
    fn item(&mut self, handle: u32) -> Result<Option<Item>> {
        self.info(handle)
    }
    fn resume_at(&self, at: u64) -> u64 {
        self.resume_at(at)
    }
    fn fetch(&mut self, item: &Item, from: u64, write: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> Result<()> {
        self.download(item, from, write)
    }
    fn alive(&self) -> bool {
        self.alive()
    }
    fn again(&self) -> usize {
        self.reconnects
    }
    fn end(self: Box<Self>) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_reach_the_disk() {
        assert!(safe("DSCF1234.JPG") && safe("_DSF0001.RAF"));
        for bad in ["..", "a.b.jpg", "x/y.jpg", "c:x.jpg", "", ".jpg", "a", "zdjęcie.jpg", "..\\a.jpg"] {
            assert!(!safe(bad), "{bad}");
        }
    }
    #[test]
    fn broken_lists_are_refused() {
        assert_eq!(list(&words(&[3, 5, 9, 7])).unwrap(), [9, 7, 5]);
        assert!(list(&words(&[3, 5])).is_err());
        assert!(list(&words(&[u32::MAX])).is_err());
        assert_eq!(list(&[]).unwrap(), Vec::<u32>::new());
    }
}
