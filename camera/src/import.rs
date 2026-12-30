//! Cały import: szukanie aparatu, lista zdjęć, miniatury i kolejka pobierania.
//! Z aparatem rozmawia jeden wątek. Okno tylko pyta o stan i zostawia prośby.
use crate::fetch::save;
use crate::session::{Dial, Session, Stage};
use crate::talk::{Photo, Talk};
use crate::{Fault, Result};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Co tyle odzywamy się do bezczynnego aparatu, żeby nie zakończył sesji.
const ALIVE: Duration = Duration::from_secs(5);
/// Po takim czasie bez zaglądania na ekran importu oddajemy komputerowi jego sieć.
const IDLE: Duration = Duration::from_secs(300);
/// Tyle plików z rzędu może się nie udać, zanim uznamy, że dalsza próba nie ma sensu.
const STREAK: usize = 5;
/// Tyle plików wokół bieżącego pokazujemy na ekranie pobierania.
const TAPE: usize = 8;

/// Zapis do dziennika, wspólny dla całej rozmowy.
pub type Say = Arc<dyn Fn(&str) + Send + Sync>;

/// To, czym droga do aparatu rozmawia z oknem.
pub struct Desk<'a> {
    own: &'a Import,
    pub stop: Arc<AtomicBool>,
    pub log: Say,
}
impl Desk<'_> {
    pub fn phase(&self, p: Phase) {
        self.own.phase(p);
    }
    pub fn check(&self) -> Result<()> {
        self.own.check()
    }
    /// Pokazuje kod parowania i czeka, aż użytkownik porówna go z ekranem aparatu.
    pub fn code(&self, code: &str) -> Result<()> {
        self.own.lock().code = Some(code.into());
        self.asked(Phase::Pair).map(|_| ())
    }
    /// Prosi o hasło z ekranu aparatu i czeka na nie. Hasło nie trafia do dziennika.
    pub fn password(&self) -> Result<String> {
        self.asked(Phase::Password)
    }
    fn asked(&self, p: Phase) -> Result<String> {
        let mut i = self.own.lock();
        (i.phase, i.answer) = (p, None);
        drop(i);
        loop {
            self.check()?;
            if let Some(p) = self.own.lock().answer.take() {
                return Ok(p);
            }
            sleep(Duration::from_millis(50));
        }
    }
}

/// Rozmowa z aparatem Fujifilm, gdy jest już do niego połączenie.
pub fn fuji(dial: Dial, desk: &Desk) -> Result<Box<dyn Talk>> {
    let log = desk.log.clone();
    let s = Session::open(dial, desk.stop.clone(), Box::new(move |t| log(t)), &|x| {
        desk.phase(match x {
            Stage::Hello => Phase::Wifi,
            Stage::Consent => Phase::Consent,
            Stage::Listing => Phase::List,
        })
    })?;
    Ok(Box::new(s))
}

/// Droga do aparatu: Bluetooth, domowa sieć albo sieć aparatu, a w testach zwykłe połączenie na tym samym komputerze.
pub trait Air {
    /// Czy `find` zwraca sieci zamiast aparatów. Wtedy zawsze pytamy, którą wybrać.
    fn networks(&self) -> bool {
        false
    }
    /// Ten ze znalezionych, z którym niedawno się udało. Bierzemy go bez pytania.
    fn known(&self) -> Option<usize> {
        None
    }
    /// Nazwy znalezionych aparatów, najlepiej słyszalny pierwszy.
    fn find(&mut self, stop: &AtomicBool) -> Result<Vec<String>>;
    /// Łączy z wybranym aparatem. Może być wołane drugi raz, gdy aparat zaraz wyłączył Wi-Fi.
    fn open(&mut self, which: usize, desk: &Desk) -> Result<Box<dyn Talk>>;
    /// Wraca do poprzedniej sieci. `false`: nie udało się.
    fn back(&mut self, secs: u64) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Off,
    Search,
    /// Kilka aparatów w pobliżu, czekamy na wybór.
    Choose,
    /// Czekamy na wybór sieci aparatu.
    Network,
    /// Czekamy na hasło do sieci aparatu.
    Password,
    Bluetooth,
    Wifi,
    /// Wita się z aparatem w domowej sieci.
    Join,
    /// Aparat i okno pokazują kod, a użytkownik potwierdza, że jest taki sam.
    Pair,
    Consent,
    List,
    On,
    /// Kończy rozmowę i wraca do poprzedniej sieci.
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Wait,
    Done,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Run {
    Going,
    Halted,
    Done,
}

/// Jeden plik do pobrania.
#[derive(Clone, Debug)]
pub struct Task {
    pub handle: u32,
    /// Numer JPG tego ujęcia, do miniatury.
    pub photo: u32,
    pub name: String,
    pub raw: bool,
    pub dir: PathBuf,
}

struct Queue {
    serial: u32,
    tasks: Vec<(Task, Step)>,
    run: Run,
    at: usize,
    /// Bieżący plik: ile już jest i ile ma.
    now: (u64, u64),
    /// Bajty pobrane w tej kolejce i czas, jaki to zajęło.
    bytes: u64,
    busy: Duration,
    /// Kiedy przyszły ostatnie dane.
    fresh: Instant,
    failed: Vec<String>,
    error: Option<String>,
}

#[derive(Serialize)]
pub struct QueueView {
    /// Inny dla każdej kolejki.
    pub serial: u32,
    pub run: Run,
    /// JPG, RAW.
    pub done: [usize; 2],
    pub total: [usize; 2],
    pub now: (u64, u64),
    pub bytes: u64,
    pub secs: f32,
    /// Sekundy bez nowych danych.
    pub quiet: u64,
    pub failed: Vec<String>,
    pub error: Option<String>,
    /// Ostatni gotowy JPG.
    pub last: Option<usize>,
    /// Numer w kolejce, nazwa, numer zdjęcia, stan, czy właśnie idzie.
    pub tape: Vec<(usize, String, u32, Step, bool)>,
}

#[derive(Serialize)]
pub struct View {
    pub phase: Phase,
    pub name: String,
    pub cams: Vec<String>,
    /// Kod parowania.
    pub code: Option<String>,
    pub error: Option<String>,
    /// Inny przy każdym połączeniu.
    pub link: u32,
    pub total: usize,
    pub seen: usize,
    /// Zdjęcia, których okno jeszcze nie zna. To samo zdjęcie drugi raz znaczy, że znalazł się jego RAW.
    pub photos: Vec<Photo>,
    /// Gotowe miniatury spośród tych, o które prosi okno.
    pub ready: Vec<u32>,
    pub queue: Option<QueueView>,
}

struct Inner {
    phase: Phase,
    name: String,
    cams: Vec<String>,
    /// Wybrany aparat albo sieć. `None` w środku: szukaj jeszcze raz.
    pick: Option<Option<usize>>,
    code: Option<String>,
    /// Odpowiedź z okna, dopóki nie odbierze go wątek rozmowy.
    answer: Option<String>,
    error: Option<String>,
    link: u32,
    total: usize,
    seen: usize,
    photos: Vec<Photo>,
    thumbs: HashMap<u32, Arc<Vec<u8>>>,
    /// Zdjęcia, których miniatury aparat nie oddał.
    blank: HashSet<u32>,
    want: Vec<u32>,
    looked: Instant,
    leave: bool,
    quit: bool,
    queues: u32,
    queue: Option<Queue>,
}

pub struct Import {
    inner: Mutex<Inner>,
    /// Przerywa bieżącą operację. Co dalej, mówią `leave` i stan kolejki.
    stop: Arc<AtomicBool>,
}

impl Default for Import {
    fn default() -> Self {
        let inner = Inner {
            phase: Phase::Off,
            name: String::new(),
            cams: vec![],
            pick: None,
            code: None,
            answer: None,
            error: None,
            link: 0,
            total: 0,
            seen: 0,
            photos: vec![],
            thumbs: HashMap::new(),
            blank: HashSet::new(),
            want: vec![],
            looked: Instant::now(),
            leave: false,
            quit: false,
            queues: 0,
            queue: None,
        };
        Self { inner: Mutex::new(inner), stop: Arc::default() }
    }
}

impl Queue {
    fn next(&self) -> Option<usize> {
        self.tasks.iter().position(|t| t.1 == Step::Wait)
    }
    fn view(&self) -> QueueView {
        let (mut done, mut total, mut last) = ([0; 2], [0; 2], None);
        for (n, (t, step)) in self.tasks.iter().enumerate() {
            total[t.raw as usize] += 1;
            if *step == Step::Done {
                done[t.raw as usize] += 1;
                if !t.raw {
                    last = Some(n);
                }
            }
        }
        let going = self.run != Run::Done;
        let from = self.at.saturating_sub(2).min(self.tasks.len().saturating_sub(TAPE));
        let tape = self
            .tasks
            .iter()
            .enumerate()
            .skip(from)
            .take(TAPE)
            .map(|(n, (t, step))| (n, t.name.clone(), t.photo, *step, going && n == self.at && *step == Step::Wait))
            .collect();
        QueueView {
            serial: self.serial,
            run: self.run,
            done,
            total,
            now: self.now,
            bytes: self.bytes,
            secs: self.busy.as_secs_f32(),
            quiet: self.fresh.elapsed().as_secs(),
            failed: self.failed.clone(),
            error: self.error.clone(),
            last,
            tape,
        }
    }
}

impl Import {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn phase(&self, p: Phase) {
        self.lock().phase = p;
    }

    /// Czy trwa rozmowa z aparatem. Komputer może być wtedy w jego sieci.
    pub fn working(&self) -> bool {
        self.lock().phase != Phase::Off
    }
    /// Stan dla okna, które zna już `from` zdjęć z połączenia `link` i chce miniatur `want`. `open`: ekran importu jest widoczny.
    pub fn view(&self, link: u32, from: usize, want: Vec<u32>, open: bool) -> View {
        let mut i = self.lock();
        if open {
            i.looked = Instant::now();
        }
        let ready = want.iter().copied().filter(|h| i.thumbs.contains_key(h)).collect();
        i.want = want;
        let from = if link == i.link { from.min(i.photos.len()) } else { 0 };
        View {
            phase: i.phase,
            name: i.name.clone(),
            cams: i.cams.clone(),
            code: i.code.clone().filter(|_| i.phase == Phase::Pair),
            error: i.error.clone(),
            link: i.link,
            total: i.total,
            seen: i.seen,
            photos: i.photos[from..].to_vec(),
            ready,
            queue: i.queue.as_ref().map(Queue::view),
        }
    }
    pub fn thumb(&self, handle: u32) -> Option<Arc<Vec<u8>>> {
        self.lock().thumbs.get(&handle).cloned()
    }
    /// Folder i nazwa pobranego już pliku.
    pub fn file(&self, serial: u32, n: usize) -> Option<(PathBuf, String)> {
        let i = self.lock();
        i.queue.as_ref().filter(|q| q.serial == serial)?.tasks.get(n).filter(|t| t.1 == Step::Done).map(|(t, _)| (t.dir.clone(), t.name.clone()))
    }
    pub fn photos(&self, handles: &[u32]) -> Vec<Photo> {
        let i = self.lock();
        let by: HashMap<u32, &Photo> = i.photos.iter().map(|p| (p.handle, p)).collect();
        handles.iter().filter_map(|h| by.get(h).map(|p| (*p).clone())).collect()
    }

    /// Zaczyna łączenie w osobnym wątku. `changed` dostaje znać, gdy w folderach przybyło zdjęć.
    pub fn connect<A: Air>(
        self: &Arc<Self>,
        air: impl FnOnce() -> A + Send + 'static,
        log: impl Fn(&str) + Send + Sync + 'static,
        changed: impl Fn() + Send + 'static,
    ) -> std::result::Result<(), String> {
        {
            let mut i = self.lock();
            if i.phase != Phase::Off {
                return Err("Połączenie z aparatem już trwa".into());
            }
            if i.quit {
                return Err("Program się zamyka".into());
            }
            (i.phase, i.error, i.pick, i.leave) = (Phase::Search, None, None, false);
            i.cams.clear();
            i.name.clear();
            (i.code, i.answer) = (None, None);
            i.looked = Instant::now();
            self.stop.store(false, SeqCst);
        }
        let own = self.clone();
        std::thread::spawn(move || {
            let (mut air, log): (A, Say) = (air(), Arc::new(log));
            let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| own.talk(&mut air, &log, &changed)))
                .unwrap_or_else(|_| Err(Fault::Odd("błąd programu".into())));
            own.phase(Phase::Closing);
            match &end {
                Ok(()) | Err(Fault::Stopped) => log("koniec połączenia"),
                Err(e) => log(&format!("BŁĄD: {e}")),
            }
            let quit = own.lock().quit;
            let home = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| air.back(if quit { 6 } else { 30 }))).unwrap_or(false);
            drop(air);
            let mut i = own.lock();
            i.error = match end {
                Ok(()) | Err(Fault::Stopped) => i.error.take(),
                Err(e) => Some(e.to_string()),
            };
            if !home {
                log("nie udało się wrócić do poprzedniej sieci");
                let back = "Nie udało się wrócić do poprzedniej sieci. Wybierz ją w Windows.";
                i.error = Some(i.error.take().map_or(back.into(), |e| format!("{e} {back}")));
            }
            if let Some(q) = i.queue.as_mut().filter(|q| q.run == Run::Going) {
                q.run = Run::Halted;
            }
            i.phase = Phase::Off;
            drop(i);
            changed();
        });
        Ok(())
    }
    /// Wybiera aparat albo sieć z listy. `None`: szukaj jeszcze raz.
    pub fn choose(&self, which: Option<usize>) {
        let mut i = self.lock();
        if matches!(i.phase, Phase::Choose | Phase::Network) && which.is_none_or(|n| n < i.cams.len()) {
            i.pick = Some(which);
        }
    }
    /// Hasło z ekranu aparatu albo zgoda na parowanie, gdy kody są takie same.
    pub fn answer(&self, text: String) {
        let mut i = self.lock();
        if matches!(i.phase, Phase::Password | Phase::Pair) {
            i.answer = Some(text);
        }
    }
    /// Kończy rozmowę. Pobrane pliki zostają, a resztę kolejki można dokończyć później.
    pub fn leave(&self) {
        let mut i = self.lock();
        i.leave = true;
        if let Some(q) = i.queue.as_mut().filter(|q| q.run == Run::Going) {
            q.run = Run::Halted;
        }
        self.stop.store(true, SeqCst);
    }
    /// Zatrzymuje pobieranie, a połączenie zostawia.
    pub fn halt(&self) {
        {
            let mut i = self.lock();
            if i.phase == Phase::On {
                if let Some(q) = i.queue.as_mut().filter(|q| q.run == Run::Going) {
                    q.run = Run::Halted;
                    self.stop.store(true, SeqCst);
                }
                return;
            }
        }
        self.leave();
    }
    /// Nowa kolejka. Pliki idą w podanej kolejności.
    pub fn start(&self, tasks: Vec<Task>) -> std::result::Result<(), String> {
        let mut i = self.lock();
        if i.phase != Phase::On || i.leave {
            return Err("Aparat nie jest już połączony. Połącz się jeszcze raz.".into());
        }
        if i.queue.as_ref().is_some_and(|q| q.run == Run::Going) {
            return Err("Poprzednie pobieranie jeszcze trwa".into());
        }
        i.queues += 1;
        let serial = i.queues;
        i.queue = Some(Queue {
            serial,
            tasks: tasks.into_iter().map(|t| (t, Step::Wait)).collect(),
            run: Run::Going,
            at: 0,
            now: (0, 0),
            bytes: 0,
            busy: Duration::ZERO,
            fresh: Instant::now(),
            failed: vec![],
            error: None,
        });
        Ok(())
    }
    /// Wznawia przerwaną kolejkę, razem z plikami, które się nie udały. `false`: trzeba się najpierw połączyć.
    pub fn resume(&self) -> std::result::Result<bool, String> {
        let mut i = self.lock();
        if !matches!(i.phase, Phase::On | Phase::Off) {
            return Err("Poczekaj, aż skończy się poprzednie połączenie".into());
        }
        let on = i.phase == Phase::On;
        let q = i.queue.as_mut().filter(|q| q.run != Run::Going && q.tasks.iter().any(|t| t.1 != Step::Done)).ok_or("Nie ma czego dokończyć")?;
        for t in q.tasks.iter_mut().filter(|t| t.1 == Step::Failed) {
            t.1 = Step::Wait;
        }
        (q.run, q.error, q.fresh) = (Run::Going, None, Instant::now());
        q.failed.clear();
        Ok(on)
    }
    /// Zamykanie programu: kończy rozmowę i czeka, aż komputer wróci do swojej sieci.
    pub fn finish(&self) {
        self.lock().quit = true;
        self.leave();
        let start = Instant::now();
        while self.working() && start.elapsed().as_secs() < 25 {
            sleep(Duration::from_millis(50));
        }
    }

    fn talk(&self, air: &mut dyn Air, log: &Say, changed: &dyn Fn()) -> Result<()> {
        let which = loop {
            self.phase(Phase::Search);
            let cams = air.find(&self.stop)?;
            self.check()?;
            if let Some(n) = self.which(cams, air)? {
                break n;
            }
        };
        let desk = Desk { own: self, stop: self.stop.clone(), log: log.clone() };
        let mut s = match air.open(which, &desk) {
            // aparat potrafi wyłączyć Wi-Fi zaraz po połączeniu, a za drugim razem działa
            Err(Fault::Gone) => {
                log("aparat wyłączył Wi-Fi, łączę się jeszcze raz");
                air.open(which, &desk)?
            }
            r => r?,
        };
        if let Some(name) = s.name() {
            self.lock().name = name;
        }
        let done = self.serve(s.as_mut(), log.as_ref(), changed);
        log(&format!("wznowień połączenia: {}", s.again()));
        if self.lock().phase == Phase::On {
            self.phase(Phase::Closing);
        }
        s.end();
        done
    }
    fn check(&self) -> Result<()> {
        if self.lock().leave { Err(Fault::Stopped) } else { Ok(()) }
    }
    /// Aparat, z którym się łączymy. `None`: szukamy jeszcze raz.
    fn which(&self, cams: Vec<String>, air: &dyn Air) -> Result<Option<usize>> {
        let (networks, mut pick) = (air.networks(), air.known().map(Some));
        if cams.is_empty() && !networks {
            return Err(Fault::Needs("Nie znaleziono aparatu. Sprawdź, czy jest włączony, ma włączony Bluetooth i czy telefon się z nim nie połączył.".into()));
        }
        if cams.len() == 1 && !networks {
            pick = Some(Some(0));
        }
        {
            let mut i = self.lock();
            (i.cams, i.pick) = (cams, pick);
            if pick.is_none() {
                i.phase = if networks { Phase::Network } else { Phase::Choose };
            }
        }
        loop {
            self.check()?;
            let mut i = self.lock();
            if let Some(n) = i.pick {
                i.phase = Phase::Search;
                i.name = n.and_then(|n| i.cams.get(n).cloned()).unwrap_or_default();
                return Ok(n);
            }
            drop(i);
            sleep(Duration::from_millis(50));
        }
    }

    fn serve(&self, s: &mut dyn Talk, log: &dyn Fn(&str), changed: &dyn Fn()) -> Result<()> {
        self.phase(Phase::List);
        let handles = s.list()?;
        {
            let mut i = self.lock();
            i.link += 1;
            i.photos.clear();
            i.thumbs.clear();
            i.blank.clear();
            i.want.clear();
            (i.total, i.seen, i.phase, i.looked) = (handles.len(), 0, Phase::On, Instant::now());
        }
        let (mut next, mut heard) = (0, Instant::now());
        loop {
            self.stop.store(false, SeqCst);
            let (going, want) = {
                let mut i = self.lock();
                if i.leave {
                    return Ok(());
                }
                let going = i.queue.as_ref().is_some_and(|q| q.run == Run::Going);
                if !going && i.looked.elapsed() > IDLE {
                    i.error = Some("Rozłączono aparat, bo przez dłuższą chwilę nic się nie działo.".into());
                    return Ok(());
                }
                (going, i.want.iter().copied().find(|h| !i.thumbs.contains_key(h) && !i.blank.contains(h)))
            };
            let step = if going {
                // po pobraniu wszystkiego oddajemy komputerowi jego sieć
                match self.load(s, log, changed) {
                    Ok(true) => return Ok(()),
                    r => r.map(|_| ()),
                }
            } else if let Some(h) = want {
                s.small(h).map(|t| {
                    let mut i = self.lock();
                    match t {
                        Some(t) => {
                            i.thumbs.insert(h, Arc::new(t));
                        }
                        None => {
                            i.blank.insert(h);
                        }
                    }
                })
            } else if let Some(h) = handles.get(next).copied() {
                s.photo(h).map(|photo| {
                    next += 1;
                    let mut i = self.lock();
                    i.seen = next;
                    i.photos.extend(photo);
                })
            } else if heard.elapsed() > ALIVE {
                s.beat()
            } else {
                sleep(Duration::from_millis(40));
                continue;
            };
            heard = Instant::now();
            match step {
                Ok(()) | Err(Fault::Stopped) => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// Pobiera kolejkę. `true`: do końca, `false`: przerwano. Błąd oznacza utratę połączenia.
    fn load(&self, s: &mut dyn Talk, log: &dyn Fn(&str), changed: &dyn Fn()) -> Result<bool> {
        let mut streak = 0;
        loop {
            self.stop.store(false, SeqCst);
            let (n, task) = {
                let mut i = self.lock();
                let leave = i.leave;
                let Some(q) = i.queue.as_mut().filter(|q| !leave && q.run == Run::Going) else { return Ok(false) };
                let Some(n) = q.next() else {
                    q.run = Run::Done;
                    log(&format!("pobrano: {} MB w {:.0} s, nieudanych plików: {}", q.bytes / 1_000_000, q.busy.as_secs_f32(), q.failed.len()));
                    drop(i);
                    changed();
                    return Ok(true);
                };
                (q.at, q.now) = (n, (0, 0));
                (n, q.tasks[n].0.clone())
            };
            let (mut clock, mut before) = (Instant::now(), None);
            let r = save(s, task.handle, Some(&task.name), &task.dir, &mut |item, got| {
                if let Some(q) = &mut self.lock().queue {
                    q.now = (got, item.size);
                    q.bytes += got - before.replace(got).unwrap_or(got);
                    q.fresh = Instant::now();
                    q.busy += clock.elapsed();
                    clock = Instant::now();
                }
            });
            let mut i = self.lock();
            let Some(q) = i.queue.as_mut() else { return Ok(false) };
            let fault = match r {
                Err(Fault::Stopped) => continue,
                Ok(_) => {
                    q.tasks[n].1 = Step::Done;
                    streak = 0;
                    None
                }
                Err(e) if matches!(e, Fault::Lost(_) | Fault::Gone) || !s.alive() => {
                    q.run = Run::Halted;
                    return Err(e);
                }
                Err(e @ Fault::Disk(_)) => Some((e.to_string(), true)),
                Err(e) => {
                    q.tasks[n].1 = Step::Failed;
                    q.failed.push(format!("{}: {e}", task.name));
                    streak += 1;
                    Some((format!("{}: {e}", task.name), streak >= STREAK))
                }
            };
            let last_jpg = !task.raw && !q.tasks.iter().any(|t| !t.0.raw && t.1 == Step::Wait) && q.next().is_some();
            let halt = fault.as_ref().is_some_and(|f| f.1);
            if halt {
                q.run = Run::Halted;
                q.error = fault.as_ref().map(|f| f.0.clone());
            }
            drop(i);
            if let Some((e, _)) = fault {
                log(&format!("BŁĄD: pobieranie: {e}"));
            }
            if last_jpg || halt {
                changed();
            }
            if halt {
                return Ok(false);
            }
        }
    }
}

/// Prawdziwa droga: Bluetooth budzi Wi-Fi, a potem komputer przechodzi do sieci aparatu.
#[cfg(windows)]
#[derive(Default)]
pub struct Radio {
    found: Vec<crate::ble::Found>,
    /// Połączenie Bluetooth trzymane do końca pobierania.
    awake: Option<crate::ble::Awake>,
    wifi: Option<Arc<crate::wifi::Wifi>>,
}
#[cfg(windows)]
impl Air for Radio {
    fn find(&mut self, stop: &AtomicBool) -> Result<Vec<String>> {
        self.found = crate::ble::find(30, stop)?;
        self.found.sort_by_key(|f| std::cmp::Reverse(f.signal));
        Ok(self.found.iter().map(|f| f.name.clone()).collect())
    }
    fn open(&mut self, which: usize, desk: &Desk) -> Result<Box<dyn Talk>> {
        desk.phase(Phase::Bluetooth);
        // druga próba zaczyna od zera, tak jak ręczne „Spróbuj jeszcze raz”
        self.awake = None;
        let old = self.wifi.take();
        if let Some(w) = &old {
            w.back(8);
        }
        let (net, awake) = match crate::ble::wake(&self.found[which], &desk.stop, &|t| (desk.log)(t)) {
            Ok(x) => x,
            Err(e) => {
                self.wifi = old;
                return Err(e);
            }
        };
        self.awake = Some(awake);
        let wifi = Arc::new(crate::wifi::Wifi::new(net, desk.stop.clone())?.or_before(old.as_deref()));
        self.wifi = Some(wifi.clone());
        desk.phase(Phase::Wifi);
        fuji(wifi.dial(), desk)
    }
    fn back(&mut self, secs: u64) -> bool {
        self.wifi.take().is_none_or(|w| w.back(secs) || !w.can_return())
    }
}
