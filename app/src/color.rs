//! Styl i kolor zdjęcia: pasek ze stylami, pliki LUT i dobór barwy. Podgląd i zapis są razem ze światłem w `main.rs`.
use crate::{App, Shared, log, raw::seen};
use photoselector_core::{
    RgbImage, analyze,
    color::{self, Color, Grade, OWN, RAWS, STYLES},
    light::{self, Light},
    raw::Raw,
};
use rayon::prelude::*;
use serde::Serialize;

/// Sprawdza ustawienia i przygotowuje je do nałożenia.
fn grade(app: &App, light: &Light, color: &Color) -> Result<Grade, String> {
    if !light.valid() || !color.valid() {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    Ok(color.grade(Some(&app.luts.of(color)?)))
}

/// Style na pasku: najpierw zdjęcie bez stylu, potem wbudowane, te do RAW-ów i na końcu wczytane.
fn ids(app: &App) -> Vec<String> {
    std::iter::once("").chain(STYLES).chain(RAWS).map(String::from).chain(app.luts.list().into_iter().map(|n| format!("{OWN}{n}"))).collect()
}

#[tauri::command(async)]
pub fn color_styles(app: Shared) -> Vec<String> {
    ids(&app)
}

/// Wielkość miniatury stylu. Boki dzielą się przez 16, żeby sąsiednie miniatury w jednym JPG się nie mieszały.
pub fn tile(w: u32, h: u32) -> (u32, u32) {
    let k = 320.0 / w.max(h) as f32;
    let side = |v: u32| (((v as f32 * k) / 16.0).round() as u32).max(1) * 16;
    (side(w), side(h))
}

/// Zdjęcie w każdym z podanych stylów, jedno pod drugim w jednym JPG. Zepsuty styl zostaje bez zmian.
#[tauri::command(async)]
pub fn color_sheet(turn: u64, id: usize, raw: Option<Raw>, light: Light, styles: Vec<String>, app: Shared) -> Result<tauri::ipc::Response, String> {
    let (l, light) = seen(&app, turn, id, raw, light)?;
    let (w, h) = tile(l.img.width(), l.img.height());
    // JPG ma najwyżej 65 535 punktów wysokości
    if !light.valid() || styles.is_empty() || styles.len() * h as usize > 65_000 {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let mut small = analyze::shrink_rgb(&l.img, w.min(l.img.width()), h.min(l.img.height()));
    light::apply(&mut small, &light);
    let (w, h) = small.dimensions();
    let app: &App = &app;
    let tiles: Vec<Vec<u8>> = styles
        .into_par_iter()
        .map(|style| {
            let mut img = small.clone();
            match grade(app, &Light::default(), &Color { style, ..Color::default() }) {
                Ok(g) => light::develop(&mut img, &Light::default(), &g),
                Err(e) => log::write("BŁĄD", &format!("miniatura stylu: {e}")),
            }
            img.into_raw()
        })
        .collect();
    let sheet = RgbImage::from_raw(w, h * tiles.len() as u32, tiles.concat()).ok_or("Nie udało się przygotować stylów")?;
    Ok(tauri::ipc::Response::new(analyze::encode_live(&sheet, l.icc.as_deref())?))
}

/// Barwa i kontrast dobrane do zdjęcia po korekcie światła.
#[tauri::command(async)]
pub fn color_plan(turn: u64, id: usize, raw: Option<Raw>, light: Light, app: Shared) -> Result<Color, String> {
    if !light.valid() {
        return Err("Nieprawidłowe ustawienia korekty".into());
    }
    let (l, light) = seen(&app, turn, id, raw, light)?;
    let (w, h) = tile(l.img.width(), l.img.height());
    let mut small = analyze::shrink_rgb(&l.img, w.min(l.img.width()), h.min(l.img.height()));
    light::apply(&mut small, &light);
    Ok(color::auto(&small))
}

#[derive(Serialize, Default)]
pub struct Loaded {
    /// Style, efekty i presety gotowe do użycia.
    pub styles: Vec<String>,
    pub effects: Vec<String>,
    pub presets: Vec<String>,
    /// Czego nie udało się wczytać i dlaczego.
    pub errors: Vec<String>,
}

/// Usuwa wczytany styl. Plik trafia do Kosza Windows.
#[tauri::command(async)]
pub fn lut_remove(style: String, app: Shared) -> Result<(), String> {
    let name = style.strip_prefix(OWN).ok_or("Tego stylu nie można usunąć")?;
    app.luts.remove(name)?;
    log::write("STYL", &format!("usunięto {name}"));
    Ok(())
}

/// Cofa ostatnie usunięcie stylu.
#[tauri::command(async)]
pub fn lut_undo(style: String, app: Shared) -> Result<String, String> {
    let name = app.luts.undo(style.strip_prefix(OWN).unwrap_or(&style))?;
    log::write("STYL", &format!("przywrócono {name}"));
    Ok(format!("{OWN}{name}"))
}
