//! Dziennik błędów, awarii i zawieszeń. Zostaje na tym komputerze i nie jest nigdzie wysyłany.
//!
//! Każde działające okno trzyma zablokowany plik `running-<pid>.txt` z listą trwających prac.
//! Jeżeli przy starcie znajdziemy taki plik bez blokady, poprzednie okno nie zamknęło się
//! normalnie, a lista mówi, nad czym wtedy pracowało.
use photoselector_core::lock;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MAX_FILE: u64 = 1_000_000;
/// Limit wpisów na jedno uruchomienie, żeby powtarzający się błąd nie zapełnił dysku.
const MAX_LINES: u32 = 10_000;
const LONG: Duration = Duration::from_secs(30);

struct Running {
    what: String,
    since: Instant,
    reported: bool,
}

struct State {
    file: Option<File>,
    lines: u32,
    marker: Option<(File, PathBuf)>,
    running: BTreeMap<u64, Running>,
    next: u64,
}

struct Log {
    dir: PathBuf,
    state: Mutex<State>,
}

static LOG: OnceLock<Log> = OnceLock::new();

/// Data i godzina na tym komputerze: 2026-12-27 10:15:00.123.
pub fn now() -> String {
    // SAFETY: funkcja tylko wypełnia przekazaną strukturę liczb.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

impl State {
    fn line(&mut self, kind: &str, text: &str) {
        self.lines += 1;
        if self.lines > MAX_LINES {
            return;
        }
        let text = if self.lines == MAX_LINES { "Za dużo wpisów, dalsze z tego uruchomienia są pomijane." } else { text };
        if let Some(f) = &mut self.file {
            // jeden zapis na wpis, żeby dwa okna nie mieszały linii
            let _ = f.write_all(format!("{} [{}] {kind}: {}\r\n", now(), std::process::id(), text.trim().replace('\n', "\r\n    ")).as_bytes());
        }
    }
    fn list(&self) -> String {
        self.running.values().fold(String::new(), |mut s, r| {
            let _ = writeln!(s, "{}", r.what);
            s
        })
    }
    fn mark(&mut self) {
        let list = self.list();
        if let Some((f, _)) = &mut self.marker {
            let _ = f.seek(SeekFrom::Start(0)).and_then(|_| f.write_all(list.as_bytes())).and_then(|()| f.set_len(list.len() as u64));
        }
    }
}

fn with(f: impl FnOnce(&mut State)) {
    if let Some(l) = LOG.get() {
        f(&mut lock(&l.state));
    }
}

/// Prace przerwane w oknach, które nie zamknęły się normalnie.
fn crashed(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !name.starts_with("running-") {
            continue;
        }
        let Ok(mut f) = OpenOptions::new().read(true).write(true).open(&p) else { continue };
        if f.try_lock().is_err() {
            continue; // inne okno nadal działa
        }
        let mut s = String::new();
        let _ = f.read_to_string(&mut s);
        drop(f);
        let _ = std::fs::remove_file(&p);
        out.push(s.trim().to_string());
    }
    out
}

/// Zwraca `true`, gdy poprzednie uruchomienie nie zakończyło się normalnie.
pub fn start(dir: PathBuf) -> bool {
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("photoselector.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_FILE) {
        let _ = std::fs::rename(&path, dir.join("photoselector.old.log"));
    }
    let lost = crashed(&dir);
    let marker = dir.join(format!("running-{}.txt", std::process::id()));
    let marker = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&marker).ok().filter(|f| f.try_lock().is_ok()).map(|f| (f, marker));
    let state = State { file: OpenOptions::new().create(true).append(true).open(path).ok(), lines: 0, marker, running: BTreeMap::new(), next: 0 };
    if LOG.set(Log { dir, state: Mutex::new(state) }).is_err() {
        return false;
    }
    write("START", &format!("PhotoSelector {}, wątki procesora: {}", env!("CARGO_PKG_VERSION"), std::thread::available_parallelism().map_or(0, |n| n.get())));
    for l in &lost {
        write(
            "PRZERWANE",
            &format!(
                "Poprzednie uruchomienie nie zamknęło się normalnie (awaria, zabity proces albo wyłączony komputer). Trwało wtedy:\n{}",
                if l.is_empty() { "nic" } else { l }
            ),
        );
    }
    std::panic::set_hook(Box::new(|p| {
        let text = p.payload().downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| p.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = p.location().map(ToString::to_string).unwrap_or_default();
        let work = CURRENT.with(|c| c.try_borrow().map(|c| c.clone()).unwrap_or_default());
        write("AWARIA", &format!("{text}\nmiejsce: {place}\nwątek: {}\npraca: {work}", std::thread::current().name().unwrap_or("bez nazwy")));
    }));
    let _ = std::thread::Builder::new().name("dziennik".into()).spawn(|| {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            with(|s| {
                let late: Vec<String> = s
                    .running
                    .values_mut()
                    .filter(|r| !r.reported && r.since.elapsed() > LONG)
                    .map(|r| {
                        r.reported = true;
                        r.what.clone()
                    })
                    .collect();
                for w in late {
                    s.line("DŁUGO", &format!("{w}: trwa ponad {} s", LONG.as_secs()));
                }
            });
        }
    });
    !lost.is_empty()
}

pub fn write(kind: &str, text: &str) {
    with(|s| s.line(kind, text));
}

pub fn dir() -> Option<&'static Path> {
    LOG.get().map(|l| l.dir.as_path())
}

/// Normalne zamknięcie.
pub fn stop() {
    with(|s| {
        s.line("KONIEC", "zamknięto normalnie");
        if let Some((f, p)) = s.marker.take() {
            drop(f);
            let _ = std::fs::remove_file(p);
        }
    });
}

thread_local! {
    static CURRENT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Trwająca praca. Znika z listy po zwolnieniu, także po przerwaniu przez awarię.
pub struct Task {
    id: u64,
    before: String,
}

pub fn task(what: String) -> Task {
    let before = CURRENT.with(|c| c.replace(what.clone()));
    let mut id = 0;
    with(|s| {
        s.next += 1;
        id = s.next;
        s.running.insert(id, Running { what, since: Instant::now(), reported: false });
        s.mark();
    });
    Task { id, before }
}

impl Drop for Task {
    fn drop(&mut self) {
        CURRENT.with(|c| c.replace(std::mem::take(&mut self.before)));
        with(|s| {
            if let Some(r) = s.running.remove(&self.id)
                && r.reported
            {
                s.line("DŁUGO", &format!("{}: zakończone po {:.0} s", r.what, r.since.elapsed().as_secs_f32()));
            }
            s.mark();
        });
    }
}
