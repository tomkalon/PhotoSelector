//! Cały import na atrapie aparatu: łączenie, lista, miniatury, kolejka, przerwanie i dokończenie.
mod fake;
use fake::*;
use photoselector_camera::import::{Air, Desk, Import, Phase, Run, Step, Task, View, fuji};
use photoselector_camera::session::Dial;
use photoselector_camera::talk::Talk;
use photoselector_camera::{Fault, Result};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Wire {
    names: Vec<&'static str>,
    /// Po jednym na każde obudzenie.
    dial: Vec<Dial>,
    home: Arc<AtomicUsize>,
}
impl Air for Wire {
    fn find(&mut self, _: &AtomicBool) -> Result<Vec<String>> {
        Ok(self.names.iter().map(|n| n.to_string()).collect())
    }
    fn open(&mut self, which: usize, desk: &Desk) -> Result<Box<dyn Talk>> {
        assert_eq!(self.names[which], "X-S20");
        if self.dial.is_empty() { Err(Fault::Needs("brak".into())) } else { fuji(self.dial.remove(0), desk) }
    }
    fn back(&mut self, _: u64) -> bool {
        self.home.fetch_add(1, SeqCst);
        true
    }
}

fn until(i: &Import, what: &str, f: impl Fn(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let v = i.view(0, 0, vec![], true);
        if f(&v) {
            return v;
        }
        assert!(start.elapsed().as_secs() < 40, "{what}: {:?} {:?}", v.phase, v.error);
        std::thread::sleep(Duration::from_millis(5));
    }
}
/// Jak w X-S20: RAW ma numer o jeden mniejszy niż JPG i jest na liście tylko z filtrem. Zdjęcie 3 nie ma RAW.
fn card(delay: u64) -> Card {
    let mut c = Card { portion: 1 << 21, delay, ..Default::default() };
    for n in 0..6u32 {
        let name = |ext: &str| &*Box::leak(format!("DSCF{:04}.{ext}", 200 + n).into_boxed_str());
        if n != 3 {
            c.files.push((n * 2 + 1, name("RAF"), photo(true, 2_600_000 + n as usize)));
            c.hidden.push(n * 2 + 1);
        }
        c.files.push((n * 2 + 2, name("JPG"), photo(false, 1_500_000 + n as usize)));
    }
    c
}
fn connect(i: &Arc<Import>, names: &[&'static str], dial: Dial) -> (Arc<AtomicUsize>, Arc<AtomicUsize>) {
    connect_many(i, names, vec![dial])
}
fn connect_many(i: &Arc<Import>, names: &[&'static str], dial: Vec<Dial>) -> (Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let (home, news) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (w, n) = (Wire { names: names.to_vec(), dial, home: home.clone() }, news.clone());
    i.connect(
        move || w,
        |_| {},
        move || {
            n.fetch_add(1, SeqCst);
        },
    )
    .unwrap();
    (home, news)
}
/// Najpierw JPG, potem RAW.
fn queue(i: &Import, v: &View, dir: &Path) -> Vec<Task> {
    let photos = i.photos(&v.photos.iter().map(|p| p.handle).collect::<Vec<_>>());
    let jpg = photos.iter().map(|p| Task { handle: p.handle, photo: p.handle, name: p.name.clone(), raw: false, dir: dir.into() });
    jpg.chain(photos.iter().filter_map(|p| Some(Task { handle: p.raw?, photo: p.handle, name: p.name.replace("JPG", "RAF"), raw: true, dir: dir.into() })))
        .collect()
}

#[test]
fn a_queue_can_be_stopped_and_finished() {
    let i = Arc::new(Import::default());
    let (card, dial) = camera(card(15));
    let (home, news) = connect(&i, &["X-T5", "X-S20"], dial);
    assert!(i.connect(|| -> Wire { unreachable!() }, |_| {}, || {}).is_err());
    assert_eq!(until(&i, "wybór", |v| v.phase == Phase::Choose).cams, ["X-T5", "X-S20"]);
    i.choose(Some(7));
    i.choose(None);
    until(&i, "drugi wybór", |v| v.phase == Phase::Choose);
    i.choose(Some(1));
    let v = until(&i, "lista", |v| v.phase == Phase::On && v.seen == 6);
    assert_eq!((v.total, &*v.name), (6, "X-S20"));
    assert_eq!(
        v.photos.iter().map(|p| (p.handle, &*p.name, p.raw)).collect::<Vec<_>>()[1..4],
        [(10, "DSCF0204.JPG", Some(9)), (8, "DSCF0203.JPG", None), (6, "DSCF0202.JPG", Some(5))]
    );
    // okno zna już 4 zdjęcia i prosi o dwie miniatury
    let start = Instant::now();
    while i.view(v.link, 4, vec![8, 2], true).ready.len() < 2 {
        assert!(start.elapsed().as_secs() < 5);
    }
    let part = i.view(v.link, 4, vec![], true);
    assert_eq!((part.photos.len(), i.thumb(8).unwrap()[0], i.thumb(4)), (2, 0xff, None));

    let dir = folder("import");
    let tasks = queue(&i, &v, &dir);
    i.start(tasks.clone()).unwrap();
    assert!(i.start(tasks).is_err());
    until(&i, "początek", |v| v.queue.as_ref().unwrap().done[0] >= 2);
    i.halt();
    std::thread::sleep(Duration::from_millis(100));
    let v = i.view(0, 0, vec![], true);
    let q = v.queue.unwrap();
    assert_eq!((v.phase, q.run, q.total), (Phase::On, Run::Halted, [6, 5]));
    assert!(q.done[0] < 6 && q.tape.iter().all(|t| !t.4 || t.3 == Step::Wait) && q.last.is_some());
    assert!(i.file(q.serial, q.last.unwrap()).unwrap().0 == dir && i.file(q.serial, 10).is_none() && i.file(q.serial + 1, 0).is_none());
    // w przerwie aparat nadal pokazuje miniatury
    while i.view(v.link, 6, vec![12], true).ready.is_empty() {}
    assert!(i.resume().unwrap());
    until(&i, "same JPG", |v| v.queue.as_ref().unwrap().done == [6, 1]);
    assert!(news.load(SeqCst) >= 1);
    let v = until(&i, "koniec", |v| v.phase == Phase::Off);
    let q = v.queue.unwrap();
    assert_eq!((q.run, q.done, q.failed.len(), v.error), (Run::Done, [6, 5], 0, None));
    assert_eq!((home.load(SeqCst), news.load(SeqCst)), (1, 3));
    for (_, name, data) in &card.files {
        assert!(std::fs::read(dir.join(name)).unwrap() == *data, "{name}");
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 11);
    assert!(i.resume().is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_lost_camera_leaves_a_queue_to_finish() {
    let i = Arc::new(Import::default());
    let (one, dial) = camera(card(10));
    connect(&i, &["X-S20"], dial);
    let v = until(&i, "lista", |v| v.phase == Phase::On && v.seen == 6);
    let dir = folder("zerwane");
    // cudzy plik o tej samej nazwie zostaje nietknięty
    std::fs::write(dir.join("DSCF0205.JPG"), "moje").unwrap();
    i.start(queue(&i, &v, &dir)).unwrap();
    until(&i, "początek", |v| v.queue.as_ref().unwrap().done[0] >= 2);
    one.dead.store(true, SeqCst);
    let v = until(&i, "zerwanie", |v| v.phase == Phase::Off);
    let q = v.queue.unwrap();
    assert!(q.run == Run::Halted && q.failed.len() == 1 && v.error.unwrap().contains("połączenie") && q.done[1] == 0);

    // po ponownym włączeniu na karcie nie ma już jednego z plików
    let mut again = card(0);
    again.files.iter_mut().find(|f| f.0 == 1).unwrap().1 = "DSCF0999.RAF";
    let (_, dial) = camera(again);
    assert!(!i.resume().unwrap());
    connect(&i, &["X-S20"], dial);
    let q = until(&i, "koniec", |v| v.phase == Phase::Off).queue.unwrap();
    assert_eq!((q.run, q.done, q.failed.len()), (Run::Done, [5, 4], 2), "{:?}", q.failed);
    assert!(std::fs::read(dir.join("DSCF0205.JPG")).unwrap() == b"moje" && !dir.join("DSCF0999.RAF").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Tak zrobił X-S20 24.12.2026: przyjął połączenie, wyłączył Wi-Fi, a po ponownym obudzeniu działał.
#[test]
fn a_camera_that_drops_its_wifi_is_woken_once_more() {
    let gone = || -> Dial { Box::new(|| Err(std::io::ErrorKind::NotConnected.into())) };
    let i = Arc::new(Import::default());
    connect_many(&i, &["X-S20"], vec![gone(), camera(card(0)).1]);
    until(&i, "druga próba", |v| v.phase == Phase::On);
    i.leave();
    until(&i, "koniec", |v| v.phase == Phase::Off);
    // tylko raz, potem decyduje użytkownik
    let (home, _) = connect_many(&i, &["X-S20"], vec![gone(), gone(), camera(card(0)).1]);
    let v = until(&i, "poddaje się", |v| v.phase == Phase::Off);
    assert!(v.error.unwrap().contains("Wi-Fi") && home.load(SeqCst) == 1);
}

#[test]
fn searching_ends_with_an_answer() {
    let i = Arc::new(Import::default());
    let nothing = || -> Dial { Box::new(|| Err(std::io::Error::other("brak"))) };
    connect(&i, &[], nothing());
    assert!(until(&i, "brak aparatu", |v| v.phase == Phase::Off).error.unwrap().contains("Nie znaleziono"));
    let (home, _) = connect(&i, &["X-T5", "X-S20"], nothing());
    until(&i, "wybór", |v| v.phase == Phase::Choose);
    i.leave();
    let v = until(&i, "przerwane", |v| v.phase == Phase::Off);
    assert_eq!((v.error, home.load(SeqCst), v.queue.is_none()), (None, 1, true));
    // w trakcie łączenia z Wi-Fi też można przerwać
    let calls = Arc::new(Mutex::new(0));
    let own = calls.clone();
    connect(
        &i,
        &["X-S20"],
        Box::new(move || {
            *own.lock().unwrap() += 1;
            Err(std::io::Error::other("brak"))
        }),
    );
    until(&i, "Wi-Fi", |v| v.phase == Phase::Wifi && *calls.lock().unwrap() > 0);
    i.finish();
    assert!(!i.working() && i.connect(|| -> Wire { unreachable!() }, |_| {}, || {}).is_err());
}
