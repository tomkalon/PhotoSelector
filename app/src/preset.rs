//! Efekty i presety: lista, miniatury, wczytywanie, zapis do pliku i usuwanie. Podgląd jest razem ze światłem w `main.rs`.
use crate::{App, Shared, color::Loaded, color::tile, log, raw::seen};
use photoselector_core::{
    Rgb, RgbImage, analyze,
    color::{Color, OWN},
    edit::{Edit, Kit},
    effect::Effects,
    imageops,
    light::{self, Light},
    preset::{Kind, Look},
    raw::Raw,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct Own {
    name: String,
    #[serde(flatten)]
    look: Look,
}
#[derive(Serialize)]
pub struct Lists {
    effects: Vec<Own>,
    presets: Vec<Own>,
}

/// Efekty i presety użytkownika. Plik zepsuty poza programem nie zabiera reszty listy.
#[tauri::command(async)]
pub fn preset_list(app: Shared) -> Lists {
    let all = |kind| {
        let read = |name: String| app.presets.get(kind, &name).inspect_err(|e| log::write("BŁĄD", &format!("{name}: {e}"))).ok().map(|look| Own { name, look });
        app.presets.list(kind).into_iter().filter_map(read).collect()
    };
    Lists { effects: all(Kind::Effect), presets: all(Kind::Preset) }
}

#[derive(Deserialize)]
pub struct Tile {
    color: Color,
    effects: Effects,
    /// Preset użytkownika. Styl może mieć tylko w swoim pliku, więc bierzemy go stamtąd.
    preset: Option<String>,
    /// Własne światło kafelka, na przykład kroku historii. Bez niego obowiązuje wspólne.
    #[serde(default)]
    light: Option<Light>,
    /// Ile razy powiększyć środek zdjęcia, żeby było widać drobne ziarno.
    zoom: f32,
}

/// Zdjęcie w każdym z podanych wyglądów, jedno pod drugim w jednym JPG. Ramka mieści się w miniaturze.
#[tauri::command(async)]
pub fn look_sheet(turn: u64, id: usize, raw: Option<Raw>, light: Light, tiles: Vec<Tile>, app: Shared) -> Result<tauri::ipc::Response, String> {
    let (l, light) = seen(&app, turn, id, raw, light)?;
    let (w, h) = tile(l.img.width(), l.img.height());
    let (w, h) = (w.min(l.img.width()), h.min(l.img.height()));
    let bad = |t: &Tile| t.light.is_some_and(|l| !l.valid()) || !t.color.valid() || !t.effects.valid() || !(1.0..=8.0).contains(&t.zoom);
    if !light.valid() || tiles.is_empty() || tiles.len() * h as usize > 65_000 || tiles.iter().any(bad) {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let app: &App = &app;
    let one = |t: &Tile| -> Result<RgbImage, String> {
        let mut img = if t.zoom > 1.0 { analyze::shrink_rgb(&middle(&l.img, t.zoom), w, h) } else { analyze::shrink_rgb(&l.img, w, h) };
        light::apply(&mut img, t.light.as_ref().unwrap_or(&light));
        let own = t.preset.as_ref().map(|n| app.presets.get(Kind::Preset, n)).transpose()?;
        let luts = own.as_ref().map_or_else(|| app.luts.of(&t.color), |p| p.cubes(&app.luts))?;
        let e = Edit { color: t.color.clone(), effects: t.effects, ..Edit::default() };
        fit(&e.look(img, Some(&Kit { luts, card: t.effects.card().and_then(|id| app.cards.get(id).ok()), ..Kit::default() }), None, t.zoom), w, h)
    };
    let all: Vec<Vec<u8>> = tiles
        .par_iter()
        .map(|t| {
            one(t)
                .unwrap_or_else(|e| {
                    log::write("BŁĄD", &format!("miniatura: {e}"));
                    analyze::shrink_rgb(&l.img, w, h)
                })
                .into_raw()
        })
        .collect();
    let sheet = RgbImage::from_raw(w, h * all.len() as u32, all.concat()).ok_or("Nie udało się przygotować miniatur")?;
    Ok(tauri::ipc::Response::new(analyze::encode_live(&sheet, l.icc.as_deref())?))
}

/// Środek zdjęcia, `zoom` razy mniejszy od całości.
fn middle(img: &RgbImage, zoom: f32) -> RgbImage {
    let part = |v: u32| ((v as f32 / zoom) as u32).clamp(1, v);
    let (w, h) = (part(img.width()), part(img.height()));
    imageops::crop_imm(img, (img.width() - w) / 2, (img.height() - h) / 2, w, h).to_image()
}
/// Cały obraz w polu o podanym rozmiarze, na tle koloru kafelka.
fn fit(img: &RgbImage, w: u32, h: u32) -> Result<RgbImage, String> {
    if img.dimensions() == (w, h) {
        return Ok(img.clone());
    }
    let k = (w as f32 / img.width() as f32).min(h as f32 / img.height() as f32).min(1.0);
    let side = |v: u32, most: u32| ((v as f32 * k).round() as u32).clamp(1, most);
    let small = analyze::shrink_rgb(img, side(img.width(), w), side(img.height(), h));
    let mut out = RgbImage::from_pixel(w, h, Rgb([38, 40, 46]));
    imageops::replace(&mut out, &small, i64::from((w - small.width()) / 2), i64::from((h - small.height()) / 2));
    Ok(out)
}

/// Pyta o pliki stylów, efektów i presetów i kopiuje je do danych programu. Bez wyboru nic się nie dzieje.
#[tauri::command(async)]
pub fn look_load(app: Shared) -> Loaded {
    let paths = rfd::FileDialog::new()
        .set_title("Wczytaj LUT, efekt albo preset")
        .add_filter("LUT, efekt i preset (.cube, .psfx, .pspreset)", &["cube", "psfx", "pspreset"])
        .pick_files()
        .unwrap_or_default();
    let mut done = Loaded::default();
    for p in paths {
        let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let kind = match p.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() {
            "psfx" => Some(Kind::Effect),
            "pspreset" => Some(Kind::Preset),
            _ => None,
        };
        let r = match kind {
            Some(k) => app.presets.add(k, &p),
            None => app.luts.add(&p).map(|n| (n, Vec::new())),
        };
        match r {
            Ok((name, skipped)) => {
                log::write("STYL", &format!("wczytano {file} jako {name}"));
                if !skipped.is_empty() {
                    done.errors.push(format!("{file}: pominięto nieznane efekty ({}).", skipped.join(", ")));
                }
                match kind {
                    Some(Kind::Effect) => done.effects.push(name),
                    Some(Kind::Preset) => done.presets.push(name),
                    None => done.styles.push(format!("{OWN}{name}")),
                }
            }
            Err(e) => {
                log::write("BŁĄD", &format!("{}: {e}", p.display()));
                done.errors.push(format!("{file}: {e}"));
            }
        }
    }
    done
}

/// Ustawienia presetu użytkownika. Styl, który preset niesie w sobie, trafia przy tym do wczytanych LUT-ów.
#[tauri::command(async)]
pub fn preset_use(name: String, app: Shared) -> Result<Look, String> {
    let mut look = app.presets.get(Kind::Preset, &name)?;
    for (style, lut) in look.color.styles_mut().zip(&look.luts) {
        if let (Some(text), Some(name)) = (lut, style.strip_prefix(OWN)) {
            *style = format!("{OWN}{}", app.luts.put(name, text)?);
        }
    }
    // o brakującym stylu lepiej powiedzieć teraz niż przy zapisie zdjęcia
    app.luts.of(&look.color)?;
    Ok(look)
}

/// Wygląd razem z treścią własnych LUT-ów, żeby plik działał też na innym komputerze.
fn whole(app: &App, kind: Kind, color: Color, effects: Effects) -> Result<Look, String> {
    let text = |style: &str| style.strip_prefix(OWN).filter(|_| kind == Kind::Preset).map(|n| app.luts.text(n)).transpose();
    let luts = color.styles().map(|s| text(s)).collect::<Result<Vec<_>, _>>()?;
    Ok(Look { color, effects, luts })
}
/// Zapisuje zmiany w presecie użytkownika, bez pytania o plik.
#[tauri::command(async)]
pub fn preset_keep(name: String, color: Color, effects: Effects, app: Shared) -> Result<(), String> {
    app.presets.keep(&name, &whole(&app, Kind::Preset, color, effects)?)?;
    log::write("STYL", &format!("zapisano zmiany w presecie {name}"));
    Ok(())
}
#[tauri::command(async)]
pub fn preset_unkeep(name: String, app: Shared) -> Result<(), String> {
    app.presets.unkeep(&name)
}
/// Nowy preset z podanym wyglądem. Zwraca nazwę, którą dostał.
#[tauri::command(async)]
pub fn preset_copy(name: String, color: Color, effects: Effects, app: Shared) -> Result<String, String> {
    let name = app.presets.copy(&name, &whole(&app, Kind::Preset, color, effects)?)?;
    log::write("STYL", &format!("skopiowano preset jako {name}"));
    Ok(name)
}
/// Pyta o miejsce i zapisuje tam plik presetu. Zwraca ścieżkę, a bez wybranego miejsca nic.
#[tauri::command(async)]
pub fn preset_file(name: String, app: Shared) -> Result<Option<String>, String> {
    let ext = Kind::Preset.ext();
    let dialog = rfd::FileDialog::new().set_title("Zapisz preset").add_filter(format!("Preset PhotoSelectora (.{ext})"), &[ext]);
    let Some(path) = dialog.set_file_name(format!("{name}.{ext}")).save_file() else { return Ok(None) };
    let path = crate::edits::with_ext(path, ext)?;
    app.presets.export(&name, &path)?;
    log::write("STYL", &format!("zapisano {}", path.display()));
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Pyta o miejsce, zapisuje plik i dodaje go do programu. Zwraca nazwę, a bez wybranego miejsca nic.
#[tauri::command(async)]
pub fn preset_save(kind: Kind, name: String, color: Color, effects: Effects, app: Shared) -> Result<Option<String>, String> {
    let look = whole(&app, kind, color, effects)?;
    let ext = kind.ext();
    let (title, filter) = if kind == Kind::Effect { ("Zapisz efekt", "Efekt PhotoSelectora") } else { ("Zapisz preset", "Preset PhotoSelectora") };
    let dialog = rfd::FileDialog::new().set_title(title).add_filter(format!("{filter} (.{ext})"), &[ext]);
    let Some(path) = dialog.set_file_name(format!("{name}.{ext}")).save_file() else { return Ok(None) };
    let path = crate::edits::with_ext(path, ext)?;
    let name = app.presets.save(kind, &path, &look, path.exists())?;
    log::write("STYL", &format!("zapisano {}", path.display()));
    Ok(Some(name))
}

/// Usuwa efekt albo preset z programu. Plik trafia do Kosza Windows.
#[tauri::command(async)]
pub fn preset_remove(kind: Kind, name: String, app: Shared) -> Result<(), String> {
    app.presets.remove(kind, &name)?;
    log::write("STYL", &format!("usunięto {name}.{}", kind.ext()));
    Ok(())
}

/// Cofa ostatnie usunięcie.
#[tauri::command(async)]
pub fn preset_undo(kind: Kind, name: String, app: Shared) -> Result<String, String> {
    app.presets.undo(kind, &name)
}
