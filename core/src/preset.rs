//! Pliki efektów (`.psfx`) i presetów (`.pspreset`). To zwykły JSON z ustawieniami, bez żadnego kodu.
//!
//! Efekt to jedno ustawienie, na przykład własne ziarno. Preset łączy kolor z efektami, a gdy używa stylu z pliku LUT,
//! niesie go w sobie, więc działa też na innym komputerze.
use crate::color::{Color, Cube, Cubes, Luts, OWN, STYLES};
use crate::effect::{EXTRA, Effects, NAMES};
use crate::lock;
use crate::shelf::Shelf;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Effect,
    Preset,
}
pub const EFFECT: &str = "psfx";
pub const PRESET: &str = "pspreset";
/// Podnieść, gdy starszy program nie poradzi sobie z nowym plikiem.
const VERSION: u32 = 3;
/// Bez trzeciego stylu, drugiego poziomu i tła wystarczy program 0.12.0.
const TWO_STYLES: u32 = 2;
/// Pliki bez drugiego stylu czytają też programy sprzed 0.12.0.
const ONE_STYLE: u32 = 1;
/// Preset może zawierać cały plik LUT.
const MOST: u64 = 32_000_000;

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Effect => EFFECT,
            Self::Preset => PRESET,
        }
    }
    fn format(self) -> &'static str {
        match self {
            Self::Effect => "photoselector-effect",
            Self::Preset => "photoselector-preset",
        }
    }
}

/// Zawartość pliku.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Look {
    pub color: Color,
    pub effects: Effects,
    /// Treść plików LUT, których używają kolejne style, tak jak w `Color::styles`.
    #[serde(skip)]
    pub luts: Vec<Option<String>>,
}

#[derive(Serialize)]
struct Out<'a> {
    format: &'a str,
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<&'a Color>,
    effects: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lut: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    second_lut: Option<&'a str>,
    /// Trzeci i następne.
    #[serde(skip_serializing_if = "Option::is_none")]
    more_luts: Option<&'a [Option<String>]>,
}
#[derive(Deserialize)]
struct In {
    format: String,
    version: u32,
    #[serde(default)]
    color: Color,
    #[serde(default)]
    effects: Map<String, Value>,
    #[serde(default)]
    lut: Option<String>,
    #[serde(default)]
    second_lut: Option<String>,
    #[serde(default)]
    more_luts: Vec<Option<String>>,
}

/// Ustawienia bez numeru zdjęcia i układu: każde zdjęcie ma dostać własny.
fn plain(e: &Effects) -> Result<Map<String, Value>, String> {
    let Value::Object(mut all) = serde_json::to_value(e).map_err(|e| e.to_string())? else { return Ok(Map::new()) };
    all.remove("seed");
    fn bare(all: &mut Map<String, Value>) {
        all.remove("layout");
        all.values_mut().filter_map(Value::as_object_mut).for_each(bare);
    }
    bare(&mut all);
    // słowa należą do zdjęcia i do autora, więc w pliku dla innych zostaje sam układ podpisu
    if let Some(c) = all.get_mut("caption").and_then(Value::as_object_mut) {
        c.retain(|k, _| !["title", "author", "text", "head", "number"].contains(&k.as_str()));
    }
    Ok(all)
}

impl Look {
    pub fn to_bytes(&self, kind: Kind) -> Result<Vec<u8>, String> {
        if !self.color.valid() || !self.effects.valid() {
            return Err("Nieprawidłowe ustawienia korekty".into());
        }
        let effects = plain(&self.effects)?;
        let extra = EXTRA.iter().any(|n| effects.contains_key(*n));
        if kind == Kind::Effect && (effects.len() != 1 || extra) {
            return Err("Plik efektu zawiera dokładnie jeden efekt.".into());
        }
        let preset = kind == Kind::Preset;
        let own = |(n, style): (usize, &String)| self.luts.get(n).cloned().flatten().filter(|_| preset && style.starts_with(OWN));
        let luts: Vec<_> = self.color.styles().enumerate().map(own).collect();
        serde_json::to_vec_pretty(&Out {
            format: kind.format(),
            version: match preset {
                true if extra || !self.color.more.is_empty() => VERSION,
                true if !self.color.second.is_empty() => TWO_STYLES,
                _ => ONE_STYLE,
            },
            color: preset.then_some(&self.color),
            effects,
            lut: luts[0].as_deref(),
            second_lut: luts[1].as_deref(),
            more_luts: Some(&luts[2..]).filter(|l| l.iter().any(Option::is_some)),
        })
        .map_err(|e| e.to_string())
    }
    /// Czyta i sprawdza plik. Drugi wynik to nazwy efektów, których ten program nie zna albo nie rozumie.
    pub fn read(kind: Kind, data: &[u8]) -> Result<(Self, Vec<String>), String> {
        let other = || match kind {
            Kind::Effect => "To nie jest plik efektu PhotoSelectora albo jest uszkodzony.".to_string(),
            Kind::Preset => "To nie jest plik presetu PhotoSelectora albo jest uszkodzony.".to_string(),
        };
        // niektóre edytory dopisują na początku znak kolejności bajtów
        let f: In = serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)).map_err(|_| other())?;
        if f.format != kind.format() {
            return Err(other());
        }
        if f.version > VERSION {
            return Err("Ten plik zapisała nowsza wersja programu. Najpierw zaktualizuj PhotoSelector.".into());
        }
        let (mut good, mut skipped) = (Map::new(), Vec::new());
        for (name, v) in f.effects {
            let one = Map::from_iter([(name.clone(), v.clone())]);
            let known = NAMES.contains(&name.as_str()) || kind == Kind::Preset && EXTRA.contains(&name.as_str());
            if known && serde_json::from_value::<Effects>(Value::Object(one)).is_ok_and(|e| e.valid()) {
                good.insert(name, v);
            } else {
                skipped.push(name.chars().take(40).collect());
            }
        }
        let effects: Effects = serde_json::from_value(Value::Object(good)).map_err(|_| other())?;
        let mut luts = vec![f.lut, f.second_lut];
        luts.extend(f.more_luts);
        luts.resize(f.color.more.len() + 2, None);
        let mut look = Self { color: f.color, effects, luts };
        if kind == Kind::Effect {
            look.color = Color::default();
            look.luts = vec![None; 2];
            if plain(&look.effects)?.len() != 1 {
                return Err(if skipped.is_empty() { other() } else { "Ten program nie zna efektu z tego pliku.".into() });
            }
        }
        if !look.color.valid() {
            return Err(other());
        }
        for (style, lut) in look.color.styles().zip(&mut look.luts) {
            if style.starts_with(OWN) {
                lut.as_deref().map(Cube::parse).transpose()?;
            } else if style.is_empty() || STYLES.contains(&style.as_str()) {
                *lut = None;
            } else {
                return Err("Ten program nie zna stylu z tego pliku.".into());
            }
        }
        Ok((look, skipped))
    }
    /// Style z plików LUT: te, które preset niesie w sobie, a gdy ich nie ma, wczytane wcześniej do programu.
    pub fn cubes(&self, luts: &Luts) -> Result<Cubes, String> {
        let one = |(n, style): (usize, &String)| match self.luts.get(n).and_then(Option::as_ref) {
            Some(t) => Ok(Some(Arc::new(Cube::parse(t)?))),
            None => luts.one(style),
        };
        self.color.styles().enumerate().map(one).collect::<Result<_, _>>().map(Cubes)
    }
}

/// Efekty i presety zapisane w danych programu.
pub struct Presets {
    effects: Shelf,
    presets: Shelf,
    /// Zapis i podmiana pliku o tej samej nazwie.
    one: Mutex<()>,
    /// Preset sprzed ostatniego zapisu zmian: nazwa i plik.
    was: Mutex<Option<(String, Vec<u8>)>>,
}

impl Presets {
    pub fn new(store: &Store) -> Self {
        Self {
            effects: Shelf::new(store.effects_dir(), EFFECT, "efektu"),
            presets: Shelf::new(store.presets_dir(), PRESET, "presetu"),
            one: Mutex::default(),
            was: Mutex::default(),
        }
    }
    fn shelf(&self, kind: Kind) -> &Shelf {
        match kind {
            Kind::Effect => &self.effects,
            Kind::Preset => &self.presets,
        }
    }
    pub fn list(&self, kind: Kind) -> Vec<String> {
        self.shelf(kind).list()
    }
    pub fn get(&self, kind: Kind, name: &str) -> Result<Look, String> {
        let data = std::fs::read(self.shelf(kind).path(name)?).map_err(|e| format!("Nie udało się odczytać pliku: {e}"))?;
        Look::read(kind, &data).map(|r| r.0)
    }
    /// Sprawdza plik i kopiuje go do danych programu. Zwraca nazwę i pominięte efekty.
    pub fn add(&self, kind: Kind, path: &Path) -> Result<(String, Vec<String>), String> {
        let e = |e: std::io::Error| format!("Nie udało się odczytać pliku: {e}");
        if std::fs::metadata(path).map_err(e)?.len() > MOST {
            return Err("Ten plik jest za duży.".into());
        }
        let data = std::fs::read(path).map_err(e)?;
        let (_, skipped) = Look::read(kind, &data)?;
        let _one = lock(&self.one);
        Ok((
            self.shelf(kind).add(&path.file_stem().unwrap_or_default().to_string_lossy(), if kind == Kind::Effect { "Efekt" } else { "Preset" }, &data)?,
            skipped,
        ))
    }
    /// Zapisuje plik we wskazanym miejscu i kopię w danych programu. `again`: użytkownik zgodził się zastąpić plik o tej nazwie.
    pub fn save(&self, kind: Kind, path: &Path, look: &Look, again: bool) -> Result<String, String> {
        let data = look.to_bytes(kind)?;
        // to, co zapisujemy, musi dać się potem wczytać
        Look::read(kind, &data)?;
        crate::store::write(path, &data).map_err(|e| format!("Nie udało się zapisać pliku: {e}"))?;
        let _one = lock(&self.one);
        let (name, shelf) = (path.file_stem().unwrap_or_default().to_string_lossy(), self.shelf(kind));
        if again && let Some(old) = shelf.list().into_iter().find(|n| n.to_lowercase() == name.to_lowercase()) {
            shelf.write(&old, &data)?;
            return Ok(old);
        }
        shelf.add(&name, if kind == Kind::Effect { "Efekt" } else { "Preset" }, &data)
    }
    fn ready(look: &Look) -> Result<Vec<u8>, String> {
        let data = look.to_bytes(Kind::Preset)?;
        Look::read(Kind::Preset, &data)?;
        Ok(data)
    }
    /// Zapisuje zmiany w presecie użytkownika. Do zamknięcia programu ostatni zapis da się cofnąć.
    pub fn keep(&self, name: &str, look: &Look) -> Result<(), String> {
        let data = Self::ready(look)?;
        let _one = lock(&self.one);
        let old = std::fs::read(self.presets.path(name)?).map_err(|e| format!("Nie udało się odczytać pliku: {e}"))?;
        self.presets.write(name, &data)?;
        *lock(&self.was) = Some((name.into(), old));
        Ok(())
    }
    /// Przywraca ustawienia sprzed ostatniego zapisu zmian.
    pub fn unkeep(&self, name: &str) -> Result<(), String> {
        let _one = lock(&self.one);
        let mut was = lock(&self.was);
        let (_, old) = was.as_ref().filter(|w| w.0 == name).ok_or("Nie da się już przywrócić poprzednich ustawień.")?;
        self.presets.path(name)?;
        self.presets.write(name, old)?;
        *was = None;
        Ok(())
    }
    /// Nowy, osobny preset. Zwraca nazwę, którą dostał.
    pub fn copy(&self, name: &str, look: &Look) -> Result<String, String> {
        let data = Self::ready(look)?;
        let _one = lock(&self.one);
        self.presets.create(name, &data)
    }
    /// Zapisuje plik presetu we wskazanym miejscu.
    pub fn export(&self, name: &str, path: &Path) -> Result<(), String> {
        let data = std::fs::read(self.presets.path(name)?).map_err(|e| format!("Nie udało się odczytać pliku: {e}"))?;
        crate::store::write(path, &data).map_err(|e| format!("Nie udało się zapisać pliku: {e}"))
    }
    /// Przenosi plik z danych programu do Kosza Windows. Ostatnie usunięcie da się cofnąć.
    pub fn remove(&self, kind: Kind, name: &str) -> Result<(), String> {
        self.shelf(kind).remove(name)
    }
    pub fn undo(&self, kind: Kind, name: &str) -> Result<String, String> {
        self.shelf(kind).undo(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::caption::{Caption, Form};
    use crate::effect::leaf::Article;
    use crate::effect::{Frame, Grain, GrainKind, Paper};

    fn look() -> Look {
        Look {
            color: Color { style: "retro".into(), power: 0.9, contrast: -0.2, ..Color::default() },
            effects: Effects {
                seed: 77,
                grain: Some(Grain { kind: GrainKind::Coarse, amount: 0.4, size: 0.3 }),
                paper: Some(Paper { layout: 5, ..Paper::default() }),
                ..Effects::default()
            },
            luts: vec![None; 2],
        }
    }
    const CUBE: &str = "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";

    #[test]
    fn a_preset_survives_the_file_without_the_layout_of_one_photo() {
        let l = look();
        let data = l.to_bytes(Kind::Preset).unwrap();
        let (back, skipped) = Look::read(Kind::Preset, &data).unwrap();
        assert!(skipped.is_empty());
        let clean = Effects { seed: 0, paper: Some(Paper::default()), ..l.effects };
        assert_eq!(back, Look { effects: clean, ..l.clone() });
        let text = String::from_utf8(data).unwrap();
        assert!(!text.contains("seed") && !text.contains("layout") && !text.contains("lut"), "{text}");
        // z podpisu zostaje układ, bo słowa należą do jednego zdjęcia i do autora
        let word = crate::effect::caption::Words::new;
        let note = Caption {
            title: word("Santa Croce"),
            author: word("fot. Jan"),
            form: Form::Lexicon,
            size: 0.7,
            gap: 0.6,
            lead: 0.5,
            text: Article::new("BAZYLIKA, kościół"),
            head: Article::new("B"),
            number: 7,
        };
        let signed = Look { effects: Effects { caption: Some(note), ..l.effects }, ..l.clone() };
        let data = signed.to_bytes(Kind::Preset).unwrap();
        let text = String::from_utf8(data.clone()).unwrap();
        assert!(!text.contains("Croce") && !text.contains("Jan"), "{text}");
        assert_eq!(
            Look::read(Kind::Preset, &data).unwrap().0.effects.caption,
            Some(Caption { form: Form::Lexicon, size: 0.7, gap: 0.6, lead: 0.5, ..Caption::default() })
        );
        // efekt to dokładnie jedno ustawienie i nie zmienia koloru
        assert!(l.to_bytes(Kind::Effect).is_err());
        let one = Look { effects: Effects { frame: Some(Frame::default()), ..Effects::default() }, ..l };
        let (back, _) = Look::read(Kind::Effect, &one.to_bytes(Kind::Effect).unwrap()).unwrap();
        assert_eq!((back.color, back.effects), (Color::default(), one.effects));
    }

    #[test]
    fn a_preset_carries_its_own_lut() {
        let own = Look { color: Color { style: "lut:Moja".into(), ..Color::default() }, luts: vec![Some(CUBE.into()), None], ..Look::default() };
        let (back, _) = Look::read(Kind::Preset, &own.to_bytes(Kind::Preset).unwrap()).unwrap();
        assert_eq!(back, own);
        let bad = Look { luts: vec![Some("LUT_3D_SIZE 2\n".into()), None], ..own };
        assert!(Look::read(Kind::Preset, &bad.to_bytes(Kind::Preset).unwrap()).is_err());
        // drugi styl też niesie swój plik, a starszy program ma wtedy poprosić o aktualizację
        let color = Color { style: "film".into(), second: "lut:Moja".into(), mix: true, share: 0.4, ..Color::default() };
        let two = Look { color, luts: vec![None, Some(CUBE.into())], ..Look::default() };
        let data = two.to_bytes(Kind::Preset).unwrap();
        assert_eq!(Look::read(Kind::Preset, &data).unwrap().0, two);
        assert!(
            String::from_utf8(data).unwrap().contains("\"version\": 2")
                && String::from_utf8(look().to_bytes(Kind::Preset).unwrap()).unwrap().contains("\"version\": 1")
        );
        let bad = Look { luts: vec![None, Some("LUT_3D_SIZE 2\n".into())], ..two };
        assert!(Look::read(Kind::Preset, &bad.to_bytes(Kind::Preset).unwrap()).is_err());
        // LUT, którego nikt nie używa, nie trafia do pliku
        let none = Look { luts: vec![Some(CUBE.into()), Some(CUBE.into())], ..look() };
        assert!(!String::from_utf8(none.to_bytes(Kind::Preset).unwrap()).unwrap().contains("LUT_3D"));
    }

    #[test]
    fn a_preset_keeps_the_second_level_the_background_and_every_lut() {
        let more = vec![crate::color::Layer { style: "lut:Moja".into(), power: 0.4 }];
        let color = Color { style: "film".into(), second: "retro".into(), more, ..Color::default() };
        let old = Some(Paper { layout: 0, ..Paper::default() });
        let effects = Effects {
            frame: Some(Frame::default()),
            over: Some(crate::effect::Over { paper: Some(Paper::default()), frame: Some(Frame::default()), ..Default::default() }),
            page: Some(crate::effect::Page { old, size: 0.6, ..Default::default() }),
            back: Some(crate::effect::Back { old, turn: -3.0, ..Default::default() }),
            ..Effects::default()
        };
        let all = Look { color, effects, luts: vec![None, None, Some(CUBE.into())] };
        let data = all.to_bytes(Kind::Preset).unwrap();
        assert_eq!(Look::read(Kind::Preset, &data).unwrap(), (all.clone(), Vec::new()));
        // starszy program zgubiłby połowę wyglądu, więc ma poprosić o aktualizację
        let text = String::from_utf8(data).unwrap();
        assert!(text.contains("\"version\": 3") && !text.contains("layout"), "{text}");
        assert!(
            Look { luts: vec![None; 3], ..all }
                .cubes(&Luts::new(&Store::new(std::env::temp_dir().join(format!("photoselector-preset-lut-{}", std::process::id()))).unwrap()))
                .is_err()
        );
        // plik jednego efektu nie zawiera poziomów ani tła
        let one = Look { effects: Effects { back: Some(Default::default()), ..Effects::default() }, ..Look::default() };
        assert!(one.to_bytes(Kind::Effect).is_err());
    }

    #[test]
    fn foreign_and_broken_files_are_refused() {
        let read = |t: &str| Look::read(Kind::Preset, t.as_bytes());
        for bad in ["", "{}", "[]", "{", r#"{"format":"inny","version":1}"#, r#"{"format":"photoselector-effect","version":1,"effects":{"grain":{}}}"#] {
            assert!(read(bad).err().unwrap().contains("nie jest plik presetu"), "{bad}");
        }
        assert!(read(r#"{"format":"photoselector-preset","version":4}"#).err().unwrap().contains("nowsza wersja"));
        assert!(read(r#"{"format":"photoselector-preset","version":1,"color":{"warm":9}}"#).is_err());
        assert!(read(r#"{"format":"photoselector-preset","version":1,"color":{"style":"obcy"}}"#).err().unwrap().contains("nie zna stylu"));
        // nieznany efekt i złe ustawienie nie psują reszty
        let (l, skipped) = read("\u{feff}{\"format\":\"photoselector-preset\",\"version\":1,\"effects\":{\"grain\":{\"size\":0.2},\"hologram\":{},\"dust\":{\"amount\":7},\"leak\":{\"kind\":\"zielony\"}}}").unwrap();
        assert!(l.effects.grain.is_some_and(|g| g.size == 0.2) && l.effects.dust.is_none() && l.effects.leak.is_none());
        assert_eq!(skipped, ["dust", "hologram", "leak"]);
        assert!(
            Look::read(Kind::Effect, br#"{"format":"photoselector-effect","version":1,"effects":{"hologram":{}}}"#).err().unwrap().contains("nie zna efektu")
        );
    }

    #[test]
    fn files_stay_in_program_data() {
        let dir = std::env::temp_dir().join(format!("photoselector-presety-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir.join("dane")).unwrap();
        let p = Presets::new(&store);
        let at = dir.join("Mój.pspreset");
        assert_eq!(p.save(Kind::Preset, &at, &look(), false).unwrap(), "Mój");
        assert_eq!(p.add(Kind::Preset, &at).unwrap(), ("Mój".to_string(), vec![]));
        // zastąpiony plik zmienia też to, co jest w programie, a inny o tej samej nazwie dostaje numer
        let new = Look { effects: Effects::default(), ..look() };
        assert_eq!(p.save(Kind::Preset, &at, &new, true).unwrap(), "Mój");
        assert_eq!((p.list(Kind::Preset), p.get(Kind::Preset, "Mój").unwrap()), (vec!["Mój".to_string()], new));
        assert_eq!(p.save(Kind::Preset, &at, &look(), false).unwrap(), "Mój (2)");
        assert!(p.list(Kind::Effect).is_empty() && p.get(Kind::Preset, "..\\Mój").is_err() && p.add(Kind::Effect, &at).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Zapis zmian nie pyta o plik, da się cofnąć, a kopia jest osobnym presetem.
    #[test]
    fn changes_are_kept_in_a_preset_and_can_be_undone() {
        let dir = std::env::temp_dir().join(format!("photoselector-preset-zmiany-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let all = Presets::new(&Store::new(dir.join("dane")).unwrap());
        let (old, new) = (look(), Look { color: Color { contrast: 0.4, ..look().color }, ..look() });
        let contrast = |name: &str| all.get(Kind::Preset, name).unwrap().color.contrast;
        assert_eq!(all.copy("Lato", &old).unwrap(), "Lato");
        // taka sama kopia też jest osobna, a zajęta nazwa dostaje numer
        assert_eq!((all.copy("Lato 2", &old).unwrap(), all.copy("lato", &old).unwrap()), ("Lato 2".into(), "lato (2)".into()));
        assert!(all.copy("../x", &old).is_err() && all.copy(" ", &old).is_err() && all.keep("Nie ma", &new).is_err());
        all.keep("Lato", &new).unwrap();
        assert_eq!((contrast("Lato"), contrast("Lato 2")), (0.4, -0.2));
        assert!(all.unkeep("Lato 2").is_err());
        all.unkeep("Lato").unwrap();
        assert!(contrast("Lato") == -0.2 && all.unkeep("Lato").is_err());
        all.export("Lato", &dir.join("plik.pspreset")).unwrap();
        assert!(Look::read(Kind::Preset, &std::fs::read(dir.join("plik.pspreset")).unwrap()).unwrap().0.color == old.color);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
