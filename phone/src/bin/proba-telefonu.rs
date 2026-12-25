//! Próba z prawdziwym telefonem: pokazuje kod QR, odbiera zdjęcia i zapisuje, co z nich zostało po drodze.
//! Zdjęcia i raport trafiają do `target/proba-telefonu`. W raporcie nie ma adresów, kodu ani miejsca zrobienia zdjęć.
use photoselector_core::{lock, meta};
use photoselector_phone::server::{Answer, Door, Request, Server, address, random, receive, safe_name};
use photoselector_phone::{day, peek, qr, system};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Tyle próba przyjmie najwyżej, żeby nie zapełnić dysku.
const LIMIT: u64 = 3_000_000_000;
const WAYS: [&str; 4] = ["zwykły wybór", "przez pliki", "dużo naraz", "jako JPG"];

struct Trial {
    dir: PathBuf,
    report: Mutex<File>,
    start: Instant,
    taken: AtomicU64,
    rows: Mutex<Vec<Value>>,
    seen: Mutex<Vec<String>>,
}

impl Trial {
    fn note(&self, text: &str) {
        println!("{text}");
        let mut f = lock(&self.report);
        let _ = writeln!(f, "{:7.1} s  {text}", self.start.elapsed().as_secs_f32()).and_then(|_| f.flush());
    }

    fn phone(&self, r: &mut Request) -> Answer {
        match (&*r.method, &*r.path) {
            ("GET", "/") => {
                let who = system(&r.agent);
                let mut seen = lock(&self.seen);
                if !seen.contains(&who) {
                    self.note(&format!("Telefon otworzył stronę: {who}"));
                    seen.push(who);
                }
                Answer::html(include_str!("telefon.html"))
            }
            ("POST", "/plik") => self.file(r),
            ("POST", "/dziennik") => {
                let mut s = String::new();
                let _ = r.body.take(300).read_to_string(&mut s);
                self.note(&format!("Telefon: {}", s.replace(char::is_control, " ")));
                Answer::json(&json!({}))
            }
            _ => Answer::error(404, "Nie ma takiej strony."),
        }
    }

    fn file(&self, r: &mut Request) -> Answer {
        let way = r.get("way").parse::<usize>().ok().filter(|w| *w < WAYS.len()).unwrap_or(0);
        let (name, kind, changed) = (
            safe_name(r.get("name")),
            r.get("type").chars().filter(|c| !c.is_control()).take(40).collect::<String>(),
            r.get("time").parse::<i64>().unwrap_or(0),
        );
        if self.taken.fetch_add(r.length, SeqCst) + r.length > LIMIT {
            self.taken.fetch_sub(r.length, SeqCst);
            return Answer::error(413, "Próba przyjmuje najwyżej 3 GB.");
        }
        let (length, from) = (r.length, Instant::now());
        let to = self.dir.join("zdjecia").join(format!("{}", way + 1));
        let path = match std::fs::create_dir_all(&to).and_then(|_| receive(&to, |_| name.clone(), r.body, length)) {
            Ok(g) => g.path,
            Err(e) => {
                self.taken.fetch_sub(length, SeqCst);
                self.note(&format!("{name}: nie zapisano. {e}"));
                return Answer::error(400, "Nie udało się zapisać pliku na komputerze.");
            }
        };
        let took = from.elapsed().as_secs_f32().max(0.001);
        let row = look(&path, &name, &kind, changed, length, took, way);
        self.note(&format!(
            "[{}] {name}: {}, {:.1} MB, {}, data w pliku: {}, data od telefonu (UTC): {}, aparat: {}, miejsce: {}, wymiary: {}, {:.1} MB/s",
            WAYS[way],
            row["kind"].as_str().unwrap_or(""),
            length as f32 / 1e6,
            if kind.is_empty() { "bez rodzaju" } else { &kind },
            row["date"].as_str().unwrap_or("brak"),
            day(changed / 1000),
            row["camera"].as_str().unwrap_or("brak"),
            row["place"].as_str().unwrap_or(""),
            row["dims"].as_str().unwrap_or("?"),
            length as f32 / 1e6 / took
        ));
        lock(&self.rows).push(row.clone());
        Answer::json(&row)
    }

    fn screen(&self, r: &Request, link: &str) -> Answer {
        match (&*r.method, &*r.path) {
            ("GET", "/") => Answer::html(include_str!("ekran.html").replace("@QR@", &qr::svg(link).unwrap_or_default()).replace("@LINK@", link)),
            ("GET", "/stan") => Answer::json(&json!({ "phones": *lock(&self.seen), "rows": *lock(&self.rows) })),
            ("POST", "/koniec") => {
                self.sum();
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                    std::process::exit(0)
                });
                Answer::json(&json!({}))
            }
            _ => Answer::error(404, "Nie ma takiej strony."),
        }
    }

    fn sum(&self) {
        let rows = lock(&self.rows).clone();
        self.note("Podsumowanie");
        for (way, name) in WAYS.iter().enumerate() {
            let r: Vec<&Value> = rows.iter().filter(|r| r["way"] == way).collect();
            if r.is_empty() {
                continue;
            }
            let has = |k: &str| r.iter().filter(|x| !x[k].is_null()).count();
            let (mb, s) = r.iter().fold((0.0, 0.0), |a, x| (a.0 + x["mb"].as_f64().unwrap_or(0.0), a.1 + x["seconds"].as_f64().unwrap_or(0.0)));
            let mut kinds: Vec<&str> = r.iter().filter_map(|x| x["kind"].as_str()).collect();
            kinds.sort_unstable();
            kinds.dedup();
            self.note(&format!(
                "  {name}: {} plików, {mb:.0} MB, {}, z datą {}, z aparatem {}, z miejscem {}, średnio {:.1} MB/s",
                r.len(),
                kinds.join(" i "),
                has("date"),
                has("camera"),
                r.iter().filter(|x| x["place"] == "jest").count(),
                mb / s.max(0.001)
            ));
        }
        self.note("Koniec próby.");
    }
}

/// Co zostało w pliku po drodze.
fn look(path: &Path, name: &str, sent: &str, changed: i64, length: u64, took: f32, way: usize) -> Value {
    let mut head = [0; 16];
    let n = File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    let kind = peek::kind(&head[..n]);
    let m = (kind == "JPG").then(|| meta::read(path).ok()).flatten().unwrap_or_default();
    json!({ "name": name, "saved": path.file_name().map(|n| n.to_string_lossy()), "way": way, "sent": sent, "changed": changed, "kind": kind, "mb": length as f64 / 1e6, "seconds": took,
        "date": m.time.map(day), "camera": Some(m.camera).filter(|c| !c.is_empty()), "dims": m.dims.map(|d| format!("{} × {}", d.0, d.1)), "turn": m.orientation,
        "place": match peek::has_place(path) { Some(true) => "jest", Some(false) => "brak", None => "bez danych" } })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |k: &str| args.iter().any(|a| a == k);
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.parent()?.join(if arg("--test") { "proba-telefonu-test" } else { "proba-telefonu" })))
        .unwrap_or_else(|| "proba-telefonu".into());
    let wait = |text: &str| {
        println!("{text}\nNaciśnij Enter, żeby zamknąć okno.");
        let _ = std::io::stdin().read_line(&mut String::new());
    };
    // raport poprzedniej próby zostaje pod osobną nazwą
    let mut report = dir.join("raport.txt");
    for i in 2.. {
        if !report.exists() {
            break;
        }
        report = dir.join(format!("raport-{i}.txt"));
    }
    let file = match std::fs::create_dir_all(&dir).and_then(|_| File::create_new(&report)) {
        Ok(f) => f,
        Err(e) => return wait(&format!("Nie udało się utworzyć raportu: {e}")),
    };
    let Some(ip) = address() else { return wait("Nie widzę domowej sieci. Połącz komputer z Wi-Fi i uruchom próbę jeszcze raz.") };
    let server = match Server::open(&random()) {
        Ok(s) => s,
        Err(e) => return wait(&format!("Nie udało się uruchomić próby: {e}")),
    };
    let (link, screen) = (server.link(ip), format!("http://127.0.0.1:{}/", server.port));
    let t = Arc::new(Trial { dir, report: Mutex::new(file), start: Instant::now(), taken: AtomicU64::new(0), rows: Mutex::default(), seen: Mutex::default() });
    println!(
        "Próba przesyłania zdjęć z telefonu.\n\nJeśli Windows zapyta o dostęp do sieci, zezwól dla sieci prywatnych.\nKod QR jest w przeglądarce. Jeśli się nie otworzyła, wejdź na {screen}\n\nRaport: {}\n",
        report.display()
    );
    if arg("--test") {
        println!("LINK {link}")
    } else {
        let _ = std::process::Command::new("explorer").arg(&screen).spawn();
    }
    server.run(move |r| match r.door {
        Door::Here => t.screen(r, &link),
        Door::Phone => t.phone(r),
        Door::Outside => Answer::error(404, "Nie ma takiej strony."),
    });
}
