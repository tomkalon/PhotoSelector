//! Okno z twarzami na rysunku z `tests/figures.cjs`: trzy osoby, środkowa ma zamknięte oczy.
use photoselector_core::{RgbImage, analyze, faces, imageops};

/// EXIF z samą orientacją.
fn turned(o: u8) -> Vec<u8> {
    [b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".as_slice(), &[o, 0, 0, 0], &[0; 4]].concat()
}

#[test]
fn portraits_go_from_left_to_right_also_in_a_turned_file() {
    let photo = include_bytes!("data/postacie.jpg");
    let dir = std::env::temp_dir().join(format!("photoselector-twarze-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let up: RgbImage = analyze::upright(photo).unwrap().0;
    // to samo zdjęcie zapisane bokiem i do góry nogami, tak jak robią to aparaty
    for (o, stored) in [(1, up.clone()), (3, imageops::rotate180(&up)), (6, imageops::rotate270(&up)), (8, imageops::rotate90(&up))] {
        let file = dir.join(format!("{o}.jpg"));
        std::fs::write(&file, analyze::encode_copy(&stored, None, Some(&turned(o))).unwrap()).unwrap();
        let all = analyze::portraits(&file).unwrap();
        assert_eq!(all.iter().map(|p| p.closed.is_some_and(|c| c > faces::CLOSED)).collect::<Vec<_>>(), [false, true, false], "orientacja {o}");
        for (p, x) in all.iter().zip([0.19, 0.42, 0.63]) {
            assert!((p.spot[0] - x).abs() < 0.03 && (0.08..0.16).contains(&p.spot[2]), "orientacja {o}: {:?}", p.spot);
            // wycinek jest kwadratem ustawionym prosto: tło i włosy u góry, ubranie na dole
            let cut = analyze::upright(&p.jpg).unwrap().0;
            assert!(cut.width() == cut.height() && cut.width() >= 200);
            let mid = cut.get_pixel(cut.width() / 2, cut.height() * 6 / 10).0;
            assert!(mid[0] > mid[2] + 30, "orientacja {o}: w środku nie ma skóry {mid:?}");
        }
    }
    std::fs::write(dir.join("pusty.jpg"), analyze::encode_copy(&RgbImage::from_pixel(900, 600, [90, 90, 90].into()), None, None).unwrap()).unwrap();
    assert_eq!(analyze::portraits(&dir.join("pusty.jpg")).unwrap(), vec![]);
    std::fs::write(dir.join("zly.jpg"), b"to nie jest zdjecie").unwrap();
    assert!(analyze::portraits(&dir.join("zly.jpg")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
