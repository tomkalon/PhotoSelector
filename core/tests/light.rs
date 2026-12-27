//! Zapis korekty na dysku: kopia nie rusza oryginału, a nadpisanie zostawia poprzednią wersję w Koszu i datę zdjęcia.
use image::RgbImage;
use photoselector_core::{
    analyze,
    color::Color,
    crop::Crop,
    edit::{Edit, Kit},
    light::Light,
    meta, scan, series,
};

fn lit(light: Light) -> Edit {
    Edit { light, ..Edit::default() }
}

/// EXIF z aparatem, datą i obrotem. Bez daty i aparatu JPG nie miałby pary.
fn exif(turn: u8) -> Vec<u8> {
    let entry = |tag: u16, kind: u16, count: u32, value: [u8; 4]| [&tag.to_le_bytes()[..], &kind.to_le_bytes(), &count.to_le_bytes(), &value].concat();
    let mut t = [&b"II"[..], &42u16.to_le_bytes(), &8u32.to_le_bytes()].concat();
    // IFD0: 8..50, IFD EXIF: 50..68, data: 68
    t.extend(
        [
            3u16.to_le_bytes().to_vec(),
            entry(0x0110, 2, 4, *b"X-1\0"),
            entry(0x0112, 3, 1, [turn, 0, 0, 0]),
            entry(0x8769, 4, 1, 50u32.to_le_bytes()),
            vec![0; 4],
        ]
        .concat(),
    );
    t.extend([1u16.to_le_bytes().to_vec(), entry(0x9003, 2, 20, 68u32.to_le_bytes()), vec![0; 4]].concat());
    t.extend(b"2026:12:06 10:11:12\0");
    [b"Exif\0\0".to_vec(), t].concat()
}

#[test]
fn copy_and_overwrite_are_safe() {
    let dir = std::env::temp_dir().join(format!("photoselector-light-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("DSCF1.JPG");
    let img = RgbImage::from_fn(400, 300, |x, y| image::Rgb([(x / 4) as u8, (y / 4) as u8, 60]));
    let before = analyze::encode_copy(&img, None, Some(&exif(1))).unwrap();
    std::fs::write(&path, &before).unwrap();
    let mean = |p: &std::path::Path| {
        let (i, _) = analyze::upright(&std::fs::read(p).unwrap()).unwrap();
        i.as_raw().iter().map(|v| u64::from(*v)).sum::<u64>() / i.as_raw().len() as u64
    };
    let (l, dark) = (Light { exposure: 1.0, ..Light::default() }, mean(&path));

    let copy = lit(l).save(&path, &Kit::default()).unwrap();
    assert!(copy.ends_with("DSCF1_korekta.JPG") && mean(&copy) > dark + 10);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(
        lit(Light { exposure: 9.0, ..l }).save(&path, &Kit::default()).is_err() && lit(Light { shadows: f32::NAN, ..l }).save(&path, &Kit::default()).is_err()
    );
    std::fs::remove_file(copy).unwrap();
    // sam kolor też zapisuje się jako korekta
    let mono = Edit { color: Color { style: "mono".into(), ..Color::default() }, ..Edit::default() }.save(&path, &Kit::default()).unwrap();
    let (pale, _) = analyze::upright(&std::fs::read(&mono).unwrap()).unwrap();
    assert!(mono.ends_with("DSCF1_korekta.JPG") && pale.pixels().all(|p| p[0].abs_diff(p[1]) < 4 && p[1].abs_diff(p[2]) < 4));
    assert!(meta::read(&mono).unwrap().time.is_some());
    std::fs::remove_file(mono).unwrap();

    let shot = scan::one(&dir, &path).unwrap();
    let file = shot.jpg.clone().unwrap();
    // plik zmieniony od wczytania katalogu nie jest ruszany
    assert!(lit(l).overwrite(&dir, &scan::FileRef { size: 1, ..file.clone() }, &Kit::default()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    // kadr i światło zapisują się w jednym pliku
    Edit { crop: Some(Crop { w: 0.5, ..Crop::FULL }), ..lit(l) }.overwrite(&dir, &file, &Kit::default()).unwrap();
    assert!(mean(&path) > dark + 10);
    assert_eq!(analyze::upright(&std::fs::read(&path).unwrap()).unwrap().0.dimensions(), (200, 300));
    // oryginał leży obok w ukrytym folderze, a lista zdjęć go nie pokazuje
    let hidden = photoselector_core::kept::all(&path);
    assert!(hidden.len() == 1 && std::fs::read(&hidden[0]).unwrap() == before);
    assert_eq!(scan::scan(&dir).0.len(), 1);
    let new = scan::one(&dir, &path).unwrap();
    assert!(new.identity().is_some() && new.identity() == shot.identity());
    assert!(meta::read(&path).unwrap().time.is_some());

    // następna korekta powstaje z oryginału, a poprzednia wersja czeka w Koszu; po sprawdzeniu usuwamy z niego tylko plik tego testu
    let (first, now) = (std::fs::read(&path).unwrap(), scan::one(&dir, &path).unwrap().jpg.unwrap());
    lit(l).overwrite_from(&hidden[0], &dir, &now, &Kit::default()).unwrap();
    assert!(std::fs::read(&hidden[0]).unwrap() == before && photoselector_core::kept::all(&path) == hidden);
    let mine: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| i.original_path() == photoselector_core::trashing::long(&path)).collect();
    assert_eq!(mine.len(), 1);
    std::fs::remove_file(&path).unwrap();
    trash::os_limited::restore_all(mine).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), first);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Po zapisie wiadomo, że zdjęcie ma już znak wodny, także po następnej poprawce i bez danych EXIF.
#[test]
fn saved_file_remembers_its_sign() {
    let dir = std::env::temp_dir().join(format!("photoselector-signed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let kit = Kit { sign: Some(std::sync::Arc::new(image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 255, 255, 255])))), ..Kit::default() };
    let sign = Edit {
        sign: Some(photoselector_core::sign::Sign { name: "Logo".into(), x: 1.0, y: 1.0, size: 0.2, power: 1.0, back: Default::default() }),
        ..Edit::default()
    };
    for (name, exif) in [("A.JPG", Some(exif(1))), ("B.JPG", None)] {
        let path = dir.join(name);
        std::fs::write(&path, analyze::encode_copy(&RgbImage::from_pixel(400, 300, image::Rgb([30, 60, 90])), None, exif.as_deref()).unwrap()).unwrap();
        let (plain, old) = (lit(Light { exposure: 0.5, ..Light::default() }).save(&path, &kit).unwrap(), meta::read(&path).unwrap());
        let marked = sign.save(&path, &kit).unwrap();
        let again = lit(Light { exposure: 0.5, ..Light::default() }).save(&marked, &kit).unwrap();
        assert_eq!([&path, &plain, &marked, &again].map(|p| scan::one(&dir, p).unwrap().signed), [false, false, true, true], "{name}");
        // komentarz niczego nie psuje: dane zdjęcia i obraz dalej się czytają
        assert_eq!(meta::read(&marked).unwrap(), meta::Meta { signed: true, recipe: true, dims: old.dims, ..old });
        assert_eq!(analyze::upright(&std::fs::read(&marked).unwrap()).unwrap().0.dimensions(), (400, 300));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Aparat zapisuje pionowe zdjęcie na boku, z obrotem w EXIF. Poprawiony plik jest już prosty, a ma zostać w swojej serii.
#[test]
fn turned_photo_stays_alike_after_a_correction() {
    let dir = std::env::temp_dir().join(format!("photoselector-turned-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let img = RgbImage::from_fn(640, 480, |x, y| image::Rgb(if x < 200 && y < 300 { [210, 200, 190] } else { [(x / 6) as u8 + 20, (y / 8) as u8 + 20, 50] }));
    for turn in 1..=8 {
        let path = dir.join(format!("A{turn}.JPG"));
        std::fs::write(&path, analyze::encode_copy(&img, None, Some(&exif(turn))).unwrap()).unwrap();
        let copy = lit(Light { exposure: 0.5, ..Light::default() }).save(&path, &Kit::default()).unwrap();
        let sig = |p: &std::path::Path| analyze::analyze(p, false).unwrap().info.sig;
        let same = series::similarity(&sig(&path), &sig(&copy));
        assert!(same > 0.97, "obrót {turn}: {same}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
