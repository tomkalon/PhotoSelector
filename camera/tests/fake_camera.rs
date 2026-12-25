//! Pobieranie z atrapy aparatu: prawdziwe TCP na tym komputerze, zmyślone zdjęcia.
mod fake;
use fake::*;
use photoselector_camera::Fault;
use photoselector_camera::fetch::{Saved, save};
use photoselector_camera::session::{Dial, Kind, Session, Stage};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

fn open(dial: Dial) -> Session {
    Session::open(dial, Arc::default(), Box::new(|_| {}), &|_| {}).unwrap()
}

#[test]
fn a_long_queue_survives_cuts() {
    let names: Vec<(u32, &'static str, Vec<u8>)> = (0..24u32)
        .flat_map(|i| {
            [(false, "JPG", 700_001), (true, "RAF", 2_300_000)].map(|(raw, ext, len)| {
                (i * 2 + raw as u32 + 1, &*Box::leak(format!("DSCF{:04}.{ext}", 100 + i).into_boxed_str()), photo(raw, len + i as usize * 77))
            })
        })
        .collect();
    let (card, dial) =
        camera(Card { files: names, refuse_hello: 1.into(), ask: 2.into(), cut: vec![3, 4, 20, 41].into(), short: vec![7, 30].into(), ..Default::default() });
    let stages = Mutex::new(vec![]);
    let mut s = Session::open(dial, Arc::default(), Box::new(|_| {}), &|x| stages.lock().unwrap().push(x)).unwrap();
    assert_eq!(*stages.lock().unwrap(), [Stage::Hello, Stage::Consent, Stage::Listing]);
    assert_eq!(s.handles, (1..=48).rev().collect::<Vec<_>>());
    let i = s.info(2).unwrap().unwrap();
    assert_eq!((&*i.name, i.kind, i.taken.as_deref()), ("DSCF0100.RAF", Kind::Raw, Some("20261218T173000")));
    assert!(s.info(999).unwrap().is_none() && s.thumb(1).unwrap().is_some());
    let dir = folder("kolejka");
    for h in s.handles.clone() {
        assert!(matches!(save(&mut s, h, None, &dir, &mut |_, _| {}).unwrap(), Saved::New(..)));
    }
    s.keep_alive().unwrap();
    for (_, name, data) in &card.files {
        assert!(std::fs::read(dir.join(name)).unwrap() == *data, "{name}");
    }
    assert_eq!((std::fs::read_dir(&dir).unwrap().count(), s.reconnects), (48, 4));
    // drugi raz niczego nie pobiera, a obcego pliku nie rusza
    let before = card.bytes.load(SeqCst);
    assert!(matches!(save(&mut s, 1, None, &dir, &mut |_, _| {}).unwrap(), Saved::Already(_)));
    std::fs::write(dir.join("DSCF0100.JPG"), "moje").unwrap();
    assert_eq!(save(&mut s, 1, None, &dir, &mut |_, _| {}).unwrap_err(), Fault::Taken("DSCF0100.JPG".into()));
    assert_eq!((card.bytes.load(SeqCst), &std::fs::read(dir.join("DSCF0100.JPG")).unwrap()[..]), (before, &b"moje"[..]));
    s.close();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn stopped_download_goes_on_from_the_same_place() {
    let data = photo(true, 5 << 20);
    let (card, dial) = camera(Card { files: vec![(1, "DSCF0001.RAF", data.clone())], ..Default::default() });
    let dir = folder("przerwane");
    let stop = Arc::new(AtomicBool::new(false));
    let mut s = Session::open(dial, stop.clone(), Box::new(|_| {}), &|_| {}).unwrap();
    assert_eq!(
        save(&mut s, 1, None, &dir, &mut |_, got| if got >= 3 << 20 {
            stop.store(true, SeqCst)
        })
        .unwrap_err(),
        Fault::Stopped
    );
    // niepełny plik nie udaje zdjęcia
    assert!(!dir.join("DSCF0001.RAF").exists() && std::fs::read_dir(&dir).unwrap().count() == 1);
    stop.store(false, SeqCst);
    let before = card.bytes.load(SeqCst);
    assert_eq!(save(&mut s, 1, None, &dir, &mut |_, _| {}).unwrap(), Saved::New(dir.join("DSCF0001.RAF"), 2 << 20));
    // reszta i 4 KB z początku, bez których aparat nie zacznie od środka
    assert_eq!(card.bytes.load(SeqCst) - before, (2 << 20) + 4096);
    assert!(std::fs::read(dir.join("DSCF0001.RAF")).unwrap() == data && std::fs::read_dir(&dir).unwrap().count() == 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn raws_are_listed_with_a_filter_and_come_in_portions() {
    const PORTION: usize = (3 << 20) - 32;
    let files =
        || vec![(1, "DSCF0001.RAF", photo(true, (7 << 20) + 77)), (2, "DSCF0001.JPG", photo(false, (4 << 20) + 5)), (3, "DSCF0002.JPG", photo(false, 5000))];
    for (step, cut) in [(0, vec![]), (1 << 20, vec![]), (0, vec![1, 4]), (1 << 20, vec![2, 7])] {
        let (card, dial) = camera(Card { files: files(), hidden: vec![1], portion: PORTION, cut: cut.into(), ..Default::default() });
        let mut s = open(dial);
        assert_eq!((s.handles.clone(), s.step as usize), (vec![3, 2], PORTION));
        assert_eq!((s.raws().unwrap(), &s.handles[..]), (vec![1], &[3, 2][..]));
        if step > 0 {
            s.step = step;
        }
        let dir = folder(&format!("porcje{step}-{}", card.cut.lock().unwrap().len()));
        for (h, name, data) in &card.files {
            save(&mut s, *h, None, &dir, &mut |_, _| {}).unwrap();
            assert!(std::fs::read(dir.join(name)).unwrap() == *data, "{name}");
        }
        // przerwany wcześniej: wznawia od początku porcji
        std::fs::remove_file(dir.join("DSCF0001.RAF")).unwrap();
        let data = &card.files[0].2;
        std::fs::write(dir.join(format!("DSCF0001.RAF.{}.part", data.len())), &data[..PORTION + 1000]).unwrap();
        assert_eq!(save(&mut s, 1, None, &dir, &mut |_, _| {}).unwrap(), Saved::New(dir.join("DSCF0001.RAF"), (data.len() - PORTION) as u64));
        assert!(std::fs::read(dir.join("DSCF0001.RAF")).unwrap() == *data);
        s.close();
        assert!(!card.filtered.load(SeqCst));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn empty_pieces_are_asked_for_again() {
    let data = photo(true, (6 << 20) + 77);
    for (empty, ok) in [((2..5).collect::<Vec<_>>(), true), ((3..99).collect(), false)] {
        let (_, dial) = camera(Card { files: vec![(1, "DSCF0001.RAF", data.clone())], empty: empty.into(), ..Default::default() });
        let dir = folder(&format!("puste{ok}"));
        assert_eq!(save(&mut open(dial), 1, None, &dir, &mut |_, _| {}).is_ok(), ok);
        assert!(!ok || std::fs::read(dir.join("DSCF0001.RAF")).unwrap() == data);
        assert_eq!(dir.join("DSCF0001.RAF").exists(), ok);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_broken_file_is_not_kept() {
    let (_, dial) = camera(Card { files: vec![(1, "DSCF0001.RAF", vec![0; 4000])], ..Default::default() });
    let dir = folder("uszkodzone");
    assert!(matches!(save(&mut open(dial), 1, None, &dir, &mut |_, _| {}).unwrap_err(), Fault::Odd(_)));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn opening_gets_past_cuts_and_steps_the_camera_hates() {
    let card = |hang| Card { files: vec![(1, "DSCF0001.JPG", photo(false, 5000))], hang_up: Mutex::new(vec![hang]), ..Default::default() };
    // przypadkowe zerwanie: druga próba przechodzi te same kroki
    let (c, dial) = camera(card((0x9054, 0, 1)));
    assert_eq!((open(dial).handles, c.greetings.load(SeqCst)), (vec![1], 2));
    // za każdym razem po tym samym kroku: trzecia próba go omija
    for step in [(0x9054, 0, 99), (0x1015, 0xdf28, 99), (0x9050, 0, 99)] {
        let (c, dial) = camera(card(step));
        assert_eq!((open(dial).handles, c.greetings.load(SeqCst)), (vec![1], 3), "{step:x?}");
    }
    // bez obowiązkowego kroku nie ma sesji, ale próby się kończą
    let (_, dial) = camera(card((0x1002, 0, 99)));
    assert!(Session::open(dial, Arc::default(), Box::new(|_| {}), &|_| {}).is_err());
}
