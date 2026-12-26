//! Cała ścieżka od skompresowanego JPG do rankingu i ponownego odczytu z cache.
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};
use photoselector_core::{scan, store::Store};

#[test]
fn jpeg_noise_and_ranking_survive_cache() {
    let root = std::env::temp_dir().join(format!(
        "photoselector-score-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let store = Store::new(root.join("data")).unwrap();
    let mut scores = Vec::new();
    for (name, level) in [("clean", 0), ("light", 8), ("heavy", 32), ("white", 0)] {
        let rel = format!("{name}.jpg");
        let path = root.join(&rel);
        let mut r = 42u32;
        let pixels: Vec<u8> = (0..640 * 480)
            .map(|i| {
                r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let grain = ((r >> 24) as i32 - 128) * level / 128;
                let tone = if i % 640 < 320 { 96 } else { 160 };
                if name == "white" { 255 } else { (tone + grain) as u8 }
            })
            .collect();
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 93).encode(&pixels, 640, 480, ExtendedColorType::L8).unwrap();
        std::fs::write(&path, jpeg).unwrap();
        let (size, mtime) = scan::stat(&path).unwrap();
        let file = scan::FileRef { rel, size, mtime };
        let a = store.analysis(&root, &file).unwrap();
        let cached = store.analysis(&root, &file).unwrap();
        assert_eq!(a.noise, cached.noise);
        assert_eq!(a.total, cached.total);
        assert_eq!(a.total, 0.75 * a.sharp + 0.25 * a.expo);
        assert!(store.thumb(&root, &file).is_file());
        // małe zdjęcie służy jako podgląd bez przekodowania
        assert_eq!(store.view(&root, &file).unwrap().0, std::fs::read(&path).unwrap());
        println!("{name}: noise {:?}, sharp {}, expo {}", a.noise, a.sharp, a.expo);
        scores.push(a);
    }
    let [clean, light, heavy, white] = &scores[..] else { unreachable!() };
    assert!(clean.noise.unwrap() < light.noise.unwrap());
    assert!(light.noise.unwrap() < heavy.noise.unwrap());
    assert!(light.clarity().unwrap() > heavy.clarity().unwrap());
    assert!(light.sharp <= clean.sharp + 2.0);
    assert!(heavy.sharp <= clean.sharp + 2.0);
    assert_eq!(white.noise, None);
    assert_eq!(white.blown, 1.0);
    assert!(white.expo < clean.expo);
    // antywirus potrafi przez chwilę trzymać świeży plik, a to tylko sprzątanie
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn screen_view_is_small_upright_and_limited() {
    let root = std::env::temp_dir().join(format!("photoselector-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let store = Store::new(root.join("data")).unwrap();
    // 4000 × 3000 z orientacją 6: po obrocie pionowe, lewy górny róg pliku trafia w prawy górny
    let img = image::RgbImage::from_fn(4000, 3000, |x, y| image::Rgb(if x < 1000 && y < 1000 { [250, 20, 20] } else { [90, 90, 90] }));
    let mut jpg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpg, 90).encode_image(&img).unwrap();
    let exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let mut data = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, exif.len() as u8 + 2];
    data.extend_from_slice(exif);
    // skrócony segment ICC: podgląd ma przenieść profil bez zmian
    let icc = b"profil testowy";
    data.extend_from_slice(&[0xFF, 0xE2, 0, 2 + 14 + icc.len() as u8]);
    data.extend_from_slice(b"ICC_PROFILE\0\x01\x01");
    data.extend_from_slice(icc);
    data.extend_from_slice(&jpg[2..]);
    std::fs::write(root.join("a.jpg"), data).unwrap();
    let (size, mtime) = scan::stat(&root.join("a.jpg")).unwrap();
    let file = scan::FileRef { rel: "a.jpg".into(), size, mtime };
    let a = store.analysis(&root, &file).unwrap();
    assert_eq!((a.width, a.height), (3000, 4000));
    for _ in 0..2 {
        // raz z analizy, raz utworzony od nowa po opróżnieniu pamięci podręcznej
        let bytes = store.view(&root, &file).unwrap().0;
        assert!(bytes.windows(icc.len()).any(|w| w == icc), "profil kolorów zostaje");
        let v = image::load_from_memory(&bytes).unwrap().into_rgb8();
        assert_eq!(v.dimensions(), (1920, 2560));
        assert!(v.get_pixel(1800, 100)[0] > 200 && v.get_pixel(100, 100)[0] < 120);
        assert_eq!(store.trim_views(u64::MAX), 0);
        // plik trzymany przez antywirusa zostaje do następnego razu, więc próbujemy przez chwilę
        assert!((0..50).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(40));
            store.trim_views(0) == 1
        }));
    }
    // uszkodzony JPG oddajemy przeglądarce bez zmian
    std::fs::write(root.join("zly.jpg"), b"\xFF\xD8zepsuty").unwrap();
    let (size, mtime) = scan::stat(&root.join("zly.jpg")).unwrap();
    let bad = scan::FileRef { rel: "zly.jpg".into(), size, mtime };
    assert!(store.analysis(&root, &bad).is_err());
    let (bytes, warning) = store.view(&root, &bad).unwrap();
    assert!(bytes == b"\xFF\xD8zepsuty" && warning.is_some());
    // sprzątanie rusza tylko pliki starej pamięci podręcznej
    let cache = root.join("data/cache");
    std::fs::create_dir(cache.join("3")).unwrap();
    for name in ["0123456789abcdef.jpg", "3/0123456789abcdef.json", "moje.jpg"] {
        std::fs::write(cache.join(name), b"x").unwrap();
    }
    assert_eq!(store.tidy(), 2);
    assert!(cache.join("moje.jpg").is_file() && !cache.join("3").exists());
    assert!(store.thumb(&root, &file).is_file());
    // kilku chętnych naraz dostaje ten sam wynik i nikt się nie zakleszcza
    let views: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|_| s.spawn(|| store.view(&root, &file).unwrap().0)).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert!(views.iter().all(|v| *v == views[0]));
    // antywirus potrafi przez chwilę trzymać świeży plik, a to tylko sprzątanie
    let _ = std::fs::remove_dir_all(&root);
}
