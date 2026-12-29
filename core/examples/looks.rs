//! Nowe style obok siebie: `looks <arkusz.jpg> <szerokość kafelka> <style po przecinku albo plik .json z poprawkami> <zdjęcie[@x,y,w,h]>...`
use image::{RgbImage, imageops};
use photoselector_core::{
    analyze,
    color::Color,
    edit::{Edit, Kit},
};
use rayon::prelude::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: u32 = a[1].parse().unwrap();
    let edits: Vec<Edit> = if a[2].ends_with(".json") {
        serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap()
    } else {
        let one = |id: &str| Edit { color: Color { style: id.trim_matches('-').into(), ..Color::default() }, ..Edit::default() };
        a[2].split(',').map(one).collect()
    };
    let rows: Vec<Vec<RgbImage>> = a[3..]
        .par_iter()
        .map(|f| {
            let (path, cut) = f.rsplit_once('@').map_or((f.as_str(), None), |(p, c)| (p, Some(c)));
            let mut img = analyze::upright(&std::fs::read(path).unwrap()).map_or_else(|_| image::open(path).unwrap().to_rgb8(), |r| r.0);
            if let Some(c) = cut {
                let v: Vec<u32> = c.split(',').map(|v| v.parse().unwrap()).collect();
                img = imageops::crop_imm(&img, v[0], v[1], v[2], v[3]).to_image();
            }
            let view = imageops::thumbnail(&img, w, w * img.height() / img.width());
            edits.iter().map(|e| e.apply(view.clone(), &Kit::default()).unwrap()).collect()
        })
        .collect();
    let h: u32 = rows.iter().map(|r| r[0].height() + 6).sum();
    // z ramką obraz jest szerszy
    let w = rows.iter().flatten().map(RgbImage::width).max().unwrap_or(w);
    let mut sheet = RgbImage::new(edits.len() as u32 * (w + 6), h);
    let mut y = 0;
    for r in &rows {
        for (x, t) in r.iter().enumerate() {
            imageops::replace(&mut sheet, t, x as i64 * i64::from(w + 6), y);
        }
        y += i64::from(r[0].height() + 6);
    }
    sheet.save(&a[0]).unwrap();
}
