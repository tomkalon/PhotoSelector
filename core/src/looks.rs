//! Style nasycone: przyroda i ulica. Każda barwa ma własne przesunięcie, siłę i jasność, więc zieleń może być głęboka
//! bez pomarańczowej skóry. Kolor gęstnieje jak na kliszy: im mocniejszy, tym ciemniejszy, a nie jaskrawszy.
use crate::light::{encoded, linear, step};

/// Barwy, dla których styl ma osobne liczby: czerwień, pomarańcz, żółć, zieleń, turkus, błękit, fiolet (w stopniach).
const HUES: [f32; 7] = [28.0, 60.0, 98.0, 135.0, 195.0, 255.0, 310.0];

struct Look {
    /// Dla każdej barwy: o ile stopni ją obrócić, ile razy wzmocnić i o ile zmienić jasność.
    hues: [[f32; 3]; 7],
    /// Kontrast i środek, wokół którego działa.
    contrast: [f32; 2],
    /// Jasność czerni i bieli.
    ends: [f32; 2],
    /// Barwa cieni i świateł, w osiach zieleń-czerwień i błękit-żółć.
    dark: [f32; 2],
    light: [f32; 2],
    /// O ile ciemnieje mocny kolor.
    dense: f32,
}

fn look(id: &str) -> Option<Look> {
    Some(match id {
        // głęboka, chłodniejsza zieleń i prawie czarne tło, a kwiaty zostają mocne
        "forest" => Look {
            hues: [[0.0, 1.2, 0.0], [2.0, 1.08, 0.0], [12.0, 1.25, -0.03], [7.0, 1.45, -0.045], [-8.0, 1.2, -0.03], [0.0, 1.2, -0.02], [-3.0, 1.35, 0.0]],
            contrast: [0.55, 0.5],
            ends: [0.0, 0.99],
            dark: [-0.006, 0.006],
            light: [0.0, 0.006],
            dense: 0.35,
        },
        // jasna, żółtawa zieleń, miękkie cienie i ciepłe światło
        "meadow" => Look {
            hues: [[4.0, 1.12, 0.01], [3.0, 1.12, 0.01], [14.0, 1.3, 0.01], [-1.0, 1.38, 0.02], [-8.0, 1.15, 0.0], [-4.0, 1.2, 0.0], [0.0, 1.2, 0.0]],
            contrast: [0.12, 0.5],
            ends: [0.05, 0.985],
            dark: [-0.001, 0.014],
            light: [-0.002, 0.016],
            dense: 0.12,
        },
        // zachód słońca i jesień: gęsty bursztyn i czerwień, ciemne ciepłe cienie
        "golden" => Look {
            hues: [[9.0, 1.22, -0.01], [0.0, 1.3, 0.0], [-12.0, 1.4, 0.0], [-10.0, 1.0, -0.02], [0.0, 0.8, -0.02], [6.0, 0.85, -0.03], [12.0, 1.0, -0.01]],
            contrast: [0.42, 0.52],
            ends: [0.015, 0.975],
            dark: [0.009, 0.014],
            light: [0.006, 0.034],
            dense: 0.3,
        },
        // stalowe cienie, brzoskwiniowe światła, a z kolorów zostaje rdza
        "rust" => Look {
            hues: [
                [14.0, 1.25, -0.01],
                [-6.0, 1.35, -0.02],
                [-18.0, 0.85, -0.02],
                [8.0, 0.42, -0.05],
                [10.0, 0.6, -0.04],
                [-18.0, 0.62, -0.05],
                [6.0, 0.55, -0.03],
            ],
            contrast: [0.55, 0.57],
            ends: [0.045, 0.975],
            dark: [-0.016, -0.011],
            light: [0.009, 0.01],
            dense: 0.25,
        },
        // południe na targu: twarde słońce, kremowe światła, ziemiste cienie i czyste kolory
        "noon" => Look {
            hues: [[8.0, 1.12, -0.01], [4.0, 1.18, 0.0], [-4.0, 1.25, 0.0], [2.0, 1.1, -0.03], [4.0, 0.95, -0.02], [-6.0, 0.95, -0.01], [0.0, 1.05, 0.0]],
            contrast: [0.6, 0.55],
            ends: [0.02, 0.975],
            dark: [0.005, 0.009],
            light: [0.002, 0.022],
            dense: 0.25,
        },
        // to samo co „rust”, ale na szarym RAW-ie: mocniejszy kontrast i kolor od podstaw, a żółty zostaje ciepły
        "raw:asphalt" => Look {
            hues: [
                [10.0, 1.6, -0.01],
                [-6.0, 1.7, -0.02],
                [-22.0, 0.95, -0.03],
                [6.0, 0.4, -0.05],
                [8.0, 0.55, -0.04],
                [-16.0, 0.55, -0.05],
                [30.0, 0.25, -0.02],
            ],
            contrast: [1.0, 0.48],
            ends: [0.045, 0.975],
            dark: [-0.02, -0.016],
            light: [0.008, 0.012],
            dense: 0.22,
        },
        // twarde słońce na tynku: czyste, ciepłe kolory i głębokie cienie
        "raw:plaster" => Look {
            hues: [[8.0, 1.75, 0.0], [2.0, 1.9, 0.01], [-14.0, 1.8, 0.0], [2.0, 1.6, -0.02], [4.0, 1.45, -0.01], [-8.0, 1.5, -0.01], [26.0, 0.6, 0.0]],
            contrast: [0.95, 0.4],
            ends: [0.012, 0.985],
            dark: [0.005, 0.009],
            light: [0.002, 0.024],
            dense: 0.24,
        },
        // czyste, świeże kolory i naturalna zieleń, bez zabarwionych cieni
        "raw:dew" => Look {
            hues: [[2.0, 1.32, 0.0], [-2.0, 1.16, 0.01], [4.0, 1.3, 0.01], [3.0, 1.36, 0.005], [-2.0, 1.4, 0.0], [-4.0, 1.5, -0.005], [0.0, 1.25, 0.0]],
            contrast: [0.65, 0.44],
            ends: [0.008, 0.99],
            dark: [-0.002, -0.002],
            light: [-0.001, 0.003],
            dense: 0.2,
        },
        // ciepłe światło i miękkie cienie, a chłodne kolory się wycofują
        "raw:honey" => Look {
            hues: [[7.0, 1.3, 0.0], [0.0, 1.24, 0.014], [-10.0, 1.35, 0.005], [-12.0, 0.92, -0.01], [0.0, 0.8, -0.01], [4.0, 0.82, -0.01], [14.0, 0.75, 0.0]],
            contrast: [0.55, 0.45],
            ends: [0.025, 0.98],
            dark: [0.006, 0.01],
            light: [0.006, 0.03],
            dense: 0.18,
        },
        // dawna odbitka: podniesione czernie, kremowe światła i przygaszone kolory
        "raw:keepsake" => Look {
            hues: [[6.0, 1.08, 0.0], [0.0, 1.1, 0.005], [-8.0, 1.0, 0.0], [8.0, 0.7, -0.015], [2.0, 0.8, -0.01], [-14.0, 0.85, -0.01], [14.0, 0.75, 0.0]],
            contrast: [0.4, 0.46],
            ends: [0.085, 0.955],
            dark: [-0.008, -0.005],
            light: [0.003, 0.018],
            dense: 0.22,
        },
        // czarno-biały: jasna skóra, ciemne niebo i liście, głęboka czerń
        "raw:graphite" => Look {
            hues: [[0.0, 0.0, 0.01], [0.0, 0.0, 0.03], [0.0, 0.0, 0.015], [0.0, 0.0, -0.03], [0.0, 0.0, -0.045], [0.0, 0.0, -0.07], [0.0, 0.0, -0.02]],
            contrast: [1.1, 0.45],
            ends: [0.0, 0.985],
            dark: [0.0, 0.0],
            light: [0.0, 0.0],
            dense: 0.0,
        },
        // ludzie w lesie i w górach: ciemniejsza, oliwkowa zieleń, ciepła jasna skóra i spokojna dal
        "raw:trail" => Look {
            hues: [[6.0, 1.28, 0.01], [-1.0, 1.18, 0.024], [-12.0, 1.05, 0.0], [-13.0, 0.85, -0.05], [-6.0, 0.85, -0.02], [-6.0, 1.1, 0.005], [8.0, 0.85, 0.0]],
            contrast: [0.6, 0.43],
            ends: [0.022, 0.98],
            dark: [-0.003, 0.0],
            light: [0.002, 0.006],
            dense: 0.22,
        },
        _ => return None,
    })
}

/// Jasność i dwie osie barwy, ułożone tak, jak widzi je oko (OKLab).
fn lab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}
/// Z powrotem do światła kanałów. Może wyjść poza 0..1.
fn rgb([l, a, b]: [f32; 3]) -> [f32; 3] {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}

/// Styl nałożony na jeden kolor. `None`, gdy nazwa jest z innej listy.
pub(crate) fn at(id: &str, c: [f32; 3]) -> Option<[f32; 3]> {
    let k = look(id)?;
    let [l, a, b] = lab(c.map(|v| v.clamp(0.0, 1.0)));
    let (chroma, hue) = (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0));
    // między dwiema sąsiednimi barwami liczby przechodzą gładko
    let n = HUES.iter().rposition(|h| *h <= hue).unwrap_or(HUES.len() - 1);
    let (from, to) = (HUES[n], HUES[(n + 1) % HUES.len()]);
    let t = step(0.0, 1.0, (hue - from).rem_euclid(360.0) / (to - from).rem_euclid(360.0));
    let [turn, gain, lift]: [f32; 3] = std::array::from_fn(|i| k.hues[n][i] + (k.hues[(n + 1) % HUES.len()][i] - k.hues[n][i]) * t);
    // prawie szare miejsca nie mają barwy, więc nie mogą się obracać ani zmieniać jasności
    let coloured = step(0.01, 0.09, chroma);
    // mocne kolory rosną coraz wolniej, więc nic się nie zlewa w jedną plamę
    let grown = chroma * (1.0 + (gain - 1.0) * if gain > 1.0 { coloured * (1.0 - step(0.1, 0.27, chroma)) } else { 1.0 });
    let tone = l + 1.5 * k.contrast[0] * l * (1.0 - l) * (l - k.contrast[1]);
    let tone = tone + coloured * (lift - k.dense * (grown - 0.05).max(0.0) * tone);
    let l = k.ends[0] + tone.clamp(0.0, 1.0) * (k.ends[1] - k.ends[0]);
    let (dark, light) = (step(0.02, 0.25, l) * (1.0 - step(0.25, 0.62, l)), step(0.5, 0.9, l));
    let (sin, cos) = (hue + turn * coloured).to_radians().sin_cos();
    let own = [grown * cos + k.dark[0] * dark + k.light[0] * light, grown * sin + k.dark[1] * dark + k.light[1] * light];
    let made = |s: f32| rgb([l, own[0] * s, own[1] * s]);
    let fits = |c: [f32; 3]| c.iter().all(|v| (-0.0005..=1.0005).contains(v));
    let mut out = made(1.0);
    if !fits(out) {
        // kolor, którego ekran nie pokaże, traci nasycenie, a nie jasność ani barwę
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..9 {
            let mid = (low + high) / 2.0;
            if fits(made(mid)) { low = mid } else { high = mid }
        }
        out = made(low);
    }
    Some(out.map(|v| encoded(v.clamp(0.0, 1.0))))
}
