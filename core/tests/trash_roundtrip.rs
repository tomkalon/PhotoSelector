//! Prawdziwy Kosz, ale wyłącznie na plikach utworzonych przez test w katalogu tymczasowym.
use photoselector_core::{
    scan::{FileRef, stat},
    trashing,
};

#[test]
fn pair_goes_to_bin_and_comes_back() {
    let root = std::env::temp_dir().join(format!(
        "photoselector-it-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(root.join("JPG")).unwrap();
    let mk = |rel: &str| {
        std::fs::write(root.join(rel), rel).unwrap();
        let (size, mtime) = stat(&root.join(rel)).unwrap();
        FileRef { rel: rel.into(), size, mtime }
    };
    let pair = vec![mk("JPG\\a.jpg"), mk("a.raf")];
    let mut changed = vec![mk("b.jpg"), mk("b.raf")];
    changed[1].size += 1;
    mk("a-kopia.jpg");
    let r = trashing::to_bin(&root, &[pair, changed]).unwrap();
    assert_eq!(r.moved.len(), 2, "{r:?}");
    assert_eq!(r.failed.len(), 1);
    assert!(!root.join("a.raf").exists() && !root.join("JPG/a.jpg").exists());
    assert!(root.join("b.jpg").exists() && root.join("b.raf").exists() && root.join("a-kopia.jpg").exists());
    assert_eq!(r.items.len(), 2, "{r:?}");
    // Kolejna wersja tego samego pliku nie może zostać nadpisana ani przywrócona zamiast pierwszej.
    std::fs::write(root.join("a.raf"), "nowa").unwrap();
    assert!(trashing::restore(&r.items).is_err());
    assert!(!root.join("JPG/a.jpg").exists());
    assert_eq!(std::fs::read_to_string(root.join("a.raf")).unwrap(), "nowa");
    let (size, mtime) = stat(&root.join("a.raf")).unwrap();
    let newer = trashing::to_bin(&root, &[vec![FileRef { rel: "a.raf".into(), size, mtime }]]).unwrap();
    assert_eq!(newer.items.len(), 1);
    assert_eq!(trashing::restore(&r.items).unwrap(), 2);
    assert_eq!(std::fs::read_to_string(root.join("a.raf")).unwrap(), "a.raf");
    std::fs::rename(root.join("a.raf"), root.join("first.raf")).unwrap();
    assert_eq!(trashing::restore(&newer.items).unwrap(), 1);
    assert_eq!(std::fs::read_to_string(root.join("a.raf")).unwrap(), "nowa");
    assert_eq!(std::fs::read_to_string(root.join("JPG/a.jpg")).unwrap(), "JPG\\a.jpg");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 6);
    // Dwie sesje naraz, w obu plik o tej samej nazwie.
    std::fs::create_dir(root.join("druga")).unwrap();
    let (one, two) = (mk("b.jpg"), mk("druga\\b.jpg"));
    let second = root.join("druga");
    let r = trashing::to_bin_all(&[(&root, &[vec![one]]), (&second, &[vec![FileRef { rel: "b.jpg".into(), ..two }]])]).unwrap();
    assert_eq!(r.moved, [root.join("b.jpg"), second.join("b.jpg")].map(|p| p.to_string_lossy().into_owned()));
    assert!(!root.join("b.jpg").exists() && !second.join("b.jpg").exists());
    assert_eq!(trashing::restore(&r.items).unwrap(), 2);
    assert_eq!(std::fs::read_to_string(second.join("b.jpg")).unwrap(), "druga\\b.jpg");
    std::fs::remove_dir_all(&root).unwrap();
}
