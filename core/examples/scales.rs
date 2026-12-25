//! Energia szczegółów w trzech skalach dla najbardziej kontrastowych pól: scales <plik>...
use photoselector_core::{analyze::*, meta};
fn main() {
    for p in std::env::args().skip(1) {
        let Ok(b) = meta::jpg_bytes(p.as_ref()) else { continue };
        let i = image::load_from_memory(&b).unwrap().to_luma8();
        let (w, h) = (i.width() as usize, i.height() as usize);
        let g = Gray { w, h, px: i.as_raw().iter().map(|v| *v as f32 / 255.0).collect() };
        let k = (3000.0 / w.max(h) as f64).min(1.0);
        let g = shrink(&g, (w as f64 * k) as usize, (h as f64 * k) as usize);
        let (h2, q) = (shrink(&g, g.w / 2, g.h / 2), shrink(&g, g.w / 4, g.h / 4));
        let (f, h, c) = (detail(&g, 64), detail(&h2, 32), detail(&q, 16));
        let n = f.len().min(h.len()).min(c.len());
        let mut ix: Vec<usize> = (0..n).collect();
        ix.sort_by(|a, b| c[*b].total_cmp(&c[*a]));
        ix.truncate(n / 10);
        let med = |f: &dyn Fn(usize) -> f32| {
            let mut v: Vec<f32> = ix.iter().map(|i| f(*i)).collect();
            v.sort_by(f32::total_cmp);
            (v[v.len() / 2], v[v.len() * 4 / 5])
        };
        let (a, b, d) = (med(&|i| (f[i] / c[i]).sqrt()), med(&|i| (h[i] / c[i]).sqrt()), med(&|i| c[i].sqrt()));
        println!(
            "{:26} f/q {:.2} {:.2} | h/q {:.2} {:.2} | q {:.4} | ocena {:.0}",
            p.rsplit(['/', '\\']).next().unwrap(),
            a.0,
            a.1,
            b.0,
            b.1,
            d.0,
            sharpness(&g)
        );
    }
}
