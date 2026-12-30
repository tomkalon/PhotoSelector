//! Praca z Claude Code użytkownika: paczka zdjęć do oceny albo przerobienia i odczyt odpowiedzi.
//!
//! Program sam nigdy nie uruchamia AI ani się do niego nie loguje. Zapisuje w folderze wymiany małe kopie
//! i opis zadania, a użytkownik otwiera ten folder w swoim Claude Code. Odpowiedzi to zwykłe pliki JSON.
//! Napisał je model językowy, więc każde pole jest sprawdzane, a z ustawień powstaje tylko to, co program sam zna.
use crate::color::{Color, STYLES};
use crate::edit::Edit;
use crate::light::Light;
use crate::store::write;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Dłuższy bok kopii dla AI. Większej model i tak nie obejrzy dokładniej, a zużyłaby więcej limitu.
pub const SIDE: u32 = 1024;
/// Zdjęć w jednej porcji. Po każdej porcji zostaje zapisany wynik.
pub const BATCH: usize = 10;
/// Tyle może mieć porcja, żeby cała seria trafiła do jednej i dało się w niej porównać podobne ujęcia.
const FULL: usize = 14;
/// Najwięcej zdjęć w jednym zadaniu.
pub const MOST: usize = 1000;
/// Po tym pliku program poznaje własny folder wymiany.
pub const MARKER: &str = "ustawienia.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ocena,
    Przerobka,
    /// Wybór zdjęć do wpisu na podany temat.
    Wybor,
}
impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Ocena => "ocena",
            Self::Przerobka => "przerobka",
            Self::Wybor => "wybor",
        }
    }
}

/// Ustawienia, które użytkownik wybiera w programie.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    /// Folder wymiany. Pusty: domyślny.
    pub dir: Option<PathBuf>,
    /// Osobny folder na dziennik ocen. Pusty: folder wymiany.
    pub log: Option<PathBuf>,
    /// Ile procent limitu planu wolno zużyć na zadania.
    pub five: u8,
    pub week: u8,
    pub model: Model,
    pub effort: Effort,
    pub eye: Eye,
}
impl Default for Setup {
    fn default() -> Self {
        Self { dir: None, log: None, five: 20, week: 10, model: Model::Haiku, effort: Effort::Medium, eye: Eye::World }
    }
}
impl Setup {
    pub fn valid(&self) -> bool {
        (1..=100).contains(&self.five) && (1..=100).contains(&self.week)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Model {
    Haiku,
    Sonnet,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
}
/// Jaki fotograf ocenia zdjęcia. Opisy są w zasadach oceniania, pod tymi samymi nazwami.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Eye {
    #[default]
    World,
    Street,
    Family,
    Gallery,
}
impl Eye {
    pub fn word(self) -> &'static str {
        match self {
            Self::World => "Świat i natura",
            Self::Street => "Ulica",
            Self::Family => "Rodzina",
            Self::Gallery => "Galeria",
        }
    }
}
impl Model {
    pub fn word(self) -> &'static str {
        match self {
            Self::Haiku => "haiku",
            Self::Sonnet => "sonnet",
        }
    }
}
impl Effort {
    pub fn word(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Co AI ma zrobić przy przerabianiu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tasks {
    pub style: bool,
    pub light: bool,
    pub crop: bool,
}

/// Zdjęcie w zadaniu, tak jak widzi je Claude. Bez miejsca na dysku.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub nr: usize,
    pub nazwa: String,
    pub plik: String,
    /// Zdjęcia z tym samym numerem to jedna seria.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seria: Option<usize>,
    /// Ustawienia aparatu słowami. Potrzebne do rad na następny raz, więc w porcjach ich nie ma.
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub aparat: String,
    /// Oceny programu. W porcjach ich nie ma, żeby nie podpowiadały odpowiedzi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<Rates>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rates {
    pub razem: f32,
    pub ostrosc: f32,
    pub ekspozycja: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub twarze: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub szum: Option<f32>,
    pub przepalenia_procent: f32,
    pub czern_procent: f32,
}

#[derive(Serialize)]
struct Task<'a> {
    rodzaj: &'a str,
    sesja: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    okiem: &'a str,
    zdjec: usize,
    porcje: Vec<String>,
    #[serde(skip_serializing_if = "str::is_empty")]
    zyczenie: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    co_zrobic: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ile: Option<usize>,
    zdjecia: &'a [Photo],
}
#[derive(Serialize)]
struct Portion<'a> {
    porcja: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    okiem: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    zyczenie: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    co_zrobic: Vec<&'a str>,
    zapisz_do: String,
    zdjecia: Vec<Photo>,
}

/// Folder zadania w folderze wymiany.
pub fn job_dir(dir: &Path, job: &str) -> PathBuf {
    dir.join("zadania").join(job)
}
/// Nazwa folderu zadania. Tylko taką program sam tworzy, więc żadna inna nie wskaże obcego miejsca.
pub fn is_job(name: &str) -> bool {
    let tail = name.strip_prefix("ocena-").or_else(|| name.strip_prefix("przerobka-")).or_else(|| name.strip_prefix("wybor-"));
    tail.is_some_and(|t| t.len() >= 8 && t.len() <= 40 && t.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
}

/// O co prosi użytkownik.
#[derive(Clone, Copy, Debug)]
pub struct Brief<'a> {
    pub kind: Kind,
    pub session: &'a str,
    pub words: &'a str,
    pub tasks: Tasks,
    pub eye: Eye,
    /// Ile zdjęć wybrać do wpisu albo albumu.
    pub count: usize,
}
/// Najwięcej zdjęć w jednym wyborze. Wpis na Instagramie mieści 20, reszta przydaje się na album.
pub const MOST_PICKS: usize = 200;

/// Dzieli zdjęcia na porcje i nie rozcina serii, chyba że nie zmieści się w jednej porcji.
fn portions(photos: &[Photo]) -> Vec<&[Photo]> {
    let mut out: Vec<&[Photo]> = vec![];
    let (mut from, mut to) = (0, 0);
    for run in photos.chunk_by(|a, b| a.seria.is_some() && a.seria == b.seria) {
        // długa seria zajmuje kilka porcji, a krótka zaczyna nową, gdy nie mieści się w obecnej
        for part in run.chunks(FULL) {
            if to > from && (to - from >= BATCH || to - from + part.len() > FULL) {
                out.push(&photos[from..to]);
                from = to;
            }
            to += part.len();
        }
    }
    if to > from {
        out.push(&photos[from..to]);
    }
    out
}

/// Zapisuje opis zadania i porcje. Podglądy muszą już być na miejscu, bo zadanie widać dopiero z tym plikiem.
pub fn write_job(dir: &Path, job: &str, brief: Brief, photos: &[Photo]) -> Result<(), String> {
    let Brief { kind, session, words, tasks, eye, count } = brief;
    let okiem = if kind == Kind::Przerobka { "" } else { eye.word() };
    let home = job_dir(dir, job);
    let err = |e: std::io::Error| format!("Nie udało się zapisać zadania dla AI: {e}");
    for d in ["porcje", "wyniki"] {
        std::fs::create_dir_all(home.join(d)).map_err(err)?;
    }
    let todo = || {
        let all = [(tasks.style, "jednolity styl"), (tasks.light, "popraw ekspozycję"), (tasks.crop, "dopasuj kadry")];
        if kind == Kind::Przerobka { all.iter().filter(|t| t.0).map(|t| t.1).collect() } else { vec![] }
    };
    let mut names = Vec::new();
    for (i, part) in portions(photos).into_iter().enumerate() {
        let name = format!("{:02}", i + 1);
        let zdjecia = part.iter().map(|p| Photo { program: None, aparat: String::new(), plik: format!("zadania/{job}/{}", p.plik), ..p.clone() }).collect();
        let p = Portion { porcja: name.clone(), okiem, zyczenie: words, co_zrobic: todo(), zapisz_do: format!("zadania/{job}/wyniki/{name}.json"), zdjecia };
        write(&home.join("porcje").join(format!("{name}.json")), &json(&p)?).map_err(err)?;
        names.push(name);
    }
    let t = Task {
        rodzaj: kind.word(),
        sesja: session,
        okiem,
        zdjec: photos.len(),
        porcje: names,
        zyczenie: words,
        co_zrobic: todo(),
        ile: (kind == Kind::Wybor).then_some(count),
        zdjecia: photos,
    };
    write(&home.join("zadanie.json"), &json(&t)?).map_err(err)?;
    // od tej chwili polecenie w Claude Code dotyczy tego zadania
    let now = dir.join("teraz.json");
    let mut all: BTreeMap<String, String> = std::fs::read(&now).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.insert(kind.word().into(), format!("zadania/{job}"));
    write(&now, &json(&all)?).map_err(err)
}
fn json<T: Serialize>(v: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(v).map_err(|e| e.to_string())
}

/// Ocena jednego zdjęcia: osobno jako zdjęcia, osobno techniki, a do tego rady.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Score {
    pub nr: usize,
    pub photo: Option<f32>,
    pub story: String,
    pub tech: Option<f32>,
    pub reason: String,
    pub fixes: Vec<Fix>,
}
/// Rada, co poprawić.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fix {
    pub co: String,
    pub rada: String,
}
/// Co da się poprawić w programie. Inne słowo z odpowiedzi trafia pod `inne`.
const FIXES: [&str; 6] = ["kadr", "poziom", "ekspozycja", "kontrast", "kolor", "styl"];
/// Propozycja dla jednego zdjęcia.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plan {
    pub nr: usize,
    pub edit: Edit,
    /// Czy program ma dobrać kadr swoim algorytmem.
    pub crop: bool,
    pub reason: String,
}

/// Wpisy z pliku odpowiedzi: sama lista albo obiekt z polem `zdjecia`. Model bywa niedokładny, więc
/// przechodzi też treść w znacznikach kodu, a wpis z błędem odpada, zamiast psuć całą porcję.
fn entries(bytes: &[u8]) -> Vec<serde_json::Map<String, serde_json::Value>> {
    let text = String::from_utf8_lossy(bytes);
    let from = text.find(['[', '{']).unwrap_or(0);
    let to = text.rfind([']', '}']).map_or(text.len(), |i| i + 1);
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text.get(from..to).unwrap_or_default()) else { return vec![] };
    let list = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(mut o) => match o.remove("zdjecia") {
            Some(serde_json::Value::Array(a)) => a,
            _ => vec![serde_json::Value::Object(o)],
        },
        _ => vec![],
    };
    list.into_iter().filter_map(|x| if let serde_json::Value::Object(o) = x { Some(o) } else { None }).take(MOST).collect()
}
/// Liczba z pola, także zapisana jako tekst.
fn number(o: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<f32> {
    let v = o.get(key)?;
    let n = v.as_f64().or_else(|| v.as_str()?.trim().trim_end_matches('%').replace(',', ".").replace('−', "-").parse().ok())?;
    n.is_finite().then_some(n as f32)
}
/// Krótki tekst w jednym wierszu.
fn line(o: &serde_json::Map<String, serde_json::Value>, key: &str, most: usize) -> String {
    let t = o.get(key).and_then(|v| v.as_str()).unwrap_or_default();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.chars().filter(|c| !c.is_control()).collect();
    if t.chars().count() <= most { t } else { t.chars().take(most - 1).chain(['…']).collect() }
}
/// Numer zdjęcia z zadania, w którym jest ich `n`.
fn nr(o: &serde_json::Map<String, serde_json::Value>, n: usize) -> Option<usize> {
    number(o, "nr").filter(|v| v.fract() == 0.0 && *v >= 1.0 && *v <= n as f32).map(|v| v as usize)
}

pub fn scores(bytes: &[u8], n: usize) -> Vec<Score> {
    let one = |o: serde_json::Map<String, serde_json::Value>| {
        let rate = |key: &str| number(&o, key).filter(|v| (0.0..=100.0).contains(v)).map(f32::round);
        // starsze odpowiedzi miały jedną ocenę, a była to ocena techniki
        let (photo, tech) = (rate("zdjecie"), rate("technika").or_else(|| rate("ocena")));
        if photo.is_none() && tech.is_none() {
            return None;
        }
        let fix = |v: &serde_json::Value| {
            let o = v.as_object()?;
            let (co, rada) = (line(o, "co", 20).to_lowercase(), line(o, "rada", 250));
            let co = if FIXES.contains(&co.as_str()) { co } else { "inne".into() };
            (!rada.is_empty()).then_some(Fix { co, rada })
        };
        let fixes = o.get("poprawki").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(fix).take(3).collect()).unwrap_or_default();
        Some(Score { nr: nr(&o, n)?, photo, story: line(&o, "opis", 900), tech, reason: line(&o, "powod", 400), fixes })
    };
    entries(bytes).into_iter().filter_map(one).collect()
}

/// Podsumowanie całej sesji: co w technice już działa i nad czym popracować.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Lesson {
    pub good: String,
    pub work: Vec<Work>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Work {
    pub topic: String,
    pub advice: String,
    /// Numery zdjęć, na których to widać.
    pub photos: Vec<usize>,
}
/// `None`, dopóki Claude nie ocenił wszystkiego.
pub fn lesson(dir: &Path, job: &str, n: usize) -> Option<Lesson> {
    let bytes = small_files(&job_dir(dir, job).join("wyniki")).into_iter().find(|f| f.0 == "lekcja")?.1;
    let o = entries(&bytes).into_iter().next()?;
    let one = |v: &serde_json::Value| {
        let o = v.as_object()?;
        let (topic, advice) = (line(o, "temat", 80), line(o, "rada", 400));
        let nrs = o.get("zdjecia").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_u64()).map(|v| v as usize);
        let photos = nrs.filter(|v| (1..=n).contains(v)).take(6).collect();
        (!topic.is_empty() && !advice.is_empty()).then_some(Work { topic, advice, photos })
    };
    let work: Vec<Work> = o.get("cwicz").and_then(|v| v.as_array()).into_iter().flatten().filter_map(one).take(3).collect();
    let l = Lesson { good: line(&o, "dobre", 300), work };
    (l != Lesson::default()).then_some(l)
}

/// Zdjęcie wybrane do wpisu.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub nr: usize,
    pub reason: String,
}
/// Gotowy wybór, w kolejności publikacji. `None`, dopóki Claude go nie zapisał.
pub fn picks(dir: &Path, job: &str, n: usize) -> Option<Vec<Pick>> {
    let bytes = small_files(&job_dir(dir, job).join("wyniki")).into_iter().find(|f| f.0 == "wybor")?.1;
    let mut out: Vec<Pick> = Vec::new();
    for o in entries(&bytes) {
        if let Some(nr) = nr(&o, n).filter(|nr| out.iter().all(|p| p.nr != *nr)) {
            out.push(Pick { nr, reason: line(&o, "powod", 400) });
        }
    }
    out.truncate(MOST_PICKS);
    Some(out)
}
/// Które zdjęcia z porcji Claude już obejrzał przed wyborem.
pub fn seen(bytes: &[u8], n: usize) -> Vec<usize> {
    entries(bytes).iter().filter(|o| number(o, "pasuje").is_some()).filter_map(|o| nr(o, n)).collect()
}

/// Ustawienia z odpowiedzi. Nieznany styl to brak stylu, a liczby spoza zakresu trafiają na jego koniec.
pub fn plans(bytes: &[u8], n: usize, tasks: Tasks) -> Vec<Plan> {
    let one = |o: serde_json::Map<String, serde_json::Value>| {
        let part = |key: &str, most: f32| (number(&o, key).unwrap_or(0.0).clamp(-most, most) * 100.0).round() / 100.0;
        let style = line(&o, "styl", 20);
        let style = if tasks.style && STYLES.contains(&style.as_str()) { style } else { String::new() };
        let light = if tasks.light {
            Light { exposure: part("ekspozycja", 2.0), highlights: part("swiatla", 1.0), shadows: part("cienie", 1.0) }
        } else {
            Light::default()
        };
        let power = number(&o, "sila").unwrap_or(1.0).clamp(0.0, 1.0);
        let color = Color {
            power: if style.is_empty() { 1.0 } else { (power * 100.0).round() / 100.0 },
            style,
            warm: part("cieplo", 1.0),
            contrast: part("kontrast", 1.0),
            saturation: part("nasycenie", 1.0),
            ..Color::default()
        };
        let edit = Edit { light, color, auto_look: true, ..Edit::default() };
        let crop = tasks.crop && o.get("kadr").and_then(serde_json::Value::as_bool).unwrap_or(false);
        edit.valid().then_some(Plan { nr: nr(&o, n)?, edit, crop, reason: line(&o, "powod", 300) })
    };
    entries(bytes).into_iter().filter_map(one).collect()
}

/// Uwaga zapisana podczas rozmowy w Claude Code.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Note {
    /// Nazwa pliku bez końcówki. Po niej program pamięta, czy uwaga była trafna.
    pub id: String,
    pub photo: String,
    pub job: String,
    /// Czego dotyczy: ostrosc, twarze, ekspozycja, kadr albo inne.
    pub part: String,
    /// Wspólna nazwa podobnych uwag.
    pub topic: String,
    pub text: String,
    pub reason: String,
}
pub const PARTS: [&str; 5] = ["ostrosc", "twarze", "ekspozycja", "kadr", "inne"];

/// Uwagi od najnowszej. Plik, którego nie da się odczytać, jest pomijany.
pub fn notes(dir: &Path) -> Vec<Note> {
    let mut all: Vec<_> = small_files(&dir.join("uwagi"));
    all.sort_by_key(|f| std::cmp::Reverse(f.2));
    all.into_iter()
        .flat_map(|(id, bytes, _)| {
            entries(&bytes).into_iter().enumerate().filter_map(move |(i, o)| {
                let part = line(&o, "czesc", 20);
                let text = line(&o, "uwaga", 300);
                let topic = line(&o, "temat", 80);
                (!text.is_empty()).then(|| Note {
                    id: if i == 0 { id.clone() } else { format!("{id}#{i}") },
                    photo: line(&o, "zdjecie", 120),
                    job: line(&o, "zadanie", 60).rsplit('/').next().unwrap_or_default().into(),
                    part: if PARTS.contains(&part.as_str()) { part } else { "inne".into() },
                    topic: if topic.is_empty() { "Pozostałe".into() } else { topic },
                    text,
                    reason: line(&o, "powod", 400),
                })
            })
        })
        .take(2000)
        .collect()
}

/// Małe pliki JSON z folderu: nazwa bez końcówki, treść i czas zapisu.
fn small_files(dir: &Path) -> Vec<(String, Vec<u8>, std::time::SystemTime)> {
    let Ok(all) = std::fs::read_dir(dir) else { return vec![] };
    all.flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let m = e.metadata().ok().filter(|m| m.is_file() && m.len() < 2_000_000)?;
            let stem = name.strip_suffix(".json")?;
            Some((stem.to_string(), std::fs::read(e.path()).ok()?, m.modified().ok()?))
        })
        .take(4000)
        .collect()
}
/// Odpowiedzi do wszystkich porcji zadania. Gdy zdjęcie jest w dwóch, liczy się późniejsza porcja.
pub fn answers(dir: &Path, job: &str) -> Vec<Vec<u8>> {
    let mut all = small_files(&job_dir(dir, job).join("wyniki"));
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all.into_iter().map(|f| f.1).collect()
}

/// Treść plików, które program wkłada do folderu wymiany.
const RULES: &str = include_str!("ai/CLAUDE.md");
const HOW: &str = include_str!("ai/jak.md");
const CRITERIA: &str = include_str!("ai/ocena.md");
const RATE: &str = include_str!("ai/skill-ocena.md");
const REWORK: &str = include_str!("ai/skill-przerob.md");
const RATER: &str = include_str!("ai/agent-ocena.md");
const REWORKER: &str = include_str!("ai/agent-przerobka.md");
const SELECT: &str = include_str!("ai/skill-wybor.md");
const SELECTOR: &str = include_str!("ai/agent-wybor.md");
const LIMIT: &str = include_str!("ai/limit.ps1");
/// Plik z zasadami oceniania. Użytkownik może go zmienić, a program go wtedy nie rusza.
pub const SKILL: &str = "Ocena zdjęć.md";
pub fn criteria() -> &'static str {
    CRITERIA
}
/// Kopia zasad, które ostatnio dał program. Po niej widać, czy użytkownik coś w nich zmienił.
const GIVEN: &str = ".claude/ocena-od-programu.md";
/// Czy plik z zasadami jest taki, jaki dał go program, choćby w starszej wersji.
fn untouched(dir: &Path, now: &str) -> bool {
    let same = |a: &str, b: &str| a.replace('\r', "").trim() == b.replace('\r', "").trim();
    // pierwsza wersja próbna nie zostawiała kopii
    let first = now.contains("Ocena od 0 do 100 i jedno krótkie zdanie po polsku, dlaczego.") && now.replace('\r', "").trim().chars().count() == FIRST;
    first || same(now, CRITERIA) || std::fs::read_to_string(dir.join(GIVEN)).is_ok_and(|g| same(now, &g))
}
/// Ile znaków miały zasady z tej pierwszej wersji.
const FIRST: usize = 893;

/// Czy folder nadaje się na wymianę: nowy, pusty albo już nasz.
pub fn usable(dir: &Path) -> bool {
    dir.join(MARKER).is_file() || std::fs::read_dir(dir).map_or(true, |mut d| d.next().is_none())
}

/// Przygotowuje folder wymiany albo odświeża w nim pliki programu.
pub fn prepare(dir: &Path, setup: &Setup) -> Result<(), String> {
    if !usable(dir) {
        return Err("Ten folder nie jest pusty. Wybierz pusty albo nowy.".into());
    }
    let err = |e: std::io::Error| format!("Nie udało się przygotować folderu dla AI: {e}");
    for d in ["zadania", "uwagi", ".claude/skills/ocena-zdjec", ".claude/skills/przerob-zdjecia", ".claude/skills/wybierz-zdjecia", ".claude/agents"] {
        std::fs::create_dir_all(dir.join(d)).map_err(err)?;
    }
    let fill = |t: &str| t.replace("{model}", setup.model.word()).replace("{myslenie}", setup.effort.word());
    let put = |to: &str, data: &[u8]| {
        let to = dir.join(to);
        if std::fs::read(&to).is_ok_and(|old| old == data) { Ok(()) } else { write(&to, data).map_err(err) }
    };
    put(
        MARKER,
        &json(
            &serde_json::json!({ "limit_5_godzin": setup.five, "limit_tygodnia": setup.week, "model": setup.model, "myslenie": setup.effort, "zdjec_w_porcji": BATCH }),
        )?,
    )?;
    put("CLAUDE.md", RULES.as_bytes())?;
    put("Jak program ocenia.md", HOW.as_bytes())?;
    put(".claude/skills/ocena-zdjec/SKILL.md", fill(RATE).as_bytes())?;
    put(".claude/skills/przerob-zdjecia/SKILL.md", fill(REWORK).as_bytes())?;
    put(".claude/skills/wybierz-zdjecia/SKILL.md", fill(SELECT).as_bytes())?;
    put(".claude/agents/wybor-porcji.md", fill(SELECTOR).as_bytes())?;
    put(".claude/agents/ocena-porcji.md", fill(RATER).as_bytes())?;
    put(".claude/agents/przerobka-porcji.md", fill(REWORKER).as_bytes())?;
    // bez tych trzech bajtów PowerShell z Windows źle czyta polskie litery
    put(".claude/limit.ps1", &[b"\xef\xbb\xbf", LIMIT.as_bytes()].concat())?;
    put(".claude/settings.json", &json(&guard(dir, setup))?)?;
    let own = match std::fs::read(dir.join(SKILL)) {
        Ok(now) => !untouched(dir, &String::from_utf8_lossy(&now)),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    };
    if !own {
        put(SKILL, CRITERIA.as_bytes())?;
    }
    put(GIVEN, CRITERIA.as_bytes())
}

/// Ustawienia Claude Code dla tego jednego folderu. Czytać wolno tylko w nim, zapisywać tylko odpowiedzi i uwagi,
/// a poleceń systemu nie ma wcale. O resztę Claude nie pyta, tylko dostaje odmowę.
/// Model jest ustawiony dla całego folderu, żeby rozmowa o ocenach też nie szła na droższym.
fn guard(dir: &Path, setup: &Setup) -> serde_json::Value {
    let script = dir.join(".claude").join("limit.ps1").to_string_lossy().replace('\\', "/");
    let run = |what: &str| serde_json::json!([{ "type": "command", "command": "powershell.exe", "args": ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, what], "timeout": 30 }]);
    serde_json::json!({
        "model": setup.model.word(),
        "effortLevel": setup.effort.word(),
        "permissions": {
            "defaultMode": "dontAsk",
            "blockReadsOutsideWorkingDirectories": true,
            "blockWritesOutsideWorkingDirectories": true,
            "allow": ["Read(/**)", "Glob", "Grep", "Agent(ocena-porcji)", "Agent(przerobka-porcji)", "Agent(wybor-porcji)", "Skill(ocena-zdjec)", "Skill(przerob-zdjecia)", "Skill(wybierz-zdjecia)", "Edit(/zadania/*/wyniki/**)", "Edit(/uwagi/**)"],
            "deny": ["Bash", "PowerShell", "WebFetch", "WebSearch", "NotebookEdit", "Edit(/.claude/**)", "Edit(/zadania/*/podglady/**)", "Edit(/zadania/*/porcje/**)", "Edit(/zadania/*/zadanie.json)"]
        },
        "statusLine": { "type": "command", "command": format!("powershell -NoProfile -ExecutionPolicy Bypass -File \"{script}\" pasek") },
        "hooks": {
            "UserPromptSubmit": [{ "hooks": run("start") }],
            "PreToolUse": [{ "matcher": "Agent", "hooks": run("porcja") }],
            "Stop": [{ "hooks": run("koniec") }]
        }
    })
}

/// Jeden wiersz dziennika ocen.
#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub data: String,
    pub sesja: String,
    /// Okiem jakiego fotografa. Starsze zadania tego nie miały.
    pub okiem: Option<&'static str>,
    pub zdjecie: String,
    pub program: Option<Rates>,
    pub ocena_zdjecia: Option<f32>,
    pub opis: String,
    pub technika: Option<f32>,
    pub powod: String,
    pub poprawki: Vec<Fix>,
    pub model: String,
    /// Zdania użytkownika: trafne, nietrafne albo jeszcze nic.
    pub trafne_zdjecie: Option<bool>,
    pub trafna_technika: Option<bool>,
    pub trafne_poprawki: Option<bool>,
}
/// Dziennik do czytania: najpierw najnowsze zadanie, a pod nim to, nad czym popracować.
pub fn journal(jobs: &[(Vec<Entry>, Option<Lesson>)]) -> String {
    let mut out = String::from("# Dziennik AI\n\nOceny z Claude Code obok ocen programu. Plik zapisuje program, więc zmiany w nim nie zostaną.\n");
    for (all, lesson) in jobs {
        let Some(e) = all.first() else { continue };
        out += &format!("\n## {}, {}{}\n", e.sesja, e.data, e.okiem.map_or(String::new(), |o| format!(", okiem: {o}")));
        if let Some(l) = lesson {
            out += &format!("\n### Nad czym popracować\n\n{}\n", l.good);
            for (i, w) in l.work.iter().enumerate() {
                out += &format!("{}{}. **{}**: {}\n", if i == 0 { "\n" } else { "" }, i + 1, w.topic, w.advice);
            }
        }
        all.iter().for_each(|e| out += &told(e));
    }
    out
}
/// Jedno zdjęcie w dzienniku.
fn told(e: &Entry) -> String {
    let mut out = String::new();
    let n = |v: Option<f32>| v.map_or_else(|| "–".into(), |v| format!("{v:.0}"));
    let p = e.program;
    let mine = |t: Option<bool>| t.map_or("", |t| if t { " (trafne)" } else { " (nietrafne)" });
    out += &format!("\n### {}\n\n", e.zdjecie);
    if e.ocena_zdjecia.is_some() {
        out += &format!("- **Zdjęcie {}**{}: {}\n", n(e.ocena_zdjecia), mine(e.trafne_zdjecie), e.opis);
    }
    out += &format!(
        "- **Technika {}**{}: {} Program {}, ostrość {}, ekspozycja {}.\n",
        n(e.technika),
        mine(e.trafna_technika),
        e.powod,
        n(p.map(|p| p.razem)),
        n(p.map(|p| p.ostrosc)),
        n(p.map(|p| p.ekspozycja))
    );
    if !e.poprawki.is_empty() {
        let all: Vec<String> = e.poprawki.iter().map(|f| format!("{}: {}", f.co, f.rada)).collect();
        out += &format!("- **Co poprawić**{}: {}\n", mine(e.trafne_poprawki), all.join(" "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(nr: usize) -> Photo {
        Photo {
            nr,
            nazwa: format!("DSCF{nr}"),
            plik: format!("podglady/{nr:03}.jpg"),
            seria: None,
            aparat: "35 mm, 1/60 s".into(),
            program: Some(Rates { razem: 61.0, ..Rates::default() }),
        }
    }

    #[test]
    fn answers_are_read_even_when_untidy() {
        let good = br#"[{"nr":1,"ocena":82,"powod":"Ostry pierwszy plan."},{"nr":"2","ocena":"78,4","powod":"a\n b"}]"#;
        let s = scores(good, 2);
        assert_eq!((s.len(), s[0].tech, s[1].tech, s[1].reason.as_str(), s[0].photo), (2, Some(82.0), Some(78.0), "a b", None));
        // trzy oddzielne części: rad jest najwyżej trzy, a pusta odpada
        let parts = r#"[{"nr":1,"zdjecie":91,"opis":"Śmiech w biegu.","technika":38,"powod":"Poruszone.","poprawki":[{"co":"Kadr","rada":"Przytnij z lewej."},{"co":"x"},{"co":"magia","rada":"b"},{"co":"kolor","rada":"c"},{"co":"styl","rada":"d"}]},{"nr":2,"zdjecie":40,"poprawki":"brak"}]"#;
        let s = scores(parts.as_bytes(), 2);
        assert_eq!((s[0].photo, s[0].tech, s[0].story.as_str(), s[1].photo, s[1].tech), (Some(91.0), Some(38.0), "Śmiech w biegu.", Some(40.0), None));
        assert_eq!((s[0].fixes.iter().map(|f| f.co.as_str()).collect::<Vec<_>>(), s[1].fixes.len()), (vec!["kadr", "inne", "kolor"], 0));
        let fenced = "Oto wynik:\n```json\n{\"zdjecia\":[{\"nr\":1,\"ocena\":50}]}\n```";
        assert_eq!(scores(fenced.as_bytes(), 1).len(), 1);
        // zły numer, zła ocena, brak oceny i śmieci
        let bad = br#"[{"nr":3,"ocena":50},{"nr":0,"ocena":50},{"nr":1.5,"ocena":50},{"nr":1,"ocena":130},{"nr":1,"ocena":-1},{"nr":1},7,"x"]"#;
        assert!(scores(bad, 2).is_empty());
        for junk in [&b""[..], b"brak", b"[", b"}{", b"\xff\xfe[]", "ą]ż[".as_bytes()] {
            assert!(scores(junk, 9).is_empty() && plans(junk, 9, Tasks::default()).is_empty());
        }
        let long = format!(r#"[{{"nr":1,"ocena":5,"powod":"{}"}}]"#, "ą".repeat(900));
        assert_eq!(scores(long.as_bytes(), 1)[0].reason.chars().count(), 400);
    }

    #[test]
    fn a_plan_uses_only_what_the_program_knows() {
        let all = Tasks { style: true, light: true, crop: true };
        let p = &plans(br#"[{"nr":1,"styl":"retro","sila":0.8,"ekspozycja":9,"cienie":0.4,"swiatla":"-0,3","kontrast":0.08,"kadr":true,"powod":"x","sign":"a","crop":{"x":1}}]"#, 1, all)[0];
        assert_eq!((p.edit.color.style.as_str(), p.edit.color.power, p.edit.light.exposure, p.edit.light.highlights, p.crop), ("retro", 0.8, 2.0, -0.3, true));
        assert!(p.edit.sign.is_none() && p.edit.crop.is_none() && p.edit.valid());
        let q = &plans(br#"[{"nr":1,"styl":"../../lut:x","ekspozycja":1,"kadr":true}]"#, 1, Tasks { style: true, ..Tasks::default() })[0];
        assert!(q.edit.color.style.is_empty() && q.edit.light == Light::default() && !q.crop);
    }

    #[test]
    fn a_series_stays_in_one_portion() {
        let all = |runs: &[(Option<usize>, usize)]| -> Vec<Photo> {
            let list = runs.iter().flat_map(|&(s, n)| vec![s; n]).enumerate();
            list.map(|(i, seria)| Photo { seria, ..photo(i + 1) }).collect()
        };
        let sizes = |runs: &[(Option<usize>, usize)]| {
            let photos = all(runs);
            let parts = portions(&photos);
            // każde zdjęcie jest w dokładnie jednej porcji, w tej samej kolejności
            assert_eq!(parts.concat(), photos);
            parts.iter().map(|p| p.len()).collect::<Vec<_>>()
        };
        assert_eq!(sizes(&[(None, 23)]), [10, 10, 3]);
        assert_eq!(sizes(&[(None, 8), (Some(1), 5), (None, 9)]), [13, 9]);
        assert_eq!(sizes(&[(None, 8), (Some(1), 7), (Some(2), 3)]), [8, 10]);
        assert_eq!(sizes(&[(Some(1), 30), (None, 1)]), [14, 14, 3]);
        assert_eq!(sizes(&[]), [0; 0]);
    }

    #[test]
    fn the_folder_is_ready_and_keeps_own_rules_of_the_user() {
        let dir = std::env::temp_dir().join(format!("photoselector-ai-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let setup = Setup::default();
        assert!(setup.valid() && usable(&dir));
        prepare(&dir, &setup).unwrap();
        // zasady od programu, także starsze, zmieniają się razem z nim, a własne zostają
        for old in [CRITERIA, "zasady z poprzedniej wersji"] {
            std::fs::write(dir.join(GIVEN), old).unwrap();
            std::fs::write(dir.join(SKILL), old.replace('\n', "\r\n")).unwrap();
            prepare(&dir, &setup).unwrap();
            assert_eq!(std::fs::read_to_string(dir.join(SKILL)).unwrap(), CRITERIA);
        }
        std::fs::write(dir.join(SKILL), "moje zasady").unwrap();
        let photos: Vec<Photo> = (1..=23).map(photo).collect();
        let brief = Brief { kind: Kind::Ocena, session: "Wigilia", words: "", tasks: Tasks::default(), eye: Eye::Street, count: 5 };
        write_job(&dir, "ocena-20261227-101500", brief, &photos).unwrap();
        prepare(&dir, &Setup { model: Model::Sonnet, five: 35, ..setup }).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(SKILL)).unwrap(), "moje zasady");
        let skill = std::fs::read_to_string(dir.join(".claude/agents/ocena-porcji.md")).unwrap();
        assert!(skill.contains("model: sonnet") && skill.contains("effort: medium") && !skill.contains("{model}"));
        let limits = std::fs::read_to_string(dir.join(MARKER)).unwrap();
        assert!(limits.contains("\"limit_5_godzin\": 35"));
        // porcje nie zdradzają ocen programu, a pełny opis je ma
        let home = job_dir(&dir, "ocena-20261227-101500");
        let part = std::fs::read_to_string(home.join("porcje/03.json")).unwrap();
        assert!(
            !part.contains("program")
                && !part.contains("aparat")
                && part.contains("\"okiem\": \"Ulica\"")
                && part.contains("zadania/ocena-20261227-101500/podglady/023.jpg")
                && !home.join("porcje/04.json").exists()
        );
        assert!(std::fs::read_to_string(home.join("zadanie.json")).unwrap().contains("\"razem\": 61.0"));
        assert!(std::fs::read_to_string(dir.join("teraz.json")).unwrap().contains("ocena-20261227-101500"));
        let rules: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(".claude/settings.json")).unwrap()).unwrap();
        assert_eq!((rules["model"].as_str(), rules["effortLevel"].as_str()), (Some("sonnet"), Some("medium")));
        assert_eq!(rules["permissions"]["defaultMode"], "dontAsk");
        assert_eq!(rules["permissions"]["blockReadsOutsideWorkingDirectories"], true);
        // odpowiedzi i uwagi
        std::fs::write(home.join("wyniki/02.json"), r#"[{"nr":11,"ocena":70}]"#).unwrap();
        std::fs::write(home.join("wyniki/01.json"), r#"[{"nr":1,"ocena":60}]"#).unwrap();
        assert_eq!(answers(&dir, "ocena-20261227-101500").iter().flat_map(|a| scores(a, 23)).map(|s| s.nr).collect::<Vec<_>>(), [1, 11]);
        std::fs::write(dir.join("uwagi/mgla.json"), r#"{"zdjecie":"DSCF3098","zadanie":"zadania/ocena-20261227-101500","czesc":"ostrosc","temat":"Mgła","uwaga":"Mierzyć na najbliższym planie","powod":"x"}"#).unwrap();
        let n = notes(&dir);
        assert_eq!((n.len(), n[0].part.as_str(), n[0].job.as_str()), (1, "ostrosc", "ocena-20261227-101500"));
        // podsumowanie nie miesza się z ocenami
        assert_eq!(lesson(&dir, "ocena-20261227-101500", 23), None);
        std::fs::write(
            home.join("wyniki/lekcja.json"),
            r#"{"dobre":"Dobre światło.","cwicz":[{"temat":"Czas","rada":"Skróć go.","zdjecia":[3,99]},{"temat":"x"}]}"#,
        )
        .unwrap();
        assert_eq!(lesson(&dir, "ocena-20261227-101500", 23).unwrap().work, [Work { topic: "Czas".into(), advice: "Skróć go.".into(), photos: vec![3] }]);
        assert_eq!(answers(&dir, "ocena-20261227-101500").iter().flat_map(|a| scores(a, 23)).count(), 2);
        // wybór na sociale liczy się dopiero z gotową listą, a powtórki i obce numery odpadają
        let pick = "wybor-20261227-101500";
        write_job(&dir, pick, Brief { kind: Kind::Wybor, words: "Poranek nad wodą", ..brief }, &photos).unwrap();
        let task = std::fs::read_to_string(job_dir(&dir, pick).join("zadanie.json")).unwrap();
        assert!(task.contains("\"ile\": 5") && task.contains("Poranek nad wodą") && is_job(pick));
        let part = br#"[{"nr":3,"pasuje":90,"powod":"x"},{"nr":4,"pasuje":10}]"#;
        std::fs::write(job_dir(&dir, pick).join("wyniki/01.json"), part).unwrap();
        assert_eq!((seen(part, 23), picks(&dir, pick, 23)), (vec![3, 4], None));
        std::fs::write(job_dir(&dir, pick).join("wyniki/wybor.json"), r#"[{"nr":3,"powod":"Na początek."},{"nr":99},{"nr":3},{"nr":1}]"#).unwrap();
        assert_eq!(picks(&dir, pick, 23).unwrap().iter().map(|p| p.nr).collect::<Vec<_>>(), [3, 1]);
        // duży wybór wraca cały, ale nie większy, niż pozwala program
        let long: Vec<_> = (1..=MOST_PICKS + 5).map(|nr| serde_json::json!({ "nr": nr, "powod": "x" })).collect();
        std::fs::write(job_dir(&dir, pick).join("wyniki/wybor.json"), serde_json::to_vec(&long).unwrap()).unwrap();
        assert_eq!(picks(&dir, pick, 1000).unwrap().len(), MOST_PICKS);
        // cudzy folder zostaje nietknięty
        let other = dir.join("cudzy");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("list.txt"), "x").unwrap();
        assert!(prepare(&other, &Setup::default()).is_err() && std::fs::read_dir(&other).unwrap().count() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_eye_has_its_words_in_the_rules() {
        for e in [Eye::World, Eye::Street, Eye::Family, Eye::Gallery] {
            assert!(CRITERIA.contains(&format!("\n- {}: ", e.word())), "{e:?}");
        }
        for f in FIXES {
            assert!(RATER.contains(&format!("`{f}`")), "{f}");
        }
    }

    #[test]
    fn job_names_cannot_point_elsewhere() {
        assert!(is_job("ocena-20261227-101500") && is_job("przerobka-20261227-101500-2"));
        for bad in ["", "ocena-", "..", "ocena-../../x", "ocena-20261227/..", "inne-20261227", "ocena-2026122x"] {
            assert!(!is_job(bad), "{bad}");
        }
    }

    #[test]
    fn the_journal_keeps_the_parts_apart() {
        let e = Entry {
            data: "27.12.2026".into(),
            sesja: "Wigilia".into(),
            okiem: Some("Ulica"),
            zdjecie: "DSCF3098".into(),
            program: Some(Rates { razem: 61.2, ostrosc: 48.0, ..Rates::default() }),
            ocena_zdjecia: Some(91.0),
            opis: "Śmiech w biegu.".into(),
            technika: Some(38.0),
            powod: "Poruszone.".into(),
            poprawki: vec![Fix { co: "kadr".into(), rada: "Przytnij z lewej.".into() }],
            model: "haiku".into(),
            trafne_zdjecie: Some(true),
            trafna_technika: Some(false),
            trafne_poprawki: None,
        };
        let t = journal(&[
            (
                vec![e.clone(), Entry { program: None, ocena_zdjecia: None, ..e }],
                Some(Lesson { good: "Dobre światło.".into(), work: vec![Work { topic: "Czas".into(), advice: "Skróć go.".into(), photos: vec![1] }] }),
            ),
            (vec![], None),
        ]);
        assert!(t.contains("### Nad czym popracować\n\nDobre światło.\n\n1. **Czas**: Skróć go.\n"));
        assert!(t.contains("- **Zdjęcie 91** (trafne): Śmiech w biegu.\n- **Technika 38** (nietrafne): Poruszone. Program 61, ostrość 48, ekspozycja 0.\n"));
        assert!(t.contains("- **Co poprawić**: kadr: Przytnij z lewej.") && t.contains("Program –, ostrość –"));
        assert_eq!((t.matches("## Wigilia").count(), t.matches("**Zdjęcie").count()), (1, 1));
    }
}
