//! Zapis kadru na dysku: dane zdjęcia zostają, oryginał się nie zmienia, a kopia jest osobnym zdjęciem w tej samej serii.
use image::RgbImage;
use photoselector_core::{
    analyze,
    crop::Crop,
    edit::{Edit, Kit},
    meta, scan, series,
};

fn cut(crop: Crop) -> Edit {
    Edit { crop: Some(crop), ..Edit::default() }
}

/// Minimalny EXIF: aparat, obrót 6, data, rozmiar i wskaźnik do miniatury.
fn exif(le: bool) -> Vec<u8> {
    let n2 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let n4 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let entry = |tag: u16, kind: u16, count: u32, value: [u8; 4]| [&n2(tag)[..], &n2(kind), &n4(count), &value].concat();
    let short = |v: u16| {
        let b = n2(v);
        [b[0], b[1], 0, 0]
    };
    let mut t = [if le { &b"II"[..] } else { b"MM" }, &n2(42), &n4(8)].concat();
    // IFD0: 8..50, IFD EXIF: 50..92, data: 92..112, miniatura: 112
    t.extend([n2(3).to_vec(), entry(0x0110, 2, 4, *b"X-1\0"), entry(0x0112, 3, 1, short(6)), entry(0x8769, 4, 1, n4(50)), n4(112).to_vec()].concat());
    t.extend([n2(3).to_vec(), entry(0x9003, 2, 20, n4(92)), entry(0xA002, 4, 1, n4(400)), entry(0xA003, 3, 1, short(300)), n4(0).to_vec()].concat());
    t.extend(b"2026:12:06 10:11:12\0");
    t.extend([n2(1).to_vec(), entry(0x0201, 4, 1, n4(5)), n4(0).to_vec()].concat());
    [b"Exif\0\0".to_vec(), t].concat()
}

#[test]
fn crop_is_saved_next_to_an_untouched_original() {
    let dir = std::env::temp_dir().join(format!("photoselector-crop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for le in [true, false] {
        let path = dir.join(format!("DSCF{}.JPG", u8::from(le)));
        // plik leży na boku: po obrocie według EXIF ma 300 × 400
        let img = RgbImage::from_fn(400, 300, |x, y| image::Rgb([(x / 2) as u8, (y / 2) as u8, 90]));
        let before = analyze::encode_copy(&img, None, Some(&exif(le))).unwrap();
        std::fs::write(&path, &before).unwrap();
        let old = meta::read(&path).unwrap();
        assert_eq!((old.orientation, old.camera.as_str(), old.time.is_some()), (6, "X-1", true));

        let c = Crop { angle: 2.0, x: 0.05, y: 0.0, w: 0.5, h: 0.5 };
        let first = cut(c).save(&path, &Kit::default()).unwrap();
        let second = cut(c).save(&path, &Kit::default()).unwrap();
        assert!(first.ends_with(format!("DSCF{}_kadr.JPG", u8::from(le))) && second.ends_with(format!("DSCF{}_kadr2.JPG", u8::from(le))));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let new = meta::read(&first).unwrap();
        assert_eq!((new.orientation, new.camera, new.time), (1, old.camera, old.time));
        let bytes = std::fs::read(&first).unwrap();
        let (out, _) = analyze::upright(&bytes).unwrap();
        assert_eq!(out.dimensions(), (150, 200));
        // po obrocie w prawo oś x pliku biegnie w dół
        let (top, bottom) = (out.get_pixel(75, 5)[0], out.get_pixel(75, 195)[0]);
        assert!(bottom > top + 60, "{top} {bottom}");
        // stara miniatura odpięta, nowy rozmiar wpisany
        let e = meta::exif_for_copy(&bytes, 1, 1).unwrap();
        assert_eq!(e.len(), exif(le).len());
        assert!(cut(Crop { x: 0.4, ..c }).save(&path, &Kit::default()).is_err());
    }
    let (shots, errors) = scan::scan(&dir);
    assert!(errors.is_empty());
    assert_eq!(shots.len(), 6);
    // bez ocen nic nie jest podobne, więc razem trzymają się tylko kadry z oryginałem
    let groups = series::group(&shots, &vec![None; 6], series::level(0), &mut Default::default());
    assert_eq!(groups.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3]);
    let one = scan::one(&dir, &dir.join("DSCF1_kadr.JPG")).unwrap();
    assert!(shots.iter().any(|s| s.jpg == one.jpg && s.identity() == one.identity()));
    std::fs::remove_dir_all(&dir).unwrap();
}
