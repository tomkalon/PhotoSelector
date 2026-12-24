//! Próbne uruchomienie prawdziwego programu, takie jak przed podmianą przy aktualizacji.
use std::process::Command;

#[test]
fn program_leaves_its_version_and_quits() {
    // obok programu, bo tak samo robi aktualizacja
    let exe = env!("CARGO_BIN_EXE_photoselector");
    let sign = std::path::Path::new(exe).with_extension(format!("{}.znak", std::process::id()));
    let run = || Command::new(exe).arg("--check").arg(&sign).status().unwrap();
    assert!(run().success());
    assert_eq!(std::fs::read_to_string(&sign).unwrap(), env!("CARGO_PKG_VERSION"));
    // istniejącego pliku nie nadpisuje
    assert!(!run().success());
    std::fs::remove_file(&sign).unwrap();
}
