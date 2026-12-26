//! Dopasowanie do wzoru: zdjęcia mają wyglądać podobnie, a nie mieć takie same suwaki.
//!
//! Każde zdjęcie mierzymy raz, z miniatury. Wystarczy to, żeby dobrać mu jasność, barwę i kontrast bez
//! ponownego oglądania obrazu, więc zmiana ustawień w oknie działa od razu.
use crate::analyze::shrink_rgb;
use crate::color::{Color, Layer, cast, curve};
use crate::effect::Effects;
use crate::faces;
use crate::light::{Light, Scene, after, luma, step};
use image::RgbImage;
use serde::{Deserialize, Serialize};

/// Tyle jasności, od najciemniejszej do najjaśniejszej, opisuje całe zdjęcie.
const TONES: usize = 48;
/// Najdalej tyle EV od ustawienia wzoru: z twarzami i bez nich.
const FAR: [f32; 2] = [1.5, 1.0];

/// To, co o zdjęciu trzeba wiedzieć, żeby je dopasować.
#[derive(Clone, Debug)]
pub struct Measure {
    tones: Vec<f32>,
    /// Jasność głównych twarzy.
    face: Option<f32>,
    /// Zabarwienie światła: cieplej i bardziej różowo, w EV. Brak, gdy na zdjęciu nie ma nic prawie szarego.
    cast: Option<[f32; 2]>,
}

/// Co ma być podobne.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Parts {
    pub light: bool,
    pub warm: bool,
    pub contrast: bool,
    pub style: bool,
}

/// Ustawienia, z którymi zdjęcie wygląda tak jak wzór.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub light: Light,
    pub color: Color,
    #[serde(default)]
    pub effects: Effects,
}

impl Measure {
    pub fn new(img: &RgbImage) -> Self {
        let (w, h) = faces::input_size(img.width(), img.height());
        let small = shrink_rgb(img, w, h);
        Self::with(&small, &faces::detect(&small).unwrap_or_default())
    }
    fn with(small: &RgbImage, found: &[faces::Face]) -> Self {
        let mut all: Vec<f32> = small.pixels().map(|p| luma(&p.0)).collect();
        all.sort_unstable_by(f32::total_cmp);
        if all.is_empty() {
            all.push(0.5);
        }
        let tones = (0..TONES).map(|i| all[((i as f32 + 0.5) / TONES as f32 * all.len() as f32) as usize]).collect();
        let scene = Scene::with(small, found, None);
        Self { tones, face: (scene.faces > 0).then_some(scene.mid), cast: cast(small) }
    }

    /// Jasności po korekcie.
    fn shown(&self, l: &Light, contrast: f32) -> Vec<f32> {
        self.tones.iter().map(|v| curve(after(l, *v), contrast)).collect()
    }
    /// Jasność tematu: twarzy, a bez nich środkowych tonów.
    fn level(&self, face: bool, l: &Light, contrast: f32) -> f32 {
        match self.face.filter(|_| face) {
            Some(v) => curve(after(l, v), contrast),
            None => mean(&self.shown(l, contrast)[TONES / 6..TONES - TONES / 6]),
        }
    }
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len() as f32
}
fn spread(v: &[f32]) -> f32 {
    let m = mean(v);
    (v.iter().map(|v| (v - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
}
/// Miejsce z przedziału, w którym rosnąca funkcja osiąga zero, albo najbliższy koniec.
fn solve(mut a: f32, mut b: f32, f: impl Fn(f32) -> f32) -> f32 {
    for _ in 0..18 {
        let m = (a + b) / 2.0;
        if f(m) < 0.0 { a = m } else { b = m }
    }
    (a + b) / 2.0
}

/// Ustawienia dla zdjęcia `x`, z którymi będzie wyglądać jak wzór `m` z wyglądem `look`. `power` od 0 do 1 to siła dopasowania.
pub fn fit(m: &Measure, look: &Look, x: &Measure, parts: &Parts, power: f32) -> Look {
    let (light, color) = (&look.light, &look.color);
    let face = m.face.is_some() && x.face.is_some();
    let goal = m.level(face, light, color.contrast);
    let tones = m.shown(light, color.contrast);
    // światła i cienie takie jak we wzorze, a dobieramy samą ekspozycję: po niej zdjęcia mają podobne tony
    let lit = |e: f32| if parts.light { Light { exposure: e, ..*light } } else { Light::default() };
    let brighter = |contrast: f32| {
        let far = FAR[usize::from(!face)];
        solve((light.exposure - far).max(-1.5), (light.exposure + far).min(1.5), |e| x.level(face, &lit(e), contrast) - goal)
    };
    let mut contrast = if parts.contrast { color.contrast } else { 0.0 };
    let mut exposure = brighter(contrast);
    if parts.contrast {
        for _ in 0..3 {
            let l = lit(exposure);
            contrast = solve((color.contrast - 0.35).max(-1.0), (color.contrast + 0.35).min(1.0), |c| spread(&x.shown(&l, c)) - spread(&tones));
            exposure = brighter(contrast);
        }
    }
    // inne tony mimo tej samej jasności to inna scena: ciemny strój albo jasne niebo nie mogą przesądzać o ekspozycji
    let rest = x.shown(&lit(exposure), contrast).iter().zip(&tones).map(|(a, b)| (a - b).abs()).sum::<f32>() / TONES as f32;
    let same = 1.0 - 0.6 * step(0.03, 0.14, rest);
    exposure = light.exposure + (exposure - light.exposure) * if face { 1.0 } else { same };
    if parts.contrast {
        contrast = color.contrast + (contrast - color.contrast) * same;
    }
    let (mut warm, mut tint) = (0.0, 0.0);
    if parts.warm {
        (warm, tint) = (color.warm, color.tint);
        if let (Some(a), Some(b)) = (m.cast, x.cast) {
            // tyle EV różnicy między kanałami daje cały suwak
            let off = |i: usize, unit: f32, most: f32| {
                let d = (a[i] - b[i]) / unit;
                if d.abs() < 0.03 { 0.0 } else { d.clamp(-most, most) }
            };
            warm = (warm + off(0, 0.8, 0.6)).clamp(-1.0, 1.0);
            tint = (tint + off(1, 0.64, 0.4)).clamp(-1.0, 1.0);
        }
    }
    let k = power.clamp(0.0, 1.0);
    let shift = |v: f32| if parts.warm { (v * k).round() + 0.0 } else { 0.0 };
    let round = |v: f32| (v * k * 100.0).round() / 100.0 + 0.0;
    let own = lit(exposure);
    // drobnej różnicy nikt nie zobaczy, a zdjęcie nie potrzebuje wtedy kopii
    let exposure = if (own.exposure * k).abs() < 0.04 { 0.0 } else { round(own.exposure) };
    let style = if parts.style { color.clone() } else { Color::default() };
    let effects = if parts.style { look.effects.scaled(k) } else { Effects::default() };
    Look {
        effects,
        light: Light { exposure, highlights: round(own.highlights), shadows: round(own.shadows) },
        color: Color {
            power: if style.style.is_empty() { 1.0 } else { round(style.power) },
            // siła mieszanki jest już w `power`, więc proporcje zostają
            share: if style.second.is_empty() || style.mix { style.share } else { round(style.share) },
            more: style.more.into_iter().map(|l| Layer { power: round(l.power), ..l }).collect(),
            style: style.style,
            second: style.second,
            mix: style.mix,
            warm: round(warm),
            tint: round(tint),
            red: shift(color.red),
            blue: shift(color.blue),
            contrast: round(contrast),
            saturation: round(style.saturation),
            clarity: round(style.clarity),
            vignette: round(style.vignette),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{Frame, Grain};
    use crate::light::{develop, linear};

    const ALL: Parts = Parts { light: true, warm: true, contrast: true, style: true };

    /// Szara scena z kilkoma kolorowymi plamami.
    fn scene() -> RgbImage {
        RgbImage::from_fn(360, 240, |x, y| {
            let v = 40.0 + 150.0 * (x as f32 / 360.0) + 20.0 * ((y as f32 / 17.0).sin());
            let v = v as u8;
            image::Rgb(if (x / 40 + y / 40) % 7 == 0 { [v, v / 2, v / 3] } else { [v, v, v] })
        })
    }
    fn changed(light: Light, color: &Color) -> RgbImage {
        let mut img = scene();
        develop(&mut img, &light, &color.grade(None));
        img
    }
    fn off(a: &RgbImage, b: &RgbImage) -> f32 {
        a.as_raw().iter().zip(b.as_raw()).map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / a.as_raw().len() as f32
    }

    #[test]
    fn the_same_photo_gets_the_same_settings() {
        let m = Measure::new(&scene());
        let look = Look {
            light: Light { exposure: 0.4, highlights: -0.3, shadows: 0.2 },
            color: Color { style: "warm".into(), power: 0.8, warm: 0.1, tint: -0.05, red: 3.0, blue: -4.0, contrast: 0.15, vignette: 0.2, ..Color::default() },
            effects: Effects { grain: Some(Grain::default()), frame: Some(Frame::default()), ..Effects::default() },
        };
        let same = fit(&m, &look, &m, &ALL, 1.0);
        assert!((same.light.exposure - 0.4).abs() < 0.02 && (same.color.contrast - 0.15).abs() < 0.02, "{same:?}");
        assert_eq!(
            (&same.color.style, same.color.power, same.color.warm, same.color.tint, same.color.vignette, same.light.shadows),
            (&"warm".to_string(), 0.8, 0.1, -0.05, 0.2, 0.2)
        );
        assert_eq!((same.color.red, same.color.blue), (3.0, -4.0));
        // drugi styl słabnie razem z pierwszym, a w mieszance zostają proporcje
        for (mix, share) in [(false, 0.3), (true, 0.6)] {
            let two = Look { color: Color { second: "retro".into(), share: 0.6, mix, ..look.color.clone() }, ..look.clone() };
            let half = fit(&m, &two, &m, &ALL, 0.5).color;
            assert_eq!((half.second.as_str(), half.power, half.share, half.mix), ("retro", 0.4, share, mix));
        }
        // bez siły nic się nie zmienia, a wzór bez ustawień nie zmienia samego siebie
        let none = fit(&m, &look, &m, &ALL, 0.0);
        assert_eq!((none.light, none.color.grade(None).is_none(), none.effects), (Light::default(), true, Effects::default()));
        assert_eq!((same.effects, fit(&m, &look, &m, &ALL, 0.5).effects.grain.map(|g| g.amount)), (look.effects, Some(0.25)));
        let plain = fit(&m, &Look { light: Light::default(), color: Color::default(), effects: Effects::default() }, &m, &ALL, 1.0);
        assert_eq!((plain.light, plain.color), (Light::default(), Color::default()));
    }

    #[test]
    fn different_exposure_and_light_end_up_looking_alike() {
        let look =
            Look { light: Light { exposure: 0.3, ..Light::default() }, color: Color { style: "film".into(), ..Color::default() }, effects: Effects::default() };
        let goal = changed(look.light, &look.color);
        let m = Measure::new(&scene());
        for (e, warm, tint) in [(-0.8, 0.0, 0.0), (0.5, 0.4, 0.0), (-0.4, -0.35, 0.2), (0.0, 0.3, -0.2)] {
            let x = changed(Light { exposure: e, ..Light::default() }, &Color { warm, tint, ..Color::default() });
            let l = fit(&m, &look, &Measure::new(&x), &ALL, 1.0);
            let (mut done, mut only) = (x.clone(), x.clone());
            develop(&mut done, &l.light, &l.color.grade(None));
            develop(&mut only, &look.light, &look.color.grade(None));
            // własne ustawienia dają wyraźnie bliższy wynik niż te same suwaki
            assert!(
                off(&done, &goal) < 5.0 && off(&done, &goal) < off(&only, &goal) * 0.5,
                "{e} {warm} {tint}: {} i {}, {l:?}",
                off(&done, &goal),
                off(&only, &goal)
            );
        }
    }

    #[test]
    fn switched_off_parts_stay_untouched() {
        let look = Look {
            light: Light { exposure: 0.6, shadows: 0.4, ..Light::default() },
            color: Color { style: "mono".into(), warm: 0.3, contrast: 0.3, saturation: 0.2, ..Color::default() },
            effects: Effects { grain: Some(Grain::default()), ..Effects::default() },
        };
        let (m, x) = (Measure::new(&scene()), Measure::new(&changed(Light { exposure: -0.7, ..Light::default() }, &Color::default())));
        let only = |light, warm, contrast, style| fit(&m, &look, &x, &Parts { light, warm, contrast, style }, 1.0);
        let l = only(true, false, false, false);
        assert!(l.light.exposure > 0.6 && l.light.shadows == 0.4 && l.color == Color::default() && l.effects.is_none(), "{l:?}");
        let l = only(false, false, false, true);
        assert_eq!((l.light, l.color), (Light::default(), Color { style: "mono".into(), saturation: 0.2, ..Color::default() }));
        let l = only(false, true, false, false);
        assert!(l.light == Light::default() && l.color.warm > 0.2 && l.color.contrast == 0.0, "{l:?}");
    }

    #[test]
    fn faces_decide_and_a_different_scene_changes_less() {
        let with =
            |face: Option<f32>, lift: f32| Measure { tones: (0..TONES).map(|i| (i as f32 / TONES as f32 * 0.6 + lift).min(1.0)).collect(), face, cast: None };
        let plain = Look { light: Light::default(), color: Color::default(), effects: Effects::default() };
        // tło jest takie samo, a twarz za ciemna
        let l = fit(&with(Some(0.6), 0.2), &plain, &with(Some(0.45), 0.2), &ALL, 1.0);
        assert!((after(&l.light, 0.45) - 0.6).abs() < 0.03, "{l:?}");
        // zdjęcie skrajnie inne nie dostaje więcej, niż da się znieść
        let night = Measure { tones: (0..TONES).map(|i| if i > TONES - 4 { 0.9 } else { 0.03 }).collect(), face: None, cast: None };
        let l = fit(&with(None, 0.3), &plain, &night, &ALL, 1.0);
        assert!(l.light.exposure > 0.0 && l.light.exposure <= 0.6 && l.light.valid() && l.color.valid(), "{l:?}");
    }

    #[test]
    fn linear_scale_is_the_one_used_by_light() {
        // `after` pracuje w skali poziomów JPG, tak jak pomiar
        assert!((linear(after(&Light { exposure: 1.0, ..Light::default() }, 0.2)) / linear(0.2)).log2() > 0.9);
    }
}
