//! Jak miara ostrości reaguje na znane rozmycie: calib <plik>...
use photoselector_core::{analyze::*, meta};
use rayon::prelude::*;
fn gauss(g: &Gray, s: f32) -> Gray {
    let r = (s * 3.0).ceil() as i32;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * s * s)).exp()).collect();
    blur(&blur(g, &k, 1), &k, g.w)
}
fn blur(g: &Gray, k: &[f32], step: usize) -> Gray {
    let sum: f32 = k.iter().sum();
    let r = k.len() / 2;
    let px = (0..g.px.len())
        .into_par_iter()
        .map(|i| {
            k.iter()
                .enumerate()
                .map(|(j, v)| {
                    let p = i as i64 + (j as i64 - r as i64) * step as i64;
                    v * g.px[p.clamp(0, g.px.len() as i64 - 1) as usize]
                })
                .sum::<f32>()
                / sum
        })
        .collect();
    Gray { w: g.w, h: g.h, px }
}
fn stats(g: &Gray) -> String {
    let fine = detail(g, 64);
    let half = shrink(g, g.w / 2, g.h / 2);
    let q = shrink(g, g.w / 4, g.h / 4);
    let (c, d) = (detail(&half, 32), detail(&q, 16));
    let n = fine.len().min(c.len()).min(d.len());
    // pola wybrane po grubych szczegółach, czyli niezależnie od szumu
    let mut ix: Vec<usize> = (0..n).collect();
    ix.sort_by(|a, b| d[*b].total_cmp(&d[*a]));
    let top = &ix[..n / 10];
    let mut r: Vec<f32> = top.iter().map(|i| (fine[*i] / d[*i].max(1e-9)).sqrt()).collect();
    r.sort_by(f32::total_cmp);
    let mut f = fine.clone();
    f.sort_by(f32::total_cmp);
    format!("teraz {:5.1} | f/d p50 {:.3} p80 {:.3} | lap p95 {:.4}", sharpness(g), r[r.len() / 2], r[r.len() * 4 / 5], f[f.len() * 95 / 100].sqrt())
}
fn main() {
    for p in std::env::args().skip(1) {
        let b = meta::jpg_bytes(p.as_ref()).unwrap();
        let i = image::load_from_memory(&b).unwrap().to_rgb8();
        let (w, h) = (i.width() as usize, i.height() as usize);
        let g = Gray {
            w,
            h,
            px: i.as_raw().as_chunks::<3>().0.iter().map(|p| (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0).collect(),
        };
        let k = (3000.0 / w.max(h) as f64).min(1.0);
        let dn = |g: &Gray| shrink(g, (w as f64 * k) as usize, (h as f64 * k) as usize);
        println!("{}", p.rsplit(['/', '\\']).next().unwrap());
        println!("  oryginał   {}", stats(&dn(&g)));
        for s in [1.0, 2.0, 4.0] {
            println!("  gauss {s}    {}", stats(&dn(&gauss(&g, s))));
        }
        println!("  ruch 9 px  {}", stats(&dn(&blur(&g, &[1.0; 9], 1))));
    }
}
