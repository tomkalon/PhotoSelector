//! Recipe z aparatu zapisane w plikach: `film <plik JPG albo RAF>...`
use photoselector_core::film;
use std::path::Path;
fn main() {
    for f in std::env::args().skip(1) {
        let t = std::time::Instant::now();
        let film = film::of(Path::new(&f));
        println!("{f} ({:.1} ms)", t.elapsed().as_secs_f32() * 1000.0);
        for (k, v) in film.rows() {
            println!("  {k}: {v}");
        }
    }
}
