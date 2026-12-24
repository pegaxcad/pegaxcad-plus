//! Büyük yüzey süreleri: `cargo run --release -p pegax-tin --example olcum [nokta]`

use pegax_tin::{analysis, surface, Tin};
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1_000_000);
    let mut s = 1u64;
    let mut r = || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    let size = (n as f64).sqrt() * 5.0;
    let points: Vec<[f64; 3]> = (0..n)
        .map(|_| [r() * size, r() * size])
        .map(|[x, y]| [434_000.0 + x, 4_188_000.0 + y, 900.0 + 40.0 * pegax_geom::math::sin(x / 700.0) + y * 0.01])
        .collect();
    let mut t0 = Instant::now();
    let mut lap = |what: &str| {
        println!("{what}: {} ms", t0.elapsed().as_millis());
        t0 = Instant::now();
    };
    let b = surface::build(&points, &[], None, 0.0, "zemin").surface.expect("yüzey");
    lap(&format!("{n} noktadan {} üçgen", b.tri.len()));
    surface::inspect(&b, surface::LONG_FACTOR, surface::MIN_ANGLE_DEG);
    lap("kalite");
    let m = b.to_tin().expect("model");
    lap("hesap modeli");
    let t = Tin::new(m);
    lap("arama ızgarası");
    analysis::volume(&t, |_, _| 900.0, None, analysis::MAX_CELLS);
    lap("hacim");
    let c = analysis::contours(&t, analysis::suggest_interval(t.max[2] - t.min[2]), analysis::MAX_SEGMENTS);
    lap(&format!("{} eşyükselti", c.len()));
    analysis::slope_areas(&t.m);
    lap("eğim sınıfları");
    analysis::flow(&t, 400);
    lap("akış");
}
