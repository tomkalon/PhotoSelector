//! Skrzynka na zdjęcia z telefonów: dokąd idą, które już doszły i co pokazać w oknie programu.
//! Telefon najpierw podaje listę, a potem wysyła tylko to, czego na komputerze jeszcze nie ma.
use crate::server::{self, Answer, Door, Request, Server, Stop, receive, safe_name};
use crate::{day, net, peek, qr};
use photoselector_core::{lock, meta, transfer};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Największe zdjęcie i najdłuższa lista, jakie przyjmujemy.
const LARGEST: u64 = 300_000_000;
const LONGEST: usize = 20_000;
/// Tyle ciszy znaczy, że telefon przestał wysyłać.
const QUIET: Duration = Duration::from_secs(12);
/// Po takim czasie bez zdjęć serwer zamyka się sam, gdy ekran importu jest zamknięty.
const IDLE: Duration = Duration::from_secs(600);
/// Numery kolejek z telefonu nie mogą się pomylić z numerami kolejek z aparatu.
pub const FIRST: u32 = 1_000_000;

/// Folder, do którego idą zdjęcia.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub name: String,
    pub root: PathBuf,
    /// Miejsce na JPG: sam `root` albo jego podfolder.
    pub dir: PathBuf,
    /// Folderu jeszcze nie ma. Powstanie z pierwszym zdjęciem.
    pub fresh: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    Wait,
    Now,
    Done,
    Failed,
    /// Wybór w telefonie się zmienił i tego zdjęcia już w nim nie ma.
    Gone,
}

struct Row {
    phone: usize,
    key: String,
    name: String,
    step: Step,
    path: Option<PathBuf>,
}
struct Phone {
    id: String,
    name: String,
    seen: Instant,
    left: bool,
    skipped: usize,
}
struct Trip {
    home: Home,
    made: bool,
    serial: u32,
    rows: Vec<Row>,
    phones: Vec<Phone>,
    order: Vec<usize>,
    had: usize,
    bytes: u64,
    over: bool,
}

#[derive(Default)]
struct State {
    home: Option<Home>,
    trip: Option<Trip>,
    serial: u32,
    code: Option<(String, u8)>,
}

struct Live {
    stop: Stop,
    port: u16,
}

pub struct Inbox {
    token: String,
    live: Mutex<Option<Live>>,
    state: Arc<Mutex<State>>,
}
impl Default for Inbox {
    fn default() -> Self {
        Self { token: server::random(), live: Mutex::default(), state: Arc::default() }
    }
}

#[derive(Serialize, PartialEq, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Run {
    Going,
    Halted,
    Done,
}

#[derive(Serialize)]
pub struct View {
    pub on: bool,
    /// Rysunek kodu QR. Pusty, gdy komputer nie jest w żadnej sieci.
    pub qr: Option<String>,
    /// To samo do wpisania ręcznie, razem z kodem `code`.
    pub at: Option<String>,
    pub code: Option<String>,
    pub net: Option<String>,
    /// Folder jest wybrany, więc telefon może zacząć.
    pub ready: bool,
    pub trip: Option<TripView>,
}
#[derive(Serialize)]
pub struct TripView {
    pub name: String,
    pub root: PathBuf,
    pub serial: u32,
    pub run: Run,
    /// Zakończone w programie. Nic więcej już nie dojdzie.
    pub over: bool,
    /// Nazwa, odebrane, wszystkie i czy właśnie wysyła.
    pub phones: Vec<(String, usize, usize, bool)>,
    pub got: usize,
    pub total: usize,
    /// Te, które już były w folderze.
    pub had: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes: u64,
    /// Ostatnie odebrane zdjęcie.
    pub last: Option<usize>,
    /// Numer, nazwa, stan.
    pub tape: Vec<TapeRow>,
}
#[derive(Serialize)]
pub struct TapeRow(usize, String, Step);

#[derive(Deserialize)]
struct List {
    files: Vec<(String, String, u64)>,
    #[serde(default)]
    skipped: usize,
}

impl Trip {
    fn active(&self, phone: usize) -> bool {
        let p = &self.phones[phone];
        !self.over && !p.left && p.seen.elapsed() < QUIET && self.rows.iter().any(|r| r.phone == phone && matches!(r.step, Step::Wait | Step::Now))
    }
    fn run(&self) -> Run {
        if (0..self.phones.len()).any(|p| self.active(p)) {
            Run::Going
        } else if self.rows.iter().any(|r| r.step == Step::Wait) {
            Run::Halted
        } else {
            Run::Done
        }
    }
    fn view(&self) -> TripView {
        let count = |p: Option<usize>, done: bool| {
            self.rows.iter().filter(|r| p.is_none_or(|p| r.phone == p) && if done { r.step == Step::Done } else { r.step != Step::Gone }).count()
        };
        // na taśmie: ostatnio odebrane, wysyłane teraz i następne w kolejce
        let later = |s: Step| self.rows.iter().enumerate().filter(move |(_, r)| r.step == s).map(|(i, _)| i);
        let coming: Vec<usize> = later(Step::Now).chain(later(Step::Wait)).take(8).collect();
        let kept = 8 - coming.len().min(6);
        let tape = self.order[self.order.len().saturating_sub(kept)..].iter().copied().chain(coming).take(8);
        TripView {
            name: self.home.name.clone(),
            root: self.home.root.clone(),
            serial: self.serial,
            run: self.run(),
            over: self.over,
            phones: self.phones.iter().enumerate().map(|(i, p)| (p.name.clone(), count(Some(i), true), count(Some(i), false), self.active(i))).collect(),
            got: count(None, true),
            total: count(None, false),
            had: self.had,
            skipped: self.phones.iter().map(|p| p.skipped).sum(),
            failed: self.rows.iter().filter(|r| r.step == Step::Failed).count(),
            bytes: self.bytes,
            last: self.order.last().copied(),
            tape: tape.map(|i| TapeRow(i, self.rows[i].name.clone(), self.rows[i].step)).collect(),
        }
    }
}

impl Inbox {
    /// Zaczyna czekać na telefony. Gdy już czeka, nic się nie zmienia.
    pub fn open(&self, say: fn(&str)) -> Result<(), String> {
        let mut live = lock(&self.live);
        if live.is_some() {
            return Ok(());
        }
        let s = Server::open(&self.token).map_err(|e| format!("Nie udało się zacząć odbierania: {e}"))?;
        *live = Some(Live { stop: s.stopper(), port: s.port });
        let (state, token) = (self.state.clone(), self.token.clone());
        std::thread::spawn(move || s.run(move |r| answer(&state, &token, r, say)));
        say("czekam na telefon");
        Ok(())
    }

    /// Folder dla następnych zdjęć. Gdy telefon już zaczął wysyłać, zostaje ten wybrany wcześniej.
    pub fn aim(&self, home: Option<Home>) {
        lock(&self.state).home = home;
    }

    /// Cztery cyfry do wpisania zamiast skanowania. Po pięciu pomyłkach przestają działać.
    pub fn code(&self) {
        let n = u64::from_str_radix(&server::random(), 16).unwrap_or(0) % 10_000;
        lock(&self.state).code = Some((format!("{n:04}"), 5));
    }

    /// Koniec odbierania. Zdjęcia zostają, a niepełny plik znika.
    pub fn end(&self) {
        if let Some(l) = lock(&self.live).take() {
            l.stop.stop();
        }
        let mut s = lock(&self.state);
        s.code = None;
        if let Some(t) = &mut s.trip {
            t.over = true;
            for r in &mut t.rows {
                if r.step == Step::Now {
                    r.step = Step::Wait
                }
            }
            // pusty folder tylko by przeszkadzał; pełnego ta funkcja nie usunie
            if t.made && t.order.is_empty() {
                let _ = std::fs::remove_dir(&t.home.root);
            }
            if t.rows.iter().all(|r| r.step != Step::Done) {
                s.trip = None
            }
        }
    }

    /// Zapomina zakończone odbieranie, żeby można było zacząć następne.
    pub fn clear(&self) {
        let mut s = lock(&self.state);
        if s.trip.as_ref().is_some_and(|t| t.over) {
            s.trip = None
        }
    }

    /// `shown`: ekran telefonu jest otwarty. Bez niego i bez zdjęć w drodze nie ma po co czekać.
    pub fn view(&self, shown: bool) -> View {
        let idle = {
            let s = lock(&self.state);
            s.trip.as_ref().is_none_or(|t| t.run() != Run::Going && t.phones.iter().all(|p| p.seen.elapsed() > IDLE))
        };
        if !shown && idle && lock(&self.live).is_some() {
            self.end()
        }
        let port = lock(&self.live).as_ref().map(|l| l.port);
        let ip = port.and_then(|_| server::address());
        let s = lock(&self.state);
        View {
            on: port.is_some(),
            qr: port.zip(ip).and_then(|(port, ip)| qr::svg(&format!("http://{ip}:{port}/{}/", self.token))),
            at: port.zip(ip).map(|(port, ip)| format!("{ip}:{port}")),
            code: s.code.as_ref().map(|c| c.0.clone()),
            net: ip.filter(|_| shown).and_then(|_| net::name()),
            ready: s.home.is_some(),
            trip: s.trip.as_ref().map(Trip::view),
        }
    }

    /// Telefon ma już wybrany folder i program jeszcze odbiera.
    pub fn working(&self) -> bool {
        lock(&self.state).trip.as_ref().is_some_and(|t| !t.over)
    }

    /// Odebrany plik: folder i ścieżka w nim.
    pub fn file(&self, serial: u32, n: usize) -> Option<(PathBuf, String)> {
        let s = lock(&self.state);
        let t = s.trip.as_ref().filter(|t| t.serial == serial)?;
        let rel = t.rows.get(n)?.path.as_ref()?.strip_prefix(&t.home.root).ok()?.to_string_lossy().into_owned();
        Some((t.home.root.clone(), rel))
    }
}

fn answer(state: &Mutex<State>, token: &str, r: &mut Request, say: fn(&str)) -> Answer {
    if r.door != Door::Phone {
        return outside(state, token, r);
    }
    match (&*r.method, &*r.path) {
        ("GET", "/") => Answer::html(include_str!("strona.html")),
        ("GET", "/latin.woff2") => Answer::file("font/woff2", include_bytes!("../../ui/fonts/manrope-latin.woff2")),
        ("GET", "/latin-ext.woff2") => Answer::file("font/woff2", include_bytes!("../../ui/fonts/manrope-latin-ext.woff2")),
        ("GET", "/stan") => {
            let s = lock(state);
            Answer::json(&json!({ "to": s.trip.as_ref().filter(|t| !t.over).map(|t| &t.home).or(s.home.as_ref()).map(|h| &h.name) }))
        }
        ("POST", "/lista") => list(state, r, say),
        ("POST", "/plik") => file(state, r, say),
        ("POST", "/przerwa") => {
            if let Some(p) = lock(state).trip.as_mut().and_then(|t| t.phones.iter_mut().find(|p| p.id == r.get("id"))) {
                p.left = true
            }
            Answer::json(&json!({}))
        }
        _ => Answer::error(404, "Nie ma takiej strony."),
    }
}

/// Wejście bez kodu QR: cztery cyfry z ekranu komputera, i tylko gdy ktoś o nie poprosił.
fn outside(state: &Mutex<State>, token: &str, r: &mut Request) -> Answer {
    let page = |say: &str| Answer::html(include_str!("kod.html").replace("@SAY@", say));
    let mut s = lock(state);
    match (&*r.method, &*r.path) {
        ("GET", "/") => page(if s.code.is_some() { "Cztery cyfry z ekranu komputera." } else { "Na komputerze naciśnij „Kod się nie skanuje?”." }),
        ("POST", "/kod") => {
            let mut body = String::new();
            let _ = r.body.take(100).read_to_string(&mut body);
            let typed: String = body.strip_prefix("kod=").unwrap_or("").chars().filter(char::is_ascii_digit).collect();
            match &mut s.code {
                Some((code, _)) if *code == typed => return Answer::go(format!("/{token}/")),
                Some((_, left)) if *left > 1 => *left -= 1,
                c => {
                    *c = None;
                    return page("Ten kod już nie działa. Pokaż na komputerze nowy.");
                }
            }
            page("To nie ten kod. Sprawdź cyfry na ekranie komputera.")
        }
        _ => Answer::error(404, "Nie ma takiej strony."),
    }
}

fn kind(agent: &str) -> &'static str {
    ["iPhone", "iPad", "Android"].into_iter().find(|k| agent.contains(k)).unwrap_or("Telefon")
}

/// Telefon mówi, co chce wysłać, a dowiaduje się, co już jest.
fn list(state: &Mutex<State>, r: &mut Request, say: fn(&str)) -> Answer {
    let id = r.get("id").to_string();
    if !(8..=40).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Answer::error(400, "Odśwież stronę i spróbuj jeszcze raz.");
    }
    let mut body = String::new();
    let ok = r.length < 4_000_000 && r.body.read_to_string(&mut body).is_ok();
    let Some(l) = serde_json::from_str::<List>(&body).ok().filter(|l| ok && !l.files.is_empty() && l.files.len() <= LONGEST) else {
        return Answer::error(400, "Odśwież stronę i spróbuj jeszcze raz.");
    };
    let mut s = lock(state);
    let serial = s.serial;
    if s.trip.as_ref().is_none_or(|t| t.over) {
        let Some(home) = s.home.clone() else { return Answer::error(409, "Wybierz na komputerze, dokąd zapisać zdjęcia, i spróbuj jeszcze raz.") };
        s.serial += 1;
        s.trip = Some(Trip { home, made: false, serial: FIRST + serial, rows: vec![], phones: vec![], order: vec![], had: 0, bytes: 0, over: false });
    }
    let Some(t) = &mut s.trip else { return Answer::error(500, "Spróbuj jeszcze raz.") };
    let phone = t.phones.iter().position(|p| p.id == id).unwrap_or_else(|| {
        let name = kind(&r.agent);
        let same = t.phones.iter().filter(|p| p.name.split(' ').next() == Some(name)).count();
        t.phones.push(Phone { id, name: if same > 0 { format!("{name} {}", same + 1) } else { name.into() }, seen: Instant::now(), left: false, skipped: 0 });
        t.phones.len() - 1
    });
    // z listy nic nie znika, bo okno pokazuje miniatury po numerach zdjęć
    let old: HashMap<String, usize> = t.rows.iter().enumerate().filter(|(_, r)| r.phone == phone).map(|(i, r)| (r.key.clone(), i)).collect();
    for r in t.rows.iter_mut().filter(|r| r.phone == phone && r.step != Step::Done) {
        r.step = Step::Gone
    }
    let mut have = Vec::with_capacity(l.files.len());
    for (key, name, _) in &l.files {
        let done = match old.get(key) {
            Some(&i) => {
                if t.rows[i].step == Step::Gone {
                    t.rows[i].step = Step::Wait
                }
                t.rows[i].step == Step::Done
            }
            None => {
                t.rows.push(Row { phone, key: key.clone(), name: safe_name(name), step: Step::Wait, path: None });
                false
            }
        };
        have.push(done);
    }
    let need: u64 = l.files.iter().zip(&have).filter(|(_, h)| !**h).map(|(f, _)| f.2).fold(0, u64::saturating_add);
    let disk = if t.home.fresh { t.home.root.parent().unwrap_or(&t.home.root) } else { &t.home.root };
    let p = &mut t.phones[phone];
    (p.seen, p.left, p.skipped) = (Instant::now(), false, l.skipped);
    if transfer::free(disk).is_some_and(|f| f < need.saturating_add(50_000_000)) {
        p.left = true;
        return Answer::error(507, "Na komputerze jest za mało miejsca na te zdjęcia.");
    }
    say(&format!("{}: {} zdjęć do sesji {}, już jest {}", p.name, have.len(), t.home.root.display(), have.iter().filter(|h| **h).count()));
    Answer::json(&json!({ "to": t.home.name, "have": have }))
}

/// Każda porcja danych odświeża czas, więc duże zdjęcie przez wolne Wi-Fi nie wygląda na przerwę.
struct Alive<'a, 'b> {
    body: &'a mut dyn Read,
    state: &'b Mutex<State>,
    phone: usize,
    last: Instant,
}
impl Read for Alive<'_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.last.elapsed() > Duration::from_millis(500) {
            self.last = Instant::now();
            if let Some(p) = lock(self.state).trip.as_mut().and_then(|t| t.phones.get_mut(self.phone)) {
                p.seen = self.last
            }
        }
        self.body.read(buf)
    }
}

/// „2026-12-22_19-16-05.jpg” z daty zrobienia zdjęcia, bo telefon nie podaje prawdziwej nazwy. Bez daty zostaje ta z telefonu.
pub fn title(file: &Path, sent: &str) -> String {
    match meta::read(file).ok().and_then(|m| m.time) {
        Some(t) => format!("{}-{:02}.jpg", day(t).replace(' ', "_").replace(':', "-"), t.rem_euclid(60)),
        None => {
            let name = safe_name(sent);
            format!("{}.jpg", name.rsplit_once('.').map_or(&*name, |n| n.0))
        }
    }
}

fn file(state: &Mutex<State>, r: &mut Request, say: fn(&str)) -> Answer {
    let (n, dir, serial, phone, name) = {
        let mut s = lock(state);
        let Some(t) = s.trip.as_mut().filter(|t| !t.over) else { return Answer::error(410, "Komputer zakończył odbieranie zdjęć.") };
        let Some(phone) = t.phones.iter().position(|p| p.id == r.get("id")) else { return Answer::error(410, "Zacznij wysyłanie jeszcze raz.") };
        let Some(n) = t.rows.iter().position(|x| x.phone == phone && x.key == r.get("key")) else {
            return Answer::error(410, "Zacznij wysyłanie jeszcze raz.");
        };
        (t.phones[phone].seen, t.phones[phone].left) = (Instant::now(), false);
        if t.rows[n].step == Step::Done {
            return Answer::json(&json!({ "had": true }));
        }
        if r.length == 0 || r.length > LARGEST {
            t.rows[n].step = Step::Failed;
            return Answer::error(415, "Tego pliku nie da się przyjąć.");
        }
        if t.home.fresh && !t.made {
            // `create_dir` nie wejdzie do folderu, który ktoś w międzyczasie założył
            if let Err(e) = std::fs::create_dir(&t.home.root) {
                say(&format!("BŁĄD: nie udało się utworzyć folderu: {e}"));
                return Answer::error(500, "Komputer nie mógł utworzyć folderu na zdjęcia.");
            }
            t.made = true;
        }
        t.rows[n].step = Step::Now;
        (n, t.home.dir.clone(), t.serial, phone, t.rows[n].name.clone())
    };
    let length = r.length;
    let mut body = Alive { body: &mut *r.body, state, phone, last: Instant::now() };
    let mut head = Vec::new();
    let read = (&mut body).take(16).read_to_end(&mut head);
    let jpg = peek::kind(&head) == "JPG";
    let got = read.and_then(|_| if jpg { receive(&dir, |f| title(f, &name), &mut Cursor::new(head).chain(body), length).map(Some) } else { Ok(None) });
    let mut s = lock(state);
    let Some(t) = s.trip.as_mut().filter(|t| t.serial == serial) else { return Answer::error(410, "Komputer zakończył odbieranie zdjęć.") };
    let row = &mut t.rows[n];
    match got {
        Ok(Some(g)) => {
            (row.step, row.name) = (Step::Done, g.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            row.path = Some(g.path);
            if !t.order.contains(&n) {
                t.order.push(n)
            }
            t.had += usize::from(g.had);
            t.bytes += length;
            t.phones[phone].seen = Instant::now();
            Answer::json(&json!({ "had": g.had }))
        }
        Ok(None) => {
            row.step = Step::Failed;
            Answer::error(415, "To nie jest plik JPG.")
        }
        Err(e) => {
            if row.step == Step::Now {
                row.step = Step::Wait
            }
            say(&format!("BŁĄD: {name}: {e}"));
            // 112: na dysku nie ma już miejsca
            if e.raw_os_error() == Some(112) {
                Answer::error(507, "Na komputerze skończyło się miejsce.")
            } else {
                Answer::error(500, "Nie udało się zapisać zdjęcia na komputerze.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;

    /// JPG, w którym jest tylko data zrobienia i `pad`, żeby zdjęcia się różniły.
    fn photo(time: Option<&str>, pad: u8) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8];
        if let Some(t) = time {
            let mut x = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x69\x87\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\x01\0\x03\x90\x02\0\x14\0\0\0\x2c\0\0\0\0\0\0\0".to_vec();
            x.extend(t.bytes().chain([0]));
            b.extend([0xFF, 0xE1]);
            b.extend((x.len() as u16 + 2).to_be_bytes());
            b.extend(x);
        }
        b.extend([0xFF, 0xDB, 0, 3, pad, 0xFF, 0xD9]);
        b
    }
    struct Net {
        port: u16,
        token: String,
    }
    impl Net {
        fn raw(&self, head: &str, body: &[u8]) -> (u16, String) {
            let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
            s.write_all(
                format!("{head} HTTP/1.1\r\nHost: 192.168.1.20:{}\r\nUser-Agent: iPhone\r\nContent-Length: {}\r\n\r\n", self.port, body.len()).as_bytes(),
            )
            .unwrap();
            s.write_all(body).unwrap();
            let mut out = Vec::new();
            s.read_to_end(&mut out).unwrap();
            let out = String::from_utf8_lossy(&out).into_owned();
            (out[9..12].parse().unwrap(), out)
        }
        fn list(&self, id: &str, keys: &[&str]) -> (u16, String) {
            let files: Vec<_> = keys.iter().map(|k| json!([k, format!("{k}.jpeg"), 100])).collect();
            self.raw(&format!("POST /{}/lista?id={id}", self.token), json!({ "files": files, "skipped": 1 }).to_string().as_bytes())
        }
        fn file(&self, id: &str, key: &str, data: &[u8]) -> (u16, String) {
            self.raw(&format!("POST /{}/plik?id={id}&key={key}", self.token), data)
        }
    }

    #[test]
    fn photos_get_names_from_dates_and_resume() {
        let place = std::env::temp_dir().join(format!("ps-inbox-{}", server::random()));
        std::fs::create_dir_all(&place).unwrap();
        let b = Inbox::default();
        b.open(|_| {}).unwrap();
        let net = Net { port: lock(&b.live).as_ref().unwrap().port, token: b.token.clone() };
        let (a, c) = ("aaaaaaaa", "cccccccc");
        // bez wybranego folderu telefon dostaje wyjaśnienie
        assert_eq!(net.list(a, &["1"]).0, 409);
        let home = Home { name: "Wigilia".into(), root: place.join("Wigilia"), dir: place.join("Wigilia"), fresh: true };
        b.aim(Some(home.clone()));
        assert!(net.raw(&format!("GET /{}/stan", net.token), b"").1.ends_with(r#"{"to":"Wigilia"}"#));
        assert!(!b.working() && !home.root.exists());
        assert!(net.list(a, &["1", "2", "3", "4", "5"]).1.contains("[false,false,false,false,false]"));
        assert!(b.working() && !home.root.exists());

        let day = Some("2026:12:22 19:16:05");
        for (key, data) in [("1", photo(day, 1)), ("2", photo(day, 2)), ("3", photo(None, 3))] {
            assert_eq!(net.file(a, key, &data).0, 200);
        }
        assert_eq!(net.file(a, "4", b"\x89PNG\r\n\x1a\n0000000000000").0, 415);
        assert_eq!((net.file(a, "9", b"abc").0, net.file(c, "1", b"abc").0), (410, 410));
        let names = || {
            let mut v: Vec<_> = std::fs::read_dir(&home.root).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            v.sort();
            v
        };
        assert_eq!(names(), ["2026-12-22_19-16-05.jpg", "2026-12-22_19-16-05_2.jpg", "3.jpg"]);
        let t = b.view(true).trip.unwrap();
        assert_eq!((t.got, t.total, t.failed, t.skipped, t.run, t.last), (3, 5, 1, 1, Run::Going, Some(2)));
        assert_eq!(b.file(FIRST, 1), Some((home.root.clone(), "2026-12-22_19-16-05_2.jpg".into())));
        assert!(b.file(FIRST, 4).is_none() && b.file(FIRST + 1, 1).is_none());

        // po przerwie telefon wysyła tylko brakujące, a drugi ma osobny wiersz
        net.raw(&format!("POST /{}/przerwa?id={a}", net.token), b"");
        assert_eq!(b.view(true).trip.unwrap().run, Run::Halted);
        assert!(net.list(a, &["1", "2", "3", "5"]).1.contains("[true,true,true,false]"));
        net.list(c, &["1"]);
        // to samo zdjęcie z drugiego telefonu nie robi drugiej kopii
        assert!(net.file(c, "1", &photo(day, 2)).1.contains(r#""had":true"#));
        assert_eq!(net.file(a, "5", &photo(Some("2026:12:23 08:00:00"), 5)).0, 200);
        let t = b.view(true).trip.unwrap();
        assert_eq!((t.phones, t.run, t.had), (vec![("iPhone".into(), 4, 4, false), ("iPhone 2".into(), 1, 1, false)], Run::Done, 1));
        assert_eq!(names().len(), 4);

        // koniec: zdjęcia zostają, a następne odbieranie zaczyna się od nowa
        b.end();
        assert!(!b.working() && b.view(true).trip.is_some_and(|t| t.over) && TcpStream::connect(("127.0.0.1", net.port)).is_err());
        b.clear();
        assert!(b.view(true).trip.is_none());
        // samo „chcę wysłać” bez żadnego zdjęcia nie zostawia folderu
        b.open(|_| {}).unwrap();
        let net = Net { port: lock(&b.live).as_ref().unwrap().port, token: b.token.clone() };
        b.aim(Some(Home { name: "Pusta".into(), root: place.join("Pusta"), dir: place.join("Pusta"), fresh: true }));
        net.list(a, &["1"]);
        assert_eq!(net.file(a, "1", b"to nie jest zdjecie").0, 415);
        assert!(place.join("Pusta").exists());
        b.end();
        assert!(!place.join("Pusta").exists() && b.view(true).trip.is_none());
        std::fs::remove_dir_all(&place).unwrap();
    }

    #[test]
    fn typed_code_opens_the_page_only_when_asked_for() {
        let b = Inbox::default();
        b.open(|_| {}).unwrap();
        let net = Net { port: lock(&b.live).as_ref().unwrap().port, token: b.token.clone() };
        let typed = |code: &str| net.raw("POST /kod", format!("kod={code}").as_bytes());
        assert!(typed("0000").1.contains("nie działa"));
        b.code();
        let code = b.view(true).code.unwrap();
        let wrong = if code == "1234" { "4321" } else { "1234" };
        assert!(typed(wrong).1.contains("To nie ten kod"));
        let (status, text) = typed(&code);
        assert!(status == 303 && text.contains(&format!("Location: /{}/\r\n", net.token)));
        for _ in 0..4 {
            typed(wrong);
        }
        assert!(b.view(true).code.is_none() && typed(&code).0 == 200);
        assert!(net.raw("GET /stan", b"").0 == 404 && net.raw("POST /plik?id=aaaaaaaa&key=1", b"abc").0 == 404);
        b.end();
    }
}
