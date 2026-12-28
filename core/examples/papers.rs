//! Kartki i podpisy na próbę: `cargo run --release -p photoselector-core --example papers -- zdjecie.jpg folder`.
use photoselector_core::{RgbImage, analyze, effect::caption::*, effect::*};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (img, _) = analyze::upright(&std::fs::read(&args[0]).unwrap()).unwrap();
    let dir = Path::new(&args[1]);
    let words = |form| Caption { title: Words::new("Bazylika Santa Croce, Florencja"), author: Words::new("fot. Jan Kowalski"), form, ..Caption::default() };
    let save = |name: String, e: &Effects| {
        assert!(e.valid());
        let out: RgbImage = e.finish(img.clone(), 1.0, None);
        std::fs::write(dir.join(name + ".jpg"), analyze::encode_copy(&out, None, None).unwrap()).unwrap();
    };
    let forms = [Form::Book, Form::Plate, Form::Postcard, Form::Etching, Form::Press];
    for (n, kind) in
        [BackKind::White, BackKind::Plain, BackKind::Cream, BackKind::Pulp, BackKind::Notebook, BackKind::Cardboard, BackKind::Album].into_iter().enumerate()
    {
        for (state, old) in [("czysta", None), ("srednia", Some((0.45, 0.35, 0.0))), ("mocna", Some((0.95, 0.9, 0.6)))] {
            let old = old.map(|(yellow, texture, wear)| Paper { yellow, texture, wear, layout: 0, ..Paper::default() });
            let back = Back { kind, size: 0.62, shade: 0.3, old, ..Back::default() };
            save(format!("{n}-{kind:?}-{state}"), &Effects { seed: 11 + n as u32, back: Some(back), caption: Some(words(forms[n % 5])), ..Effects::default() });
        }
    }
    for form in forms {
        let frame = Frame { color: if form == Form::Plate { FrameColor::Black } else { FrameColor::Cream }, ..Frame::default() };
        save(format!("ramka-{form:?}"), &Effects { seed: 5, frame: Some(frame), caption: Some(words(form)), ..Effects::default() });
    }
}
