//! Mały serwer HTTP dla telefonu w tej samej sieci. Zna tylko losowy adres z kodu QR, a zapisuje tylko do jednego folderu.
use photoselector_core::{lock, transfer};
use std::collections::HashMap;
use std::fs::File;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PORT: u16 = 8642;
/// Tyle połączeń naraz wystarcza kilku telefonom, a nie zajmie całego komputera.
const AT_ONCE: usize = 24;

/// Skąd przyszło pytanie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Door {
    /// Zna adres z kodu QR.
    Phone,
    /// Z tego komputera, pod adresem `127.0.0.1`.
    Here,
    /// Z sieci, ale bez losowej części adresu.
    Outside,
}

pub struct Request<'a> {
    pub method: String,
    /// Ścieżka bez losowej części; w pozostałych przypadkach cała.
    pub path: String,
    pub query: Vec<(String, String)>,
    pub agent: String,
    pub length: u64,
    pub door: Door,
    pub body: &'a mut dyn Read,
}
impl Request<'_> {
    pub fn get(&self, key: &str) -> &str {
        self.query.iter().find(|q| q.0 == key).map_or("", |q| &q.1)
    }
}

pub struct Answer {
    pub code: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
    to: Option<String>,
}
impl Answer {
    pub fn html(s: impl Into<Vec<u8>>) -> Self {
        Self::file("text/html; charset=utf-8", s)
    }
    pub fn json(v: &serde_json::Value) -> Self {
        Self::file("application/json", v.to_string())
    }
    pub fn error(code: u16, s: &str) -> Self {
        Self { code, ..Self::file("text/plain; charset=utf-8", s) }
    }
    pub fn file(kind: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self { code: 200, kind, body: body.into(), to: None }
    }
    /// Przejście pod inny adres na tym samym serwerze.
    pub fn go(to: String) -> Self {
        Self { code: 303, to: Some(to), ..Self::file("text/plain; charset=utf-8", "") }
    }
}

pub struct Server {
    listener: TcpListener,
    pub port: u16,
    token: String,
    live: Arc<Live>,
}

/// Otwarte połączenia, żeby dało się je przerwać z zewnątrz.
#[derive(Default)]
struct Live {
    stopped: AtomicBool,
    ended: AtomicBool,
    next: AtomicU64,
    open: Mutex<HashMap<u64, TcpStream>>,
}

/// Zamyka serwer z innego wątku.
pub struct Stop {
    port: u16,
    live: Arc<Live>,
}
impl Stop {
    /// Przerywa wszystkie połączenia i zwalnia port. Plik przerwany w połowie znika.
    pub fn stop(&self) {
        self.live.stopped.store(true, SeqCst);
        // serwer czeka na połączenie, więc sami je robimy
        let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], self.port)), Duration::from_millis(500));
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            let open = lock(&self.live.open);
            if self.live.ended.load(SeqCst) && open.is_empty() {
                break;
            }
            for s in open.values() {
                let _ = s.shutdown(Shutdown::Both);
            }
            drop(open);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Adres tego komputera w domowej sieci. Nic nie wysyła, pyta tylko Windows, którędy wyszłoby połączenie.
pub fn address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) if a.ip().is_private() => Some(*a.ip()),
        _ => None,
    }
}

/// 64 losowe bity z ziarna systemu. Kod żyje tylko tyle, co program, i działa tylko w domowej sieci.
pub fn random() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}

impl Server {
    pub fn open(token: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("0.0.0.0", PORT)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        Ok(Self { port: listener.local_addr()?.port(), listener, token: token.into(), live: Arc::default() })
    }
    pub fn stopper(&self) -> Stop {
        Stop { port: self.port, live: self.live.clone() }
    }
    /// To, co jest w kodzie QR.
    pub fn link(&self, ip: Ipv4Addr) -> String {
        format!("http://{ip}:{}/{}/", self.port, self.token)
    }

    pub fn run(self, serve: impl Fn(&mut Request) -> Answer + Send + Sync + 'static) {
        let (serve, token, live, port) = (Arc::new(serve), Arc::new(self.token), self.live, self.port);
        for stream in self.listener.incoming() {
            if live.stopped.load(SeqCst) {
                break;
            }
            let Ok(stream) = stream else {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            };
            let id = live.next.fetch_add(1, SeqCst);
            {
                let mut open = lock(&live.open);
                if open.len() >= AT_ONCE {
                    continue;
                }
                let Ok(copy) = stream.try_clone() else { continue };
                open.insert(id, copy);
            }
            let (serve, token, live) = (serve.clone(), token.clone(), live.clone());
            std::thread::spawn(move || {
                struct Done(Arc<Live>, u64);
                impl Drop for Done {
                    fn drop(&mut self) {
                        lock(&self.0.open).remove(&self.1);
                    }
                }
                let done = Done(live, id);
                let _ = handle(stream, &done.0, &token, port, &*serve);
            });
        }
        drop(self.listener);
        live.ended.store(true, SeqCst);
    }
}

/// Czeka na dane do 30 sekund, ale co chwilę sprawdza, czy serwer się nie zamyka. W Windows samo zamknięcie połączenia nie budzi czekającego odczytu.
struct Patient<'a> {
    stream: TcpStream,
    live: &'a Live,
}
impl Read for Patient<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let start = Instant::now();
        loop {
            if self.live.stopped.load(SeqCst) {
                return Err(std::io::ErrorKind::ConnectionAborted.into());
            }
            match self.stream.read(buf) {
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) && start.elapsed() < Duration::from_secs(30) => {}
                r => return r,
            }
        }
    }
}

fn handle(stream: TcpStream, live: &Live, token: &str, port: u16, serve: &dyn Fn(&mut Request) -> Answer) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(300)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let here = stream.peer_addr()?.ip().is_loopback();
    let mut out = stream.try_clone()?;
    let mut input = BufReader::with_capacity(1 << 18, Patient { stream, live });
    let mut head = String::new();
    let mut top = (&mut input).take(16_384);
    while !head.ends_with("\r\n\r\n") {
        if top.read_line(&mut head)? == 0 {
            return Ok(());
        }
    }
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or(""));
    let field = |name: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.trim());
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let length: u64 = field("content-length").parse().unwrap_or(0);
    let phone = path.strip_prefix('/').and_then(|p| p.strip_prefix(token)).filter(|p| p.starts_with('/'));
    // ekran na komputerze: tylko stąd i tylko pod własnym adresem, żeby inne strony nie mogły go pytać
    let own = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let screen = here && own.iter().any(|o| o == field("host")) && (field("origin").is_empty() || own.iter().any(|o| field("origin") == format!("http://{o}")));
    // z sieci tylko pod adresem z cyfr: obca strona z własną nazwą nie podszyje się pod ten serwer
    let outside = field("host").parse::<SocketAddrV4>().is_ok_and(|h| h.port() == port)
        && (field("origin").is_empty() || field("origin") == format!("http://{}", field("host")));
    let at = match phone {
        Some(p) => Some((p, Door::Phone)),
        None if screen => Some((path, Door::Here)),
        None if outside => Some((path, Door::Outside)),
        None => None,
    };
    let a = match at {
        Some((p, door)) => {
            let query = query.split('&').filter_map(|q| q.split_once('=')).map(|(k, v)| (k.to_string(), decode(v))).collect();
            let mut body = (&mut input).take(length);
            let r = serve(&mut Request { method, path: p.to_string(), query, agent: field("user-agent").to_string(), length, door, body: &mut body });
            // odrzucony, ale krótki plik doczytujemy, bo inaczej telefon nie zobaczy odpowiedzi
            let _ = std::io::copy(&mut body.take(8 << 20), &mut std::io::sink());
            r
        }
        None => Answer::error(404, "Nie ma takiej strony."),
    };
    let to = a.to.map_or(String::new(), |t| format!("Location: {t}\r\n"));
    write!(
        out,
        "HTTP/1.1 {} OK\r\n{to}Content-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: same-origin\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src blob: data:; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n",
        a.code,
        a.kind,
        a.body.len()
    )?;
    out.write_all(&a.body)?;
    out.flush()
}

/// `%C5%BC` → `ż`.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| std::str::from_utf8(b.get(i + 1..i + 3)?).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Nazwa z telefonu jako bezpieczna nazwa pliku: bez folderów i znaków, których Windows nie przyjmie.
pub fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = last.chars().map(|c| if c.is_control() || r#"<>:"|?*"#.contains(c) { '_' } else { c }).take(120).collect();
    let s = s.trim_matches(['.', ' ']);
    let stem = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&&*stem) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if s.is_empty() {
        "zdjecie".into()
    } else if device {
        format!("_{s}")
    } else {
        s.into()
    }
}

pub struct Got {
    pub path: PathBuf,
    /// Identyczny plik już tam był, więc drugi nie powstał.
    pub had: bool,
}

/// Zapisuje cały plik pod wolną nazwą. Przerwany nie zostawia śladu. `name` dostaje gotowy plik, żeby nazwać go według daty.
pub fn receive(dir: &Path, name: impl FnOnce(&Path) -> String, body: &mut dyn Read, length: u64) -> std::io::Result<Got> {
    let part = dir.join(format!("{}.photoselector-tmp", random()));
    let done = (|| {
        let got = std::io::copy(body, &mut File::create_new(&part)?)?;
        if got != length {
            return Err(std::io::Error::other("Połączenie przerwane przed końcem pliku."));
        }
        let name = name(&part);
        let (stem, end) = name.rsplit_once('.').map_or((&*name, String::new()), |(a, b)| (a, format!(".{b}")));
        for i in 1..10_000 {
            let path = dir.join(if i == 1 { name.clone() } else { format!("{stem}_{i}{end}") });
            match transfer::rename_new(&part, &path) {
                Ok(()) => return Ok(Got { path, had: false }),
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e),
                Err(_) => {
                    if std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == length) && transfer::same_bytes(&part, &path)? {
                        return Ok(Got { path, had: true });
                    }
                }
            }
        }
        Err(std::io::Error::other("Za dużo plików o tej samej nazwie."))
    })();
    let _ = std::fs::remove_file(&part);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for (a, b) in
            [("IMG_1.jpg", "IMG_1.jpg"), ("../../a\\b:c.jpg", "b_c.jpg"), ("con.jpg", "_con.jpg"), ("  .. ", "zdjecie"), ("Żółw 1.HEIC", "Żółw 1.HEIC")]
        {
            assert_eq!(safe_name(a), b);
        }
        assert_eq!(decode("%C5%BC%zz%4"), "ż%zz%4");
    }

    fn ask(port: u16, text: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(text.as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn only_token_and_screen() {
        let dir = std::env::temp_dir().join(format!("ps-phone-{}", random()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Server::open(&random()).unwrap();
        let (port, token, to, stop) = (s.port, s.token.clone(), dir.clone(), s.stopper());
        std::thread::spawn(move || {
            s.run(move |r| match (&*r.method, r.door) {
                ("POST", Door::Phone) => {
                    let (n, l) = (safe_name(r.get("name")), r.length);
                    receive(&to, |_| n, r.body, l)
                        .map_or(Answer::error(400, "nie"), |g| Answer::html(format!("{} {}", g.path.file_name().unwrap().display(), g.had)))
                }
                (_, door) => Answer::html(format!("{} {door:?}", r.path)),
            })
        });
        assert!(ask(port, &format!("GET /{token}/ HTTP/1.1\r\nHost: x\r\n\r\n")).ends_with("/ Phone"));
        assert!(ask(port, &format!("GET / HTTP/1.1\r\nHost: 192.168.1.20:{port}\r\n\r\n")).ends_with("/ Outside"));
        assert!(ask(port, "GET / HTTP/1.1\r\nHost: zla.strona\r\n\r\n").starts_with("HTTP/1.1 404"));
        assert!(ask(port, &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://zla\r\n\r\n")).starts_with("HTTP/1.1 404"));
        assert!(ask(port, &format!("GET /stan HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")).ends_with("/stan Here"));
        let post = |what: &str| ask(port, &format!("POST /{token}/plik?name=..%2Fa.jpg HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\n\r\n{what}"));
        // inne zdjęcie dostaje wolną nazwę, a to samo nie zapisuje się drugi raz
        assert!(
            post("abc").ends_with("\r\n\r\na.jpg false")
                && post("xyz").ends_with("a_2.jpg false")
                && post("abc").ends_with("a.jpg true")
                && post("xyz").ends_with("a_2.jpg true")
        );
        // przerwane w połowie: żadnego pliku ani resztek
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(format!("POST /{token}/plik?name=b.jpg HTTP/1.1\r\nHost: x\r\nContent-Length: 9\r\n\r\nabc").as_bytes()).unwrap();
        c.shutdown(std::net::Shutdown::Write).unwrap();
        c.read_to_end(&mut Vec::new()).unwrap();
        // zamknięcie w trakcie wysyłania: port jest od razu wolny, a niepełny plik znika
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(format!("POST /{token}/plik?name=c.jpg HTTP/1.1\r\nHost: x\r\nContent-Length: 9\r\n\r\nabc").as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        stop.stop();
        assert!(TcpListener::bind(("0.0.0.0", port)).is_ok());
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["a.jpg", "a_2.jpg"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
