//! Próba z prawdziwym aparatem: szuka go, budzi Wi-Fi, sprawdza listę RAW i pobiera najwyżej kilka.
//! Zdjęcia i raport trafiają do `target/proba-aparatu`. W raporcie nie ma nazwy sieci, hasła ani adresów.
//! `proba-aparatu --sprawdz` tylko sprawdza komputer: niczego nie łączy.
#[cfg(windows)]
fn main() {
    windows::main();
}
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod windows {
    use photoselector_camera::fetch::{Saved, save};
    use photoselector_camera::session::{Item, Kind, STEP, Session, Stage};
    use photoselector_camera::{Fault, Network, Result, ble, wifi::Wifi};
    use std::fs::File;
    use std::io::{BufRead, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::Instant;

    /// Więcej próba nie pobierze, choćby na karcie było 100 GB.
    const LIMIT: u64 = 800_000_000;

    static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();
    /// Ctrl+C kończy po dobroci, żeby wrócić do poprzedniej sieci.
    unsafe extern "system" fn ctrl(_: u32) -> i32 {
        if let Some(s) = STOP.get() {
            s.store(true, SeqCst);
        }
        1
    }

    struct Report {
        file: Mutex<File>,
        start: Instant,
    }
    impl Report {
        /// Na ekran i do pliku.
        fn say(&self, text: &str) {
            println!("{text}");
            self.note(text);
        }
        /// Tylko do pliku.
        fn note(&self, text: &str) {
            let mut f = self.file.lock().unwrap_or_else(|e| e.into_inner());
            let _ = writeln!(f, "{:7.2} s  {text}", self.start.elapsed().as_secs_f32()).and_then(|_| f.flush());
        }
    }

    pub fn main() {
        let dir =
            std::env::current_exe().ok().and_then(|p| Some(p.parent()?.parent()?.join("proba-aparatu"))).unwrap_or_else(|| PathBuf::from("proba-aparatu"));
        let photos = dir.join("zdjecia");
        let file = std::fs::create_dir_all(&photos).and_then(|_| File::create(dir.join("raport.txt")));
        let file = match file {
            Ok(f) => f,
            Err(e) => return println!("Nie udało się utworzyć raportu: {e}"),
        };
        let r = Arc::new(Report { file: Mutex::new(file), start: Instant::now() });
        let stop = STOP.get_or_init(Arc::default).clone();
        // SAFETY: funkcja żyje przez cały czas działania programu.
        unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(ctrl), 1) };
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.iter().any(|a| a == "--sprawdz") {
            return check(&r, &stop);
        }
        let series = args.iter().find_map(|a| a.parse().ok()).unwrap_or(3).min(50);
        println!(
            "Próba importu z aparatu.\n\n1. Włącz aparat z kartą. Na telefonie zamknij aplikację Fujifilm.\n2. Komputer na chwilę przejdzie na Wi-Fi aparatu, więc zniknie internet. Na końcu sam wróci.\n3. Pobiorę tylko {series} najnowsze RAW i jeden JPG, razem około 100 MB.\n   Na karcie nic się nie zmieni. Kopie trafią do:\n   {}\n\nNaciśnij Enter, żeby zacząć.",
            photos.display()
        );
        let _ = std::io::stdin().lock().read_line(&mut String::new());
        match trial(&r, &photos, series, &stop) {
            Ok(()) => r.say("\nPróba zakończona powodzeniem."),
            Err(e) => r.say(&format!("\nPróba przerwana. {e}")),
        }
        println!("Raport: {}\nNaciśnij Enter, żeby zamknąć okno.", dir.join("raport.txt").display());
        let _ = std::io::stdin().lock().read_line(&mut String::new());
    }

    /// Bez łączenia z czymkolwiek: czy Windows daje dostęp do Bluetooth i Wi-Fi.
    fn check(r: &Report, stop: &Arc<AtomicBool>) {
        match Wifi::new(Network { ssid: "PhotoSelector-test".into(), password: "12345678".into() }, stop.clone()) {
            Ok(w) => r.say(&format!("Wi-Fi: dostęp jest, poprzednia sieć do przywrócenia: {}", if w.can_return() { "tak" } else { "nie" })),
            Err(e) => r.say(&format!("Wi-Fi: {e}")),
        }
        match ble::find(8, stop) {
            Ok(l) => r.say(&format!("Bluetooth: działa, aparatów w pobliżu: {}", l.len())),
            Err(e) => r.say(&format!("Bluetooth: {e}")),
        }
    }

    fn trial(r: &Arc<Report>, photos: &Path, series: usize, stop: &Arc<AtomicBool>) -> Result<()> {
        r.say("Szukam aparatu przez Bluetooth…");
        let list = ble::find(30, stop)?;
        let cam =
            list.iter().max_by_key(|c| c.signal).ok_or(Fault::Needs("Nie znaleziono aparatu. Sprawdź, czy jest włączony i ma włączony Bluetooth.".into()))?;
        r.say(&format!("Znaleziono {} ({} dBm). Uruchamiam jego Wi-Fi…", cam.name, cam.signal));
        let (net, awake) = ble::wake(cam, stop, &|t| r.note(t))?;
        let wifi = Arc::new(Wifi::new(net, stop.clone())?);
        r.say("Łączę z Wi-Fi aparatu. Internet na chwilę zniknie…");
        let done = work(r, &wifi, photos, series, stop);
        r.note(&format!("Bluetooth na końcu połączony: {}", awake.connected()));
        r.say("Wracam do poprzedniej sieci…");
        r.say(if !wifi.can_return() {
            "Przed próbą nie było połączenia Wi-Fi."
        } else if wifi.back(30) {
            "Poprzednia sieć działa."
        } else {
            "Nie udało się wrócić do poprzedniej sieci. Wybierz ją w Windows."
        });
        done
    }

    fn work(r: &Arc<Report>, wifi: &Arc<Wifi>, photos: &Path, series: usize, stop: &Arc<AtomicBool>) -> Result<()> {
        let (own, net) = (r.clone(), wifi.clone());
        let log = Box::new(move |t: &str| {
            own.note(t);
            if t.contains("połączenie") || t.contains("Utracono") {
                own.note(&net.state());
            }
        });
        let mut s = Session::open(wifi.dial(), stop.clone(), log, &|x| match x {
            Stage::Hello => r.note("powitanie"),
            Stage::Consent => r.say("Połączono. Jeśli aparat pyta o zgodę, naciśnij na nim MENU/OK."),
            Stage::Listing => r.say("Czytam listę zdjęć…"),
        })?;
        let done = photos_from(r, &mut s, photos, series);
        r.note(&format!("wznowień połączenia: {}", s.reconnects));
        s.close();
        done
    }

    fn photos_from(r: &Report, s: &mut Session, photos: &Path, series: usize) -> Result<()> {
        r.say(&format!("Plików na karcie: {}", s.handles.len()));
        // opisy najnowszych, z zapasem na filmy i zdjęcia bez pary
        let (t, take) = (Instant::now(), s.handles.iter().copied().take(30).collect::<Vec<_>>());
        let mut items: Vec<Item> = vec![];
        for h in &take {
            items.extend(s.info(*h)?);
        }
        let count = |k| items.iter().filter(|i| i.kind == k).count();
        r.say(&format!(
            "Opisy {} plików: {:.1} s. JPG {}, RAW {}, inne {}",
            take.len(),
            t.elapsed().as_secs_f32(),
            count(Kind::Jpg),
            count(Kind::Raw),
            count(Kind::Other)
        ));
        for i in items.iter().take(6) {
            r.note(&format!("numer {}, {}, {:?}, {} B, {:?}", i.handle, i.name, i.kind, i.size, i.taken));
        }
        let (t, mut got) = (Instant::now(), 0);
        let jpgs: Vec<Item> = items.iter().filter(|i| i.kind == Kind::Jpg).cloned().collect();
        for i in jpgs.iter().take(20) {
            got += s.thumb(i.handle)?.is_some() as usize;
        }
        r.say(&format!("Miniatury: {got} z {} w {:.1} s", jpgs.len().min(20), t.elapsed().as_secs_f32()));

        let raws = s.raws()?;
        r.say(&format!("RAW na karcie: {}, JPG: {}", raws.len(), s.handles.len()));
        if raws.len() < 100 {
            r.say("To za mało jak na tę kartę, więc przerywam.");
            return Ok(());
        }
        let mut items: Vec<Item> = vec![];
        for h in raws.iter().take(series.max(3)) {
            items.extend(s.info(*h)?);
        }
        for i in &items {
            r.note(&format!("numer {}, {}, {:?}, {:?}", i.handle, i.name, i.kind, i.taken));
        }
        if items.len() < 3 || items.iter().any(|i| i.kind != Kind::Raw) {
            r.say("Na liście RAW jest coś innego, więc przerywam.");
            return Ok(());
        }
        let (raw, again) = (photos.join("raw"), photos.join("jpg-drugi-raz"));
        for d in [&raw, &again] {
            std::fs::create_dir_all(d).map_err(|e| Fault::Disk(e.to_string()))?;
        }
        // gdy duże kawałki kiedyś zawiodły, następna próba idzie od razu małymi
        let mark = photos.with_file_name("male-kawalki.txt");
        let (full, mut left) = (s.step, LIMIT);
        r.note(&format!("największy kawałek: {full} B"));
        if mark.exists() {
            s.step = STEP;
        } else {
            let _ = std::fs::write(&mark, "");
        }
        r.say(&format!("\nPobieram RAW kawałkami po {} B:", s.step));
        copy(r, s, &items[1..2], &raw, &mut left)?;
        let _ = std::fs::remove_file(&mark);
        r.say("Dokańczam RAW przerwany w poprzedniej próbie:");
        copy(r, s, &items[..1], &raw, &mut left)?;
        r.say("Jeden JPG tak samo, do porównania z pobranym wcześniej:");
        copy(r, s, &jpgs[..1], &again, &mut left)?;
        if let (Ok(a), Ok(b)) = (std::fs::read(again.join(&jpgs[0].name)), std::fs::read(photos.join(&jpgs[0].name))) {
            r.say(if a == b { "JPG identyczny." } else { "JPG różni się od poprzedniego!" });
        }
        s.step = STEP;
        r.say(&format!("Reszta RAW kawałkami po {STEP} B:"));
        copy(r, s, &items[2..], &raw, &mut left)
    }

    fn copy(r: &Report, s: &mut Session, items: &[Item], photos: &Path, left: &mut u64) -> Result<()> {
        let (all, mut bytes) = (Instant::now(), 0u64);
        for (n, i) in items.iter().enumerate() {
            if *left < 60_000_000 {
                r.say("\nLimit próby osiągnięty, resztę pomijam.");
                break;
            }
            let t = Instant::now();
            match save(s, i.handle, None, photos, &mut |x, got| {
                print!("\r{} z {}  {}  {}%   ", n + 1, items.len(), x.name, got * 100 / x.size.max(1));
                let _ = std::io::stdout().flush();
            }) {
                Ok(Saved::New(_, got)) => {
                    bytes += got;
                    *left = left.saturating_sub(got);
                    r.note(&format!("{} {} B w {:.2} s, {:.1} MB/s", i.name, got, t.elapsed().as_secs_f32(), got as f32 / 1e6 / t.elapsed().as_secs_f32()));
                }
                Ok(Saved::Already(_)) => r.note(&format!("{} już było", i.name)),
                Err(e @ (Fault::Taken(_) | Fault::Refused(..))) => r.say(&format!("\n{}: {e}", i.name)),
                Err(e) => {
                    println!();
                    return Err(e);
                }
            }
        }
        if !items.is_empty() {
            println!();
            let secs = all.elapsed().as_secs_f32();
            r.say(&format!("Do {} plików, {:.0} MB w {secs:.0} s, średnio {:.1} MB/s", items.len(), bytes as f32 / 1e6, bytes as f32 / 1e6 / secs.max(0.01)));
        }
        Ok(())
    }
}
